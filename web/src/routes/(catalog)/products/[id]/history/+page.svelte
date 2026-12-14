<script lang="ts">
	import { resolve } from '$app/paths';
	import PageMeta from '../../../../../lib/catalog/PageMeta.svelte';
	import { basisLabel, displayUnit, fieldName, firstObserved, labelPack, recordedLabel } from '../../../../../lib/catalog/label-display';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();
	let item = $derived(data.product);
	let diff = $derived(data.diff);
	let options = $derived([...new Map([
		...data.versions.map((version) => [version.id, version] as const),
		...(diff ? [[diff.before.id, diff.before], [diff.after.id, diff.after]] as const : [])
	]).values()]);
	const relationships = {
		after_corrects_before: 'The second label corrects the transcription of the first.',
		before_corrects_after: 'The first label corrects the transcription of the second.',
		coexisting: 'Both labels are active. Check the pack to see which one applies.',
		undetermined: 'The order in which these labels appeared on packs is unknown.'
	};
</script>

{#snippet ingredients(values?: string[] | null)}
	{#if values == null}Unknown
	{:else if values.length === 0}Empty declaration
	{:else}
		<ol>{#each values as ingredient, index (index)}<li>{ingredient}</li>{/each}</ol>
	{/if}
{/snippet}

<PageMeta title={`${item.brand} ${item.family} label history · LabelDiff`}
	description={`Reviewed label versions and transcription corrections for ${item.brand} ${item.family}.`} canonical={data.canonical} />

<div class="wrap page">
	<a class="back" href={resolve('/(catalog)/products/[id]', { id: item.id })}>← {item.brand} {item.family}</a>
	<h1>Label history</h1>
	<p class="muted">This history covers reviewed observations for this pack. Earlier labels and transition dates may be unknown.</p>

	<section aria-labelledby="versions" class="section">
		<h2 id="versions" class="section-title">Reviewed versions</h2>
		{#if data.versions.length}
			<ul class="versions">
				{#each data.versions as version (version.id)}
					<li>
						<div>
							<a href={resolve(`/(catalog)/products/[id]?version=${version.id}`, { id: item.id })}>Recorded {recordedLabel(version.recorded_at)}</a>
							<p>First observed {firstObserved(version.first_observed_on)}</p>
							{#if version.has_undated_observations}<small>Some observations have no date.</small>{/if}
							{#if version.corrects.length}
								<div class="corrections">
									{#each version.corrects as previous (previous)}
										<a href={resolve(`/(catalog)/products/[id]/history?before=${previous}&after=${version.id}`, { id: item.id })}>See transcription correction</a>
									{/each}
								</div>
							{/if}
						</div>
						<span class="badge">{version.active ? 'Active reviewed label' : 'Earlier reviewed label'}</span>
					</li>
				{/each}
			</ul>
		{:else}<p class="muted">No reviewed versions on this page.</p>{/if}
		{#if data.cursor || data.nextCursor}
			<form method="GET" class="pages" aria-label="History pages">
				{#if data.cursor}<button class="button secondary">First page</button>{/if}
				{#if data.nextCursor}<button class="button secondary" name="cursor" value={data.nextCursor}>Next page →</button>{/if}
			</form>
		{/if}
	</section>

	<section aria-labelledby="differences" class="section">
		<h2 id="differences" class="section-title">Label differences</h2>
		{#if options.length >= 2}
			<form method="GET" class="selector">
				{#if data.cursor}<input type="hidden" name="cursor" value={data.cursor} />{/if}
				<label for="before-label">First label</label>
				<select name="before" id="before-label" value={data.before} required>
					{#each options as version (version.id)}
						<option value={version.id}>{recordedLabel(version.recorded_at)} · {version.id.slice(0, 8)}</option>
					{/each}
				</select>
				<label for="after-label">Second label</label>
				<select name="after" id="after-label" value={data.after} required>
					{#each options as version (version.id)}
						<option value={version.id}>{recordedLabel(version.recorded_at)} · {version.id.slice(0, 8)}</option>
					{/each}
				</select>
				<button class="button">Compare versions</button>
			</form>
		{:else}
			<p class="muted">Two reviewed versions are needed to show differences.</p>
		{/if}

		{#if diff}
			<p class="relationship">{relationships[diff.relationship]}</p>
			{#if diff.net_quantity || diff.ingredients || diff.nutrients.length}
				<div class="table-scroll" role="region" aria-labelledby="differences">
					<table>
						<thead><tr><th scope="col">Changed field</th><th scope="col">First label</th><th scope="col">Second label</th></tr></thead>
						<tbody>
							{#if diff.net_quantity}
								<tr><th scope="row">Net quantity</th><td>{labelPack(diff.net_quantity.before)}</td><td>{labelPack(diff.net_quantity.after)}</td></tr>
							{/if}
							{#if diff.ingredients}
								<tr><th scope="row">Ingredients</th><td>{@render ingredients(diff.ingredients.before)}</td><td>{@render ingredients(diff.ingredients.after)}</td></tr>
							{/if}
							{#each diff.nutrients as change (change.field)}
								{@const declared = change.before ?? change.after}
								<tr>
									<th scope="row">{declared ? fieldName(declared.code) : change.field}<small>{declared ? basisLabel(declared.basis) : ''}</small></th>
									<td>{change.before ? `${change.before.value} ${displayUnit(change.before.unit)}` : 'Unknown'}</td>
									<td>{change.after ? `${change.after.value} ${displayUnit(change.after.unit)}` : 'Unknown'}</td>
								</tr>
							{/each}
						</tbody>
					</table>
				</div>
			{:else}<p class="muted">There are no material differences in the recorded label fields.</p>{/if}
		{/if}
	</section>
</div>

<style>
	.page { padding-top: clamp(1.45rem, 4vw, 2.65rem); }
	.back { font-size: .88rem; text-underline-offset: .2em; }
	h1 { margin: .85rem 0 .6rem; font: 500 clamp(2.5rem, 6vw, 4.6rem)/1 var(--display); letter-spacing: -.055em; }
	.muted, small { color: var(--muted); line-height: 1.45; }
	.section { margin-top: clamp(1.65rem, 4vw, 2.7rem); }
	.versions { list-style: none; margin: .85rem 0 0; padding: 0; border: 1px solid var(--edge); border-radius: .8rem; background: #fffdf8; }
	.versions li { display: flex; flex-wrap: wrap; gap: .45rem 1rem; justify-content: space-between; align-items: start; padding: .9rem 1.1rem; }
	.versions li + li { border-top: 1px solid var(--edge); }
	.versions p { margin: .25rem 0; color: var(--muted); }
	.versions a { text-underline-offset: .16em; }
	.corrections { display: flex; flex-wrap: wrap; gap: .35rem .75rem; margin-top: .45rem; font-size: .85rem; }
	.badge { display: inline-block; border-radius: 100px; background: var(--pale); color: var(--green); padding: .26rem .58rem; font-size: .74rem; font-weight: 650; }
	.selector, .pages { display: flex; flex-wrap: wrap; gap: .6rem; align-items: center; margin-top: .85rem; }
	.selector label { font-size: .88rem; font-weight: 650; }
	select { min-height: 2.75rem; max-width: 100%; border: 1px solid var(--edge); border-radius: .4rem; background: white; color: var(--ink); font: inherit; padding: .4rem; }
	.relationship { background: var(--pale); border-radius: .5rem; padding: .72rem .85rem; }
	.table-scroll { overflow-x: auto; border: 1px solid var(--edge); border-radius: .8rem; background: #fffdf8; }
	table { width: 100%; border-collapse: collapse; text-align: left; font-size: .92rem; }
	th, td { border-bottom: 1px solid var(--edge); padding: .6rem .75rem; vertical-align: top; overflow-wrap: anywhere; }
	tbody tr:last-child :is(th, td) { border-bottom: 0; }
	thead th { background: var(--pale); }
	tbody th { font-weight: 650; }
	th small { display: block; font-weight: 400; }
	ol { margin: 0; padding-left: 1rem; }
	@media (max-width: 31rem) {
		.selector { display: grid; grid-template-columns: minmax(0, 1fr); justify-items: start; }
		th, td { padding: .45rem .4rem; }
		th:first-child { width: 34%; }
	}
</style>
