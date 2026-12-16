import { expect, test, type Page } from '@playwright/test';

const fixture = (path: string) => new URL(`../../../../fixtures/${path}`, import.meta.url).pathname;

/** Opens the page, records CSP violations and console errors, and loads a file. */
async function load(page: Page, path: string) {
	const errors: string[] = [];
	page.on('console', (msg) => {
		if (msg.type() === 'error') errors.push(msg.text());
	});
	page.on('pageerror', (err) => errors.push(err.message));
	await page.addInitScript(() => {
		const violations: string[] = [];
		(window as unknown as { cspViolations: string[] }).cspViolations = violations;
		document.addEventListener('securitypolicyviolation', (e) =>
			violations.push(e.violatedDirective)
		);
	});
	await page.goto('/');
	await expect(page.getByTestId('core-status')).toHaveText(/^kaleidata-core /);
	await page.getByTestId('file-input').setInputFiles(fixture(path));
	await expect(page.getByTestId('gallery')).toBeVisible();
	return {
		errors,
		violations: () =>
			page.evaluate(() => (window as unknown as { cspViolations: string[] }).cspViolations)
	};
}

test('the gallery shows a card for every chart kind and draws visible ones', async ({ page }) => {
	const { errors, violations } = await load(page, 'csv/sales.csv');
	const cards = page.getByTestId('chart-card');
	for (const kind of [
		'table',
		'bar',
		'line',
		'scatter',
		'pie',
		'heatmap',
		'histogram',
		'boxplot',
		'treemap'
	]) {
		await expect(cards.and(page.locator(`[data-kind="${kind}"]`)).first()).toBeAttached();
	}
	await expect(cards.first().locator('table')).toBeVisible();
	await expect(
		page.locator('[data-testid="chart-card"][data-kind="bar"] canvas').first()
	).toBeVisible();
	const histogram = cards.and(page.locator('[data-kind="histogram"]')).first();
	await histogram.scrollIntoViewIfNeeded();
	await expect(histogram.locator('canvas')).toBeVisible();
	// Bars and lines split into series by a third column, with a legend.
	for (const kind of ['bar', 'line']) {
		const series = cards
			.and(page.locator(`[data-kind="${kind}"]`))
			.filter({ has: page.getByRole('heading', { name: /、(region|product)ごと$/ }) })
			.first();
		await series.scrollIntoViewIfNeeded();
		await expect(series.locator('canvas')).toBeVisible();
	}
	const boxplot = cards.and(page.locator('[data-kind="boxplot"]')).first();
	await boxplot.scrollIntoViewIfNeeded();
	await expect(boxplot.locator('canvas')).toBeVisible();
	// Treemaps, plain and nested by a second category.
	for (const name of [/^ツリーマップ: region × /, /^ツリーマップ: region > product × /]) {
		const treemap = cards
			.and(page.locator('[data-kind="treemap"]'))
			.filter({ has: page.getByRole('heading', { name }) })
			.first();
		await treemap.scrollIntoViewIfNeeded();
		await expect(treemap.locator('canvas')).toBeVisible();
	}
	expect(await violations()).toEqual([]);
	expect(errors).toEqual([]);
});

test('cards are drawn when scrolled into view and disposed when they leave', async ({ page }) => {
	await load(page, 'csv/sales.csv');
	const last = page.getByTestId('chart-card').last();
	await expect(last).not.toBeInViewport();
	await expect(last.locator('canvas')).toHaveCount(0);

	await last.scrollIntoViewIfNeeded();
	await expect(last.locator('canvas').first()).toBeVisible();

	await page.evaluate(() => window.scrollTo(0, 0));
	await expect(last.locator('canvas')).toHaveCount(0);
});

test('rejected candidates are listed only when asked for', async ({ page }) => {
	await load(page, 'json/objects.json');
	const list = page.getByTestId('rejected-list');
	await expect(list.getByRole('listitem').first()).toBeHidden();
	await list.locator('summary').click();
	await expect(list.getByRole('listitem').first()).toBeVisible();
});

test('rejected candidates are grouped by kind, with the ones never tried', async ({ page }) => {
	// 12 numeric columns: 66 scatter plots and 660 bubble charts, beyond the cap.
	const { errors, violations } = await load(page, 'csv/many_numbers.csv');
	const list = page.getByTestId('rejected-list');
	await expect(list.locator('summary')).toHaveText(/試していない候補 [\d,]+ 件/);
	await list.locator('summary').click();
	const scatter = list.getByTestId('rejected-group').and(page.locator('[data-kind="scatter"]'));
	await expect(scatter.getByRole('heading', { name: /^散布図（\d+ 件）$/ })).toBeVisible();
	await expect(scatter.getByTestId('omitted')).toHaveText(
		'候補が多いため、ほかの 626 件は試していません'
	);
	expect(await violations()).toEqual([]);
	expect(errors).toEqual([]);
});

test('data without any chart says so and lists the reasons', async ({ page }) => {
	await load(page, 'csv/header_only.csv');
	await expect(page.getByTestId('gallery-empty')).toBeVisible();
	await expect(page.getByTestId('rejected-list')).toBeAttached();
});

// Rich-text tooltips are drawn on the canvas, so their content is not in the
// DOM. This test hovers across the chart (the bar tooltip triggers on the
// axis, anywhere in the plot) and checks that doing so adds no elements, no
// styles and no CSP violations; the heading check covers the card title.
test('names and values that look like HTML stay text, even when hovered', async ({ page }) => {
	const { errors, violations } = await load(page, 'csv/hostile_names.csv');
	const styles = await page.locator('style').count();
	const bodyChildren = await page.locator('body > *').count();
	const bar = page.locator('[data-testid="chart-card"][data-kind="bar"] canvas').first();
	await expect(bar).toBeVisible();
	const box = await bar.boundingBox();
	expect(box).not.toBeNull();
	if (box) {
		for (let step = 1; step < 10; step++) {
			await page.mouse.move(box.x + (box.width * step) / 10, box.y + box.height / 2);
		}
	}
	await expect(
		page.getByTestId('chart-card').filter({ hasText: '<img src=x' }).first()
	).toBeVisible();
	expect(await page.locator('main img').count()).toBe(0);
	expect(await page.locator('style').count()).toBe(styles);
	expect(await page.locator('body > *').count()).toBe(bodyChildren);
	expect(await page.evaluate(() => 'pwned' in window)).toBe(false);
	expect(await violations()).toEqual([]);
	expect(errors).toEqual([]);
});

test('three numeric columns give a bubble chart', async ({ page }) => {
	const { errors, violations } = await load(page, 'csv/towns.csv');
	const bubble = page
		.getByTestId('chart-card')
		.and(page.locator('[data-kind="scatter"]'))
		.filter({ has: page.getByRole('heading', { name: /、大きさ: / }) })
		.first();
	await bubble.scrollIntoViewIfNeeded();
	await expect(bubble.locator('canvas')).toBeVisible();
	expect(await violations()).toEqual([]);
	expect(errors).toEqual([]);
});
