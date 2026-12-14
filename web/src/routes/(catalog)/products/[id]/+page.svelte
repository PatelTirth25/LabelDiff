<script lang="ts">
	import { resolve } from '$app/paths';
	import { categories, packLabel } from '../../../../lib/catalog/categories';
	import { fieldName, observedLabel, recordedLabel, sourceKind } from '../../../../lib/catalog/label-display';
	import { selectionKey } from '../../../../lib/catalog/selection';
	import PageMeta from '../../../../lib/catalog/PageMeta.svelte';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();
	let item = $derived(data.product);
	let label = $derived(data.label);
	let versions = $derived(data.versions);
	let productName = $derived(`${item.brand} ${item.family} · ${item.variant}`);
	let category = $derived(categories.find(({ id }) => item.categories.includes(id)));
	let ingredients = $derived(label?.snapshot.claims.ingredients);
	let nutrientGroups = $derived(Map.groupBy(label?.snapshot.claims.nutrients ?? [],
		(nutrient) => `${nutrient.basis.reference}/${nutrient.basis.preparation}`));
	const referenceNames: Record<string, string> = { per_100g: 'Per 100 g', per_100ml: 'Per 100 mL', per_serving: 'Per serving' };
	const preparationNames: Record<string, string> = { as_sold: 'as sold', as_prepared: 'as prepared' };
	const panels: Record<string, string> = { front: 'Front of pack', gtin: 'Barcode', nutrition: 'Nutrition panel', ingredients: 'Ingredients panel', pack_details: 'Pack details' };
</script>

<PageMeta title={`${productName} · LabelDiff`} description={`Ingredients, declared nutrition and source evidence for ${productName} (${packLabel(item)}).`} canonical={data.canonical} />

