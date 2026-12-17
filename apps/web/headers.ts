/**
 * HTTP headers that every way of serving the app must send (ADR-0024).
 *
 * This is the only place they are defined. The build writes them to `_headers`
 * next to index.html; Cloudflare reads that file.
 */

/**
 * CSP for Web Worker scripts.
 *
 * A worker loaded from a same-origin URL does not inherit the page's CSP; its
 * policy comes from the HTTP headers of the worker script itself. The page's
 * <meta> CSP therefore does not protect the worker, which is where user data is
 * processed (ADR-0001).
 */
export const WORKER_CSP = [
	"default-src 'none'",
	"script-src 'self' 'wasm-unsafe-eval'",
	"connect-src 'self'",
	// Nested workers would not get this header, so forbid them.
	"worker-src 'none'",
	"base-uri 'none'"
].join('; ');

/**
 * CSP for everything else. The page's full policy is in its <meta> tag, which
 * holds the hashes of its inline scripts; both policies apply. A <meta> tag
 * cannot set frame-ancestors, so that one has to be a header.
 */
export const PAGE_CSP = ["connect-src 'self'", "frame-ancestors 'none'"].join('; ');

export interface HeaderRule {
	/** An exact path, or a prefix followed by `*`. */
	path: string;
	/** Headers that an earlier rule (or the host) set, and this one drops. */
	unset?: string[];
	set: Record<string, string>;
}

/** Sorted by path, since Cloudflare applies the rules in that order. */
export const HEADER_RULES: HeaderRule[] = [
	{
		path: '/*',
		set: {
			'Content-Security-Policy': PAGE_CSP,
			'Referrer-Policy': 'no-referrer',
			'X-Content-Type-Options': 'nosniff'
		}
	},
	{
		// The file names contain a hash of the content.
		path: '/_app/immutable/*',
		// Two values for a header are joined, so drop the host's default first.
		unset: ['Cache-Control'],
		set: { 'Cache-Control': 'public, max-age=31536000, immutable' }
	},
	{
		path: '/_app/immutable/workers/*',
		unset: ['Content-Security-Policy'],
		set: { 'Content-Security-Policy': WORKER_CSP }
	}
];

/** The rules in the format of a `_headers` file. */
export function headersFile(rules: HeaderRule[] = HEADER_RULES): string {
	return rules
		.map(({ path, unset = [], set }) =>
			[
				path,
				...unset.map((name) => `  ! ${name}`),
				...Object.entries(set).map(([name, value]) => `  ${name}: ${value}`)
			].join('\n')
		)
		.join('\n\n')
		.concat('\n');
}

/** The headers of a response for this path (without a query). */
export function headersFor(
	pathname: string,
	rules: HeaderRule[] = HEADER_RULES
): Map<string, string> {
	const headers = new Map<string, string>();
	for (const { path, unset = [], set } of rules) {
		const matches = path.endsWith('*') ? pathname.startsWith(path.slice(0, -1)) : pathname === path;
		if (!matches) continue;
		for (const name of unset) headers.delete(name);
		for (const [name, value] of Object.entries(set)) {
			const earlier = headers.get(name);
			headers.set(name, earlier === undefined ? value : `${earlier}, ${value}`);
		}
	}
	return headers;
}
