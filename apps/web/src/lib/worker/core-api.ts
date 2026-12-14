import { version } from '#wasm';

/**
 * API that the core worker exposes to the UI thread through Comlink.
 *
 * Keep it small and pass only plain, serializable values. Never log or
 * report user data from here (see ADR-0001).
 */
export interface CoreApi {
	/** Returns the version of the bundled `kaleidata-core`. */
	version(): Promise<string>;
}

/**
 * Creates the API. Every method waits for `ready` (the WASM initialization)
 * so that calls made before initialization finishes are not lost.
 */
export function createCoreApi(ready: Promise<unknown>): CoreApi {
	return {
		async version() {
			await ready;
			return version();
		}
	};
}
