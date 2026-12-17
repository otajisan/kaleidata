import { describe, expect, it } from 'vitest';
import { SPEC_VERSION, type ChartSpec } from '../spec';
import { DEFAULT_LOOK } from './edit';
import { cleanXml, renderSvg } from './render';

function scatter(points: number, name = 'x'): ChartSpec {
	const values = Array.from({ length: points }, (_, i) => i);
	return {
		spec_version: SPEC_VERSION,
		kind: 'scatter',
		encodings: [
			{ channel: 'x', field: 0, measure: 'quantitative' },
			{ channel: 'y', field: 1, measure: 'quantitative' }
		],
		data: { fields: [name, 'y'], columns: [values, values] }
	};
}

function bar(names: string[]): ChartSpec {
	return {
		spec_version: SPEC_VERSION,
		kind: 'bar',
		encodings: [
			{ channel: 'x', field: 0, measure: 'nominal' },
			{ channel: 'y', field: 1, measure: 'quantitative', aggregate: 'sum' }
		],
		data: { fields: ['<script>alert(1)</script>', 'n'], columns: [names, names.map(() => 1)] }
	};
}


describe('renderSvg', () => {
	it('draws a chart of the fixed size without a DOM', async () => {
		const svg = await renderSvg(bar(['a', 'b']));
		expect(svg).toMatch(/^<svg width="960" height="600"/);
		expect(svg).toContain('>a</text>');
	});

	it('keeps the name of the horizontal axis inside the image', async () => {
		const svg = await renderSvg(scatter(10, 'a_rather_long_name'));
		const x = /translate\(([\d.]+) [\d.]+\)"[^>]*>a_rather_long_name</.exec(svg)?.[1];
		// At 12px, 18 characters need about 110px.
		expect(Number(x)).toBeLessThan(960 - 100);
	});

	it('draws every point, not only the first batch', async () => {
		// Many points share one path, so the points are counted by their arcs.
		const arcs = (svg: string) =>
			[...svg.matchAll(/ d="([^"]*)"/g)].reduce(
				(sum, [, d = '']) => sum + (d.match(/M[^M]*A/g)?.length ?? 0),
				0
			);
		expect(arcs(await renderSvg(scatter(10)))).toBe(10);
		expect(arcs(await renderSvg(scatter(5000)))).toBe(5000);
	});

	it('keeps names and values as text', async () => {
		const svg = await renderSvg(bar(['<img src=x onerror=alert(1)>', '"&\'', '{a|b}']));
		expect(svg).not.toMatch(/<script|<img|<foreignObject/i);
		expect(svg).toContain('&lt;img src=x onerror=alert(1)&gt;');
	});

	it.each(['地域 A rather long series name', 'W'.repeat(20)])(
		'shows every series in the legend, above the plot: %s',
		async (prefix) => {
			const names = Array.from({ length: 10 }, (_, i) => `${prefix} ${i}`);
			const spec = bar(names);
			spec.data.fields = ['name', 'n'];
			spec.encodings.push({ channel: 'color', field: 0, measure: 'nominal' });
			const svg = await renderSvg(spec, undefined, { ...DEFAULT_LOOK, yName: 'the axis' });
			const y = (text: string) =>
				[...svg.matchAll(new RegExp(`translate\\([\\d.]+ ([\\d.]+)\\)"[^>]*>${text}<`, 'g'))].map(
					(match) => Number(match[1])
				);
			const axis = y('the axis')[0] ?? 0;
			expect(axis).toBeGreaterThan(0);
			for (const name of names) expect(Math.min(...y(name))).toBeLessThan(axis - 10);
		}
	);

	it('rejects a table', async () => {
		await expect(renderSvg({ ...bar(['a']), kind: 'table' })).rejects.toThrow();
	});
});

describe('cleanXml', () => {
	it('replaces what XML does not allow and keeps the rest', () => {
		expect(cleanXml('a\u0000b\u001Fc\uD800d\tе\n😀')).toBe('a�b�c�d\tе\n😀');
	});
});
