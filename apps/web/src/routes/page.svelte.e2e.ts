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
// carry its own CSP header (see WORKER_CSP in vite.config.ts and ADR-0001).
test('serves the worker script with a CSP header', async ({ page }) => {
	const workerResponse = page.waitForResponse((res) => res.url().includes('/workers/'));
	await page.goto('/');
	const res = await workerResponse;
	const csp = (await res.allHeaders())['content-security-policy'] ?? '';
	expect(csp).toContain("connect-src 'self'");
	expect(csp).toContain("default-src 'none'");
	expect(csp).toContain("worker-src 'none'");
});
