<script lang="ts">
	import { resolve } from '$app/paths';
	import { packLabel } from './categories';
	import { explanation, outcome, ruleLabel, observedValue, locationName, observationAge, rupees } from './spec-display';
	import type { components } from '../api.generated';

	type Entry = components['schemas']['PreviewEntry'];
	type Rule = components['schemas']['Requirement'];
	let { entry, rules, archived = false, priceStale = false }: {
		entry: Entry; rules: Rule[]; archived?: boolean; priceStale?: boolean
	} = $props();
	let { product, evaluation } = $derived(entry);
	let requirements = $derived(new Map(rules.map((rule) => [rule.id, rule])));
</script>

<article>
	<div class="product-header">
		<div>
			<h3><a href={resolve('/(catalog)/products/[id]', { id: product.id })}>{product.brand} {product.family}</a></h3>
			<p>{product.variant} · {packLabel(product)}</p>
		</div>
		<span class={['badge', evaluation.state]}>{archived ? 'At evaluation · ' : ''}{outcome[evaluation.state]}</span>
	</div>
	{#if priceStale}<p class="stale">Price evidence is stale.</p>{/if}
	<p>{explanation[evaluation.reason]}</p>
	{#each evaluation.versions as version (version.version_id)}
		<details open={evaluation.versions.length === 1}>
			<summary>Label {version.version_id.slice(0, 8)} · {outcome[version.state]}</summary>
			<ul class="rules">
				{#each version.rules as result (result.requirement_id)}
					{@const rule = requirements.get(result.requirement_id)}
					{#if rule}
						<li>
							<div class="rule">
								<strong>{ruleLabel(rule)}</strong>
								<span class={['badge', result.state]}>{outcome[result.state]}</span>
							</div>
							<p>{explanation[result.reason]}</p>
							{#if result.observed != null}<small>Declared value · {observedValue(rule, result.observed)}</small>{/if}
							{#if result.price}
								<small>
									{result.price.retailer} · {locationName(result.price.location)} · {observationAge(result.price.age_seconds)}{archived ? ' at evaluation' : ''}
									<br />{rupees(result.price.pack_price_paise)} per pack{#if result.price.unit_price_paise} · {result.price.unit_price_rounded ? '≈' : ''}{rupees(result.price.unit_price_paise)}/kg{/if}
									<br />Price recorded for this trade item
								</small>
							{/if}
						</li>
					{/if}
				{/each}
			</ul>
			<a class="label-link" href={resolve(`/(catalog)/products/[id]?version=${version.version_id}`, { id: product.id })}>Open reviewed label</a>
		</details>
	{/each}
</article>

<style>
	article { min-width: 0; margin: .75rem 0; border: 1px solid var(--edge); border-radius: .85rem; background: #fffdf8; padding: clamp(.85rem, 2vw, 1.3rem); }
	p { line-height: 1.45; color: var(--muted); margin: .5rem 0; }
	small, .label-link { font-size: .85rem; }
	.stale { background: #f4ebd0; color: #624914; border-radius: .45rem; padding: .55rem .7rem; }
	.product-header, .rule { display: flex; align-items: start; justify-content: space-between; flex-wrap: wrap; gap: .5rem; }
	h3 { font: 500 1.48rem/1.18 var(--display); margin: 0; }
	h3 a { text-underline-offset: .15em; }
	.product-header p { margin: .25rem 0 0; font-size: .88rem; }
	.badge { border-radius: 1rem; padding: .22rem .5rem; font-weight: 650; font-size: .76rem; }
	.badge.match { background: var(--pale); color: var(--green); }
	.badge.mismatch { color: #7e331c; background: #fae8df; }
	.badge.unknown { color: #624914; background: #f4ebd0; }
	details { border-top: 1px solid var(--edge); padding-top: .5rem; margin: .65rem 0 0; }
	summary { cursor: pointer; color: var(--green); font-size: .93rem; font-weight: 650; }
	.rules { margin: .6rem 0; padding: 0; list-style: none; }
	.rules li { padding: .55rem 0; border-bottom: 1px solid var(--edge); }
	.rules p { margin: .24rem 0; font-size: .9rem; }
	small { display: block; color: var(--muted); line-height: 1.4; overflow-wrap: anywhere; }
</style>
