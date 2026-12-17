/**
 * Checks on a chosen file that need only its name and size, and the messages
 * shown for every way loading can fail.
 *
 * Messages never include file contents, column names or values (ADR-0001).
 */

import type { ClientErrorKind } from './worker/client';

/**
 * Largest file accepted, in bytes. The worker holds the bytes, the decoded
 * text and the parsed table at once, so memory use is several times this.
 */
export const MAX_FILE_BYTES = 50 * 1024 * 1024;

/** Extensions accepted, lower case with the dot. */
export const ACCEPTED_EXTENSIONS = [
	'.csv',
	'.tsv',
	'.tab',
	'.txt',
	'.json',
	'.ndjson',
	'.jsonl'
] as const;

/** Value for the `accept` attribute of the file input. */
export const ACCEPT_ATTRIBUTE = ACCEPTED_EXTENSIONS.join(',');

/** Why a file was refused before reading it. */
export type FileRefusal = 'unsupported_type' | 'too_large';

/** Every reason loading can fail, as shown to the user. */
export type LoadErrorKind = FileRefusal | Exclude<ClientErrorKind, 'cancelled'>;

/** Returns why `file` cannot be loaded, or `null` if it can be tried. */
export function refuseFile(file: Pick<File, 'name' | 'size'>): FileRefusal | null {
	const name = file.name.toLowerCase();
	if (!ACCEPTED_EXTENSIONS.some((ext) => name.endsWith(ext))) return 'unsupported_type';
	if (file.size > MAX_FILE_BYTES) return 'too_large';
	return null;
}

const MEGABYTE = 1024 * 1024;

/** Message for each failure. Fixed text only: never interpolate user data. */
export const LOAD_ERROR_MESSAGES: Record<LoadErrorKind, string> = {
	unsupported_type: '対応していない形式です。CSV・TSV・JSON・NDJSON のファイルを選んでください。',
	too_large: `ファイルが大きすぎます。${MAX_FILE_BYTES / MEGABYTE} MB までのファイルを選んでください。`,
	empty_input: 'ファイルにデータがありません。',
	too_many_columns: '列が多すぎるため読み込めません。',
	too_many_cells: 'データが大きすぎるため読み込めません。',
	malformed_record: 'CSV / TSV の形式が正しくないため読み込めません。',
	invalid_json: 'JSON の形式が正しくないため読み込めません。',
	unsupported_json:
		'この形の JSON には対応していません。オブジェクトの配列・配列の配列・値の配列と、オブジェクトの配列を 1 つだけ含むオブジェクトに対応しています。',
	internal: '読み込み中にエラーが発生しました。もう一度お試しください。',
	timeout: '処理に時間がかかりすぎたため中止しました。'
};
