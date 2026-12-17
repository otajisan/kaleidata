import { transfer, wrap, type Remote } from 'comlink';
import { isBinding, isOmitted, isReason, isRejected, isValidSpec } from '../spec';
import type { Binding, ChartKind, ChartSpec } from '../spec';
import type { AnalyzeErrorKind, AnalyzeResult, CoreApi, RebuildResult } from './core-api';

/** A connection to the core worker. */
export interface CoreConnection {
	/** Proxy to the API running in the worker. */
	api: Remote<CoreApi>;
	/**
	 * Rejects if the worker script fails to load or throws. Calls through `api`
	 * never settle in that case, so race them against this.
	 */
	failed: Promise<never>;
	/** Stops the worker. */
	terminate(): void;
}

/** Starts the core worker. All heavy work runs there, off the UI thread. */
export function connectCore(): CoreConnection {
	const worker = new Worker(new URL('./core.worker.ts', import.meta.url), { type: 'module' });
	const failed = new Promise<never>((_, reject) => {
		// Not `once`: every error must be suppressed, because the default handler
		// would log details that may include user data.
		worker.addEventListener('error', (event) => {
			event.preventDefault();
			reject(new Error('The core worker failed.'));
		});
		// A message that cannot be deserialized is lost; treat it as a failure.
		worker.addEventListener('messageerror', () => {
			reject(new Error('The core worker failed.'));
		});
	});
	// Avoid an unhandled rejection when nobody is waiting on `failed`.
	failed.catch(() => {});
	return { api: wrap<CoreApi>(worker), failed, terminate: () => worker.terminate() };
}

/** Seed for sampling. Fixed so that the same file gives the same charts. */
export const DEFAULT_SEED = 0x6b616c65;

/** How long an analysis may run before the worker is stopped. */
export const DEFAULT_TIMEOUT_MS = 60_000;

/**
 * Why a call ended without a result, besides the core's own errors:
 * `timeout` (it ran too long) and `cancelled` (`terminate` was called).
 */
export type ClientErrorKind = AnalyzeErrorKind | 'timeout' | 'cancelled';

type ClientError = { status: 'error'; kind: ClientErrorKind };

/** Why the worker itself gave no answer. */
type WorkerErrorKind = 'internal' | 'timeout' | 'cancelled';
type WorkerError = { status: 'error'; kind: WorkerErrorKind };

/** Result of `CoreClient.analyze`. */
export type ClientAnalyzeResult =
	| (Extract<AnalyzeResult, { status: 'ok' }> & {
			/** Specs dropped because they failed the UI-side check. */
			droppedSpecs: number;
	  })
	| ClientError;

/** Result of `CoreClient.rebuild`. */
export type ClientRebuildResult =
	| Exclude<RebuildResult, { status: 'error' }>
	| { status: 'error'; kind: 'no_table' | 'internal' | 'timeout' | 'cancelled' };

/** Result of `CoreClient.version`. */
export type VersionResult =
	{ status: 'ok'; version: string } | { status: 'stopped' } | { status: 'failed' };

/** Options of `CoreClient.analyze` and `CoreClient.rebuild`. */
export interface AnalyzeOptions {
	/** Seed for sampling. */
	seed?: number;
	/** Time limit in milliseconds. */
	timeoutMs?: number;
}

/**
 * Talks to the core worker and recovers from its failures: if the worker
 * crashes, runs out of memory, reports an internal error or runs past the
 * time limit, it is stopped, the call resolves to an error, and the next call
 * starts a fresh worker. The UI never waits on a dead or stuck worker.
 */
export class CoreClient {
	#live: Live | null = null;
	readonly #connect: () => CoreConnection;

	constructor(connect: () => CoreConnection = connectCore) {
		this.#connect = connect;
	}

	/**
	 * Starts the worker if needed and returns the core version. Call it early
	 * so that the worker and the WASM module are loaded before the first file
	 * arrives. `stopped` means the worker was stopped meanwhile (cancel or
	 * timeout), which says nothing about whether it works.
	 */
	async version(): Promise<VersionResult> {
		let live: Live;
		try {
			live = this.#live ??= start(this.#connect());
		} catch {
			return { status: 'failed' };
		}
		let version: string | ClientError;
		try {
			version = await Promise.race([
				live.connection.api.version(),
				live.connection.failed,
				live.stopped
			]);
		} catch {
			version = { status: 'error', kind: 'internal' };
		}
		if (typeof version === 'string') return { status: 'ok', version };
		if (version.kind === 'timeout' || version.kind === 'cancelled') return { status: 'stopped' };
		// Do not keep a worker that could not start; the next call starts a new one.
		this.#stop(live, 'internal');
		return { status: 'failed' };
	}

