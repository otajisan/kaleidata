import { statSync, writeFileSync } from 'node:fs';
import { expect, test, type Page } from '@playwright/test';

/** Rows in the generated file. M1 requires 100,000 rows not to freeze the UI. */
const ROWS = 100_000;

/**
 * Longest the UI thread may be blocked at once while a large file is loaded
 * and the gallery is drawn. Long tasks start at 50 ms. On a desktop there
 * are none at all; the limit leaves room for slower CI runners. On CI a
 * test that goes over it runs once more (see playwright.config.ts).
 */
const MAX_LONG_TASK_MS = 200;

/**
 * Builds a synthetic CSV with ROWS rows: a date, two categories, a decimal
 * and an integer. A fixed linear congruential generator keeps it the same on
 * every run. Generated here so that no large file is committed.
 */
function syntheticCsv(rows: number): Buffer {
	const regions = ['North', 'South', 'East', 'West', 'Central', 'Islands'];
	const products = Array.from({ length: 20 }, (_, i) => `P${String(i + 1).padStart(2, '0')}`);
	let state = 12345;
	const next = () => {
		state = (Math.imul(state, 1103515245) + 12345) >>> 0;
		return state / 2 ** 32;
	};
	const start = Date.UTC(2020, 0, 1);
	const lines = ['date,region,product,price,quantity'];
	for (let i = 0; i < rows; i++) {
		const day = new Date(start + Math.floor(i / 100) * 86_400_000).toISOString().slice(0, 10);
		const region = regions[Math.floor(next() * regions.length)];
		const product = products[Math.floor(next() * products.length)];
		const price = (100 + next() * 900).toFixed(2);
		const quantity = 1 + Math.floor(next() * 50);
		lines.push(`${day},${region},${product},${price},${quantity}`);
	}
	return Buffer.from(lines.join('\n') + '\n');
}

/** Records long tasks on the UI thread from page start. */
async function observeLongTasks(page: Page) {
	await page.addInitScript(() => {
		const tasks: { start: number; duration: number }[] = [];
		const record = (entries: PerformanceEntryList) => {
			for (const entry of entries) tasks.push({ start: entry.startTime, duration: entry.duration });
		};
		const observer = new PerformanceObserver((list) => record(list.getEntries()));
		observer.observe({ type: 'longtask', buffered: true });
		// Entries reach the callback asynchronously; `flush` takes the pending ones.
		Object.defineProperty(window, '__longTasks', {
			value: { tasks, flush: () => record(observer.takeRecords()) }
		});
	});
}

/** Long tasks that started at or after `since` (a `performance.now()` value). */
async function longTasksSince(page: Page, since: number) {
	// Let the last frame finish so that its task, if long, is recorded.
	await page.evaluate(
		() => new Promise((resolve) => requestAnimationFrame(() => setTimeout(resolve, 0)))
	);
	return page.evaluate((since) => {
		const { tasks, flush } = (
			window as unknown as {
				__longTasks: { tasks: { start: number; duration: number }[]; flush: () => void };
			}
		).__longTasks;
		flush();
		return tasks.filter((task) => task.start >= since).map((task) => task.duration);
	}, since);
}

