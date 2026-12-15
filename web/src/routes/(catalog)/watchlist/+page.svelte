<script lang="ts">
	import { resolve } from '$app/paths';
	import { SvelteURLSearchParams } from 'svelte/reactivity';
	import { packLabel } from '../../../lib/catalog/categories';
	import { explanation, outcome, rupees } from '../../../lib/catalog/spec-display';
	import type { components } from '../../../lib/api.generated';
	import type { PageProps } from './$types';

	let { data, form }: PageProps = $props();
	const time = new Intl.DateTimeFormat('en-IN', {
		dateStyle: 'medium', timeStyle: 'short', timeZone: 'Asia/Kolkata'
	});
	const priceReasons = new Set<components['schemas']['EvaluationReason']>([
		'price_evidence_required', 'missing_net_quantity', 'unsupported_pack_unit', 'invalid_net_quantity',
		'missing_sale_price', 'stale_sale_price', 'offer_unavailable', 'offer_availability_unknown',
		'conditional_offer', 'offer_limit_exceeded'
	]);

	function paging(items?: string | null, specs?: string | null) {
		const params = new SvelteURLSearchParams();
		if (items) params.set('items', items);
		if (specs) params.set('specs', specs);
		return params.size ? resolve(`/(catalog)/watchlist?${params}`) : resolve('/(catalog)/watchlist');
	}
</script>

<svelte:head>
	<title>Watchlist and saved specs · LabelDiff</title>
	<meta name="robots" content="noindex" />
</svelte:head>

