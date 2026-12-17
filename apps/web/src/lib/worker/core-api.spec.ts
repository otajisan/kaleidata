import { readFileSync } from 'node:fs';
import { beforeAll, describe, expect, it } from 'vitest';
import { initSync } from '#wasm';
import { COLUMN_FIELDS } from '../charts/edit';
import { isValidSpec } from '../spec';
import { createCoreApi } from './core-api';

// Requires `pnpm build:wasm` to have generated the bindings.
const wasmUrl = new URL('../../../generated/wasm/kaleidata_wasm_bg.wasm', import.meta.url);

/** Reads a synthetic fixture into a fresh ArrayBuffer, as `File.arrayBuffer()` would. */
const fixture = (path: string): ArrayBuffer => {
	const bytes = readFileSync(new URL(`../../../../../fixtures/${path}`, import.meta.url));
	return bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength);
};

describe('createCoreApi', () => {
	// Each test must work on its own, so initialize WASM here rather than in a test.
	beforeAll(() => {
		initSync({ module: readFileSync(wasmUrl) });
	});

	it('returns the core version once the WASM module is ready', async () => {
		const api = createCoreApi(Promise.resolve());
		await expect(api.version()).resolves.toMatch(/^\d+\.\d+\.\d+/);
	});

	it('rejects when initialization fails', async () => {
		const api = createCoreApi(Promise.reject(new Error('init failed')));
		await expect(api.version()).rejects.toThrow('The core failed to start.');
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

	it('analyzes a CSV file into valid chart specs', async () => {
		const result = await createCoreApi(Promise.resolve()).analyze(fixture('csv/sales.csv'), 1);
		expect(result.status).toBe('ok');
		if (result.status !== 'ok') return;
		expect(result.encoding).toBe('utf-8');
		expect(result.analysis.format).toEqual({
			type: 'delimited',
			delimiter: 'comma',
			has_header: true
		});
		expect(result.analysis.schema.columns.map((c) => c.name)).toEqual([
			'region',
			'product',
			'units',
			'price',
			'date'
		]);
		const kinds = new Set(result.analysis.specs.map((s) => s.kind));
		expect([...kinds]).toEqual([
			'table',
			'bar',
			'line',
			'histogram',
			'boxplot',
			'scatter',
			'pie',
			'treemap',
			'heatmap'
		]);
		expect(result.analysis.specs.every(isValidSpec)).toBe(true);
	});

	it('decodes Shift_JIS before reading', async () => {
		const result = await createCoreApi(Promise.resolve()).analyze(
			fixture('encoding/shift_jis.csv'),
			1
		);
		expect(result.status).toBe('ok');
		if (result.status !== 'ok') return;
		expect(result.encoding).toBe('shift_jis');
		expect(result.hasInvalidBytes).toBe(false);
		expect(result.analysis.schema.columns[0]?.name).toBe('地域');
	});

	it('reads JSON', async () => {
		const result = await createCoreApi(Promise.resolve()).analyze(fixture('json/objects.json'), 1);
		expect(result.status).toBe('ok');
		if (result.status !== 'ok') return;
		expect(result.analysis.format).toEqual({ type: 'json' });
		expect(result.analysis.specs.length).toBeGreaterThan(0);
	});

	it('returns the error kind only for unreadable input', async () => {
		const api = createCoreApi(Promise.resolve());
		await expect(api.analyze(new ArrayBuffer(0), 1)).resolves.toEqual({
			status: 'error',
			kind: 'empty_input'
		});
		const broken = new TextEncoder().encode('[{"secret": ');
		await expect(api.analyze(broken.buffer, 1)).resolves.toEqual({
			status: 'error',
			kind: 'invalid_json'
		});
	});

	it('reports an internal error instead of rejecting, and stays broken', async () => {
		const api = createCoreApi(Promise.reject(new Error('secret detail')));
		const internal = { status: 'error', kind: 'internal' };
		await expect(api.analyze(fixture('csv/sales.csv'), 1)).resolves.toEqual(internal);
		await expect(api.analyze(fixture('csv/sales.csv'), 1)).resolves.toEqual(internal);
	});

	it('rebuilds charts of the last file', async () => {
		const api = createCoreApi(Promise.resolve());
		// The WASM instance is shared by the tests of this file: start without a table.
		await api.analyze(new ArrayBuffer(0), 1);
		const request = { kind: 'bar', binding: { channels: { x: 0 } }, seed: 1 } as const;
		await expect(api.rebuild(request)).resolves.toEqual({ status: 'error', kind: 'no_table' });

		const result = await api.analyze(fixture('csv/sales.csv'), 1);
		if (result.status !== 'ok') throw new Error('unreadable');
		const { specs, bindings } = result.analysis;
		expect(bindings.length).toBe(specs.length);
		for (const [i, spec] of specs.entries()) {
			const binding = bindings[i] ?? { channels: {} };
			const rebuilt = await api.rebuild({ kind: spec.kind, binding, seed: 1 });
			expect(rebuilt).toEqual({ status: 'ok', spec });
			// The editor offers every channel and column the core used.
			for (const [channel, column] of Object.entries(binding.channels)) {
				const field = COLUMN_FIELDS[spec.kind].find((f) => f.channel === channel);
				const measure = result.analysis.schema.columns[column]?.measure;
				expect(field?.measures).toContain(measure);
			}
		}

		const max = { channels: { x: 0, y: 2 }, aggregate: 'max' } as const;
		const edited = await api.rebuild({ kind: 'bar', binding: max, seed: 1 });
		expect(edited.status === 'ok' && edited.spec.encodings[1]?.aggregate).toBe('max');
		// An unbound channel is left out, not read as column 0.
		const unbound = { channels: { x: 0, y: undefined } };
		const counted = await api.rebuild({ kind: 'bar', binding: unbound, seed: 1 });
		expect(counted.status === 'ok' && counted.spec.encodings[1]?.aggregate).toBe('count');
		const same = { channels: { x: 0, color: 0 } };
		await expect(api.rebuild({ kind: 'bar', binding: same, seed: 1 })).resolves.toEqual({
			status: 'rejected',
			reason: { reason: 'same_column', column: 0 }
		});
	});
});