test('a 100,000-row file loads without freezing the UI', async ({ page }) => {
	test.setTimeout(120_000);
	await observeLongTasks(page);
	await page.goto('/');
	await expect(page.getByTestId('core-status')).toHaveText(/^kaleidata-core /);
	await page.waitForLoadState('networkidle');
	// Without long task support the check below would pass vacuously.
	expect(await page.evaluate(() => PerformanceObserver.supportedEntryTypes)).toContain('longtask');
	const csv = syntheticCsv(ROWS);
	const path = test.info().outputPath('large.csv');
	writeFileSync(path, csv);

	// A file on disk, as a user would pick it; passing a buffer instead makes
	// Playwright itself block the page while it copies the bytes in.
	const since = await page.evaluate(() => performance.now());
	await page.getByTestId('file-input').setInputFiles(path);

	await expect(page.getByTestId('load-summary')).toContainText(`${ROWS} 行`, {
		timeout: 60_000
	});
	const loaded = await page.evaluate(() => performance.now());

	// Draw every card, as a user scrolling through the gallery would. Saving
	// files is not measured here.
	const cards = page.locator('[data-testid="chart-card"]:not([data-kind="table"])');
	const count = await cards.count();
	expect(count).toBeGreaterThan(0);
	for (let i = 0; i < count; i++) {
		const card = cards.nth(i);
		await card.scrollIntoViewIfNeeded();
		await expect(card).toHaveAttribute('data-drawn', 'true', { timeout: 30_000 });
	}
	const drawn = await page.evaluate(() => performance.now());

	// Timings for the PR and CI logs. Synthetic data only.
	const tasks = await longTasksSince(page, since);
	const longest = Math.max(0, ...tasks);
	console.log(
		`rows=${ROWS} bytes=${csv.length} load=${Math.round(loaded - since)}ms ` +
			`draw=${Math.round(drawn - loaded)}ms cards=${count} longTasks=${tasks.length} ` +
			`longest=${Math.round(longest)}ms`
	);
	expect(longest).toBeLessThan(MAX_LONG_TASK_MS);

	// Rebuild a chart from all the rows (ADR-0020).
	const card = page.locator('[data-testid="chart-card"][data-kind="bar"]').first();
	await card.getByRole('button', { name: /を編集$/ }).click();
	const start = await page.evaluate(() => performance.now());
	await card.getByLabel('集計').selectOption({ label: '最大' });
	await expect(card.getByRole('heading')).toHaveText(/（最大）$/);
	await expect(card).toHaveAttribute('data-drawn', 'true');
	const took = (await page.evaluate(() => performance.now())) - start;
	const rebuilding = await longTasksSince(page, start);
	const worst = Math.max(0, ...rebuilding);
	console.log(
		`rebuild rows=${ROWS} took=${Math.round(took)}ms longTasks=${rebuilding.length} ` +
			`longest=${Math.round(worst)}ms`
	);
	expect(worst).toBeLessThan(MAX_LONG_TASK_MS);
});

/** Columns and rows of the generated wide file (#55). */
const WIDE_COLUMNS = 100;
const WIDE_ROWS = 10_000;

/**
 * Builds a synthetic CSV with WIDE_COLUMNS columns: a date, then categories
 * (3 to 40 values) and numbers (integers and decimals) in turn. Every pair
 * of columns gives candidates, so this exercises the candidate caps
 * (ADR-0016) rather than the row count. Generated here, as above.
 */
function wideCsv(columns: number, rows: number): Buffer {
	let state = 54321;
	const next = () => {
		state = (Math.imul(state, 1103515245) + 12345) >>> 0;
		return state / 2 ** 32;
	};
	const kinds = Array.from({ length: columns - 1 }, (_, i) => i % 3);
	const header = ['date', ...kinds.map((kind, i) => `${['cat', 'int', 'num'][kind]}${i + 1}`)];
	const start = Date.UTC(2020, 0, 1);
	const lines = [header.join(',')];
	for (let row = 0; row < rows; row++) {
		const cells = [new Date(start + Math.floor(row / 10) * 86_400_000).toISOString().slice(0, 10)];
		kinds.forEach((kind, i) => {
			if (kind === 0) cells.push(`k${Math.floor(next() * (3 + (i % 38)))}`);
			else if (kind === 1) cells.push(String(Math.floor(next() * 1000)));
			else cells.push((next() * 100 - 20).toFixed(3));
		});
		lines.push(cells.join(','));
	}
	return Buffer.from(lines.join('\n') + '\n');
}

