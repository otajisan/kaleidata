import prettier from 'eslint-config-prettier';
import path from 'node:path';
import js from '@eslint/js';
import svelte from 'eslint-plugin-svelte';
import { defineConfig, includeIgnoreFile } from 'eslint/config';
import globals from 'globals';
import ts from 'typescript-eslint';

// Lint is the last line of defense; the worker CSP header is the real guard
// (see WORKER_CSP in vite.config.ts and CLAUDE.md).
const NO_NETWORK = 'Workers must not use the network (ADR-0001).';
const NETWORK_GLOBALS = [
	'fetch',
	'XMLHttpRequest',
	'WebSocket',
	'EventSource',
	'WebTransport',
	'importScripts',
	'Worker',
	'SharedWorker'
];

const gitignorePath = path.resolve(import.meta.dirname, '.gitignore');

export default defineConfig(
	includeIgnoreFile(gitignorePath),
	js.configs.recommended,
	ts.configs.recommendedTypeChecked,
	svelte.configs.recommended,
	prettier,
	svelte.configs.prettier,
	{
		languageOptions: {
			parserOptions: { projectService: true },
			globals: { ...globals.browser, ...globals.node }
		},
		rules: {
			// typescript-eslint strongly recommend that you do not use the no-undef lint rule on TypeScript projects.
			// see: https://typescript-eslint.io/troubleshooting/faqs/eslint/#i-get-errors-from-the-no-undef-rule-about-global-variables-not-being-defined-even-though-there-are-no-typescript-errors
			'no-undef': 'off'
		}
	},
	{
		files: ['**/*.svelte', '**/*.svelte.ts', '**/*.svelte.js'],
		languageOptions: {
			parserOptions: {
				projectService: true,
				extraFileExtensions: ['.svelte'],
				parser: ts.parser
			}
		}
	},
	{
		// The worker processes user data and is not covered by the page's <meta> CSP,
		// so network APIs are banned there outright (ADR-0001).
		files: ['src/lib/worker/**/*.ts'],
		// client.ts runs on the UI thread and starts the worker.
		ignores: ['src/lib/worker/**/*.spec.ts', 'src/lib/worker/client.ts'],
		rules: {
			'no-restricted-globals': [
				'error',
				...NETWORK_GLOBALS.map((name) => ({ name, message: NO_NETWORK }))
			],
			'no-restricted-properties': [
				'error',
				...['self', 'globalThis', 'window'].flatMap((object) =>
					NETWORK_GLOBALS.map((property) => ({ object, property, message: NO_NETWORK }))
				),
				{ object: 'navigator', property: 'sendBeacon', message: NO_NETWORK }
			],
			'no-restricted-syntax': [
				'error',
				{ selector: 'ImportExpression', message: `Dynamic import. ${NO_NETWORK}` },
				{
					selector: 'MemberExpression[object.name=/^(self|globalThis|window)$/][computed=true]',
					message: `Computed access to the global object. ${NO_NETWORK}`
				}
			]
		}
	},
	{
		// Override or add rule settings here, such as:
		// 'svelte/button-has-type': 'error'
		rules: {}
	}
);
