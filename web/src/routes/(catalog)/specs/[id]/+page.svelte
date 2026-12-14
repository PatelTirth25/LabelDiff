<script lang="ts">
	import { resolve } from '$app/paths';
	import SpecFields from '../../../../lib/catalog/SpecFields.svelte';
	import SpecResult from '../../../../lib/catalog/SpecResult.svelte';
	import { recordedLabel } from '../../../../lib/catalog/label-display';
	import { locationName, ruleLabel } from '../../../../lib/catalog/spec-display';
	import type { PageProps } from './$types';

	let { data, form }: PageProps = $props();
	let values = $derived(form?.values ?? data.initial);
	let saved = $derived(data.saved);
	let current = $derived(saved.version_id === saved.current_version_id);
	let results = $derived(data.results);
	const evaluatedTime = new Intl.DateTimeFormat('en-IN', {
		dateStyle: 'medium', timeStyle: 'short', timeZone: 'Asia/Kolkata'
	});
</script>

<svelte:head>
	<title>{saved.spec.name} · LabelDiff</title>
	<meta name="robots" content="noindex" />
</svelte:head>

<div class="wrap page">
	<a href={resolve('/(catalog)/watchlist')}>← Saved specs and watchlist</a>
	<h1>{saved.spec.name}</h1>
	<p class="muted">Revision {saved.revision} · Saved {recordedLabel(saved.updated_at)}</p>
	{#if form?.message}<p role="alert" class="error">{form.message}</p>{/if}

	<div class="layout">
		<div class="controls">
			{#if current}
				<details class="card" open={!!form?.values}>
					<summary>Edit specification</summary>
					<form method="POST" action="?/revise" class="editor">
						<input type="hidden" name="base" value={form?.baseVersion ?? saved.version_id} />
						<input type="hidden" name="key" value={form?.submissionKey ?? data.revisionKey} />
						{#if data.editableRules}
							<SpecFields {values} />
						{:else}
							<label for="spec-name">Specification name</label>
							<input id="spec-name" name="name" maxlength="128" value={values.name} required />
							<p class="muted">This revision has multiple rules for one field. Edit its full rule list through the API.</p>
						{/if}
						<button class="button">Save revision</button>
					</form>
				</details>
			{:else}
				<a class="button secondary" href={resolve('/(catalog)/specs/[id]', { id: saved.id })}>Open current revision</a>
			{/if}

			<section class="card" aria-labelledby="saved-rules">
				<h2 id="saved-rules">Saved requirements</h2>
				<ul>{#each saved.spec.requirements as rule (rule.id)}<li>{ruleLabel(rule)}</li>{/each}</ul>
				{#if saved.spec.price_context}
					<p class="muted">{locationName(saved.spec.price_context.location_scope)} · Prices within {saved.spec.price_context.max_age_days} days</p>
				{/if}
			</section>

			<section class="card" aria-labelledby="revision-history">
				<h2 id="revision-history">Revision history</h2>
				<ul>
					{#each saved.revisions as revision (revision.id)}
						<li><a aria-current={revision.id === saved.version_id ? 'page' : undefined}
							href={resolve(`/(catalog)/specs/[id]?version=${revision.id}`, { id: saved.id })}>
							Revision {revision.revision} · {recordedLabel(revision.created_at)}
						</a></li>
					{/each}
				</ul>
				{#if saved.next_before_revision}
					<a href={resolve(`/(catalog)/specs/[id]?version=${saved.version_id}&before=${saved.next_before_revision}`, { id: saved.id })}>Older revisions</a>
				{/if}
			</section>

			{#if current}
				<details class="card">
					<summary>Delete specification</summary>
					<form method="POST" action="?/retire">
						<p>This removes the specification and its results from your account view.</p>
						<button class="button secondary">Confirm deletion</button>
					</form>
				</details>
			{/if}
		</div>

		<section id="saved-results" aria-labelledby="results-title">
			<div class="results-header">
				<h2 id="results-title" class="section-title">Saved results</h2>
				{#if current}
					<form method="POST" action="?/evaluate">
						<input type="hidden" name="version" value={saved.version_id} />
						<input type="hidden" name="key" value={form?.evaluationKey ?? data.evaluationKey} />
						<button class="button secondary">Evaluate again</button>
					</form>
				{/if}
			</div>
			<p class="muted">Evaluated {evaluatedTime.format(new Date(results.evaluation.evaluated_at))} IST · Revision {saved.revision}</p>
			{#if results.evaluation.has_more}
				<p class="muted">This evaluation covers the first {results.evaluation.page_limit} products in this category.</p>
			{/if}
			{#if results.recent_evaluations.length > 1}
				<details class="card">
					<summary>Recent evaluations for this revision</summary>
					<ul>
						{#each results.recent_evaluations as run, index (run.id)}
							<li><a aria-current={run.id === results.evaluation.id ? 'page' : undefined}
								href={resolve(`/(catalog)/specs/[id]?version=${saved.version_id}&evaluation=${run.id}#saved-results`, { id: saved.id })}>
								{evaluatedTime.format(new Date(run.evaluated_at))} IST{index === 0 ? ' · Latest' : ''}
							</a></li>
						{/each}
					</ul>
				</details>
			{/if}

			{#each results.results as result (result.item_id)}
				{#if result.candidate}
					<SpecResult entry={result.candidate} rules={saved.spec.requirements} archived priceStale={result.price_stale} />
				{:else}
					<p class="card muted">The evidence for this saved result is no longer available.</p>
				{/if}
			{:else}
				<p class="muted">There were no published products in this evaluation.</p>
			{/each}
		</section>
	</div>
</div>

<style>
	.page { padding-top: clamp(1.55rem, 5vw, 3.4rem); }
	h1 { margin: .45rem 0 0; font: 500 clamp(2.4rem, 5vw, 4.6rem)/1 var(--display); letter-spacing: -.05em; overflow-wrap: anywhere; }
	.layout { margin-top: 1.2rem; display: grid; grid-template-columns: minmax(17rem, 23rem) minmax(0, 1fr); gap: clamp(1rem, 4vw, 2.25rem); align-items: start; }
	.results-header { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: .5rem; }
	.card { border: 1px solid var(--edge); border-radius: .8rem; background: #fffdf8; padding: clamp(.85rem, 2vw, 1.3rem); margin-bottom: .75rem; }
	.card h2 { font: 500 1.35rem/1.15 var(--display); margin: 0; }
	ul { padding-left: 1.1rem; margin-bottom: .25rem; }
	li + li { margin-top: .35rem; }
	summary { cursor: pointer; color: var(--green); font-weight: 650; }
	p { line-height: 1.4; }
	.editor { margin-top: .65rem; display: grid; gap: .5rem; }
	.editor > input:not([type='hidden']) { min-height: 2.75rem; border: 1px solid var(--edge); border-radius: .45rem; padding: .45rem .55rem; font: inherit; width: 100%; }
	.editor .button { justify-self: start; }
	.muted { color: var(--muted); }
	.error { color: #842c22; }
	@media (max-width: 46rem) { .layout { grid-template-columns: minmax(0, 1fr); } }
</style>
