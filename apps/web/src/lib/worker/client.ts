import { wrap, type Remote } from 'comlink';
import type { CoreApi } from './core-api';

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
	});
	// Avoid an unhandled rejection when nobody is waiting on `failed`.
	failed.catch(() => {});
	return { api: wrap<CoreApi>(worker), failed, terminate: () => worker.terminate() };
}
