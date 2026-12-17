/**
 * Script of a saved HTML file (ADR-0022): draws the charts of the payload in
 * the same page, offline. Names and values are untrusted: they reach the page
 * as text nodes or on a canvas, never as HTML.
 */

import { describe, label, toOption } from '../lib/charts/adapter';
import { init } from '../lib/charts/echarts';
import { applyLook, withFirstColor } from '../lib/charts/edit';
import { echartsTheme, type ChartTheme } from '../lib/charts/themes';
import type { ChartSpec } from '../lib/spec';
import { PAYLOAD_ID, type Payload, type SavedChart } from './payload';

function element<K extends keyof HTMLElementTagNameMap>(
	tag: K,
	parent: Node,
	text?: string
): HTMLElementTagNameMap[K] {
	const node = document.createElement(tag);
	if (text !== undefined) node.textContent = text;
	parent.appendChild(node);
	return node;
}

function drawTable(spec: ChartSpec, parent: HTMLElement) {
	const scroll = element('div', parent);
	scroll.className = 'scroll';
	// Scrolling with the keyboard needs focus.
	scroll.tabIndex = 0;
	const table = element('table', scroll);
	const head = element('tr', element('thead', table));
	for (const name of spec.data.fields) element('th', head, name).scope = 'col';
	const body = element('tbody', table);
	const rows = spec.data.columns[0]?.length ?? 0;
	for (let row = 0; row < rows; row++) {
		const line = element('tr', body);
		for (const column of spec.data.columns) element('td', line, label(column[row] ?? null));
	}
}

/** Draws a chart while it is on screen, as the gallery does. */
function drawChart({ spec, look }: SavedChart, theme: ChartTheme, title: string, parent: Node) {
	const host = element('div', parent);
	host.className = 'chart';
	host.setAttribute('role', 'img');
	host.setAttribute('aria-label', title);
	const colors = withFirstColor(theme, look.color);
	let chart: ReturnType<typeof init> | undefined;
	new IntersectionObserver(
		(entries) => {
			const visible = entries.at(-1)?.isIntersecting;
			if (!visible) {
				chart?.dispose();
				chart = undefined;
			} else if (!chart) {
				try {
					const option = toOption(spec, colors);
					if (!option) return;
					chart = init(host, echartsTheme(colors), { renderer: 'canvas' });
					chart.setOption(applyLook(option, look));
				} catch {
					// Only this chart is missing; the error could hold user data.
					chart?.dispose();
					chart = undefined;
					host.textContent = 'グラフを描画できませんでした。';
				}
			}
		},
		{ rootMargin: '200px 0px' }
	).observe(host);
	new ResizeObserver(() => chart?.resize()).observe(host);
}

function show({ theme, charts }: Payload) {
	const root = document.documentElement;
	root.style.colorScheme = theme.dark ? 'dark' : 'light';
	for (const [name, color] of [
		['--surface', theme.surface],
		['--text', theme.text],
		['--muted', theme.mutedText],
		['--line', theme.gridLine]
	] as const) {
		root.style.setProperty(name, color);
	}
	const main = document.querySelector('main');
	if (!main) return;
	if (charts.length === 1) main.className = 'single';
	for (const chart of charts) {
		const figure = element('figure', main);
		const title = chart.look.title.trim() || describe(chart.spec);
		element('figcaption', figure, title);
		if (chart.spec.kind === 'table') drawTable(chart.spec, figure);
		else drawChart(chart, theme, title, figure);
	}
}

show(JSON.parse(document.getElementById(PAYLOAD_ID)?.textContent ?? '') as Payload);
