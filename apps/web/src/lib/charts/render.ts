/**
 * Drawing a chart to a file without showing it (ADR-0018). The size is fixed,
 * so the same spec gives the same file whatever the window or the card, and
 * cards that are off screen can be saved too.
 */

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
	return { ...applyLook(option, look, true), progressive: 0 };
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
		return dataUrlToBlob(chart.getDataURL({ type: 'png', pixelRatio: PNG_PIXEL_RATIO }));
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
