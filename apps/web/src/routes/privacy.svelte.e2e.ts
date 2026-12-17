import { expect, test } from '@playwright/test';

test('the privacy policy opens in a new tab, keeping the data and sending nothing', async ({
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
	const link = page.getByRole('link', { name: 'プライバシーポリシー' });
	await link.hover();
	// Longer than SvelteKit waits before it preloads a hovered link.
	await page.waitForTimeout(300);
	const popup = page.waitForEvent('popup');
	await link.click();
	const policy = await popup;

	await expect(policy.getByRole('heading', { level: 1 })).toHaveText('プライバシーポリシー');
	await expect(page.getByTestId('load-summary')).toContainText('3 行');
	expect(requests).toEqual([]);
});

test.describe('without JavaScript', () => {
	test.use({ javaScriptEnabled: false });

	test('the privacy policy can be read', async ({ page }) => {
		await page.goto('/privacy/');
		await expect(page.getByRole('heading', { level: 1 })).toHaveText('プライバシーポリシー');
		await expect(page.getByText('ブラウザの中だけで処理します')).toBeVisible();
	});
});
