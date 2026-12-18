import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { SPEC_VERSION, type ChartSpec } from '../spec';
import { toOption } from './adapter';
import { renderSvg } from './render';
import { THEME_LABELS, THEME_NAMES, THEMES } from './themes';

function pie(slices: number): ChartSpec {
	const names = Array.from({ length: slices }, (_, i) => `c${i}`);
	return {
		spec_version: SPEC_VERSION,
		kind: 'pie',
		encodings: [
			{ channel: 'color', field: 0, measure: 'nominal' },
			{ channel: 'theta', field: 1, measure: 'quantitative', aggregate: 'sum' }
		],
		data: { fields: ['name', 'n'], columns: [names, names.map(() => 1)] }
	};
}

function lines(series: number): ChartSpec {
	const names = Array.from({ length: series }, (_, i) => `s${i}`);
	return {
		spec_version: SPEC_VERSION,
		kind: 'line',
		encodings: [
			{ channel: 'x', field: 0, measure: 'temporal', time_unit: 'day' },
			{ channel: 'y', field: 1, measure: 'quantitative', aggregate: 'sum' },
			{ channel: 'color', field: 2, measure: 'nominal' }
		],
		data: {
			fields: ['day', 'n', 'name'],
			columns: [names.map(() => '2026-01-01'), names.map(() => 1), names]
		}
	};
}

describe('themes', () => {
	it('have a label and colours that differ within the palette', () => {
		for (const name of THEME_NAMES) {
			const { palette } = THEMES[name];
			expect(THEME_LABELS[name]).not.toBe('');
			expect(new Set(palette).size).toBe(palette.length);
		}
	});

	it('use the surface of the cards behind the charts', () => {
		const css = readFileSync(new URL('../theme.css', import.meta.url), 'utf8');
		// Light, dark, and dark again for the OS setting before data-theme is set (ADR-0026).
		const surfaces = [...css.matchAll(/--surface: (#[0-9a-f]{6});/g)].map((m) => m[1]);
		expect(surfaces).toHaveLength(3);
		const [light, dark, osDark] = surfaces;
		expect(THEMES.light.surface).toBe(light);
		expect(THEMES['color-safe'].surface).toBe(light);
		expect(THEMES.dark.surface).toBe(dark);
		expect(THEMES.dark.surface).toBe(osDark);
	});

	it('give the page the same dark colours from the OS setting as from the dark theme', () => {
		const css = readFileSync(new URL('../theme.css', import.meta.url), 'utf8');
		const block = (selector: string) => {
			const start = css.indexOf(`${selector} {`);
			const body = css.slice(start, css.indexOf('}', start));
			return body.match(/--[\w-]+: [^;]+;/g);
		};
		const dark = block(":root[data-theme='dark']");
		expect(dark?.length).toBeGreaterThan(5);
		expect(block(':root:not([data-theme])')).toEqual(dark);
	});

	it('mark only the shapes that repeat a colour', () => {
		const theme = THEMES['color-safe'];
		const marked = (option: unknown) => {
			const { series } = option as { series: { data: { itemStyle?: unknown }[] }[] };
			return series[0]?.data.map((d) => d.itemStyle !== undefined);
		};
		expect(marked(toOption(pie(6), theme))).toEqual(Array<unknown>(6).fill(false));
		expect(marked(toOption(pie(7), theme))).toEqual([...Array<unknown>(6).fill(false), true]);

		const { series } = toOption(lines(7), theme) as { series: { lineStyle?: unknown }[] };
		expect(series.map((s) => s.lineStyle)).toEqual([
			...Array<unknown>(6).fill(undefined),
			{ type: 'dashed' }
		]);
	});

	it('colour the saved image', async () => {
		for (const name of THEME_NAMES) {
			const theme = THEMES[name];
			const svg = await renderSvg(pie(2), theme);
			expect(svg).toContain(`fill="${theme.surface}"`);
			expect(svg).toContain(`fill="${theme.palette[0]}"`);
			expect(svg).toContain(`fill="${theme.palette[1]}"`);
		}
	});

	it('draw the stripes of a repeated colour in the saved image', async () => {
		expect(await renderSvg(pie(8), THEMES.light)).not.toContain('<pattern');
		expect(await renderSvg(pie(9), THEMES.light)).toContain('<pattern');
	});
});