<div class="wrap product">
	{#if category}
		<a class="back" href={resolve('/(catalog)/category/[slug]', { slug: category.slug })}>← {category.name}</a>
	{:else}<a class="back" href={resolve('/(catalog)/search')}>← Browse products</a>{/if}
	<header class="product-heading">
		<div>
			<p class="brand">{item.brand}</p>
			<h1>{item.family}</h1>
			<p class="variant">{item.variant}</p>
		</div>
		<dl class="pack-meta">
			<div><dt>Net quantity</dt><dd>{packLabel(item)}</dd></div>
			<div><dt>Market</dt><dd>{item.market === 'IN' ? 'India' : item.market}</dd></div>
			<div><dt>Barcode</dt><dd>{item.gtins.length ? item.gtins.join(', ') : 'Unavailable'}</dd></div>
		</dl>
	</header>

	<nav class="product-actions" aria-label="Label actions">
		<a class="button secondary" href={resolve(`/(catalog)/watchlist?item=${item.id}`)}>Add to watchlist</a>
		{#if label}<a class="button" href={resolve(`/(catalog)/compare?items=${selectionKey(item.id, label.version.id)}`)}>Compare this label</a>{/if}
		<a class="button secondary" href={resolve('/(catalog)/products/[id]/history', { id: item.id })}>Label history</a>
		<a class="button secondary" href={resolve(`/(catalog)/contributions/new?item=${item.id}`)}>Contribute a label</a>
		{#if label}<a class="button secondary" href={resolve(`/(catalog)/contributions/new?item=${item.id}&version=${label.version.id}`)}>Request a correction</a>{/if}
	</nav>

	{#if item.ambiguous}
		<p class="notice">Multiple reviewed labels are available for this pack. Match the values below with the label on your package.</p>
	{/if}
	{#if versions.length > 1 || data.continued || data.nextCursor || (label && !label.version.active)}
		<div class="version">
			{#if versions.length}
				<form method="GET">
					<label for="version">Label version</label>
					<select id="version" name="version" value={label?.version.id ?? ''}>
						{#if label && !versions.some(({ id }) => id === label.version.id)}
							<option value={label.version.id}>Selected label · {recordedLabel(label.version.recorded_at)}</option>
						{/if}
						{#each versions as candidate (candidate.id)}
							<option value={candidate.id}>Recorded {recordedLabel(candidate.recorded_at)} · {candidate.id.slice(0, 8)}</option>
						{/each}
					</select>
					<button class="button secondary">Show label</button>
				</form>
			{/if}
			{#if data.continued || data.nextCursor}
				<form method="GET" aria-label="Label version pages">
					{#if data.continued}<button class="button secondary">First labels</button>{/if}
					{#if data.nextCursor}<button class="button secondary" name="version_cursor" value={data.nextCursor}>More labels →</button>{/if}
				</form>
			{/if}
		</div>
	{/if}
	{#if label && !label.version.active}<p class="notice">This is an earlier reviewed label.</p>{/if}

	<div class="detail-grid">
		<div class="stack">
			<section class="card" aria-labelledby="ingredients">
				<h2 id="ingredients">Ingredients</h2>
				{#if ingredients == null}
					<p class="muted">Unknown · no ingredient declaration is available for this label.</p>
				{:else if ingredients.length === 0}
					<p class="muted">The reviewed ingredient list is empty.</p>
				{:else}
					<ol>{#each ingredients as ingredient, index (index)}<li>{ingredient}</li>{/each}</ol>
				{/if}
			</section>
			<section class="card" aria-labelledby="nutrition">
				<h2 id="nutrition">Declared nutrition</h2>
				{#if nutrientGroups.size === 0}<p class="muted">Unknown · no nutrition declaration is available for this label.</p>{/if}
				{#each nutrientGroups as [basis, nutrients] (basis)}
					{@const [reference, preparation] = basis.split('/')}
					<table>
						<caption>{referenceNames[reference] ?? fieldName(reference)} · {preparationNames[preparation] ?? fieldName(preparation)}</caption>
						<thead><tr><th scope="col">Nutrient</th><th scope="col">Declared amount</th></tr></thead>
						<tbody>
							{#each nutrients as nutrient (`${nutrient.code}:${nutrient.unit}`)}
								<tr><th scope="row">{fieldName(nutrient.code)}</th><td>{nutrient.value} {nutrient.unit}</td></tr>
							{/each}
						</tbody>
					</table>
				{/each}
			</section>
		</div>
		<aside class="card" aria-labelledby="sources">
			<h2 id="sources">Sources and evidence</h2>
			{#if label?.version.sources.length}
				<ul class="sources">
					{#each label.version.sources as source (source)}
						<li>
							<span class="badge">{sourceKind(source)}</span>
							<h3>{source.name}</h3>
							<p>Observed {observedLabel(source)}</p>
						</li>
					{/each}
				</ul>
			{:else}<p class="muted">No source information is available.</p>{/if}
			{#if label?.evidence.length}
				<ul class="image-links">
					{#each label.evidence as image (image.id)}
						<li><a href={resolve('/v1/evidence/[image]/preview', { image: image.id })}>View {panels[image.panel]?.toLowerCase() ?? 'label image'}</a></li>
					{/each}
				</ul>
			{:else}<p class="muted">No public label photos are available.</p>{/if}
		</aside>
	</div>
</div>

<style>
	.product { padding-top: clamp(1.45rem, 4vw, 2.65rem); }
	.back { font-size: .88rem; text-underline-offset: .2em; }
	.product-heading { display: flex; justify-content: space-between; align-items: end; flex-wrap: wrap; gap: 1rem 2rem; margin: .9rem 0 1.3rem; padding: clamp(1.2rem, 4vw, 2.1rem); background: var(--pale); border-radius: .95rem; }
	.brand { margin: 0 0 .25rem; font-weight: 700; color: var(--green); }
	h1 { font: 500 clamp(2.45rem, 5.2vw, 4.9rem)/1 var(--display); letter-spacing: -.06em; margin: 0; overflow-wrap: anywhere; }
	.variant { font-size: 1.1rem; margin: .55rem 0 0; color: var(--muted); }
	.pack-meta { display: flex; gap: .8rem 1.5rem; flex-wrap: wrap; margin: 0; }
	dt { font-size: .8rem; color: var(--muted); }
	dd { margin: .2rem 0 0; font-weight: 620; overflow-wrap: anywhere; }
	.notice { background: #f0e7d5; border-left: 3px solid #a85730; color: #57391f; padding: .72rem .9rem; line-height: 1.5; }
	.product-actions { display: flex; flex-wrap: wrap; gap: .5rem; margin-bottom: 1rem; }
	.version { display: flex; align-items: center; flex-wrap: wrap; gap: .5rem 1rem; margin-bottom: 1rem; }
	form { display: flex; align-items: center; flex-wrap: wrap; gap: .5rem; }
	label { font-size: .88rem; font-weight: 650; }
	select { min-height: 2.75rem; max-width: 100%; border: 1px solid var(--edge); border-radius: .4rem; background: white; color: var(--ink); font: inherit; padding: .45rem; }
	.detail-grid { display: grid; grid-template-columns: minmax(0, 1.65fr) minmax(0, 1fr); align-items: start; gap: 1rem; }
	.stack { display: grid; gap: 1rem; }
	.card { min-width: 0; border: 1px solid var(--edge); border-radius: .75rem; padding: clamp(1rem, 3vw, 1.5rem); background: #fffdf8; }
	h2 { margin: 0 0 1rem; font: 500 clamp(1.45rem, 3vw, 2rem)/1.12 var(--display); letter-spacing: -.035em; }
	ol { margin: 0; padding-left: 1.4rem; line-height: 1.6; overflow-wrap: anywhere; }
	ol li + li { margin-top: .35rem; }
	.muted { color: var(--muted); margin: 0; line-height: 1.55; }
	table { width: 100%; border-collapse: collapse; text-align: left; font-size: .91rem; margin-bottom: 1rem; }
	table:last-child { margin-bottom: 0; }
	caption { text-align: left; font-weight: 650; color: var(--green); margin-bottom: .5rem; }
	th, td { padding: .55rem .25rem; border-bottom: 1px solid var(--edge); }
	tbody th { font-weight: 500; overflow-wrap: anywhere; }
	td, thead th:last-child { text-align: right; }
	td { font-variant-numeric: tabular-nums; white-space: nowrap; }
	.sources { padding: 0; list-style: none; margin: 0 0 1rem; }
	.sources li + li { border-top: 1px solid var(--edge); padding-top: .85rem; margin-top: .85rem; }
	.badge { background: var(--pale); color: var(--green); border-radius: 100px; display: inline-block; padding: .27rem .6rem; font-size: .74rem; font-weight: 660; }
	.sources h3 { margin: .5rem 0 .25rem; font-size: 1rem; overflow-wrap: anywhere; }
	.sources p { margin: 0; color: var(--muted); font-size: .88rem; }
	.image-links { padding-left: 1.15rem; line-height: 1.9; margin: 1rem 0 0; }
	@media (max-width: 43rem) { .detail-grid { grid-template-columns: 1fr; } }
</style>
