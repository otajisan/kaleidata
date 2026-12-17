import { readdirSync, readFileSync } from 'node:fs';
import path from 'node:path';

/**
 * Licenses of the software that kaleidata distributes. A package under any
 * other license, or without a license text, fails the build: check first that
 * it may be shipped, and how.
 */
const ALLOWED = new Set([
	'0BSD',
	'Apache-2.0',
	'BSD-2-Clause',
	'BSD-3-Clause',
	'BSL-1.0',
	'ISC',
	'MIT',
	'Unicode-3.0',
	'Unlicense',
	'Zlib'
]);

const LICENSE_FILE = /^(un)?licen[cs]e|^copying|^copyright|^notice/i;

/** Text with the line ends of this repository. */
export const normalize = (text: string) => text.replace(/\r\n?/g, '\n').trim();

export interface Package {
	name: string;
	version: string;
	/** SPDX expression; `/` is an old way to write `OR`. */
	license: string | null | undefined;
	dir: string;
}

/** Whether an SPDX expression can be met with allowed licenses only. */
export function isAllowed(expression: string): boolean {
	return expression
		.replace(/[()]/g, ' ')
		.split(/\sAND\s/)
		.every((part) => part.split(/\sOR\s|\//).some((id) => ALLOWED.has(id.trim())));
}

/** The license texts to ship with a package. */
export function licenseText({ name, license, dir }: Package): string {
	if (!license || !isAllowed(license)) {
		throw new Error(`${name} has a license that is not allowed: ${license ?? 'none'}.`);
	}
	const entries = readdirSync(dir, { withFileTypes: true });
	const files = entries
		.filter((entry) => entry.isFile() && LICENSE_FILE.test(entry.name))
		.map((entry) => entry.name);
	// Third-party code inside a package, as in ECharts.
	if (entries.some((entry) => entry.isDirectory() && entry.name === 'licenses')) {
		files.push(...readdirSync(path.join(dir, 'licenses')).map((file) => `licenses/${file}`));
	}
	// Where MIT alone is enough, leave out the other choices.
	const mit = files.find((file) => /^licen[cs]e-mit/i.test(file));
	const chosen =
		mit && !/\sAND\s/.test(license)
			? files.filter((file) => file === mit || /notice|third|^licenses\//i.test(file))
			: files;
	if (chosen.length === 0) throw new Error(`${name} has no license text.`);
	return chosen
		.sort()
		.map((file) => normalize(readFileSync(path.join(dir, file), 'utf8')))
		.join('\n\n');
}

export const SEPARATOR = `\n\n${'-'.repeat(72)}\n\n`;

const byName = (a: Package, b: Package) =>
	a.name.localeCompare(b.name, 'en') || a.version.localeCompare(b.version, 'en');

/** One section for each text, naming all packages that share it. */
export function licenseSections(packages: Package[]): string {
	const byText = new Map<string, string[]>();
	for (const each of packages.toSorted(byName)) {
		const text = licenseText(each);
		const title = `${each.name} ${each.version} (${each.license})`;
		byText.set(text, [...(byText.get(text) ?? []), title]);
	}
	return [...byText].map(([text, titles]) => `${titles.join('\n')}\n\n${text}`).join(SEPARATOR);
}

/** The npm packages that these bundled modules come from. */
export function npmPackages(moduleIds: Iterable<string>): Package[] {
	const dirs = new Set<string>();
	for (const id of moduleIds) {
		// The last node_modules: pnpm nests them.
		const match = /^\0?(.*[/\\]node_modules[/\\](?:@[^/\\]+[/\\])?[^/\\]+)[/\\]/.exec(id);
		if (match?.[1]) dirs.add(match[1]);
	}
	return [...dirs].map((dir) => {
		const { name, version, license } = JSON.parse(
			readFileSync(path.join(dir, 'package.json'), 'utf8')
		) as Package;
		return { name, version, license, dir };
	});
}
