/** Parts of a saved HTML file, made at build time by `viewer-plugin.ts`. */
declare module 'virtual:viewer' {
	/** The viewer (`main.ts` with ECharts) as one classic script. */
	export const script: string;
	/** CSP source expression that allows `script`. */
	export const scriptHash: string;
	export const css: string;
	/** CSP source expression that allows `css`. */
	export const cssHash: string;
	/** License texts of everything in `script`. */
	export const licenses: string;
	/** The whole page, to be filled by `fillTemplate` (ADR-0028). */
	export const template: string;
}
