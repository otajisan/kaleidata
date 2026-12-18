/**
 * Sample data for trying the app without a file of one's own (ADR-0026).
 *
 * Synthetic sales of a made-up shop, generated here from a fixed seed, so that
 * the same file comes out every time and nothing is fetched. It has dates,
 * categories and numbers, so that every kind of chart can be drawn.
 */

export const SAMPLE_FILE_NAME = 'sample-sales.csv';

const STORES: Record<string, string[]> = {
	北: ['札幌', '仙台'],
	東: ['渋谷', '横浜'],
	西: ['梅田', '神戸'],
	南: ['博多', '那覇']
};

const CATEGORIES: { name: string; price: number }[] = [
	{ name: 'コーヒー', price: 480 },
	{ name: '紅茶', price: 420 },
	{ name: 'ケーキ', price: 560 },
	{ name: 'サンド', price: 650 },
	{ name: 'グッズ', price: 1800 }
];

const DAYS = 60;
const ROWS_PER_DAY = 4;

/** The sample as CSV text. */
export function sampleCsv(): string {
	let state = 20261218;
	const next = () => {
		state = (Math.imul(state, 1103515245) + 12345) >>> 0;
		return state / 2 ** 32;
	};
	const pick = <T>(items: readonly T[]): T => items[Math.floor(next() * items.length)];

	const regions = Object.keys(STORES);
	const start = Date.UTC(2026, 0, 1);
	const lines = ['日付,地域,店舗,分類,数量,単価,評価'];
	for (let day = 0; day < DAYS; day++) {
		const date = new Date(start + day * 86_400_000).toISOString().slice(0, 10);
		// Sales grow over the weeks, and weekends sell more.
		const weekend = [0, 6].includes(new Date(start + day * 86_400_000).getUTCDay()) ? 1.4 : 1;
		const trend = 1 + day / DAYS;
		for (let i = 0; i < ROWS_PER_DAY; i++) {
			const region = pick(regions);
			const store = pick(STORES[region] ?? []);
			const category = pick(CATEGORIES);
			const units = Math.max(1, Math.round((4 + next() * 20) * weekend * trend));
			const price = Math.round(category.price * (0.9 + next() * 0.2));
			const rating = (2.5 + next() * 2.5).toFixed(1);
			lines.push([date, region, store, category.name, units, price, rating].join(','));
		}
	}
	return lines.join('\n') + '\n';
}

/** The sample as a file, to load as if the user had chosen it. */
export function sampleFile(): File {
	return new File([sampleCsv()], SAMPLE_FILE_NAME, { type: 'text/csv' });
}
