<script lang="ts">
	import { resolve } from '$app/paths';
	import PageMeta from '../../../lib/catalog/PageMeta.svelte';
	import { packLabel } from '../../../lib/catalog/categories';
	import { basisLabel, displayUnit, fieldName, observedLabel, recordedLabel, sourceKind } from '../../../lib/catalog/label-display';
	import { maxSelections, selectionKey } from '../../../lib/catalog/selection';
	import type { components } from '../../../lib/api.generated';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();
	let comparison = $derived(data.comparison);
	const reasons: Record<string, string> = {
		missing_quantity: 'Pack quantity missing',
		missing_protein: 'Protein declaration missing',
		incompatible_basis: 'Basis cannot be scaled to this pack',
		missing_price: 'Pack price missing',
		zero_protein: 'Declared protein is zero',
		outside_decimal_range: 'Outside supported precision'
	};
</script>

{#snippet carrySelection(keepQuery: boolean)}
	{#each data.selected as selected (selected.key)}
		<input type="hidden" name="items" value={selected.key} />
		<input type="hidden" name="price" value={selected.price_inr ?? ''} />
	{/each}
	{#if keepQuery && data.query}<input type="hidden" name="q" value={data.query} />{/if}
{/snippet}

{#snippet metric(value: components['schemas']['Metric'], prefix = '', suffix = '')}
	{#if value.amount == null}
		<span class="unknown">Unknown</span>
		{#if value.unknown_reason}<small>{reasons[value.unknown_reason] ?? 'Unavailable'}</small>{/if}
	{:else}
		{prefix}{value.amount}{suffix}
	{/if}
{/snippet}

<PageMeta title="Compare labels · LabelDiff" description="Compare reviewed ingredients, nutrition, pack sizes and sources side by side." canonical={data.canonical} />

<div class="wrap page">
	<header>
		<h1>Compare labels</h1>
		<p>Select two to four reviewed labels to compare their ingredients, nutrition and pack sizes.</p>
	</header>

	{#if data.entries.length}
		<section aria-labelledby="selected-labels" class="section">
			<h2 id="selected-labels" class="section-title">Selected labels</h2>
			<form method="GET" class="selection">
				{#if data.query}<input name="q" type="hidden" value={data.query} />{/if}
				<div class="selection-grid">
					{#each data.selected as selected, index (selected.key)}
						{@const entry = data.entries[index]}
						<article>
							<input type="hidden" name="items" value={selected.key} />
							<p class="brand">{entry.product.brand}</p>
							<h3><a href={resolve(`/(catalog)/products/[id]?version=${entry.version.id}`, { id: entry.product.id })}>{entry.product.family} · {entry.product.variant}</a></h3>
							<p class="subtle">{packLabel(entry.product)} · Recorded {recordedLabel(entry.version.recorded_at)}</p>
							<div class="selection-controls">
								<label for={`price-${index}`}>Pack price (₹, optional)</label>
								<input id={`price-${index}`} name="price" inputmode="decimal" maxlength="11"
									pattern={'[0-9]+([.][0-9]{1,2})?'} value={selected.price_inr ?? ''} />
								<button formnovalidate class="button secondary" name="remove" value={selected.key} aria-label={`Remove ${entry.product.family} label ${index + 1}`}>Remove</button>
							</div>
						</article>
					{/each}
				</div>
				<button class="button secondary">Update prices</button>
			</form>
		</section>
	{/if}

	{#if comparison}
		<section class="section" aria-labelledby="comparison-table">
			<h2 id="comparison-table" class="section-title">Label comparison</h2>
			<!-- svelte-ignore a11y_no_noninteractive_tabindex (Keyboard users can focus and scroll the comparison table.) -->
			<div class="table-scroll" role="region" tabindex="0" aria-labelledby="comparison-table">
				<table>
					<thead>
						<tr><th scope="col">Field</th>
							{#each comparison.entries as entry (entry.version.id)}
								<th scope="col">{entry.product.brand} {entry.product.family}<small>{entry.product.variant} · {packLabel(entry.product)}</small></th>
							{/each}
						</tr>
					</thead>
					<tbody>
						<tr><th scope="row">Net quantity</th>
							{#each comparison.entries as entry (entry.version.id)}
								<td>{entry.net_quantity ? `${entry.net_quantity.amount} ${displayUnit(entry.net_quantity.unit)}` : 'Unknown'}</td>
							{/each}
						</tr>
						<tr><th scope="row">Protein per pack</th>
							{#each comparison.entries as entry (entry.version.id)}
								<td>{@render metric(entry.protein_g_per_pack, '', ' g')}</td>
							{/each}
						</tr>
						<tr><th scope="row">Cost per gram of protein<small>From your pack price</small></th>
							{#each comparison.entries as entry (entry.version.id)}
								<td>{@render metric(entry.cost_inr_per_protein_g, '₹', '')}</td>
							{/each}
						</tr>
						<tr><th scope="row">Ingredients</th>
							{#each comparison.entries as entry (entry.version.id)}
								<td>{entry.ingredients == null ? 'Unknown' : entry.ingredients.length ? entry.ingredients.join(', ') : 'Empty declaration'}</td>
							{/each}
						</tr>
						{#each comparison.nutrients as nutrient (`${nutrient.code}:${nutrient.unit}:${nutrient.basis.preparation}:${nutrient.basis.reference}`)}
							<tr><th scope="row">{fieldName(nutrient.code)}<small>{basisLabel(nutrient.basis)}</small></th>
								{#each nutrient.amounts as value, index (index)}
									<td>{value == null ? 'Unknown' : `${value} ${displayUnit(nutrient.unit)}`}</td>
								{/each}
							</tr>
						{/each}
						<tr><th scope="row">Sources and dates</th>
							{#each comparison.entries as entry (entry.version.id)}
								<td>
									{#each entry.version.sources as source (source)}
										<div class="source">{source.name}<small>{sourceKind(source)} · Observed {observedLabel(source)}</small></div>
									{:else}<span>Unknown</span>{/each}
									{#if !entry.version.active}<small>Earlier reviewed label</small>{/if}
								</td>
							{/each}
						</tr>
					</tbody>
				</table>
			</div>
		</section>
	{/if}

	{#if data.selected.length < maxSelections}
		<section aria-labelledby="find-labels" class="section picker">
			<h2 id="find-labels" class="section-title">Find labels to compare</h2>
			<form method="GET" class="search" role="search">
				{@render carrySelection(false)}
				<label for="compare-query">Brand or product</label>
				<input id="compare-query" name="q" type="search" maxlength="256" value={data.query} />
				<button class="button">Search</button>
			</form>
			{#if data.chosen}
				<form method="GET" class="choose">
					{@render carrySelection(true)}
					<label for="add-label">Label for {data.chosen.brand} {data.chosen.family} · {packLabel(data.chosen)}</label>
					<select id="add-label" name="add" required>
						<option value="">Select a reviewed label</option>
						{#each data.labels as label (label.id)}
							{@const key = selectionKey(data.chosen.id, label.id)}
							<option value={key} disabled={data.selected.some((item) => item.key === key)}>
								Recorded {recordedLabel(label.recorded_at)} · {label.id.slice(0, 8)}
							</option>
						{/each}
					</select>
					<button class="button">Add label</button>
				</form>
			{/if}
			{#if data.matches.length}
				<ul class="matches">
					{#each data.matches as product (product.id)}
						<li>
							<div><strong>{product.brand} {product.family} · {product.variant}</strong><small>{packLabel(product)}</small></div>
							<form method="GET">
								{@render carrySelection(true)}
								<button class="button secondary" name="choose" value={product.id}>Choose label</button>
							</form>
						</li>
					{/each}
				</ul>
			{:else}
				<p class="subtle">{data.query ? 'No matching products.' : 'No published products on this page.'}</p>
			{/if}
			{#if data.continued || data.nextCursor}
				<form method="GET" class="pages">
					{@render carrySelection(true)}
					{#if data.continued}<button class="button secondary">First matches</button>{/if}
					{#if data.nextCursor}<button class="button secondary" name="cursor" value={data.nextCursor}>More matches →</button>{/if}
				</form>
			{/if}
		</section>
	{/if}
</div>

<style>
	.page { padding-top: clamp(1.55rem, 5vw, 3.3rem); }
	header h1 { margin: 0; font: 500 clamp(2.55rem, 6vw, 4.6rem)/1 var(--display); letter-spacing: -.055em; }
	header p, .subtle { color: var(--muted); line-height: 1.45; }
	header p { margin: .8rem 0 0; }
	.section { margin-top: clamp(1.8rem, 4vw, 2.85rem); }
	.section-title { margin-bottom: .8rem; }
	.selection-grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(100%, 14rem), 1fr)); gap: .65rem; margin-bottom: .6rem; }
	article, .picker { border: 1px solid var(--edge); border-radius: .8rem; background: #fffdf8; padding: clamp(.8rem, 2.2vw, 1.3rem); min-width: 0; }
	.brand, .subtle { margin: .2rem 0 .55rem; font-size: .86rem; }
	.brand { color: var(--muted); font-weight: 650; }
	h3 { font: 500 1.3rem/1.2 var(--display); margin: 0 0 .3rem; overflow-wrap: anywhere; }
	h3 a { text-underline-offset: .15em; }
	.selection-controls { display: flex; gap: .4rem; flex-wrap: wrap; align-items: center; }
	label { font-size: .88rem; font-weight: 650; }
	.selection-controls label { flex-basis: 100%; }
	input, select { min-height: 2.75rem; max-width: 100%; border: 1px solid var(--edge); border-radius: .45rem; padding: .45rem .65rem; font: inherit; background: #fff; color: var(--ink); }
	input[inputmode='decimal'] { flex: 1 1 4rem; width: 5rem; min-width: 4rem; }
	.search, .choose, .pages { display: flex; gap: .5rem; align-items: center; flex-wrap: wrap; }
	.search label, .choose label { flex-basis: 100%; }
	input[type='search'] { flex: 1 1 10rem; }
	.choose { background: var(--pale); padding: .8rem; margin-top: .8rem; border-radius: .5rem; }
	.matches { list-style: none; padding: 0; margin: 1rem 0; }
	.matches li { display: flex; gap: .75rem; justify-content: space-between; align-items: center; border-top: 1px solid var(--edge); padding: .6rem 0; }
	.matches small, table small { display: block; color: var(--muted); font-weight: 400; line-height: 1.35; margin-top: .2rem; }
	.table-scroll { overflow-x: auto; border: 1px solid var(--edge); border-radius: .8rem; background: #fffdf8; }
	table { width: 100%; border-collapse: collapse; font-size: .91rem; text-align: left; }
	th, td { padding: .65rem .75rem; vertical-align: top; border-bottom: 1px solid var(--edge); overflow-wrap: anywhere; }
	thead th { background: var(--pale); min-width: 8rem; }
	thead th:first-child, tbody th { position: sticky; left: 0; min-width: 7rem; width: 19%; }
	tbody th { background: #fcfaf3; font-weight: 650; }
	tbody tr:last-child :is(th, td) { border-bottom: 0; }
	.unknown { color: var(--muted); }
	.source + .source { margin-top: .5rem; }
	form .button { min-height: 2.75rem; }
	@media (max-width: 30rem) {
		.matches li { align-items: start; }
		th, td { padding: .48rem .43rem; }
		thead th { min-width: 6.5rem; }
	}
</style>
