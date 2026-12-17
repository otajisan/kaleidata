import { readFileSync } from 'node:fs';
import { expect, test, type Locator, type Page } from '@playwright/test';

const fixture = (path: string) => new URL(`../../../../fixtures/${path}`, import.meta.url).pathname;

/** Loads sales.csv and opens the editor of the first chart of `kind`. */
async function edit(page: Page, kind: string) {
	await page.goto('/');
	await expect(page.getByTestId('core-status')).toHaveText(/^kaleidata-core /);
	await page.getByTestId('file-input').setInputFiles(fixture('csv/sales.csv'));
	await expect(page.getByTestId('load-summary')).toBeVisible();
	const card = page.locator(`[data-testid="chart-card"][data-kind="${kind}"]`).first();
	await card.getByRole('button', { name: /を編集$/ }).click();
	return { card, editor: card.getByTestId('chart-editor') };
}

async function save(page: Page, card: Locator, format: string) {
	const download = page.waitForEvent('download');
	await card.locator('summary').click();
	await card.getByRole('button', { name: new RegExp(`${format} で保存$`) }).click();
	const file = await download;
	return { name: file.suggestedFilename(), text: readFileSync(await file.path()).toString() };
}

interface SavedSpec {
	encodings: { channel: string; aggregate?: string }[];
	data: { fields: string[]; columns: unknown[][] };
}
const aggregateOf = (text: string) =>
	(JSON.parse(text) as SavedSpec).encodings.find((e) => e.channel === 'y')?.aggregate;

test('the look is edited in the picture but not in the JSON', async ({ page }) => {
	const { card, editor } = await edit(page, 'bar');
	const before = await save(page, card, 'JSON');
	await editor.getByLabel('タイトル').fill('<b>わたしの売上</b>');
	await editor.getByLabel('横軸の名前').fill('地域の名前');
	await editor.getByLabel('2 番目の色').check();
	await expect(card.getByRole('heading')).toHaveText('<b>わたしの売上</b>');

	const svg = await save(page, card, 'SVG');
	expect(svg.name).toBe('b_わたしの売上_b.svg');
	expect(svg.text).toContain('&lt;b&gt;わたしの売上&lt;/b&gt;');
	expect(svg.text).toContain('地域の名前');
	expect(svg.text).toContain('fill="#f47230"');
	expect((await save(page, card, 'JSON')).text).toBe(before.text);

	await editor.getByRole('button', { name: '元に戻す' }).click();
	await expect(card.getByRole('heading')).toHaveText(/^棒グラフ: /);
	await expect(editor.getByRole('button', { name: '元に戻す' })).toBeDisabled();
});

test('the aggregate and the columns are edited without any network request', async ({ page }) => {
	const { card, editor } = await edit(page, 'bar');
	const requests: string[] = [];
	page.context().on('request', (req) => {
		if (!req.url().startsWith('blob:')) requests.push(req.url());
	});
	await editor.getByLabel('集計').selectOption({ label: '最大' });
	await expect(card.getByRole('heading')).toHaveText(/（最大）$/);
	expect(aggregateOf((await save(page, card, 'JSON')).text)).toBe('max');

	await editor.getByLabel('値').selectOption({ label: '（行の件数）' });
	await expect(card.getByRole('heading')).toHaveText(/ 件数$/);
	await expect(editor.getByLabel('集計')).toHaveCount(0);
	expect(requests).toEqual([]);
});

test('a choice that cannot be drawn keeps the chart and says why', async ({ page }) => {
	const { card, editor } = await edit(page, 'bar');
	const title = (await card.getByRole('heading').textContent()) ?? '';
	// Split by the column that is already on the axis.
	const category = await editor.getByLabel('分類').inputValue();
	await editor.getByLabel('系列').selectOption(category);
	await expect(editor.getByTestId('edit-problem')).toContainText('2 か所に使われています');
	await expect(card.getByRole('heading')).toHaveText(title);
	await expect(editor.getByLabel('系列')).toHaveValue(category);
	await editor.getByLabel('系列').selectOption({ label: '（分けない）' });
	await expect(editor.getByTestId('edit-problem')).toBeEmpty();
});

test('edits are kept while the card is off screen', async ({ page }) => {
	const { card, editor } = await edit(page, 'bar');
	await editor.getByLabel('タイトル').fill('残るタイトル');
	await page.getByTestId('chart-card').last().scrollIntoViewIfNeeded();
	await expect(card).toHaveAttribute('data-drawn', 'false');
	await card.scrollIntoViewIfNeeded();
	await expect(card).toHaveAttribute('data-drawn', 'true');
	await expect(card.getByRole('heading')).toHaveText('残るタイトル');
});
