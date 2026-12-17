import type { Remote } from 'comlink';
import { describe, expect, it } from 'vitest';
import { SPEC_VERSION, type Analysis, type ChartSpec } from '../spec';
import { CoreClient, type CoreConnection } from './client';
import type { AnalyzeResult, CoreApi, RebuildResult } from './core-api';

const table: ChartSpec = {
	spec_version: SPEC_VERSION,
	kind: 'table',
	encodings: [],
	data: { fields: ['a'], columns: [[1]] }
};

const analysis = (specs: unknown[]): Analysis => ({
	format: { type: 'json' },
	schema: { row_count: 1, columns: [] },
	specs: specs as ChartSpec[],
	bindings: specs.map((_, i) => ({ channels: { x: i } })),
	rejected: [],
	omitted: []
});

const ok = (specs: unknown[]): AnalyzeResult => ({
	status: 'ok',
	encoding: 'utf-8',
	hasInvalidBytes: false,
	analysis: analysis(specs)
});

/** A fake connection whose `analyze` returns `result` (or never settles if it fails). */
function fakeConnection(
	behavior: AnalyzeResult | 'crash' | 'reject' | 'hang' | 'dead',
	versionHangs = behavior === 'hang',
	rebuild: () => Promise<RebuildResult> = () =>
		Promise.resolve({ status: 'error', kind: 'no_table' })
) {
	let reject: (error: Error) => void = () => {};
	const failed = new Promise<never>((_, r) => (reject = r));
	failed.catch(() => {});
	const state = { terminated: false };
	const api = {
		version: () => {
			if (versionHangs) return new Promise<never>(() => {});
			if (behavior === 'dead') {
				reject(new Error('worker died'));
				return new Promise<never>(() => {});
			}
			return Promise.resolve('0.0.0');
		},
		analyze: async () => {
			if (behavior === 'crash' || behavior === 'dead') {
				reject(new Error('worker died'));
				return new Promise<never>(() => {});
			}
			if (behavior === 'reject') throw new Error('secret detail');
			if (behavior === 'hang') return new Promise<never>(() => {});
			return behavior;
		},
		rebuild: () => rebuild()
	} satisfies CoreApi;
	const connection: CoreConnection = {
		// The fake implements the same methods; Comlink's proxy type adds nothing used here.
		api: api as unknown as Remote<CoreApi>,
		failed,
		terminate: () => (state.terminated = true)
	};
	return { connection, state };
}

/** A client that hands out the given connections in order and counts them. */
function clientWith(...connections: CoreConnection[]) {
	const started = { count: 0 };
	const client = new CoreClient(() => {
		const next = connections[started.count++];
		if (!next) throw new Error('no more connections');
		return next;
	});
	return { client, started };
}

