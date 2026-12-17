/**
 * Human-readable text for the reasons a candidate chart was rejected. Reasons
 * from the core hold column indexes and numbers only; column names come from
 * the schema and are shown as plain text.
 */

import { CHART_KINDS } from '../spec';
import type { Channel, ChartKind, Omitted, Reason, Rejected, Schema } from '../spec';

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

/** Explains why a chart cannot be drawn. */
export function reasonText(r: Reason, schema: Schema): string {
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
			return `${col()}は合計しても意味のない量（単価・率など）なので、全体に占める割合では表しません`;
		case 'not_positive':
			return `${col()}に負の値があるか、合計が 0 です`;
		case 'unbound_channel':
		case 'no_value_column':
			return '必要な列が割り当てられていません';
		case 'same_column':
			return `${col()}が 2 か所に使われています`;
		case 'unsupported_aggregate':
			return 'このグラフでは使えない集計方法です';
		case 'unsupported_channel':
			return 'このグラフでは使えない列の割り当てです';
		case 'invalid_spec':
			return 'グラフのデータを作れませんでした';
		default:
			return '表示できませんでした';
	}
}

/** What each channel means on the chart, for the list of candidates. */
const CHANNEL_LABELS: Record<Channel, string> = {
	x: '横軸',
	x2: '横軸の終わり',
	y: '縦軸',
	color: '色',
	size: '大きさ',
	theta: '角度',
	detail: '内訳'
};

/** The columns a candidate used and their roles, for example "横軸: region、縦軸: units". */
export function bindingText(rejected: Rejected, schema: Schema): string {
	const parts = Object.entries(rejected.binding.channels).map(
		([channel, index]) =>
			`${CHANNEL_LABELS[channel as Channel] ?? channel}: ${columnName(schema, index)}`
	);
	return parts.length > 0 ? parts.join('、') : 'データ全体';
}

/** Rejected and omitted candidates of one kind of chart. */
export interface RejectedGroup {
	kind: ChartKind;
	rejected: Rejected[];
	omitted: Omitted | null;
}

/** Groups the candidates by kind of chart, in the order of `CHART_KINDS`. */
export function groupByKind(rejected: Rejected[], omitted: Omitted[]): RejectedGroup[] {
	return CHART_KINDS.map((kind) => ({
		kind,
		rejected: rejected.filter((r) => r.kind === kind),
		omitted: omitted.find((o) => o.kind === kind && o.count > 0) ?? null
	})).filter((group) => group.rejected.length > 0 || group.omitted !== null);
}

function omittedCount(count: number, atLeast: boolean): string {
	return `${num(count)} 件${atLeast ? '以上' : ''}`;
}

/** Explains the candidates of a kind that were never tried. */
export function omittedText(omitted: Omitted): string {
	return `候補が多いため、ほかの ${omittedCount(omitted.count, omitted.at_least)}は試していません`;
}

/** Summary of the whole list, for example "表示できなかった候補（3 件、試していない候補 120 件）". */
export function summaryText(rejected: Rejected[], omitted: Omitted[]): string {
	const total = omitted.reduce((sum, o) => sum + o.count, 0);
	const tail =
		total > 0
			? `、試していない候補 ${omittedCount(
					total,
					omitted.some((o) => o.at_least)
				)}`
			: '';
	return `表示できなかった候補（${num(rejected.length)} 件${tail}）`;
}
