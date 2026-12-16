/**
 * Human-readable text for the reasons a candidate chart was rejected. Reasons
 * from the core hold column indexes and numbers only; column names come from
 * the schema and are shown as plain text.
 */

import type { Rejected, Schema } from '../spec';

function columnName(schema: Schema, index: unknown): string {
	if (typeof index !== 'number') return '?';
	return schema.columns[index]?.name ?? `列 ${index + 1}`;
}

function num(value: unknown): string {
	return typeof value === 'number' ? value.toLocaleString('ja-JP') : '?';
}

function percent(value: unknown): string {
	return typeof value === 'number' ? `${Math.round(value * 100)}%` : '?';
}

/** Explains why a candidate was not drawn, for the debug list. */
export function reasonText(rejected: Rejected, schema: Schema): string {
	const r = rejected.reason;
	const col = () => `「${columnName(schema, r.column)}」`;
	switch (r.reason) {
		case 'missing_column':
			return '列が見つかりません';
		case 'too_many_categories':
			return `${col()}の値の種類が多すぎます（${num(r.actual)} 種類、上限 ${num(r.limit)}）`;
		case 'too_few_categories':
			return `${col()}の値の種類が少なすぎます（${num(r.actual)} 種類、${num(r.min)} 種類以上が必要）`;
		case 'too_many_missing':
			return `${col()}の欠損が多すぎます（${percent(r.actual)}、上限 ${percent(r.limit)}）`;
		case 'not_enough_rows':
			return `行が足りません（${num(r.actual)} 行、${num(r.min)} 行以上が必要）`;
		case 'not_numeric':
			return `${col()}が数値ではありません`;
		case 'wrong_measure':
			return `${col()}はこのグラフに使えない種類の列です`;
		case 'not_additive':
			return `${col()}は合計しても意味のない量（単価・率など）なので、円グラフにしません`;
		case 'not_positive':
			return `${col()}に負の値があるか、合計が 0 です`;
		case 'unbound_channel':
		case 'no_value_column':
			return '必要な列が割り当てられていません';
		case 'invalid_spec':
			return 'グラフのデータを作れませんでした';
		default:
			return '表示できませんでした';
	}
}

/** Names of the columns a candidate used, joined for display. */
export function bindingText(rejected: Rejected, schema: Schema): string {
	const names = Object.values(rejected.binding.channels).map((i) => columnName(schema, i));
	return names.length > 0 ? names.join(' × ') : '全体';
}
