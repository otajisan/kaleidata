import { defineConfig, devices } from '@playwright/test';

// Set to test a server that is already running, such as the deployed site.
const baseURL = process.env.BASE_URL;

export default defineConfig({
	testMatch: '**/*.e2e.{ts,js}',
	forbidOnly: !!process.env.CI,
	reporter: process.env.CI ? 'github' : 'list',
	use: { baseURL: baseURL || 'http://localhost:4173' },
	projects: [{ name: 'chromium', use: { ...devices['Desktop Chrome'] } }],
	webServer: baseURL
		? undefined
		: {
				command: 'pnpm build && pnpm preview --strictPort',
				port: 4173,
				// The command includes a production build, which can be slow on cold CI runners.
				timeout: 120_000,
				reuseExistingServer: !process.env.CI
			}
});