describe('CoreClient', () => {
	it('returns the analysis and reuses the worker', async () => {
		const { connection } = fakeConnection(ok([table]));
		const { client, started } = clientWith(connection);
		const first = await client.analyze(new ArrayBuffer(1));
		await client.analyze(new ArrayBuffer(1));
		expect(first).toEqual({ ...ok([table]), droppedSpecs: 0 });
		expect(started.count).toBe(1);
	});

	it('drops specs that fail the UI-side check', async () => {
		const bad = { ...table, spec_version: 99 };
		const { client } = clientWith(fakeConnection(ok([table, bad])).connection);
		const result = await client.analyze(new ArrayBuffer(1));
		expect(result.status === 'ok' && result.analysis.specs).toEqual([table]);
		expect(result.status === 'ok' && result.droppedSpecs).toBe(1);
	});

	it('keeps the bindings in step with the specs', async () => {
		const bad = { ...table, spec_version: 99 };
		const { client } = clientWith(fakeConnection(ok([bad, table])).connection);
		const result = await client.analyze(new ArrayBuffer(1));
		expect(result.status === 'ok' && result.analysis.specs).toEqual([table]);
		expect(result.status === 'ok' && result.analysis.bindings).toEqual([{ channels: { x: 1 } }]);

		const unbound = ok([table]);
		if (unbound.status === 'ok') unbound.analysis.bindings = [];
		const { client: second } = clientWith(fakeConnection(unbound).connection);
		const dropped = await second.analyze(new ArrayBuffer(1));
		expect(dropped.status === 'ok' && dropped.analysis.specs).toEqual([]);
	});

	it('treats missing debug lists as empty and drops malformed entries', async () => {
		const result = ok([table]);
		if (result.status !== 'ok') throw new Error('unreachable');
		const missing = {
			...result,
			analysis: { ...result.analysis, rejected: undefined, omitted: 'x' }
		} as unknown as AnalyzeResult;
		const { client: first } = clientWith(fakeConnection(missing).connection);
		const empty = await first.analyze(new ArrayBuffer(1));
		expect(empty.status === 'ok' && empty.analysis).toMatchObject({ rejected: [], omitted: [] });

		const good = {
			rejected: { kind: 'bar', binding: { channels: { x: 0 } }, reason: { reason: 'x' } },
			omitted: { kind: 'scatter', count: 3, at_least: false }
		};
		const partial = {
			...result,
			analysis: {
				...result.analysis,
				rejected: [null, good.rejected, { kind: 'bar', binding: { channels: { x: 'a' } } }],
				omitted: [null, { kind: 'nope', count: 1, at_least: false }, good.omitted]
			}
		} as unknown as AnalyzeResult;
		const { client } = clientWith(fakeConnection(partial).connection);
		const analyzed = await client.analyze(new ArrayBuffer(1));
		expect(analyzed.status === 'ok' && analyzed.analysis).toMatchObject({
			rejected: [good.rejected],
			omitted: [good.omitted]
		});
	});

	it('passes read errors through without restarting the worker', async () => {
		const { connection, state } = fakeConnection({ status: 'error', kind: 'empty_input' });
		const { client } = clientWith(connection);
		await expect(client.analyze(new ArrayBuffer(0))).resolves.toEqual({
			status: 'error',
			kind: 'empty_input'
		});
		expect(state.terminated).toBe(false);
	});

	it.each(['crash', 'reject'] as const)(
		'recovers when the worker fails (%s) by starting a new one',
		async (failure) => {
			const dead = fakeConnection(failure);
			const fresh = fakeConnection(ok([table]));
			const { client, started } = clientWith(dead.connection, fresh.connection);
			await expect(client.analyze(new ArrayBuffer(1))).resolves.toEqual({
				status: 'error',
				kind: 'internal'
			});
			expect(dead.state.terminated).toBe(true);
			const next = await client.analyze(new ArrayBuffer(1));
			expect(next.status).toBe('ok');
			expect(started.count).toBe(2);
		}
	);

	it('restarts the worker after an internal error', async () => {
		const broken = fakeConnection({ status: 'error', kind: 'internal' });
		const { client } = clientWith(broken.connection, fakeConnection(ok([])).connection);
		await client.analyze(new ArrayBuffer(1));
		expect(broken.state.terminated).toBe(true);
	});

	it('treats a malformed result as an internal error', async () => {
		const malformed = { status: 'ok', analysis: {} } as unknown as AnalyzeResult;
		const { client } = clientWith(fakeConnection(malformed).connection);
		await expect(client.analyze(new ArrayBuffer(1))).resolves.toEqual({
			status: 'error',
			kind: 'internal'
		});
	});

	it('settles pending calls when the worker is stopped', async () => {
		const hanging = fakeConnection('hang');
		const { client } = clientWith(hanging.connection);
		const pending = client.analyze(new ArrayBuffer(1));
		client.terminate();
		await expect(pending).resolves.toEqual({ status: 'error', kind: 'cancelled' });
		expect(hanging.state.terminated).toBe(true);
	});

	it('reports an internal error when the worker cannot be started', async () => {
		const client = new CoreClient(() => {
			throw new Error('blocked');
		});
		await expect(client.analyze(new ArrayBuffer(1))).resolves.toEqual({
			status: 'error',
			kind: 'internal'
		});
	});

	it('stops a worker that runs past the time limit', async () => {
		const hanging = fakeConnection('hang');
		const { client, started } = clientWith(hanging.connection, fakeConnection(ok([])).connection);
		await expect(client.analyze(new ArrayBuffer(1), { timeoutMs: 10 })).resolves.toEqual({
			status: 'error',
			kind: 'timeout'
		});
		expect(hanging.state.terminated).toBe(true);
		await client.analyze(new ArrayBuffer(1));
		expect(started.count).toBe(2);
	});

	it('starts the worker for the version and reuses it for analysis', async () => {
		const { client, started } = clientWith(fakeConnection(ok([])).connection);
		await expect(client.version()).resolves.toEqual({ status: 'ok', version: '0.0.0' });
		await client.analyze(new ArrayBuffer(1));
		expect(started.count).toBe(1);
	});

	it('returns null for the version when the worker fails', async () => {
		const client = new CoreClient(() => {
			throw new Error('blocked');
		});
		await expect(client.version()).resolves.toEqual({ status: 'failed' });
	});

	it('reports a version request cut short by a cancel as stopped, not failed', async () => {
		const hanging = fakeConnection('hang');
		const { client } = clientWith(hanging.connection);
		const pending = client.version();
		client.terminate();
		await expect(pending).resolves.toEqual({ status: 'stopped' });
	});

	it('reports a version request cut short by a timeout as stopped', async () => {
		const hanging = fakeConnection('hang');
		const { client } = clientWith(hanging.connection, fakeConnection(ok([])).connection);
		const pending = client.version();
		await client.analyze(new ArrayBuffer(1), { timeoutMs: 10 });
		await expect(pending).resolves.toEqual({ status: 'stopped' });
	});

	it('reports a version request cut short by an internal error as failed', async () => {
		const broken = fakeConnection({ status: 'error', kind: 'internal' }, true);
		const { client } = clientWith(broken.connection);
		const pending = client.version();
		await client.analyze(new ArrayBuffer(1));
		await expect(pending).resolves.toEqual({ status: 'failed' });
	});

	it('drops a worker that fails to start, so the next call starts a new one', async () => {
		const dead = fakeConnection('dead');
		const fresh = fakeConnection(ok([table]));
		const { client, started } = clientWith(dead.connection, fresh.connection);
		await expect(client.version()).resolves.toEqual({ status: 'failed' });
		expect(dead.state.terminated).toBe(true);
		const result = await client.analyze(new ArrayBuffer(1));
		expect(result.status).toBe('ok');
		expect(started.count).toBe(2);
	});

	describe('rebuild', () => {
		const binding = { channels: { x: 0 } };
		const clientFor = (rebuild: () => Promise<RebuildResult>) => {
			const fake = fakeConnection(ok([table]), false, rebuild);
			return { ...clientWith(fake.connection), state: fake.state };
		};

		it('passes the chart or the reason on', async () => {
			const answers: RebuildResult[] = [
				{ status: 'ok', spec: table },
				{ status: 'rejected', reason: { reason: 'wrong_measure', column: 0 } },
				{ status: 'error', kind: 'no_table' }
			];
			for (const answer of answers) {
				const { client, state } = clientFor(() => Promise.resolve(answer));
				await client.analyze(new ArrayBuffer(1));
				await expect(client.rebuild('bar', binding)).resolves.toEqual(answer);
				expect(state.terminated).toBe(false);
			}
		});

		it('does not start a worker, which would have no file', async () => {
			const { client, started } = clientFor(() => Promise.reject(new Error('unused')));
			await expect(client.rebuild('bar', binding)).resolves.toEqual({
				status: 'error',
				kind: 'no_table'
			});
			expect(started.count).toBe(0);
		});

		it('stops a worker that fails, hangs or returns a broken chart', async () => {
			const broken = { status: 'ok', spec: { ...table, spec_version: 99 } } as const;
			const cases: [() => Promise<RebuildResult>, string][] = [
				[() => Promise.reject(new Error('secret detail')), 'internal'],
				[() => Promise.resolve(broken), 'internal'],
				[() => new Promise(() => {}), 'timeout']
			];
			for (const [rebuild, kind] of cases) {
				const { client, state } = clientFor(rebuild);
				await client.analyze(new ArrayBuffer(1));
				await expect(client.rebuild('bar', binding, { timeoutMs: 5 })).resolves.toEqual({
					status: 'error',
					kind
				});
				expect(state.terminated).toBe(true);
			}
		});
	});
});