test('a file with 100 columns loads and scrolls without freezing the UI', async ({ page }) => {
	test.setTimeout(180_000);
	await observeLongTasks(page);
	await page.goto('/');
	await expect(page.getByTestId('core-status')).toHaveText(/^kaleidata-core /);
	await page.waitForLoadState('networkidle');
	const csv = wideCsv(WIDE_COLUMNS, WIDE_ROWS);
	const path = test.info().outputPath('wide.csv');
	writeFileSync(path, csv);

	const since = await page.evaluate(() => performance.now());
	await page.getByTestId('file-input').setInputFiles(path);
	await expect(page.getByTestId('load-summary')).toContainText(`${WIDE_ROWS} 行`, {
		timeout: 60_000
	});
	const loaded = await page.evaluate(() => performance.now());

	// The UI answers while the gallery is up: the rejected list opens.
	const list = page.getByTestId('rejected-list');
	await list.locator('summary').click();
	await expect(list.getByTestId('rejected-group').first()).toBeVisible();
	await list.locator('summary').click();

	// Scroll through the whole gallery in screen-sized steps, letting the
	// cards in view draw, as a user skimming it would.
	await expect(page.getByTestId('gallery')).toHaveAttribute('aria-busy', 'false');
	const cards = page.getByTestId('chart-card');
	const count = await cards.count();
	expect(count).toBeGreaterThan(100);
	const height = await page.evaluate(() => document.documentElement.scrollHeight);
	const step = await page.evaluate(() => window.innerHeight);
	let steps = 0;
	for (let y = 0; y < height; y += step) {
		await page.evaluate((y) => window.scrollTo(0, y), y);
		// Wait until every chart card on screen is drawn (or shows a failure),
		// so that the drawing is inside the measured span.
		await page.waitForFunction(
			() =>
				[...document.querySelectorAll('[data-testid="chart-card"]:not([data-kind="table"])')]
					.filter((card) => {
						const rect = card.getBoundingClientRect();
						return rect.bottom > 0 && rect.top < window.innerHeight;
					})
					.every((card) => card.querySelector('canvas') || card.querySelector('.body > p')),
			undefined,
			{ timeout: 30_000 }
		);
		steps++;
	}
	const last = cards.last();
	await last.scrollIntoViewIfNeeded();
	await expect(last.locator('canvas, table').first()).toBeVisible({ timeout: 30_000 });
	const scrolled = await page.evaluate(() => performance.now());

	// Timings for the PR and CI logs. Synthetic data only.
	const tasks = await longTasksSince(page, since);
	const longest = Math.max(0, ...tasks);
	console.log(
		`columns=${WIDE_COLUMNS} rows=${WIDE_ROWS} bytes=${csv.length} ` +
			`load=${Math.round(loaded - since)}ms scroll=${Math.round(scrolled - loaded)}ms ` +
			`cards=${count} steps=${steps} longTasks=${tasks.length} longest=${Math.round(longest)}ms`
	);
	expect(longest).toBeLessThan(MAX_LONG_TASK_MS);

	// Save all of them at once (ADR-0023), in every format.
	const bulk = page.getByTestId('bulk-save');
	for (const format of ['png', 'svg', 'json', 'html']) {
		await bulk.getByLabel('形式').selectOption(format);
		const start = await page.evaluate(() => performance.now());
		const download = page.waitForEvent('download', { timeout: 120_000 });
		await bulk.getByRole('button', { name: 'まとめて保存' }).click();
		const file = await download;
		await expect(page.getByTestId('bulk-message')).toContainText('件を保存しました');
		const took = (await page.evaluate(() => performance.now())) - start;
		const bytes = statSync(await file.path()).size;
		const saving = await longTasksSince(page, start);
		const worst = Math.max(0, ...saving);
		console.log(
			`bulk=${format} cards=${count} bytes=${bytes} took=${Math.round(took)}ms ` +
				`longTasks=${saving.length} longest=${Math.round(worst)}ms`
		);
		expect(worst).toBeLessThan(MAX_LONG_TASK_MS);
	}
});
