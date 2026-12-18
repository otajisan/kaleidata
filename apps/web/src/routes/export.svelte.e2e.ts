import { readFileSync } from 'node:fs';
import { expect, test, type Locator, type Page } from '@playwright/test';

const fixture = (path: string) => new URL(`../../../../fixtures/${path}`, import.meta.url).pathname;

async function load(page: Page, path: string) {
	await page.goto('/');
	await expect(page.getByTestId('core-status')).toHaveText(/^kaleidata-core /);
	await page.waitForLoadState('networkidle');
	await page.getByTestId('file-input').setInputFiles(fixture(path));
	await expect(page.getByTestId('load-summary')).toBeVisible();
}

const cardOf = (page: Page, kind: string) =>
	page.locator(`[data-testid="chart-card"][data-kind="${kind}"]`).first();

/** Saves a card and returns the name and the bytes of the file. */
async function save(page: Page, card: Locator, format: string) {
	const download = page.waitForEvent('download');
	await card.locator('summary').click();
	await card.getByRole('button', { name: new RegExp(`${format} で保存$`) }).click();
	const file = await download;
	return { name: file.suggestedFilename(), bytes: readFileSync(await file.path()) };
}

test('a chart card saves PNG, SVG and JSON without any network request', async ({ page }) => {
	await load(page, 'csv/sales.csv');
	const requests: string[] = [];
	page.context().on('request', (req) => {
		if (!req.url().startsWith('blob:')) requests.push(req.url());
	});
	const card = cardOf(page, 'bar');

	const png = await save(page, card, 'PNG');
	expect(png.name).toMatch(/^bar_.+\.png$/);
	expect([...png.bytes.subarray(0, 8)]).toEqual([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);
	// Width and height in the IHDR chunk.
	expect([png.bytes.readUInt32BE(16), png.bytes.readUInt32BE(20)]).toEqual([1920, 1200]);

	const svg = await save(page, card, 'SVG');
	expect(svg.name).toMatch(/^bar_.+\.svg$/);
	expect(svg.bytes.toString()).toMatch(/^<svg /);

	const json = await save(page, card, 'JSON');
	expect(json.name).toMatch(/^bar_.+\.json$/);
	expect(JSON.parse(json.bytes.toString())).toMatchObject({ spec_version: 1, kind: 'bar' });

	expect(requests).toEqual([]);
});

test('only one save menu is open at a time', async ({ page }) => {
	await load(page, 'csv/sales.csv');
	const cards = page.getByTestId('chart-card');
	await cards.nth(0).locator('summary').click();
	await expect(page.locator('details.save[open]')).toHaveCount(1);
	await cards.nth(1).locator('summary').click();
	await expect(page.locator('details.save[open]')).toHaveCount(1);
	await expect(cards.nth(1).locator('details.save')).toHaveAttribute('open');
});

test('a table card cannot be saved as an image', async ({ page }) => {
	await load(page, 'csv/sales.csv');
	const card = cardOf(page, 'table');
	await expect(card.getByRole('button', { includeHidden: true })).toHaveText(['HTML', 'JSON']);
	const json = await save(page, card, 'JSON');
	expect(JSON.parse(json.bytes.toString())).toMatchObject({ kind: 'table' });
});

test('a saved SVG with hostile names is well-formed and runs nothing', async ({ page }) => {
	await load(page, 'csv/hostile_names.csv');
	const svg = (await save(page, cardOf(page, 'bar'), 'SVG')).bytes.toString();
	const result = await page.evaluate((text) => {
		const doc = new DOMParser().parseFromString(text, 'image/svg+xml');
		const all = [...doc.querySelectorAll('*')];
		return {
			broken: doc.querySelector('parsererror') !== null,
			scripts: all.filter((e) => /^(script|img|foreignObject|iframe)$/i.test(e.localName)).length,
			handlers: all.flatMap((e) => [...e.attributes]).filter((a) => /^on/i.test(a.name)).length
		};
	}, svg);
	expect(result).toEqual({ broken: false, scripts: 0, handlers: 0 });
});

test('a card that is off screen can be saved', async ({ page }) => {
	await load(page, 'csv/sales.csv');
	const last = page.locator('[data-testid="chart-card"]:not([data-kind="table"])').last();
	await expect(last).not.toBeInViewport();
	const download = page.waitForEvent('download');
	// Click without scrolling the card into view.
	await last
		.getByRole('button', { name: /PNG で保存$/, includeHidden: true })
		.evaluate((button: HTMLButtonElement) => button.click());
	expect((await download).suggestedFilename()).toMatch(/\.png$/);
});

test('the chosen theme is used on the page and in the saved file, not in the JSON', async ({
	page
}) => {
	await load(page, 'csv/sales.csv');
	const card = cardOf(page, 'bar');
	const before = await save(page, card, 'JSON');
	/** Colour of the corner of the chart on the card. */
	const corner = () =>
		card.locator('canvas').evaluate((canvas: HTMLCanvasElement) => {
			const pixel = canvas.getContext('2d')?.getImageData(1, 1, 1, 1).data;
			return pixel ? [...pixel] : [];
		});
	await expect(card).toHaveAttribute('data-drawn', 'true');
	expect(await corner()).toEqual([255, 255, 255, 255]);

	await page
		.getByRole('radiogroup', { name: 'テーマ' })
		.getByRole('radio', { name: 'ダーク' })
		.check();
	await expect.poll(corner).toEqual([25, 25, 25, 255]);
	await expect(card).toHaveCSS('background-color', 'rgb(25, 25, 25)');
	expect((await save(page, card, 'SVG')).bytes.toString()).toContain('fill="#191919"');
	expect((await save(page, card, 'JSON')).bytes.equals(before.bytes)).toBe(true);

	// The choice is not stored.
	await page.reload();
	await expect(page.getByRole('radio', { name: 'ライト' })).toBeChecked();
});
