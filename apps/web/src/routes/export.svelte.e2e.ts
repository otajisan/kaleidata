import { readFileSync } from 'node:fs';
import { expect, test } from '@playwright/test';

const fixture = (path: string) => new URL(`../../../../fixtures/${path}`, import.meta.url).pathname;

test('a chart card saves a PNG without any network request', async ({ page }) => {
	await page.goto('/');
	await expect(page.getByTestId('core-status')).toHaveText(/^kaleidata-core /);
	await page.waitForLoadState('networkidle');
	await page.getByTestId('file-input').setInputFiles(fixture('csv/sales.csv'));

	const card = page.locator('[data-testid="chart-card"][data-kind="bar"]').first();
	const save = card.getByRole('button', { name: /PNG で保存/ });
	await expect(save).toBeEnabled();

	const requests: string[] = [];
	page.context().on('request', (req) => {
		if (!req.url().startsWith('blob:')) requests.push(req.url());
	});
	const download = page.waitForEvent('download');
	await save.click();
	const file = await download;

	expect(file.suggestedFilename()).toMatch(/^bar_.+\.png$/);
	const path = await file.path();
	const bytes = readFileSync(path);
	expect([...bytes.subarray(0, 8)]).toEqual([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);
	expect(requests).toEqual([]);
});

test('table cards have no PNG button', async ({ page }) => {
	await page.goto('/');
	await expect(page.getByTestId('core-status')).toHaveText(/^kaleidata-core /);
	await page.getByTestId('file-input').setInputFiles(fixture('csv/sales.csv'));
	const table = page.locator('[data-testid="chart-card"][data-kind="table"]').first();
	await expect(table).toBeVisible();
	await expect(table.getByRole('button')).toHaveCount(0);
});

test('a card that is not drawn cannot be saved yet', async ({ page }) => {
	await page.goto('/');
	await expect(page.getByTestId('core-status')).toHaveText(/^kaleidata-core /);
	await page.getByTestId('file-input').setInputFiles(fixture('csv/sales.csv'));
	const last = page.locator('[data-testid="chart-card"]:not([data-kind="table"])').last();
	await expect(last).not.toBeInViewport();
	await expect(last.getByRole('button', { name: /PNG で保存/ })).toBeDisabled();
	await last.scrollIntoViewIfNeeded();
	await expect(last.getByRole('button', { name: /PNG で保存/ })).toBeEnabled();
});
