/**
 * Labels returned by `detect_encoding` in kaleidata-core (WHATWG Encoding
 * Standard names). The core detects the encoding; the worker converts the
 * bytes with the platform's TextDecoder (ADR-0006).
 */
export type TextEncodingLabel = 'utf-8' | 'shift_jis' | 'utf-16le' | 'utf-16be';

/**
 * Decodes `bytes` with the encoding detected by the core. A byte order mark
 * that matches the encoding is removed. Invalid bytes become U+FFFD.
 *
 * Call this in the worker only: decoding a large file blocks the thread.
 */
export function decodeText(bytes: Uint8Array, label: TextEncodingLabel): string {
	return new TextDecoder(label).decode(bytes);
}
