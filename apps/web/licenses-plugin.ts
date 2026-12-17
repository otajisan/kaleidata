import { readFileSync } from 'node:fs';
import path from 'node:path';
import type { Plugin } from 'vite';
import { licenseSections, normalize, npmPackages, SEPARATOR } from './licenses.ts';

const INTRO = `kaleidata is made with the software listed here. The list covers the web app,
its WebAssembly module and the kaleidata binaries, so not every item is part of
each of them.`;

/**
 * Writes `licenses.txt`: the licenses of everything that is distributed. The
 * npm packages are those whose modules end up in the bundles, so that a new
 * dependency cannot be forgotten.
 */
export function licenses(): { page: Plugin; worker: Plugin } {
	// The worker is bundled on its own, before the page's bundle is finished.
	const moduleIds = new Set<string>();
	const root = import.meta.dirname;
	return {
		worker: {
			name: 'kaleidata:licenses-worker',
			generateBundle() {
				for (const id of this.getModuleIds()) moduleIds.add(id);
			}
		},
		page: {
			name: 'kaleidata:licenses',
			generateBundle() {
				if (this.environment.name !== 'client') return;
				for (const id of this.getModuleIds()) moduleIds.add(id);
				const read = (file: string) => normalize(readFileSync(path.join(root, file), 'utf8'));
				this.emitFile({
					type: 'asset',
					fileName: 'licenses.txt',
					source: `${[
						INTRO,
						`kaleidata (MIT OR Apache-2.0)\n\n${read('../../LICENSE-MIT')}`,
						licenseSections(npmPackages(moduleIds)),
						read('generated/wasm/licenses.txt')
					].join(SEPARATOR)}\n`
				});
			}
		}
	};
}
