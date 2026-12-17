import { expect, test, type Browser, type Page } from '@playwright/test';

const fixture = (path: string) => new URL(`../../../../fixtures/${path}`, import.meta.url).pathname;

/** Saves the first chart of `kind` as HTML and returns the path of the file. */
async function saveHtml(page: Page, file: string, kind: string, out: string) {
	await page.goto('/');
	await expect(page.getByTestId('core-status')).toHaveText(/^kaleidata-core /);
	await page.waitForLoadState('networkidle');
	await page.getByTestId('file-input').setInputFiles(fixture(file));
	await expect(page.getByTestId('load-summary')).toBeVisible();
	const requests: string[] = [];
	page.context().on('request', (req) => {
		if (!req.url().startsWith('blob:')) requests.push(req.url());
	});
	const card = page.locator(`[data-testid="chart-card"][data-kind="${kind}"]`).first();
	const download = page.waitForEvent('download');
	await card.locator('summary').click();
	await card.getByRole('button', { name: /HTML で保存$/ }).click();
	await (await download).saveAs(out);
	// Saving needs nothing that was not loaded with the page.
	expect(requests).toEqual([]);
	return out;
}

/** Opens a saved file from disk in an offline browser, recording what goes wrong. */
async function openOffline(browser: Browser, path: string) {
	const context = await browser.newContext({ offline: true });
	const page = await context.newPage();
	const problems: string[] = [];
	const requests: string[] = [];
	page.on('console', (msg) => problems.push(msg.text()));
	page.on('pageerror', (err) => problems.push(err.message));
	page.on('dialog', (dialog) => {
		problems.push(`dialog: ${dialog.message()}`);
		void dialog.dismiss();
	});
	page.on('request', (req) => requests.push(req.url()));
	await page.goto(`file://${path}`);
	return { page, problems, requests };
}

test('a saved HTML file draws the chart offline, with tooltips', async ({
	page,
	browser
}, info) => {
	const path = await saveHtml(page, 'csv/sales.csv', 'bar', info.outputPath('bar.html'));
	const { page: saved, problems, requests } = await openOffline(browser, path);
	await expect(saved.locator('figcaption')).toHaveText(/^棒グラフ: /);
	const canvas = saved.locator('canvas');
	await expect(canvas).toBeVisible();
	const pixels = () => canvas.evaluate((c: HTMLCanvasElement) => c.toDataURL());
	// Wait until drawing has settled, so that only the tooltip can change it.
	let still = '';
	await expect
		.poll(async () => {
			const before = still;
			still = await pixels();
			return still === before;
		})
		.toBe(true);
	await canvas.hover();
	// The tooltip is drawn on the canvas.
	await expect.poll(pixels).not.toBe(still);
	await saved.mouse.move(0, 0);
	await expect.poll(pixels).toBe(still);

	// Code that got into the page anyway could not send anything.
	const blocked = await saved.evaluate(() =>
		fetch('https://example.com/').then(
			() => false,
			() => true
		)
	);
	expect(blocked).toBe(true);
	expect(problems.filter((p) => !p.includes('example.com'))).toEqual([]);
	expect(requests).toEqual([`file://${path}`]);
	await saved.context().close();
});

for (const kind of ['table', 'bar', 'treemap']) {
	test(`hostile names stay text in a saved ${kind}`, async ({ page, browser }, info) => {
		const path = await saveHtml(page, 'csv/hostile_names.csv', kind, info.outputPath('h.html'));
		const { page: saved, problems } = await openOffline(browser, path);
		await expect(saved.locator(kind === 'table' ? 'table' : 'canvas')).toBeVisible();
		await saved.locator('figure').hover();
		await expect(saved.locator('main :is(script, img, iframe, a, b)')).toHaveCount(0);
		expect(problems).toEqual([]);
		await saved.context().close();
	});
}
