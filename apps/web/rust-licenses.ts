/**
 * Prints the licenses of the Rust code in the WASM and in the binaries.
 * Run by scripts/build-wasm.sh, so that the web build does not need cargo.
 */
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { licenseSections, normalize, SEPARATOR, type Package } from './licenses.ts';

interface Metadata {
	packages: {
		id: string;
		name: string;
		version: string;
		license: string | null;
		manifest_path: string;
		targets: { kind: string[] }[];
	}[];
	resolve: {
		nodes: { id: string; deps: { pkg: string; dep_kinds: { kind: string | null }[] }[] }[];
	};
	workspace_members: string[];
}

/** The WASM, and every platform that has a release binary. */
const TARGETS = [
	'wasm32-unknown-unknown',
	'x86_64-unknown-linux-musl',
	'aarch64-unknown-linux-musl',
	'x86_64-apple-darwin',
	'aarch64-apple-darwin',
	'x86_64-pc-windows-msvc'
];

const root = path.join(import.meta.dirname, '../..');
const metadata = JSON.parse(
	execFileSync(
		'cargo',
		[
			'metadata',
			'--locked',
			'--format-version=1',
			...TARGETS.flatMap((target) => ['--filter-platform', target])
		],
		{ cwd: root, encoding: 'utf8', maxBuffer: 1 << 28, stdio: ['ignore', 'pipe', 'inherit'] }
	)
) as Metadata;

const packages = new Map(metadata.packages.map((each) => [each.id, each]));
const nodes = new Map(metadata.resolve.nodes.map((each) => [each.id, each]));
const members = new Set(metadata.workspace_members);
const seen = new Set<string>();
const shipped: Package[] = [];

function visit(id: string) {
	if (seen.has(id)) return;
	seen.add(id);
	const each = packages.get(id);
	if (!each) throw new Error(`cargo metadata does not describe ${id}.`);
	// Macros run in the compiler; neither they nor their dependencies are shipped.
	if (each.targets.some(({ kind }) => kind.includes('proc-macro'))) return;
	if (!members.has(id)) shipped.push({ ...each, dir: path.dirname(each.manifest_path) });
	for (const { pkg, dep_kinds } of nodes.get(id)?.deps ?? []) {
		// null is a normal dependency, not one for tests or build scripts.
		if (dep_kinds.some(({ kind }) => kind === null)) visit(pkg);
	}
}
members.forEach(visit);

const std = readFileSync(path.join(import.meta.dirname, 'rust-std-licenses.txt'), 'utf8');
process.stdout.write(`${licenseSections(shipped)}${SEPARATOR}${normalize(std)}\n`);
