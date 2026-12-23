import { unzipSync } from 'fflate';
import { describe, expect, it } from 'vitest';
import { PAYLOAD_ID } from '../viewer/payload';
import { entryName, saveCharts, ZipWriter } from './bulk';
import { DEFAULT_LOOK } from './charts/edit';
import { THEMES } from './charts/themes';
import { SPEC_VERSION, type ChartSpec } from './spec';

const bar: ChartSpec = {
	spec_version: SPEC_VERSION,
	kind: 'bar',
	encodings: [
		{ channel: 'x', field: 0, measure: 'nominal' },
		{ channel: 'y', field: 1, measure: 'quantitative', aggregate: 'sum' }
	],
	data: { fields: ['地域', 'n'], columns: [['a'], [1]] }
};
const table: ChartSpec = { ...bar, kind: 'table', encodings: [] };
/** Passes as a chart but cannot be drawn. */
const broken: ChartSpec = { ...bar, encodings: [] };

const saved = (...specs: ChartSpec[]) => specs.map((spec) => ({ spec, look: DEFAULT_LOOK }));
const theme = THEMES.light;

async function unzip(blob: Blob) {
	const files = unzipSync(new Uint8Array(await blob.arrayBuffer()));
	const decoder = new TextDecoder();
	return Object.fromEntries(Object.entries(files).map(([k, v]) => [k, decoder.decode(v)]));
}

describe('saveCharts', () => {
	it('zips images, numbered, and counts what is left out', async () => {
		const progress: number[] = [];
		const result = await saveCharts(saved(table, bar, broken, bar), {
			format: 'svg',
			theme,
			onProgress: (n) => progress.push(n)
		});
		expect(result).toMatchObject({ fileName: 'kaleidata_svg.zip', saved: 2, tables: 1, failed: 1 });
		const files = await unzip(result?.blob ?? new Blob());
		expect(Object.keys(files)).toEqual(['002_bar_地域_n.svg', '004_bar_地域_n.svg']);
		expect(Object.values(files).every((svg) => svg.startsWith('<svg '))).toBe(true);
		expect(progress).toEqual([1, 2, 3, 4]);
	});

	it('zips the specs, tables included', async () => {
		const result = await saveCharts(saved(table, bar), { format: 'json', theme });
		const files = await unzip(result?.blob ?? new Blob());
		expect(Object.values(files).map((text) => JSON.parse(text) as unknown)).toEqual([table, bar]);
	});

	it('puts every chart in one HTML file', async () => {
		const charts = saved(table, bar);
		const result = await saveCharts(charts, { format: 'html', theme });
		const html = (await result?.blob?.text()) ?? '';
		const json = new RegExp(`id="${PAYLOAD_ID}">(.*?)</script>`, 's').exec(html)?.[1];
		expect(JSON.parse(json ?? '')).toEqual({ theme, charts });
	});

	it('stops when asked, and makes no empty zip', async () => {
		const stop = new AbortController();
		const charts = saved(bar, bar, bar);
		let done = 0;
		const onProgress = (n: number) => {
			done = n;
			stop.abort();
		};
		const options = { format: 'json', theme, onProgress, signal: stop.signal } as const;
		await expect(saveCharts(charts, options)).resolves.toBeNull();
		expect(done).toBe(1);
		await expect(saveCharts(saved(table), { format: 'png', theme })).resolves.toEqual({
			blob: null,
			tables: 1,
			failed: 0
		});
	});
});

describe('ZipWriter', () => {
	const files = [
		['a.png', 'stored as it is'],
		['b.svg', '<svg>deflated</svg>'.repeat(50)],
		['c.json', '{"n": 1}']
	] as const;

	async function zipped(partBytes: number) {
		const zip = new ZipWriter(partBytes);
		const encoder = new TextEncoder();
		for (const [name, text] of files) zip.add(name, encoder.encode(text), name !== 'a.png');
		return unzip(zip.finish());
	}

	it('gives the same files whether the output is moved into blobs often or never', async () => {
		const whole = await zipped(Number.POSITIVE_INFINITY);
		expect(whole).toEqual(Object.fromEntries(files));
		// One byte moves the output into a new blob after every file.
		expect(await zipped(1)).toEqual(whole);
	});
});

describe('entryName', () => {
	it('keeps the order and uses a given title', () => {
		const [chart] = saved(bar);
		if (!chart) throw new Error('unreachable');
		const titled = { ...chart, look: { ...DEFAULT_LOOK, title: '../売上' } };
		expect(entryName(titled, 0, 5, 'png')).toBe('001_売上.png');
		expect(entryName(chart, 41, 1200, 'png')).toBe('0042_bar_地域_n.png');
	});
});
