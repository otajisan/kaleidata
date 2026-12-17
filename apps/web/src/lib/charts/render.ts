/**
 * Drawing a chart to a file without showing it (ADR-0018). The size is fixed,
 * so the same spec gives the same file whatever the window or the card, and
 * cards that are off screen can be saved too.
 */

import { breathe } from '../breathe';
import { dataUrlToBlob } from '../export';
import type { ChartSpec } from '../spec';
import { toOption, type ChartOption } from './adapter';
import { applyLook, DEFAULT_LOOK, withFirstColor, type Look } from './edit';
import { echartsTheme, THEMES, type ChartTheme } from './themes';

/** Size of a saved chart in CSS pixels. */
export const IMAGE_SIZE = { width: 960, height: 600 } as const;

/** Pixels per CSS pixel in a PNG. */
export const PNG_PIXEL_RATIO = 2;

export type ImageFormat = 'png' | 'svg';

/** Longest name in the legend of a picture, in pixels. */
const LEGEND_NAME_WIDTH = 280;

/**
 * Shows the whole legend, on as many lines as it needs, and moves the plot
 * down to make room: nobody can page through the legend of a picture.
 */
function wholeLegend(option: ChartOption): ChartOption {
	const { legend, grid, series } = option;
	if (!legend || Array.isArray(legend) || !grid || Array.isArray(grid)) return option;
	// The width of the text is estimated on the safe side (no DOM to measure
	// it in): 12px for a capital, 8px for other Latin letters
	// and 13px for anything else, at a font size of 12px.
	const textWidth = (text: string) =>
		[...text].reduce(
			(sum, char) => sum + (/[A-Z@%]/.test(char) ? 12 : char < '\u0250' ? 8 : 13),
			0
		);
	let lines = 1;
	let used = 0;
	for (const { name } of Array.isArray(series) ? series : []) {
		// The symbol and the gaps around it take 40px.
		const width = Math.min(textWidth(String(name ?? '')), LEGEND_NAME_WIDTH) + 40;
		if (used > 0 && used + width > IMAGE_SIZE.width - 20) {
			lines++;
			used = 0;
		}
		used += width;
	}
	const top = typeof grid.top === 'number' ? grid.top : 0;
	return {
		...option,
		legend: {
			...legend,
			type: 'plain',
			textStyle: { width: LEGEND_NAME_WIDTH, overflow: 'truncate' }
		},
		// There is room for two lines already.
		grid: { ...grid, top: top + Math.max(0, lines - 2) * 24 }
	};
}

/**
 * The option for drawing everything at once: by default ECharts spreads many
 * points over several frames, and a file would hold only the first ones.
 */
function still(
	spec: ChartSpec,
	theme: ChartTheme,
	look: Look
): ChartOption & { progressive: number } {
	const option = toOption(spec, theme);
	if (!option) throw new Error('A table is not drawn as an image.');
	return { ...wholeLegend(applyLook(option, look, true)), progressive: 0 };
}

/**
 * Makes `svg` well-formed XML: control characters and lone surrogates, which
 * column names and values may hold, are not allowed even when escaped.
 */
export function cleanXml(svg: string): string {
	return (
		svg
			// eslint-disable-next-line no-control-regex
			.replace(/[\u0000-\u0008\u000B\u000C\u000E-\u001F￾￿]/g, '�')
			.replace(/\p{Cs}/gu, '�')
	);
}

/** Draws `spec` as SVG text. Needs no DOM. */
export async function renderSvg(
	spec: ChartSpec,
	theme: ChartTheme = THEMES.light,
	look: Look = DEFAULT_LOOK
): Promise<string> {
	const colors = withFirstColor(theme, look.color);
	const { init } = await import('./echarts');
	const chart = init(null, echartsTheme(colors), { renderer: 'svg', ssr: true, ...IMAGE_SIZE });
	try {
		chart.setOption(still(spec, colors, look));
		return cleanXml(chart.renderToSVGString());
	} finally {
		chart.dispose();
	}
}

/**
 * Draws `spec` as a PNG. Each step is long for a chart with many points, so
 * the page gets control back in between. Not `canvas.toBlob`: browsers may
 * encode in idle time, which a background tab hardly gets.
 */
async function renderPng(spec: ChartSpec, theme: ChartTheme, look: Look): Promise<Blob> {
	const colors = withFirstColor(theme, look.color);
	const { init } = await import('./echarts');
	// Never attached to the page.
	const host = document.createElement('div');
	const chart = init(host, echartsTheme(colors), {
		renderer: 'canvas',
		devicePixelRatio: PNG_PIXEL_RATIO,
		...IMAGE_SIZE
	});
	try {
		chart.setOption(still(spec, colors, look));
		await breathe();
		const canvas = chart.renderToCanvas({ pixelRatio: PNG_PIXEL_RATIO });
		await breathe();
		return dataUrlToBlob(canvas.toDataURL('image/png'));
	} finally {
		chart.dispose();
	}
}

/** Draws `spec` as an image file. Rejects for a table or if drawing fails. */
export async function renderImage(
	spec: ChartSpec,
	format: ImageFormat,
	theme: ChartTheme = THEMES.light,
	look: Look = DEFAULT_LOOK
): Promise<Blob> {
	if (format === 'png') return renderPng(spec, theme, look);
	return new Blob([await renderSvg(spec, theme, look)], { type: 'image/svg+xml' });
}
