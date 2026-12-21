/**
 * A saved HTML file as a template (ADR-0022, ADR-0028). The build makes it
 * once from the viewer; the web app and the CLI fill in the title and the
 * payload, so that both write the same page with the same CSP.
 *
 * Runs in Node.js too (`viewer-plugin.ts`): keep it free of browser APIs.
 */

import { PAYLOAD_ID, type Payload } from './payload.ts';

/** Where the title goes, escaped as HTML text. */
export const TITLE_MARK = '<!--kaleidata:title-->';

/** Where the payload goes, as JSON without a `<`. */
export const PAYLOAD_MARK = '<!--kaleidata:payload-->';

/** File of the web build that carries the template to the CLI. */
export const VIEWER_FILE = '_viewer.json';

/** Version of the shape of `VIEWER_FILE`; the CLI refuses any other. */
export const VIEWER_FORMAT = 1;

/** What the viewer is made of, as `viewer-plugin.ts` builds it. */
export interface ViewerParts {
	/** The viewer with ECharts, as one classic script. */
	script: string;
	/** CSP source expression that allows `script`. */
	scriptHash: string;
	css: string;
	/** CSP source expression that allows `css`. */
	cssHash: string;
	/** License texts of everything in `script`. */
	licenses: string;
}

/** Nothing may be loaded or sent: only the two inline blocks are allowed. */
export function viewerCsp(scriptHash: string, cssHash: string): string {
	return [
		"default-src 'none'",
		`script-src ${scriptHash}`,
		`style-src ${cssHash}`,
		"base-uri 'none'",
		"form-action 'none'"
	].join('; ');
}

function escapeHtml(text: string): string {
	return text.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
}

/**
 * The page with a mark where the title and the payload go. Neither mark can
 * appear anywhere else: the script has no `<!--` (the plugin checks), the
 * styles are ours, and the licenses are escaped.
 */
export function viewerTemplate({
	script,
	scriptHash,
	css,
	cssHash,
	licenses
}: ViewerParts): string {
	const template = `<!doctype html>
<html lang="ja">
<head>
<meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="${viewerCsp(scriptHash, cssHash)}">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>${TITLE_MARK}</title>
<style>${css}</style>
</head>
<body>
<main></main>
<noscript>グラフを表示するには JavaScript が必要です。</noscript>
<footer>
<p>kaleidata で作成。このファイルはオフラインで動き、外部と通信しません。</p>
<details><summary>同梱しているソフトウェアのライセンス</summary><pre>${escapeHtml(licenses)}</pre></details>
</footer>
<script type="application/json" id="${PAYLOAD_ID}">${PAYLOAD_MARK}</script>
<script>${script}</script>
</body>
</html>
`;
	for (const mark of [TITLE_MARK, PAYLOAD_MARK]) {
		if (template.split(mark).length !== 2) throw new Error('A mark of the template is not unique.');
	}
	return template;
}

/**
 * The payload as JSON that can stand inside a `<script>`: without a `<`,
 * no value can close the element or open a comment.
 */
function inlineJson(payload: Payload): string {
	return JSON.stringify(payload).replace(/</g, '\\u003c');
}

/**
 * The file as text; `title` names the page. Neither value can hold a mark
 * once escaped, and functions keep a `$` in them from being read as a pattern.
 */
export function fillTemplate(template: string, payload: Payload, title: string): string {
	return template
		.replace(TITLE_MARK, () => escapeHtml(title))
		.replace(PAYLOAD_MARK, () => inlineJson(payload));
}
