import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { initSync } from '#wasm';
import { createCoreApi } from './core-api';

// Requires `pnpm build:wasm` to have generated the bindings.
const wasmUrl = new URL('../../../generated/wasm/kaleidata_wasm_bg.wasm', import.meta.url);

describe('createCoreApi', () => {
	it('returns the core version once the WASM module is ready', async () => {
		const api = createCoreApi(Promise.resolve(initSync({ module: readFileSync(wasmUrl) })));
		await expect(api.version()).resolves.toMatch(/^\d+\.\d+\.\d+/);
	});

	it('waits for initialization before calling into WASM', async () => {
		let resolveReady: () => void = () => {};
		const ready = new Promise<void>((resolve) => (resolveReady = resolve));
		const api = createCoreApi(ready);
		let settled = false;
		const pending = api.version().then((v) => {
			settled = true;
			return v;
		});
		await Promise.resolve();
		expect(settled).toBe(false);
		resolveReady();
		await expect(pending).resolves.toMatch(/^\d+\.\d+\.\d+/);
	});
});
