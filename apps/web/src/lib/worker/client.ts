import { transfer, wrap, type Remote } from 'comlink';
import { isValidSpec } from '../spec';
import type { AnalyzeResult, CoreApi } from './core-api';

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

/** Result of `CoreClient.analyze`. */
export type ClientAnalyzeResult =
	| (Extract<AnalyzeResult, { status: 'ok' }> & {
			/** Specs dropped because they failed the UI-side check. */
			droppedSpecs: number;
	  })
	| Extract<AnalyzeResult, { status: 'error' }>;

/**
 * Talks to the core worker and recovers from its failures: if the worker
 * crashes, runs out of memory or reports an internal error, the call resolves
 * to `{ status: 'error', kind: 'internal' }` and the next call starts a fresh
 * worker. The UI never waits on a dead worker.
 */
export class CoreClient {
	#live: Live | null = null;
	readonly #connect: () => CoreConnection;

	constructor(connect: () => CoreConnection = connectCore) {
		this.#connect = connect;
	}

	/**
	 * Analyzes a whole file. The buffer is transferred to the worker (not
	 * copied) and is detached afterwards.
	 */
	async analyze(buffer: ArrayBuffer, seed = DEFAULT_SEED): Promise<ClientAnalyzeResult> {
		let live: Live;
		try {
			live = this.#live ??= start(this.#connect());
		} catch {
			return { status: 'error', kind: 'internal' };
		}
		let result: AnalyzeResult;
		try {
			result = await Promise.race([
				live.connection.api.analyze(transfer(buffer, [buffer]), seed),
				live.connection.failed,
				live.stopped
			]);
		} catch {
			result = { status: 'error', kind: 'internal' };
		}
		if (result.status === 'ok' && !Array.isArray(result.analysis?.specs)) {
			result = { status: 'error', kind: 'internal' };
		}
		if (result.status === 'error') {
			if (result.kind === 'internal') this.#stop(live);
			return result;
		}
		const specs = result.analysis.specs.filter(isValidSpec);
		return {
			...result,
			analysis: { ...result.analysis, specs },
			droppedSpecs: result.analysis.specs.length - specs.length
		};
	}

	/**
	 * Stops the worker. Calls still waiting on it resolve to an internal
	 * error; a later call starts a new worker.
	 */
	terminate(): void {
		if (this.#live) this.#stop(this.#live);
	}

	#stop(live: Live): void {
		live.stop();
		if (this.#live === live) this.#live = null;
	}
}

/** A running connection, and a promise that rejects once it is stopped. */
interface Live {
	connection: CoreConnection;
	/** Rejects when `stop` is called, so that pending calls settle. */
	stopped: Promise<never>;
	stop(): void;
}

function start(connection: CoreConnection): Live {
	let reject: (error: Error) => void = () => {};
	const stopped = new Promise<never>((_, r) => (reject = r));
	stopped.catch(() => {});
	return {
		connection,
		stopped,
		stop: () => {
			connection.terminate();
			reject(new Error('The core worker was stopped.'));
		}
	};
}
