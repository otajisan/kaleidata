import { expect, test, type Page } from '@playwright/test';

/** Opens the page and waits until the core and the lazy modules are loaded. */
async function open(page: Page) {
	await page.goto('/');
	await expect(page.getByTestId('core-status')).toHaveText(/^kaleidata-core /);
	await page.waitForLoadState('networkidle');
}

async function loadSample(page: Page) {
	await page.getByRole('button', { name: 'サンプルデータで試す' }).click();
	await expect(page.getByTestId('load-summary')).toContainText('sample-sales.csv');
}

test('the sample data fills the gallery without any network request', async ({ page }) => {
	await open(page);
	const requests: string[] = [];
	page.context().on('request', (req) => {
		if (!req.url().startsWith('blob:')) requests.push(req.url());
	});
	await loadSample(page);
	await expect(page.getByTestId('load-summary')).toContainText('240 行 × 7 列');
	await expect(page.getByTestId('chart-card').first()).toBeVisible();
	// The hero gives way to the gallery, and another file can still be dropped.
	await expect(page.getByRole('button', { name: 'サンプルデータで試す' })).toHaveCount(0);
	await expect(page.getByTestId('drop-zone')).toBeVisible();
	expect(requests).toEqual([]);
});

test('the chips show one kind of chart, and the bulk save follows them', async ({ page }) => {
	await open(page);
	await loadSample(page);
	const filter = page.getByTestId('kind-filter');
	const cards = page.getByTestId('chart-card');
	const total = await cards.count();

	const chip = filter.locator('[data-kind="scatter"]');
	const count = Number(await chip.locator('.count').textContent());
	expect(count).toBeGreaterThan(0);
	await chip.click();
	await expect(chip).toHaveAttribute('aria-pressed', 'true');
	await expect(cards).toHaveCount(count);
	await expect(page.locator('[data-testid="chart-card"]:not([data-kind="scatter"])')).toHaveCount(
		0
	);
	await expect(page.getByTestId('bulk-count')).toContainText(`表示中の ${count} 件`);

	// Clicking the chosen chip again, or "all", shows every chart.
	await chip.click();
	await expect(cards).toHaveCount(total);
	await chip.click();
	await filter.getByRole('button', { name: /^すべて/ }).click();
	await expect(cards).toHaveCount(total);
	await expect(page.getByTestId('bulk-count')).toContainText(`全 ${total} 件`);
});

test.describe('with a dark OS', () => {
	test.use({ colorScheme: 'dark' });

	test('the page starts dark', async ({ page }) => {
		await open(page);
		await expect(page.getByRole('radio', { name: 'ダーク' })).toBeChecked();
		await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark');
		await expect(page.locator('body')).toHaveCSS('background-color', 'rgb(15, 16, 19)');
		await loadSample(page);
		await expect(page.getByTestId('chart-card').first()).toHaveCSS(
			'background-color',
			'rgb(25, 25, 25)'
		);
	});
});

test.describe('with reduced motion', () => {
	test.use({ reducedMotion: 'reduce' });

	test('the kaleidoscope stands still', async ({ page }) => {
		await open(page);
		const outer = page.locator('.hero .kaleidoscope .outer');
		const angle = () => outer.evaluate((g) => getComputedStyle(g).transform);
		const first = await angle();
		await page.waitForTimeout(500);
		expect(await angle()).toBe(first);
	});
});
