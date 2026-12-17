import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import path from 'node:path';
import { build, type Plugin } from 'vite';

const ID = 'virtual:viewer';
const RESOLVED = `\0${ID}`;

const root = import.meta.dirname;
// Browsers turn CRLF into LF before they check a CSP hash, so a checkout with
// CRLF must not be hashed as it is.
const read = (...parts: string[]) =>
	readFileSync(path.join(...parts), 'utf8').replace(/\r\n?/g, '\n');

/** Directory of a package, as seen from `from`. */
function packageDir(name: string, from: string): string {
	// Not every package exports its package.json, so walk up from its entry.
	let dir = path.dirname(createRequire(from).resolve(name));
	while (path.basename(dir) !== name) {
		const parent = path.dirname(dir);
		if (parent === dir) throw new Error(`Cannot find the package ${name}.`);
		dir = parent;
	}
	return dir;
}

/** Full license texts of everything bundled into the viewer. */
function licenses(): string {
	const echarts = packageDir('echarts', path.join(root, 'package.json'));
	const inEcharts = path.join(echarts, 'package.json');
	return [
		['kaleidata (MIT OR Apache-2.0)', read(root, '../../LICENSE-MIT')],
		['Apache ECharts', `${read(echarts, 'NOTICE')}\n\n${read(echarts, 'LICENSE')}`],
		['Apache ECharts: d3', read(echarts, 'licenses/LICENSE-d3')],
		['ZRender', read(packageDir('zrender', inEcharts), 'LICENSE')],
		['tslib', read(packageDir('tslib', inEcharts), 'LICENSE.txt')]
	]
		.map(([name, text]) => `${name}\n\n${text?.trim()}`)
		.join(`\n\n${'-'.repeat(72)}\n\n`);
}

/** CSP source that allows exactly this inline script or style. */
function cspHash(text: string): string {
	return `'sha256-${createHash('sha256').update(text).digest('base64')}'`;
}

async function bundle(entry: string): Promise<{ code: string; files: string[] }> {
	const result = await build({
		configFile: false,
		root,
		logLevel: 'warn',
		// Library builds leave this to the consumer, but there is none here.
		define: { 'process.env.NODE_ENV': '"production"' },
		build: {
			write: false,
			minify: true,
			lib: { entry, formats: ['iife'], name: 'viewer' }
		}
	});
	const output = Array.isArray(result) ? result[0] : result;
	if (!output || !('output' in output) || output.output.length !== 1) {
		throw new Error('The viewer must be a single script.');
	}
	const [chunk] = output.output;
	const code = chunk.code.trim();
	// These would end the inline script, or change it or its hash.
	if (/<\/script|<!--|\r/i.test(code)) throw new Error('The viewer cannot be inlined.');
	return { code, files: chunk.moduleIds.filter((id) => path.isAbsolute(id)) };
}

/**
 * Provides `virtual:viewer`: the script, styles and licenses that a saved HTML
 * file is made of, and the hashes its CSP needs (ADR-0022).
 */
export function viewer(): Plugin {
	// The module is loaded for the server and the client build alike.
	let bundled: ReturnType<typeof bundle> | undefined;
	const entry = path.join(root, 'src/viewer/main.ts');
	return {
		name: 'kaleidata:viewer',
		resolveId: (id) => (id === ID ? RESOLVED : undefined),
		async load(id) {
			if (id !== RESOLVED) return;
			// Watch before bundling, so that fixing a broken build is noticed.
			this.addWatchFile(entry);
			bundled ??= bundle(entry);
			// A failure must not be kept: the next load may come after a fix.
			bundled.catch(() => (bundled = undefined));
			const { code, files } = await bundled;
			const stylesheet = path.join(root, 'src/viewer/viewer.css');
			const css = read(stylesheet).trim();
			for (const file of [...files, stylesheet]) this.addWatchFile(file);
			const module = {
				script: code,
				scriptHash: cspHash(code),
				css,
				cssHash: cspHash(css),
				licenses: licenses()
			};
			return Object.entries(module)
				.map(([name, value]) => `export const ${name} = ${JSON.stringify(value)};`)
				.join('\n');
		},
		watchChange() {
			bundled = undefined;
		}
	};
}
