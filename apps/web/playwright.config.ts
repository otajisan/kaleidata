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
			dependencies: ['chromium']
		}
	],
	// Never reuse a server here: it might serve something else.
	webServer: command
		? { command, url: baseURL, timeout: 60_000, reuseExistingServer: false }
		: baseURL
			? undefined
			: preview
});
