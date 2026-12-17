import type { Binding, ChartKind, ChartSpec, Reason } from '../spec';
import type { ClientRebuildResult } from '../worker/client';
import { describe, KIND_LABELS } from './adapter';
import { DEFAULT_LOOK, type Look } from './edit';

/** Asks the core for a chart (`CoreClient.rebuild`). */
export type Rebuild = (kind: ChartKind, binding: Binding) => Promise<ClientRebuildResult>;

/** Why the last change of the data was not applied. */
export type EditProblem = { type: 'rejected'; reason: Reason } | { type: 'no_data' };

/**
 * One chart of the gallery with its edits (ADR-0021). It outlives the drawing
 * on the card, so edits are kept while the card is off screen.
 */
export class ChartState {
	readonly #original: { spec: ChartSpec; binding: Binding };
	/** Counts changes of the data, so that only the last answer is used. */
	#request = 0;

	/** The chart as it is shown and saved. */
	spec: ChartSpec = $state.raw() as ChartSpec;
	/** What the form shows; differs from the chart while `problem` is set. */
	binding: Binding = $state.raw() as Binding;
	look: Look = $state.raw(DEFAULT_LOOK);
	/** True if it was chosen for saving several charts at once. */
	selected = $state(false);
	/** True while the core works on a change. */
	busy = $state(false);
	problem: EditProblem | null = $state.raw(null);

	constructor(spec: ChartSpec, binding: Binding) {
		this.#original = { spec, binding };
		this.spec = spec;
		this.binding = binding;
	}

	/** The title given by a person, or the automatic one. */
	get title(): string {
		return this.look.title.trim() || this.automaticTitle;
	}

	get automaticTitle(): string {
		try {
			return describe(this.spec);
		} catch {
			return KIND_LABELS[this.spec.kind];
		}
	}

	get edited(): boolean {
		return (
			this.look !== DEFAULT_LOOK ||
			this.spec !== this.#original.spec ||
			this.binding !== this.#original.binding
		);
	}

	changeLook(change: Partial<Look>): void {
		this.look = { ...this.look, ...change };
	}

	/**
	 * Rebuilds the chart from `binding`. If it cannot be drawn, the chart stays
	 * as it was and `problem` says why.
	 */
	async changeData(binding: Binding, rebuild: Rebuild): Promise<void> {
		const request = ++this.#request;
		this.binding = binding;
		this.busy = true;
		const result = await rebuild(this.spec.kind, binding);
		// A later change or a reset replaced this one.
		if (request !== this.#request) return;
		this.busy = false;
		if (result.status === 'ok') {
			this.spec = result.spec;
			this.problem = null;
		} else if (result.status === 'rejected') {
			this.problem = { type: 'rejected', reason: result.reason };
		} else {
			// Whatever stopped the worker, the file went with it (ADR-0020).
			this.problem = { type: 'no_data' };
		}
	}

	/** Undoes every edit. */
	reset(): void {
		this.#request++;
		this.spec = this.#original.spec;
		this.binding = this.#original.binding;
		this.look = DEFAULT_LOOK;
		this.busy = false;
		this.problem = null;
	}
}
