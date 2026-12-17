/**
 * Colour themes of the charts (ADR-0019). A ChartSpec holds no colours: the
 * theme is given when a chart is drawn, on the page and in saved files alike.
 *
 * The categorical palettes were checked for neighbouring colours that look
 * alike with protan and deutan vision. Keep the order when editing them.
 */

export const THEME_NAMES = ['light', 'dark', 'color-safe'] as const;
export type ThemeName = (typeof THEME_NAMES)[number];

export const THEME_LABELS: Record<ThemeName, string> = {
	light: 'ライト',
	dark: 'ダーク',
	'color-safe': '色覚に配慮'
};

export interface ChartTheme {
	/** True if the surface is dark. */
	dark: boolean;
	/** Behind the chart; also the gaps between touching shapes. */
	surface: string;
	/** Colours of series and categories, in order. */
	palette: readonly string[];
	/** Colours of a quantity, from near zero to the largest. */
	ramp: readonly string[];
	/** Titles and names. */
	text: string;
	/** Axis labels and legends. */
	mutedText: string;
	axisLine: string;
	gridLine: string;
}

const LIGHT: ChartTheme = {
	dark: false,
	surface: '#ffffff',
	palette: ['#257de0', '#f47230', '#00b894', '#f2a600', '#ee7fac', '#008a17', '#6a4ce2', '#ec4647'],
	ramp: ['#e9f3fe', '#b6d5f8', '#6aabf1', '#257de0', '#0e3d7e'],
	text: '#191919',
	mutedText: '#5c5c5c',
	axisLine: '#8c8c8c',
	gridLine: '#e7e7e7'
};

const DARK: ChartTheme = {
	dark: true,
	surface: '#191919',
	palette: ['#338ced', '#e76624', '#00a888', '#d28e05', '#e24d8b', '#0aac23', '#9887ef', '#eb6263'],
	ramp: ['#1d2a3a', '#0f4a96', '#2370cd', '#6aabf1', '#cce3fd'],
	text: '#efefef',
	mutedText: '#b0b0b0',
	axisLine: '#777777',
	gridLine: '#303030'
};

/** Okabe-Ito without black (the text) and yellow (too faint on white). */
const COLOR_SAFE: ChartTheme = {
	...LIGHT,
	palette: ['#0072b2', '#e69f00', '#009e73', '#d55e00', '#56b4e9', '#cc79a7']
};

export const THEMES: Record<ThemeName, ChartTheme> = {
	light: LIGHT,
	dark: DARK,
	'color-safe': COLOR_SAFE
};

/** The theme in the form `echarts.init` takes. */
export function echartsTheme(theme: ChartTheme): object {
	const axis = {
		axisLine: { lineStyle: { color: theme.axisLine } },
		axisTick: { lineStyle: { color: theme.axisLine } },
		splitLine: { lineStyle: { color: theme.gridLine } },
		axisLabel: { color: theme.mutedText },
		nameTextStyle: { color: theme.mutedText }
	};
	return {
		darkMode: theme.dark,
		color: [...theme.palette],
		backgroundColor: theme.surface,
		// Named fonts first: ECharts measures text on a canvas outside the page,
		// where `sans-serif` alone can be another font than on the page (it
		// depends on the language), and labels would overlap or be cut off.
		textStyle: { color: theme.text, fontFamily: 'Arial, Helvetica, sans-serif' },
		title: { textStyle: { color: theme.text } },
		legend: {
			textStyle: { color: theme.mutedText },
			pageTextStyle: { color: theme.mutedText },
			pageIconColor: theme.text,
			pageIconInactiveColor: theme.gridLine
		},
		tooltip: {
			backgroundColor: theme.surface,
			borderColor: theme.axisLine,
			textStyle: { color: theme.text }
		},
		axisPointer: { lineStyle: { color: theme.axisLine } },
		visualMap: { textStyle: { color: theme.mutedText } },
		valueAxis: axis,
		categoryAxis: axis,
		timeAxis: { ...axis, axisLabel: { ...axis.axisLabel, hideOverlap: true } },
		// The default symbol is hollow, with a fixed white inside.
		line: { symbol: 'circle' },
		boxplot: { itemStyle: { color: theme.surface } }
	};
}
