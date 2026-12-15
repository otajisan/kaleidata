/**
 * Saving charts as files, entirely in the browser: images are made from the
 * chart's canvas and handed to the browser's download, never sent anywhere.
 */

import type { ChartSpec } from './spec';

/** Longest file name, without the extension. */
const MAX_NAME_LENGTH = 100;

/**
 * Makes `name` safe as a file name on Windows, macOS and Linux: characters
 * that are reserved or invisible become `_`, runs of them collapse, leading
 * and trailing dots and spaces go, and the result is shortened. Returns
 * `fallback` if nothing is left.
 */
export function sanitizeFileName(name: string, fallback = 'chart'): string {
	const cleaned = name
		.normalize('NFC')
		.replace(/\s+/g, ' ')
		// Reserved on Windows, path separators, control and bidi characters.
		// eslint-disable-next-line no-control-regex
		.replace(/[<>:"/\\|?*\u0000-\u001f\u007f\u200e\u200f\u202a-\u202e\u2066-\u2069]+/g, '_')
		.replace(/_+/g, '_')
		.replace(/^[\s._]+|[\s._]+$/g, '');
	const shortened = [...cleaned]
		.slice(0, MAX_NAME_LENGTH)
		.join('')
		.replace(/[\s._]+$/, '');
	// Names Windows reserves for devices.
	if (/^(con|prn|aux|nul|com\d|lpt\d)$/i.test(shortened)) return `${shortened}_`;
	return shortened || fallback;
}

/** File name for a chart image, for example `bar_product_units.png`. */
export function imageFileName(spec: ChartSpec, extension = 'png'): string {
	return `${sanitizeFileName([spec.kind, ...spec.data.fields].join('_'))}.${extension}`;
}

/** Decodes a base64 `data:` URL (as returned by ECharts) into a Blob. */
export function dataUrlToBlob(url: string): Blob {
	const match = /^data:([^;,]+);base64,(.*)$/s.exec(url);
	if (!match) throw new Error('Not a base64 data URL.');
	const binary = atob(match[2] ?? '');
	const bytes = new Uint8Array(binary.length);
	for (let i = 0; i < binary.length; i++) bytes[i] = binary.charCodeAt(i);
	return new Blob([bytes], { type: match[1] });
}

/** Starts a download of `blob` named `fileName`, using a temporary object URL. */
export function downloadBlob(blob: Blob, fileName: string): void {
	const url = URL.createObjectURL(blob);
	const link = document.createElement('a');
	link.href = url;
	link.download = fileName;
	link.rel = 'noopener';
	document.body.append(link);
	link.click();
	link.remove();
	// Give the browser time to start the download before revoking.
	setTimeout(() => URL.revokeObjectURL(url), 10_000);
}
