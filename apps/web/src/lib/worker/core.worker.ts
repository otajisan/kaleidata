import { expose } from 'comlink';
import init from '#wasm';
import { createCoreApi } from './core-api';

// Expose synchronously so that no message is dropped while the WASM module loads.
expose(createCoreApi(init()));
