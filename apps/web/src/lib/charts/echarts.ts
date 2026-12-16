/**
 * The parts of ECharts the gallery uses, and nothing else (tree shaking).
 * Import this module lazily: it is loaded only when the first chart is drawn.
 */

import {
	BarChart,
	BoxplotChart,
	HeatmapChart,
	LineChart,
	PieChart,
	ScatterChart,
	TreemapChart
} from 'echarts/charts';
import {
	GridComponent,
	LegendPlainComponent,
	TooltipComponent,
	VisualMapComponent
} from 'echarts/components';
import { init, use } from 'echarts/core';
import { CanvasRenderer } from 'echarts/renderers';

use([
	BarChart,
	LineChart,
	ScatterChart,
	PieChart,
	HeatmapChart,
	BoxplotChart,
	TreemapChart,
	GridComponent,
	LegendPlainComponent,
	TooltipComponent,
	VisualMapComponent,
	CanvasRenderer
]);

export { init };