<div class="wrap page">
	<h1>Saved specs and watchlist</h1>
	<div class="actions">
		<a class="button" href={resolve('/(catalog)/specs')}>New PurchaseSpec</a>
		<a class="button secondary" href={resolve('/(catalog)/search')}>Find a product</a>
		<form method="POST"><button class="button secondary" name="intent" value="logout">Sign out</button></form>
	</div>
	{#if form?.message}<p role="alert" class="error">{form.message}</p>{/if}
	<details class="account">
		<summary>Delete account</summary>
		<p>This removes your saved specs, watchlist and email settings, signs you out, and withdraws your contributions.</p>
		<form method="POST">
			<label><input name="confirm" type="checkbox" value="yes" required /> I want to delete this account.</label>
			<button class="button secondary" name="intent" value="erase">Delete my account</button>
		</form>
	</details>
	{#if data.product}
		<form class="card" method="POST">
			<h2>Add {data.product.brand} {data.product.family}?</h2>
			<p class="muted">{data.product.variant} · {packLabel(data.product)}</p>
			<input type="hidden" name="item" value={data.product.id} />
			<button class="button" name="intent" value="add">Watch this product</button>
		</form>
	{:else if data.itemUnavailable}
		<p class="muted">This product is unavailable.</p>
	{/if}

	<div class="layout">
		<section aria-labelledby="saved-specs">
			<h2 id="saved-specs" class="section-title">Saved specifications</h2>
			{#if data.saved.specs.length}
				<ul>
					{#each data.saved.specs as spec (spec.id)}
						<li class="card">
							<h3><a href={resolve('/(catalog)/specs/[id]', { id: spec.id })}>{spec.spec.name}</a></h3>
							<p class="muted">Revision {spec.revision} · {spec.spec.category === 'peanut_butter' ? 'Peanut butter' : 'Protein bars'}</p>
							{#if spec.last_evaluated_at}<p>Evaluated {time.format(new Date(spec.last_evaluated_at))} IST</p>{/if}
						</li>
					{/each}
				</ul>
			{:else}
				<p class="muted">No saved specifications on this page.</p>
			{/if}
			<div class="actions">
				{#if data.specCursor}<a href={paging(data.itemCursor)}>First specifications</a>{/if}
				{#if data.saved.next_cursor}<a href={paging(data.itemCursor, data.saved.next_cursor)}>Next specifications →</a>{/if}
			</div>
		</section>

		<section aria-labelledby="saved-items">
			<h2 id="saved-items" class="section-title">Watched products</h2>
			{#if data.watchlist.items.length}
				<ul>
					{#each data.watchlist.items as entry (entry.item_id)}
						<li class="card">
							{#if entry.product}
								<h3><a href={resolve('/(catalog)/products/[id]', { id: entry.item_id })}>{entry.product.brand} {entry.product.family}</a></h3>
								<p class="muted">{entry.product.variant} · {packLabel(entry.product)}</p>
							{:else}
								<h3>Product unavailable</h3>
							{/if}
							{#if entry.saved_result}
								{@const saved = entry.saved_result}
								{@const details = saved.candidate.evaluation}
								{@const rules = details.versions.flatMap((version) => version.rules)}
								{@const unconfirmedPrice = rules.find((rule) => priceReasons.has(rule.reason))}
								{@const price = rules.find((rule) => rule.price?.unit_price_paise != null)?.price}
								<p><strong>{outcome[details.state]} at evaluation</strong> · {time.format(new Date(saved.evaluated_at))} IST</p>
								<p class="muted">{explanation[details.reason]}</p>
								{#if saved.price_stale}
									<p class="stale">Price evidence is stale.</p>
								{:else if unconfirmedPrice}
									<p class="muted">{explanation[unconfirmedPrice.reason]}</p>
								{:else if price?.unit_price_paise}
									<p class="muted">Observed unit price · {price.unit_price_rounded ? '≈' : ''}{rupees(price.unit_price_paise)}/kg</p>
								{/if}
								<a href={resolve(`/(catalog)/specs/[id]?version=${saved.version_id}&evaluation=${saved.evaluation_id}#saved-results`, { id: saved.spec_id })}>
									Result for {saved.spec_name}
								</a>
							{:else}
								<p class="muted">No saved evaluation for this product.</p>
							{/if}
							<form method="POST">
								<input type="hidden" name="item" value={entry.item_id} />
								<button class="button secondary" name="intent" value="remove" aria-label={entry.product ? `Remove ${entry.product.family}` : 'Remove unavailable product'}>Remove</button>
							</form>
						</li>
					{/each}
				</ul>
			{:else}
				<p class="muted">No watched products on this page.</p>
			{/if}
			<div class="actions">
				{#if data.itemCursor}<a href={paging(undefined, data.specCursor)}>First products</a>{/if}
				{#if data.watchlist.next_cursor}<a href={paging(data.watchlist.next_cursor, data.specCursor)}>Next products →</a>{/if}
			</div>
		</section>
	</div>
</div>

<style>
	.account { margin-block: 1rem; }
	.account summary { cursor: pointer; }
	.account form { display: flex; flex-wrap: wrap; align-items: center; gap: .65rem; }
	.page { padding-top: clamp(1.55rem, 5vw, 3.4rem); }
	h1 { margin: 0 0 .9rem; font: 500 clamp(2.4rem, 5vw, 4.6rem)/1 var(--display); letter-spacing: -.05em; }
	.layout { display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1fr); align-items: start; gap: clamp(1rem, 4vw, 2rem); margin-top: 1.4rem; }
	.actions { display: flex; flex-wrap: wrap; gap: .5rem; align-items: center; }
	.card { border: 1px solid var(--edge); border-radius: .8rem; background: #fffdf8; padding: clamp(.85rem, 2vw, 1.3rem); margin: .65rem 0; }
	.card form { margin-top: .6rem; }
	.card h2, h3 { margin: 0; font: 500 1.38rem/1.2 var(--display); overflow-wrap: anywhere; }
	ul { list-style: none; padding-left: 0; margin: 0; }
	p { margin: .45rem 0; line-height: 1.4; }
	.muted { color: var(--muted); }
	.stale { color: #624914; background: #f4ebd0; border-radius: .45rem; padding: .45rem .55rem; }
	.error { color: #842c22; }
	@media (max-width: 44rem) { .layout { grid-template-columns: minmax(0, 1fr); } }
</style>
