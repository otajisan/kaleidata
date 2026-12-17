import { readFileSync } from 'node:fs';
import { expect, test, type Page, type Request } from '@playwright/test';

const fixture = (path: string) => new URL(`../../../../fixtures/${path}`, import.meta.url);

/** Opens the page and waits until the core is ready. */
async function open(page: Page) {
	await page.goto('/');
	await expect(page.getByTestId('core-status')).toHaveText(/^kaleidata-core /);
	// The chart library is preloaded after start-up; let it finish.
	await page.waitForLoadState('networkidle');
}

/** Records every request made from now on, including those from workers. */
function recordRequests(page: Page): Request[] {
	const requests: Request[] = [];
	// The context sees requests from the page and from its workers.
	page.context().on('request', (req) => requests.push(req));
	return requests;
}

/** Drops a file on the drop zone the way a browser does, with a DataTransfer. */
async function drop(page: Page, path: string, name: string) {
	const bytes = [...readFileSync(fixture(path))];
	const dataTransfer = await page.evaluateHandle(
		({ bytes, name }) => {
			const transfer = new DataTransfer();
			transfer.items.add(new File([new Uint8Array(bytes)], name));
			return transfer;
		},
		{ bytes, name }
	);
	const zone = page.getByTestId('drop-zone');
	await zone.dispatchEvent('dragover', { dataTransfer });
	await zone.dispatchEvent('drop', { dataTransfer });
}

test('dropping a CSV file lists charts without any network request', async ({ page }) => {
	await open(page);
	const requests = recordRequests(page);

	await drop(page, 'csv/sales.csv', 'sales.csv');

	await expect(page.getByTestId('load-summary')).toContainText('5 列');
	await expect(page.getByTestId('chart-card').first()).toContainText('テーブル');
	await expect(page.getByTestId('gallery')).toContainText('散布図');
	expect(requests.map((r) => r.url())).toEqual([]);
});

test('choosing a TSV file with the picker lists charts', async ({ page }) => {
	await open(page);
	const requests = recordRequests(page);

	const chooser = page.waitForEvent('filechooser');
	await page.getByRole('button', { name: 'ファイルを選ぶ' }).click();
	await (await chooser).setFiles(fixture('csv/sales.tsv').pathname);

	await expect(page.getByTestId('load-summary')).toContainText('sales.tsv');
	await expect(page.getByTestId('gallery')).toContainText('棒グラフ');
	expect(requests.map((r) => r.url())).toEqual([]);
});

test('the picker can be opened with the keyboard', async ({ page }) => {
	await open(page);
	const chooser = page.waitForEvent('filechooser');
	await page.getByRole('button', { name: 'ファイルを選ぶ' }).focus();
	await page.keyboard.press('Enter');
	await (await chooser).setFiles(fixture('json/objects.json').pathname);

	await expect(page.getByTestId('load-summary')).toContainText('objects.json');
	await expect(page.getByTestId('chart-card')).not.toHaveCount(0);
});

test('an NDJSON file with nested objects is read', async ({ page }) => {
	await open(page);
	await page.getByTestId('file-input').setInputFiles(fixture('json/events.ndjson').pathname);
	await expect(page.getByTestId('load-summary')).toContainText('6 行 × 4 列');
	await expect(page.getByTestId('gallery')).toContainText('user.plan');
});

test('a Shift_JIS file is decoded', async ({ page }) => {
	await open(page);
	await drop(page, 'encoding/shift_jis.csv', 'shift_jis.csv');
	await expect(page.getByTestId('load-summary')).toContainText('4 列');
	await expect(page.getByTestId('gallery')).toContainText('地域');
});

test('an unsupported file type is refused with a message', async ({ page }) => {
	await open(page);
	await page.getByTestId('file-input').setInputFiles({
		name: 'secret.xlsx',
		mimeType: 'application/octet-stream',
		buffer: Buffer.from('secret_value')
	});
	await expect(page.getByTestId('load-error')).toHaveText(/対応していない形式です/);
});

test('an unreadable file shows the error kind only', async ({ page }) => {
	const errors: string[] = [];
	page.on('console', (msg) => {
		if (msg.type() === 'error') errors.push(msg.text());
	});
	await open(page);
	await page.getByTestId('file-input').setInputFiles({
		name: 'broken.json',
		mimeType: 'application/json',
		buffer: Buffer.from('[{"secret_name": "secret_value"')
	});
	const error = page.getByTestId('load-error');
	await expect(error).toHaveText(/JSON の形式が正しくない/);
	await expect(page.locator('body')).not.toContainText('secret');
	expect(errors).toEqual([]);
});
