import { wrap, type Remote } from 'comlink';
import type { CoreApi } from './core-api';

/** A connection to the core worker. */
export interface CoreConnection {
	/** Proxy to the API running in the worker. */
	api: Remote<CoreApi>;
	/** Stops the worker. */
	terminate(): void;
}

/** Starts the core worker. All heavy work runs there, off the UI thread. */
export function connectCore(): CoreConnection {
	const worker = new Worker(new URL('./core.worker.ts', import.meta.url), { type: 'module' });
	return { api: wrap<CoreApi>(worker), terminate: () => worker.terminate() };
}
