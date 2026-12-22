/**
 * Saving many charts at once (ADR-0023). Everything runs on the UI thread, one
 * chart at a time, and gives control back in between.
 */

import { Zip, ZipDeflate, ZipPassThrough } from 'fflate';
import type { SavedChart } from '../viewer/payload';
import { breathe } from './breathe';
import { renderImage } from './charts/render';
import type { ChartTheme } from './charts/themes';
import { chartFileName, specJson } from './export';

export const BULK_FORMATS = ['png', 'svg', 'json', 'html'] as const;
export type BulkFormat = (typeof BULK_FORMATS)[number];

export interface BulkOptions {
	format: BulkFormat;
	theme: ChartTheme;
	/** Called after each chart with the number done so far. */
	onProgress?: (done: number) => void;
	/** Stops the work; the result is then `null`. */
	signal?: AbortSignal;
}

export interface BulkResult {
	blob: Blob;
	fileName: string;
	/** Charts in the file. */
	saved: number;
	/** Tables left out because they are not drawn as images. */
	tables: number;
	/** Charts left out because drawing them failed. */
	failed: number;
}

/** Bytes of zip output kept as chunks before they are moved into a blob. */
export const ZIP_PART_BYTES = 8 * 1024 * 1024;

/**
 * A zip file that is built one entry at a time. The output moves into a blob
 * every `partBytes` or so: a blob copies its bytes when it is made, and
 * copying the whole zip at the end (over 100 MB of PNG) blocked the page for
 * long. A blob made of blobs copies nothing.
 */
export class ZipWriter {
	readonly #partBytes: number;
	readonly #parts: Blob[] = [];
	#chunks: Uint8Array<ArrayBuffer>[] = [];
	#chunkBytes = 0;
	#error: Error | null = null;
	readonly #zip = new Zip((error, chunk) => {
		if (error) {
			this.#error = error;
		} else {
			this.#chunks.push(chunk);
			this.#chunkBytes += chunk.length;
		}
	});

	constructor(partBytes = ZIP_PART_BYTES) {
		this.#partBytes = partBytes;
	}

	/** Adds a file. Pass `compress: false` for data that is already compressed. */
	add(name: string, bytes: Uint8Array, compress: boolean): void {
		const entry = compress ? new ZipDeflate(name) : new ZipPassThrough(name);
		this.#zip.add(entry);
		entry.push(bytes, true);
		if (this.#error) throw this.#error;
		if (this.#chunkBytes >= this.#partBytes) this.#seal();
	}

	finish(): Blob {
		this.#zip.end();
		if (this.#error) throw this.#error;
		this.#seal();
		return new Blob(this.#parts, { type: 'application/zip' });
	}

	/** Moves the chunks so far into a blob. */
	#seal(): void {
		if (this.#chunks.length === 0) return;
		this.#parts.push(new Blob(this.#chunks));
		this.#chunks = [];
		this.#chunkBytes = 0;
	}
}

/** File name of the `i`-th of `count` charts: numbered, so that none repeat. */
export function entryName(chart: SavedChart, i: number, count: number, format: string): string {
	const digits = Math.max(3, String(count).length);
	const number = String(i + 1).padStart(digits, '0');
	return `${number}_${chartFileName(chart.spec, format, chart.look.title)}`;
}

/**
 * Makes one file of all `charts`: a zip of images or JSON files, or a single
 * HTML page. Charts that cannot be drawn are left out and counted. Returns
 * `null` if it was stopped or nothing could be saved.
 */
export async function saveCharts(
	charts: readonly SavedChart[],
	{ format, theme, onProgress, signal }: BulkOptions
): Promise<BulkResult | { blob: null; tables: number; failed: number } | null> {
	if (format === 'html') {
		const { chartsHtml } = await import('./html');
		await breathe();
		if (signal?.aborted) return null;
		const html = chartsHtml({ theme, charts: [...charts] }, 'kaleidata');
		onProgress?.(charts.length);
		const blob = new Blob([html], { type: 'text/html' });
		return { blob, fileName: 'kaleidata.html', saved: charts.length, tables: 0, failed: 0 };
	}

	const zip = new ZipWriter();
	const encoder = new TextEncoder();
	let saved = 0;
	let tables = 0;
	let failed = 0;
	for (const [i, chart] of charts.entries()) {
		await breathe();
		if (signal?.aborted) return null;
		if (format !== 'json' && chart.spec.kind === 'table') {
			tables++;
		} else {
			let bytes: Uint8Array | null = null;
			try {
				bytes =
					format === 'json'
						? encoder.encode(specJson(chart.spec))
						: new Uint8Array(
								await (await renderImage(chart.spec, format, theme, chart.look)).arrayBuffer()
							);
			} catch {
				// Counted only: the error could hold user data (ADR-0001).
				failed++;
			}
			if (bytes) {
				zip.add(entryName(chart, i, charts.length, format), bytes, format !== 'png');
				saved++;
			}
		}
		onProgress?.(i + 1);
	}
	if (signal?.aborted) return null;
	if (saved === 0) return { blob: null, tables, failed };
	return { blob: zip.finish(), fileName: `kaleidata_${format}.zip`, saved, tables, failed };
}
