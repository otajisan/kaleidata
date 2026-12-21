/**
 * Saving charts as one HTML file that works offline (ADR-0022). Import it
 * lazily: it carries the viewer, with ECharts, as text.
 */

import { template } from 'virtual:viewer';
import type { Payload } from '../viewer/payload';
import { fillTemplate } from '../viewer/template';

/**
 * The file as text; `title` names the page. The CLI fills the same template
 * (ADR-0028).
 */
export function chartsHtml(payload: Payload, title: string): string {
	return fillTemplate(template, payload, title);
}
