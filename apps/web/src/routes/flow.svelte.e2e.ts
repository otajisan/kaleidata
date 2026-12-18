import { readFileSync } from 'node:fs';
import { expect, test } from '@playwright/test';
import { unzipSync } from 'fflate';

/** Ten long series names, and more rows than a table card shows. */
function regionsCsv(): Buffer {
	const lines = ['month,region,units'];
	for (let month = 1; month <= 12; month++) {
		for (let region = 1; region <= 10; region++) {
			const date = `2024-${String(month).padStart(2, '0')}-01`;
			lines.push(`${date},A rather long region name ${region},${month * region}`);
		}
	}
	return Buffer.from(lines.join('\n') + '\n');
}

test('from a file to edited charts in a zip, sending nothing', async ({ page }) => {
	await page.goto('/');
	await expect(page.getByTestId('core-status')).toHaveText(/^kaleidata-core /);
	await page.waitForLoadState('networkidle');
	const requests: string[] = [];
	const logs: string[] = [];
	page.context().on('request', (req) => {
		if (!req.url().startsWith('blob:')) requests.push(req.url());
	});
	page.on('console', (msg) => logs.push(msg.text()));
	page.on('pageerror', (err) => logs.push(err.message));

	await page
		.getByTestId('file-input')
		.setInputFiles({ name: 'regions.csv', mimeType: 'text/csv', buffer: regionsCsv() });
	await expect(page.getByTestId('load-summary')).toContainText('120 行');
	await page.getByRole('radio', { name: 'ダーク' }).check();

	// The note about the rows left out is inside the table's card.
	const table = page.locator('[data-testid="chart-card"][data-kind="table"]').first();
	const note = table.getByText('先頭 100 行を表示しています。');
	const [cardBox, noteBox] = [await table.boundingBox(), await note.boundingBox()];
	if (!cardBox || !noteBox) throw new Error('not shown');
	expect(noteBox.y + noteBox.height).toBeLessThanOrEqual(cardBox.y + cardBox.height);

	// Every card is really drawn, those with many series included.
	const cards = page.locator('[data-testid="chart-card"]:not([data-kind="table"])');
	for (const each of await cards.all()) {
		await each.scrollIntoViewIfNeeded();
		await expect(each).toHaveAttribute('data-drawn', 'true');
	}

	const card = page.locator('[data-testid="chart-card"][data-kind="bar"]').first();
	await card.getByRole('button', { name: /を編集$/ }).click();
	await card.getByLabel('集計').selectOption({ label: '平均' });
	await expect(card.getByRole('heading')).toHaveText(/（平均）$/);
	await card.getByLabel('タイトル').fill('地域ごとの平均');
	await card.getByRole('checkbox', { name: /を選ぶ$/ }).check();

	const bulk = page.getByTestId('bulk-save');
	const save = async (format: string) => {
		await bulk.getByLabel('形式').selectOption(format);
		const download = page.waitForEvent('download');
		await bulk.getByRole('button', { name: 'まとめて保存' }).click();
		const files = Object.entries(unzipSync(readFileSync(await (await download).path())));
		expect(files).toHaveLength(1);
		const [name, bytes] = files[0] ?? ['', new Uint8Array()];
		return { name, text: new TextDecoder().decode(bytes) };
	};
	const svg = await save('svg');
	expect(svg.name).toBe('001_地域ごとの平均.svg');
	expect(svg.text).toContain('地域ごとの平均');
	expect(svg.text).toContain('fill="#191919"');
	const json = await save('json');
	expect(json.text).toContain('"mean"');
	expect(json.text).not.toContain('地域ごとの平均');

	expect(requests).toEqual([]);
	expect(logs).toEqual([]);
});
