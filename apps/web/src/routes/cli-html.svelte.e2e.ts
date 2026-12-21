import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { expect, test, type Page } from '@playwright/test';

// A kaleidata binary built with the same web build as the server under test,
// as in the selfhost and release workflows (ADR-0028).
const binary = process.env.KALEIDATA_BIN;

const fixture = (path: string) => new URL(`../../../../fixtures/${path}`, import.meta.url).pathname;

/** Saves every chart of `file` as one HTML page from the web app. */
async function saveFromWeb(page: Page, file: string): Promise<string> {
	await page.goto('/');
	await expect(page.getByTestId('core-status')).toHaveText(/^kaleidata-core /);
	await page.waitForLoadState('networkidle');
	await page.getByTestId('file-input').setInputFiles(fixture(file));
	await expect(page.getByTestId('load-summary')).toBeVisible();
	const bulk = page.getByTestId('bulk-save');
	await bulk.getByLabel('形式').selectOption('html');
	const download = page.waitForEvent('download');
	await bulk.getByRole('button', { name: 'まとめて保存' }).click();
	return readFileSync(await (await download).path(), 'utf8');
}

const PAYLOAD = /(<script type="application\/json" id="kaleidata">)(.*?)(<\/script>)/s;

test('the CLI writes the page that the web app saves, and it draws offline', async ({
	page,
	browser
}, info) => {
	test.skip(!binary, 'Set KALEIDATA_BIN to a kaleidata binary with the web app.');
	const path = info.outputPath('cli.html');
	execFileSync(binary ?? '', ['analyze', fixture('csv/sales.csv'), '--format', 'html', '-o', path]);
	const cli = readFileSync(path, 'utf8');
	const web = await saveFromWeb(page, 'csv/sales.csv');

	// The same template, CSP and viewer, and the same charts in the same look.
	const template = (html: string) => html.replace(PAYLOAD, '$1$3');
	expect(template(cli)).toBe(template(web));
	const payload = (html: string) => JSON.parse(PAYLOAD.exec(html)?.[2] ?? '') as unknown;
	expect(payload(cli)).toEqual(payload(web));
	const charts = (payload(cli) as { charts: unknown[] }).charts.length;
	expect(charts).toBeGreaterThan(1);

	const context = await browser.newContext({ offline: true });
	const saved = await context.newPage();
	const problems: string[] = [];
	const requests: string[] = [];
	saved.on('console', (msg) => problems.push(msg.text()));
	saved.on('pageerror', (err) => problems.push(err.message));
	saved.on('request', (req) => requests.push(req.url()));
	await saved.goto(`file://${path}`);
	await expect(saved.locator('figcaption')).toHaveCount(charts);
	await expect(saved.locator('canvas').first()).toBeVisible();
	const blocked = await saved.evaluate(() =>
		fetch('https://example.com/').then(
			() => false,
			() => true
		)
	);
	expect(blocked).toBe(true);
	expect(problems.filter((p) => !p.includes('example.com'))).toEqual([]);
	expect(requests).toEqual([`file://${path}`]);
	await context.close();
});
