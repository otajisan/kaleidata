import { analyze, detect_encoding, rebuild, version } from '#wasm';
import type { Analysis, Binding, ChartKind, ChartSpec, Reason } from '../spec';
import { decodeText, type TextEncodingLabel } from './decode';

/** Error kinds the core reports while reading (`kaleidata_core::Error::kind`). */
const READ_ERROR_KINDS = [
	'empty_input',
	'too_many_columns',
	'too_many_cells',
	'malformed_record',
	'invalid_json',
	'unsupported_json'
] as const;

export type ReadErrorKind = (typeof READ_ERROR_KINDS)[number];

/**
 * Why a file could not be analyzed. `internal` means the worker itself failed
 * (a panic, running out of memory, a broken result); restart the worker then.
 * Kinds carry no user data.
 */
export type AnalyzeErrorKind = ReadErrorKind | 'internal';

/** Result of `CoreApi.analyze`. */
export type AnalyzeResult =
	| {
			status: 'ok';
			/** Encoding the file was decoded with. */
			encoding: TextEncodingLabel;
			/** True if some bytes were invalid and replaced with U+FFFD. */
			hasInvalidBytes: boolean;
			analysis: Analysis;
	  }
	| { status: 'error'; kind: AnalyzeErrorKind };

/** A chart to build from the last file analyzed (ADR-0020). */
export interface RebuildRequest {
	kind: ChartKind;
	binding: Binding;
	/** Seed for sampling; pass the one given to `analyze`. */
	seed: number;
}

/**
 * Result of `CoreApi.rebuild`. `rejected` is a normal answer: the chart cannot
 * be drawn from these columns. `no_table` means that the worker holds no file,
 * because it was restarted or the last file could not be read.
 */
export type RebuildResult =
	| { status: 'ok'; spec: ChartSpec }
	| { status: 'rejected'; reason: Reason }
	| { status: 'error'; kind: 'no_table' | 'internal' };

/**
 * API that the core worker exposes to the UI thread through Comlink.
 *
 * Keep it small and pass only plain, serializable values. Never log or
 * report user data from here (see ADR-0001).
 */
export interface CoreApi {
	/** Returns the version of the bundled `kaleidata-core`. */
	version(): Promise<string>;
	/**
	 * Detects the encoding of a whole file, decodes it, and lists the charts
	 * it supports. Pass the buffer as a Comlink transferable; it is not used
	 * after the call. Never rejects: failures become `{ status: 'error' }`.
	 */
	analyze(buffer: ArrayBuffer, seed: number): Promise<AnalyzeResult>;
	/**
	 * Builds one chart of the last file analyzed, whose table stays in the
	 * memory of the worker. Never rejects.
	 */
	rebuild(request: RebuildRequest): Promise<RebuildResult>;
}

interface DetectedEncoding {
	encoding: TextEncodingLabel;
	has_invalid_bytes: boolean;
}

type Outcome = { status: 'ok'; analysis: Analysis } | { status: 'error'; kind: ReadErrorKind };

const INTERNAL = { status: 'error', kind: 'internal' } as const;

/**
 * Creates the API. Every method waits for `ready` (the WASM initialization)
 * so that calls made before initialization finishes are not lost.
 */
export function createCoreApi(ready: Promise<unknown>): CoreApi {
	// After a panic the WASM instance may be left inconsistent; refuse further
	// work so that the client restarts the worker.
	let broken = false;
	return {
		async version() {
			try {
				await ready;
				return version();
			} catch {
				// Same policy as `analyze`: never pass error details on.
				throw new Error('The core failed to start.');
			}
		},
		async analyze(buffer, seed) {
			if (broken) return INTERNAL;
			try {
				await ready;
				const bytes = new Uint8Array(buffer);
				const detected = JSON.parse(detect_encoding(bytes)) as DetectedEncoding;
				const text = decodeText(bytes, detected.encoding);
				const outcome = JSON.parse(analyze(text, seed >>> 0)) as Outcome;
				if (outcome.status === 'error') {
					// Unknown kinds would mean the core and this file disagree.
					const known = (READ_ERROR_KINDS as readonly string[]).includes(outcome.kind);
					return known ? outcome : INTERNAL;
				}
				return {
					status: 'ok',
					encoding: detected.encoding,
					hasInvalidBytes: detected.has_invalid_bytes,
					analysis: outcome.analysis
				};
			} catch {
				// Do not pass the error on: its message may contain user data.
				broken = true;
				return INTERNAL;
			}
		},
		async rebuild({ kind, binding, seed }) {
			if (broken) return INTERNAL;
			try {
				await ready;
				// An `undefined` column means an unbound channel; in the typed array it
				// would become column 0.
				const bound = Object.entries(binding.channels).filter(([, column]) => column !== undefined);
				const channels = bound.map(([channel]) => channel);
				const columns = Uint32Array.from(bound.map(([, column]) => column));
				const json = rebuild(kind, channels.join(), columns, binding.aggregate ?? '', seed >>> 0);
				const outcome = JSON.parse(json) as RebuildResult;
				if (outcome.status === 'error' && outcome.kind !== 'no_table') return INTERNAL;
				return outcome;
			} catch {
				broken = true;
				return INTERNAL;
			}
		}
	};
}