	/**
	 * Analyzes a whole file. The buffer is transferred to the worker (not
	 * copied) and is detached afterwards. Never rejects.
	 */
	async analyze(buffer: ArrayBuffer, options: AnalyzeOptions = {}): Promise<ClientAnalyzeResult> {
		const { seed = DEFAULT_SEED, timeoutMs = DEFAULT_TIMEOUT_MS } = options;
		let live: Live;
		try {
			live = this.#live ??= start(this.#connect());
		} catch {
			return { status: 'error', kind: 'internal' };
		}
		let result: AnalyzeResult | WorkerError = await this.#call<AnalyzeResult>(
			live,
			timeoutMs,
			async (api) => api.analyze(transfer(buffer, [buffer]), seed)
		);
		if (result.status === 'ok' && !Array.isArray(result.analysis?.specs)) {
			result = { status: 'error', kind: 'internal' };
		}
		if (result.status === 'error') {
			if (result.kind === 'internal') this.#stop(live, 'internal');
			return result;
		}
		// A spec and its binding are kept or dropped together, so that the two
		// lists stay in step.
		const bindings: unknown = result.analysis.bindings;
		const specs: ChartSpec[] = [];
		const kept: Binding[] = [];
		result.analysis.specs.forEach((spec: unknown, i) => {
			const binding: unknown = Array.isArray(bindings) ? bindings[i] : undefined;
			if (!isValidSpec(spec) || !isBinding(binding)) return;
			specs.push(spec);
			kept.push(binding);
		});
		// The debug lists are optional: malformed entries are dropped, not fatal.
		const list = <T>(value: unknown, isValid: (item: unknown) => item is T): T[] =>
			Array.isArray(value) ? value.filter(isValid) : [];
		return {
			...result,
			analysis: {
				...result.analysis,
				specs,
				bindings: kept,
				rejected: list(result.analysis.rejected, isRejected),
				omitted: list(result.analysis.omitted, isOmitted)
			},
			droppedSpecs: result.analysis.specs.length - specs.length
		};
	}

	/**
	 * Builds one chart of the last file analyzed from an edited binding
	 * (ADR-0020). Never rejects. A worker that fails or runs past the time
	 * limit is stopped, and its file is gone with it: later calls give
	 * `no_table` until a file is analyzed again. Do not call it while `analyze`
	 * runs: the binding would be applied to the new file.
	 */
	async rebuild(
		kind: ChartKind,
		binding: Binding,
		options: AnalyzeOptions = {}
	): Promise<ClientRebuildResult> {
		const { seed = DEFAULT_SEED, timeoutMs = DEFAULT_TIMEOUT_MS } = options;
		const live = this.#live;
		// A new worker would have no file either.
		if (!live) return { status: 'error', kind: 'no_table' };
		const result = await this.#call<RebuildResult>(live, timeoutMs, async (api) =>
			api.rebuild({ kind, binding, seed })
		);
		if (result.status === 'ok' && isValidSpec(result.spec)) return result;
		if (result.status === 'rejected' && isReason(result.reason)) return result;
		const error = result.status === 'error' ? result.kind : 'internal';
		if (error === 'internal') this.#stop(live, 'internal');
		return { status: 'error', kind: error };
	}

	/**
	 * Waits for a call to the worker, its failure, its stop or the time limit
	 * (which stops it), whichever comes first. Never rejects.
	 */
	async #call<T>(
		live: Live,
		timeoutMs: number,
		call: (api: Remote<CoreApi>) => Promise<T>
	): Promise<T | WorkerError> {
		const timer = setTimeout(() => this.#stop(live, 'timeout'), timeoutMs);
		try {
			return await Promise.race([call(live.connection.api), live.connection.failed, live.stopped]);
		} catch {
			return { status: 'error', kind: 'internal' };
		} finally {
			clearTimeout(timer);
		}
	}

	/**
	 * Stops the worker. Calls still waiting on it resolve to `cancelled`; a
	 * later call starts a new worker.
	 */
	terminate(): void {
		if (this.#live) this.#stop(this.#live, 'cancelled');
	}

	#stop(live: Live, kind: WorkerErrorKind): void {
		live.stop(kind);
		if (this.#live === live) this.#live = null;
	}
}

/** A running connection, and a promise that settles once it is stopped. */
interface Live {
	connection: CoreConnection;
	/** Resolves when `stop` is first called, so that pending calls settle. */
	stopped: Promise<WorkerError>;
	stop(kind: WorkerErrorKind): void;
}

function start(connection: CoreConnection): Live {
	let resolve: (error: WorkerError) => void = () => {};
	const stopped = new Promise<WorkerError>((r) => (resolve = r));
	return {
		connection,
		stopped,
		stop: (kind) => {
			connection.terminate();
			resolve({ status: 'error', kind });
		}
	};
}
