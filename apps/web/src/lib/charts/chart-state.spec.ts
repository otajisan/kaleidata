import { describe, expect, it } from 'vitest';
import { SPEC_VERSION, type ChartSpec } from '../spec';
import type { ClientRebuildResult } from '../worker/client';
import { ChartState } from './chart-state.svelte';

const spec = (name: string): ChartSpec => ({
	spec_version: SPEC_VERSION,
	kind: 'histogram',
	encodings: [
		{ channel: 'x', field: 0, measure: 'quantitative' },
		{ channel: 'x2', field: 1, measure: 'quantitative' },
		{ channel: 'y', field: 2, measure: 'quantitative', aggregate: 'count' }
	],
	data: { fields: [name, name, 'count'], columns: [[0], [1], [2]] }
});
const bound = (x: number) => ({ channels: { x } });
const answer = (result: ClientRebuildResult) => () => Promise.resolve(result);

describe('ChartState', () => {
	it('replaces the chart, and puts the first one back', async () => {
		const original = spec('a');
		const chart = new ChartState(original, bound(0));
		expect(chart.edited).toBe(false);
		await chart.changeData(bound(1), answer({ status: 'ok', spec: spec('b') }));
		chart.changeLook({ title: 't' });
		expect(chart.spec.data.fields[0]).toBe('b');
		expect(chart.title).toBe('t');
		expect(chart.edited).toBe(true);
		chart.changeLook({ title: ' ' });
		expect(chart.title).toBe('ヒストグラム: b（件数）');
		chart.reset();
		expect(chart.spec).toBe(original);
		expect(chart.binding).toEqual(bound(0));
		expect(chart.title).toBe('ヒストグラム: a（件数）');
		expect(chart.edited).toBe(false);
	});

	it('keeps the chart but shows the choice when it cannot be drawn', async () => {
		const original = spec('a');
		const chart = new ChartState(original, bound(0));
		const reason = { reason: 'wrong_measure', column: 1 };
		await chart.changeData(bound(1), answer({ status: 'rejected', reason }));
		expect(chart.spec).toBe(original);
		expect(chart.binding).toEqual(bound(1));
		expect(chart.problem).toEqual({ type: 'rejected', reason });
		await chart.changeData(bound(2), answer({ status: 'error', kind: 'no_table' }));
		expect(chart.problem).toEqual({ type: 'no_data' });
		await chart.changeData(bound(3), answer({ status: 'ok', spec: spec('b') }));
		expect(chart.problem).toBeNull();
	});

	it('uses only the answer to the last change', async () => {
		const chart = new ChartState(spec('a'), bound(0));
		const resolvers: ((result: ClientRebuildResult) => void)[] = [];
		const rebuild = () =>
			new Promise<ClientRebuildResult>((resolve) => void resolvers.push(resolve));
		const changes = [chart.changeData(bound(1), rebuild), chart.changeData(bound(2), rebuild)];
		resolvers[1]?.({ status: 'ok', spec: spec('second') });
		resolvers[0]?.({ status: 'ok', spec: spec('first') });
		await Promise.all(changes);
		expect(chart.spec.data.fields[0]).toBe('second');
		expect(chart.busy).toBe(false);

		const late = chart.changeData(bound(3), rebuild);
		chart.reset();
		resolvers[2]?.({ status: 'ok', spec: spec('late') });
		await late;
		expect(chart.spec.data.fields[0]).toBe('a');
	});
});
