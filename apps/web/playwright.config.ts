import { defineConfig, devices } from '@playwright/test';

// By default the tests build the app and run against `vite preview`. Set
// BASE_URL to test a server that is already running, such as the deployed
// site, and E2E_SERVER too if this command has to start that server.
const baseURL = process.env.BASE_URL;
const command = process.env.E2E_SERVER;
if (command && !baseURL) throw new Error('E2E_SERVER needs BASE_URL.');

// Tests that time how long the UI thread is blocked. They run alone, after all
// the others: browsers of other tests running in parallel take the CPU and
// stretch the long tasks they measure. If another test fails, they are skipped.
// To run only them: pnpm test:e2e --project=timing --no-deps
const timing = /large\.svelte\.e2e\.ts$/;

// On CI a failed timing test runs once more (#110). Some long tasks there are
// not the app's script, and their length varies from run to run:
// - Chrome turns what a canvas drew into pixels in one task, which no script
//   can split. For a jagged line of 3,000 points it took 160 ms with the CPU
//   slowed 4 times. The longest task of PNG saving on CI was 89 to 147 ms,
//   and once 210 ms.
// - Once a task of 202 ms came during SVG saving, whose longest step takes
//   65 ms even with the CPU slowed 4 times.
// Work that is not split up blocks the page in every run, so it still fails
// both, and a retry shows as flaky in the report.
const timingRetries = process.env.CI ? 1 : 0;

const preview = {
	command: 'pnpm build && pnpm preview --strictPort',
	port: 4173,
	// The command includes a production build, which can be slow on cold CI runners.
	timeout: 120_000,
	reuseExistingServer: !process.env.CI
};

export default defineConfig({
	testMatch: '**/*.e2e.{ts,js}',
	forbidOnly: !!process.env.CI,
	reporter: process.env.CI ? 'github' : 'list',
	use: { baseURL: baseURL || 'http://localhost:4173' },
	projects: [
		{ name: 'chromium', use: { ...devices['Desktop Chrome'] }, testIgnore: timing },
		{
			name: 'timing',
			use: { ...devices['Desktop Chrome'] },
			testMatch: timing,
			dependencies: ['chromium'],
			retries: timingRetries
		}
	],
	// Never reuse a server here: it might serve something else.
	webServer: command
		? { command, url: baseURL, timeout: 60_000, reuseExistingServer: false }
		: baseURL
			? undefined
			: preview
});
