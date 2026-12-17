import { readFileSync, writeFileSync } from 'node:fs';
import { expect, test, type Page } from '@playwright/test';
import { unzipSync } from 'fflate';

const fixture = (path: string) => new URL(`../../../../fixtures/${path}`, import.meta.url).pathname;

async function load(page: Page, path: string) {
	await page.goto('/');
	await expect(page.getByTestId('core-status')).toHaveText(/^kaleidata-core /);
	await page.waitForLoadState('networkidle');
	await page.getByTestId('file-input').setInputFiles(fixture(path));
	await expect(page.getByTestId('load-summary')).toBeVisible();
}

/** Saves in `format` and returns the name and the bytes of the file. */
async function saveAll(page: Page, format: string) {
	const bulk = page.getByTestId('bulk-save');
	await bulk.getByLabel('形式').selectOption(format);
	const download = page.waitForEvent('download');
	await bulk.getByRole('button', { name: 'まとめて保存' }).click();
	const file = await download;
	return { name: file.suggestedFilename(), bytes: readFileSync(await file.path()) };
}

test('all charts are saved in one zip when none is chosen, without any network request', async ({
	page
}) => {
	await load(page, 'csv/sales.csv');
	const requests: string[] = [];
	page.context().on('request', (req) => {
		if (!req.url().startsWith('blob:')) requests.push(req.url());
	});
	const cards = await page.getByTestId('chart-card').count();
	const tables = await page.locator('[data-testid="chart-card"][data-kind="table"]').count();

	const png = await saveAll(page, 'png');
	expect(png.name).toBe('kaleidata_png.zip');
	const images = Object.entries(unzipSync(png.bytes));
	expect(images).toHaveLength(cards - tables);
	for (const [name, bytes] of images) {
		expect(name).toMatch(/^\d{3}_.+\.png$/);
		expect([...bytes.subarray(0, 4)]).toEqual([0x89, 0x50, 0x4e, 0x47]);
	}
	await expect(page.getByTestId('bulk-message')).toContainText(
		`テーブル ${tables} 件は画像にできないため`
	);

	const json = await saveAll(page, 'json');
	expect(Object.keys(unzipSync(json.bytes))).toHaveLength(cards);
	expect(requests).toEqual([]);
});

test('only the chosen charts are saved, with their edits', async ({ page, browser }, info) => {
	await load(page, 'csv/sales.csv');
	const charts = page.locator('[data-testid="chart-card"]:not([data-kind="table"])');
	await charts
		.nth(0)
		.getByRole('button', { name: /を編集$/ })
		.click();
	await charts.nth(0).getByLabel('タイトル').fill('売上のまとめ');
	await charts
		.nth(0)
		.getByRole('checkbox', { name: /を選ぶ$/ })
		.check();
	await charts
		.nth(2)
		.getByRole('checkbox', { name: /を選ぶ$/ })
		.check();
	await expect(page.getByTestId('bulk-count')).toHaveText('2 件を選択中');

	const names = Object.keys(unzipSync((await saveAll(page, 'svg')).bytes));
	expect(names).toHaveLength(2);
	expect(names[0]).toBe('001_売上のまとめ.svg');

	const html = await saveAll(page, 'html');
	const path = info.outputPath('all.html');
	writeFileSync(path, html.bytes);
	const context = await browser.newContext({ offline: true });
	const saved = await context.newPage();
	await saved.goto(`file://${path}`);
	await expect(saved.locator('figcaption')).toHaveCount(2);
	await expect(saved.locator('figcaption').first()).toHaveText('売上のまとめ');
	await context.close();

	await page.getByRole('button', { name: '選択を解除' }).click();
	await expect(page.getByTestId('bulk-count')).toContainText('全 ');
	await expect(page.getByRole('checkbox', { checked: true })).toHaveCount(0);
});

test('saving can be stopped', async ({ page }) => {
	await load(page, 'csv/sales.csv');
	const downloads: string[] = [];
	page.on('download', (file) => downloads.push(file.suggestedFilename()));
	// Both clicks in the page, so that the second one always comes in time.
	await page.getByTestId('bulk-save').evaluate(async (bulk) => {
		const button = (label: string) =>
			[...bulk.querySelectorAll('button')].find((b) => b.textContent?.trim() === label);
		button('まとめて保存')?.click();
		while (!button('中止')) await Promise.resolve();
		button('中止')?.click();
	});
	await expect(page.getByTestId('bulk-message')).toHaveText('中止しました。');
	await expect(page.getByRole('button', { name: 'まとめて保存' })).toBeVisible();
	expect(downloads).toEqual([]);
});
