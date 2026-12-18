import { readFileSync } from 'node:fs';
import { beforeAll, describe, expect, it } from 'vitest';
import { initSync } from '#wasm';
import { refuseFile } from './file-input';
import { SAMPLE_FILE_NAME, sampleCsv, sampleFile } from './sample';
import { createCoreApi } from './worker/core-api';

// Requires `pnpm build:wasm` to have generated the bindings.
const wasmUrl = new URL('../../generated/wasm/kaleidata_wasm_bg.wasm', import.meta.url);

describe('sample data', () => {
	beforeAll(() => {
		initSync({ module: readFileSync(wasmUrl) });
	});

	it('is the same every time', () => {
		expect(sampleCsv()).toBe(sampleCsv());
	});

	it('is a file the app accepts', async () => {
		const file = sampleFile();
		expect(file.name).toBe(SAMPLE_FILE_NAME);
		expect(refuseFile(file)).toBeNull();
		const lines = (await file.text()).trimEnd().split('\n');
		expect(lines[0]).toBe('日付,地域,店舗,分類,数量,単価,評価');
		expect(lines).toHaveLength(241);
	});

	it('gives every kind of chart', async () => {
		const api = createCoreApi(Promise.resolve());
		const bytes = new TextEncoder().encode(sampleCsv());
		const result = await api.analyze(bytes.buffer, 1);
		expect(result.status).toBe('ok');
		if (result.status !== 'ok') return;
		const kinds = new Set(result.analysis.specs.map((spec) => spec.kind));
		expect([...kinds].sort()).toEqual(
			[
				'bar',
				'boxplot',
				'heatmap',
				'histogram',
				'line',
				'pie',
				'scatter',
				'table',
				'treemap'
			].sort()
		);
	});
});
