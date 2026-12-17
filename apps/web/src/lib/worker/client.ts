import { transfer, wrap, type Remote } from 'comlink';
import { isOmitted, isRejected, isValidSpec } from '../spec';
import type { AnalyzeErrorKind, AnalyzeResult, CoreApi } from './core-api';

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

/** Result of `CoreClient.analyze`. */
export type ClientAnalyzeResult =
	| (Extract<AnalyzeResult, { status: 'ok' }> & {
			/** Specs dropped because they failed the UI-side check. */
			droppedSpecs: number;
	  })
	| ClientError;

/** Result of `CoreClient.version`. */
export type VersionResult =
	{ status: 'ok'; version: string } | { status: 'stopped' } | { status: 'failed' };

/** Options of `CoreClient.analyze`. */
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
		const timer = setTimeout(() => this.#stop(live, 'timeout'), timeoutMs);
		let result: AnalyzeResult | ClientError;
		try {
			result = await Promise.race([
				live.connection.api.analyze(transfer(buffer, [buffer]), seed),
				live.connection.failed,
				live.stopped
			]);
		} catch {
			result = { status: 'error', kind: 'internal' };
		} finally {
			clearTimeout(timer);
		}
		if (result.status === 'ok' && !Array.isArray(result.analysis?.specs)) {
			result = { status: 'error', kind: 'internal' };
		}
		if (result.status === 'error') {
			if (result.kind === 'internal') this.#stop(live, 'internal');
			return result;
		}
		const specs = result.analysis.specs.filter(isValidSpec);
		// The debug lists are optional: malformed entries are dropped, not fatal.
		const list = <T>(value: unknown, isValid: (item: unknown) => item is T): T[] =>
			Array.isArray(value) ? value.filter(isValid) : [];
		return {
			...result,
			analysis: {
				...result.analysis,
				specs,
				rejected: list(result.analysis.rejected, isRejected),
				omitted: list(result.analysis.omitted, isOmitted)
			},
			droppedSpecs: result.analysis.specs.length - specs.length
		};
	}

	/**
	 * Stops the worker. Calls still waiting on it resolve to `cancelled`; a
	 * later call starts a new worker.
	 */
	terminate(): void {
		if (this.#live) this.#stop(this.#live, 'cancelled');
	}

	#stop(live: Live, kind: ClientErrorKind): void {
		live.stop(kind);
		if (this.#live === live) this.#live = null;
	}
}

/** A running connection, and a promise that settles once it is stopped. */
interface Live {
	connection: CoreConnection;
	/** Resolves when `stop` is first called, so that pending calls settle. */
	stopped: Promise<ClientError>;
	stop(kind: ClientErrorKind): void;
}

function start(connection: CoreConnection): Live {
	let resolve: (error: ClientError) => void = () => {};
	const stopped = new Promise<ClientError>((r) => (resolve = r));
	return {
		connection,
		stopped,
		stop: (kind) => {
			connection.terminate();
			resolve({ status: 'error', kind });
		}
	};
}
