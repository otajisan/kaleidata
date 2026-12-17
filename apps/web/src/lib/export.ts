/**
 * Saving charts as files, entirely in the browser: files are made in memory
 * and handed to the browser's download, never sent anywhere.
 */

import type { ChartSpec } from './spec';

/** Longest file name without the extension, in characters and in UTF-8 bytes. */
const MAX_NAME_LENGTH = 100;
const MAX_NAME_BYTES = 200;

const encoder = new TextEncoder();

/** Cuts `name` to the limits without splitting a character. */
function shorten(name: string): string {
	let out = '';
	let bytes = 0;
	let chars = 0;
	for (const char of name) {
		const size = encoder.encode(char).length;
		if (chars + 1 > MAX_NAME_LENGTH || bytes + size > MAX_NAME_BYTES) break;
		out += char;
		bytes += size;
		chars += 1;
	}
	return out;
}

/**
 * Makes `name` safe as a file name on Windows, macOS and Linux: characters
 * that are reserved or invisible become `_`, runs of them collapse, leading
 * and trailing dots and spaces go, and the result is shortened. Returns
 * `fallback` if nothing is left.
 */
export function sanitizeFileName(name: string, fallback = 'chart'): string {
	const cleaned = name
		.normalize('NFC')
		// Line breaks and tabs read as spaces; other control characters go below.
		.replace(/[\t\n\v\f\r]+/g, ' ')
		// Reserved on Windows, path separators, control or format characters
		// (Cc, Cf: zero-width, bidi overrides, BOM, soft hyphen and the like) and
		// lone surrogates (Cs).
		.replace(/[<>:"/\\|?*\p{Cc}\p{Cf}\p{Cs}]+/gu, '_')
		.replace(/\s+/g, ' ')
		.replace(/_+/g, '_')
		.replace(/^[\s._]+|[\s._]+$/g, '');
	const shortened = shorten(cleaned).replace(/[\s._]+$/, '');
	// Names Windows reserves for devices.
	if (/^(con|prn|aux|nul|com\d|lpt\d)$/i.test(shortened)) return `${shortened}_`;
	return shortened || fallback;
}

/**
 * File name for a saved chart: the title given to it, or the kind and the
 * columns, for example `bar_product_units.png`.
 */
export function chartFileName(spec: ChartSpec, extension: string, title = ''): string {
	const automatic = [spec.kind, ...spec.data.fields].join('_');
	return `${sanitizeFileName(title.trim() || automatic)}.${extension}`;
}

/**
 * The ChartSpec as JSON (ADR-0004), as the core made it: the aggregated or
 * sampled data of this chart, not the whole file.
 */
export function specJson(spec: ChartSpec): string {
	return `${JSON.stringify(spec)}\n`;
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
