import type { Look } from '../lib/charts/edit';
import type { ChartTheme } from '../lib/charts/themes';
import type { ChartSpec } from '../lib/spec';

/** Id of the element that holds the payload as JSON. */
export const PAYLOAD_ID = 'kaleidata';

/** A chart as it is saved: the spec and the edits of its look. */
export interface SavedChart {
	spec: ChartSpec;
	look: Look;
}

/** What a saved HTML file shows (ADR-0022). Holds user data. */
export interface Payload {
	theme: ChartTheme;
	charts: SavedChart[];
}
