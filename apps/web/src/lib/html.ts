/**
 * Saving charts as one HTML file that works offline (ADR-0022). Import it
 * lazily: it carries the viewer, with ECharts, as text.
 */

import { css, cssHash, licenses, script, scriptHash } from 'virtual:viewer';
import { PAYLOAD_ID, type Payload } from '../viewer/payload';

/** Nothing may be loaded or sent: only the two inline blocks are allowed. */
export const VIEWER_CSP = [
	"default-src 'none'",
	`script-src ${scriptHash}`,
	`style-src ${cssHash}`,
	"base-uri 'none'",
	"form-action 'none'"
].join('; ');

function escapeHtml(text: string): string {
	return text.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
}

/**
 * The payload as JSON that can stand inside a `<script>`: without a `<`,
 * no value can close the element or open a comment.
 */
function inlineJson(payload: Payload): string {
	return JSON.stringify(payload).replace(/</g, '\\u003c');
}

/** The file as text; `title` names the page. */
export function chartsHtml(payload: Payload, title: string): string {
	return `<!doctype html>
<html lang="ja">
<head>
<meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="${VIEWER_CSP}">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>${escapeHtml(title)}</title>
<style>${css}</style>
</head>
<body>
<main></main>
<noscript>グラフを表示するには JavaScript が必要です。</noscript>
<footer>
<p>kaleidata で作成。このファイルはオフラインで動き、外部と通信しません。</p>
<details><summary>同梱しているソフトウェアのライセンス</summary><pre>${escapeHtml(licenses)}</pre></details>
</footer>
<script type="application/json" id="${PAYLOAD_ID}">${inlineJson(payload)}</script>
<script>${script}</script>
</body>
</html>
`;
}
