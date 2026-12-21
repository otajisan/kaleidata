import { expect, test } from '@playwright/test';

test('shows the app name', async ({ page }) => {
	await page.goto('/');
	await expect(page.getByRole('heading', { level: 1 })).toHaveText('kaleidata');
});

test('calls the WASM core through the worker without console errors', async ({ page }) => {
	const errors: string[] = [];
	page.on('console', (msg) => {
		if (msg.type() === 'error') errors.push(msg.text());
	});
	page.on('pageerror', (err) => errors.push(err.message));

	await page.goto('/');
	await expect(page.getByTestId('core-status')).toHaveText(/^kaleidata-core \d+\.\d+\.\d+/);
	expect(errors).toEqual([]);
});

test('sets a CSP that only allows connections to the same origin', async ({ page }) => {
	await page.goto('/');
	const csp = await page
		.locator('meta[http-equiv="content-security-policy"]')
		.getAttribute('content');
	expect(csp).toContain("connect-src 'self'");
	expect(csp).toContain("default-src 'self'");
});

test('blocks requests to other origins', async ({ page, baseURL }) => {
	const origin = new URL(baseURL ?? 'http://localhost:4173').origin;
	const outgoing: string[] = [];
	page.on('request', (req) => {
		if (new URL(req.url()).origin !== origin) outgoing.push(req.url());
	});

	await page.goto('/');
	const blocked = await page.evaluate(async () => {
		try {
			await fetch('https://example.com/');
			return false;
		} catch {
			return true;
		}
	});

	expect(blocked).toBe(true);
	expect(outgoing).toEqual([]);
});

// The page's <meta> CSP does not apply to workers, so the worker script must
// carry its own CSP header (see WORKER_CSP in headers.ts and ADR-0024).
test('serves the worker script with a CSP header', async ({ page }) => {
	const workerResponse = page.waitForResponse((res) => res.url().includes('/workers/'));
	await page.goto('/');
	const res = await workerResponse;
	const headers = await res.allHeaders();
	const csp = headers['content-security-policy'] ?? '';
	expect(csp).toContain("connect-src 'self'");
	expect(csp).toContain("default-src 'none'");
	expect(csp).toContain("worker-src 'none'");
	// Joined with the CSP of pages, or sent twice, it would contain this too.
	expect(csp).not.toContain('frame-ancestors');
	expect(headers['cache-control']).toContain('immutable');
});

test('serves the page with headers a <meta> tag cannot set', async ({ page }) => {
	const res = await page.goto('/');
	const headers = (await res?.allHeaders()) ?? {};
	expect(headers['content-security-policy']).toContain("frame-ancestors 'none'");
	expect(headers['x-content-type-options']).toBe('nosniff');
	expect(headers['referrer-policy']).toBe('no-referrer');
	expect(headers['cache-control'] ?? '').not.toContain('immutable');
});

test('links to the licenses of the bundled software', async ({ page }) => {
	await page.goto('/');
	const popup = page.waitForEvent('popup');
	await page.getByRole('link', { name: 'ライセンス' }).click();
	const body = (await popup).locator('body');
	// From the page, the worker, the viewer, the WASM and the binary.
	for (const name of ['svelte', 'comlink', 'echarts', 'csv', 'axum', 'Rust standard library']) {
		await expect(body).toContainText(`${name} `);
	}
});

// Checks the link itself and that hovering it sends nothing. That no request
// leaves the page at all is what the CSP guarantees (see the tests above).
test('links to GitHub Sponsors in a new tab, with nothing loaded from the sponsor site', async ({
	page
}) => {
	await page.goto('/');
	await expect(page.getByTestId('core-status')).toHaveText(/^kaleidata-core /);
	await page.waitForLoadState('networkidle');
	await page.getByTestId('file-input').setInputFiles({
		name: 'shops.csv',
		mimeType: 'text/csv',
		buffer: Buffer.from('shop,units\nA,1\nB,2\nC,3\n')
	});
	await expect(page.getByTestId('load-summary')).toContainText('3 行');

	const requests: string[] = [];
	page.on('request', (req) => requests.push(req.url()));
	const link = page.getByRole('link', { name: '開発を支援' });
	await expect(link).toHaveAttribute('href', 'https://github.com/sponsors/otajisan');
	// A new tab, so that the loaded data is not lost.
	await expect(link).toHaveAttribute('target', '_blank');
	await expect(link).toHaveAttribute('rel', /\bnoopener\b/);
	// Keeps SvelteKit's router, and so its preloading, away from the link.
	await expect(link).toHaveAttribute('rel', /\bexternal\b/);
	// Only a link: no widget, image or script of the sponsor site (ADR-0029).
	await expect(page.locator('footer').locator('script, img, iframe')).toHaveCount(0);
	await link.hover();
	// Longer than SvelteKit waits before it preloads a hovered link.
	await page.waitForTimeout(300);
	// Not clicked, so that the test does not connect to GitHub.
	expect(requests).toEqual([]);
});
