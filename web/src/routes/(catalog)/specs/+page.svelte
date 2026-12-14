<script lang="ts">
	import { resolve } from '$app/paths';
	import { packLabel } from '../../../lib/catalog/categories';
	import { explanation, outcome, ruleLabel, observedValue, locationName, observationAge, rupees } from '../../../lib/catalog/spec-display';
	import type { PageProps } from './$types';

	let { data, form }: PageProps = $props();
	let values = $derived(form?.values ?? data.initial);
	let category = $derived(values.category);
	let scope = $derived(values.scope);
	let preview = $derived(form?.preview);
	let requirements = $derived(new Map(form?.spec?.requirements.map((rule) => [rule.id, rule])));
</script>

<svelte:head>
	<title>PurchaseSpec preview · LabelDiff</title>
	<meta name="description" content="Check buying requirements against reviewed labels and recorded prices." />
</svelte:head>

<div class="wrap specs">
	<header>
		<h1>Preview a PurchaseSpec</h1>
		<p>Check your buying requirements against reviewed labels and recorded sale prices.</p>
	</header>

	<div class="workspace">
		<form class="editor" method="POST">
			<h2 class="section-title">Requirements</h2>
			<label for="spec-category">Product category</label>
			<select id="spec-category" name="category" bind:value={category}>
				<option value="peanut_butter">Peanut butter</option>
				<option value="protein_bars">Protein bars</option>
			</select>

			{#if category === 'peanut_butter'}
				<label for="texture">Texture</label>
				<select id="texture" name="texture" value={values.texture}>
					<option value="">Any texture</option>
					<option value="crunchy">Crunchy</option>
					<option value="smooth">Smooth</option>
				</select>
			{/if}

			<label for="protein">Protein (g per 100 g)</label>
			<div class="field-pair">
				<select name="protein_op" aria-label="Protein threshold" value={values.protein_op}>
					<option value="gte">At least</option>
					<option value="lte">At most</option>
				</select>
				<input id="protein" name="protein" type="number" min="0" max="100" step="0.001" placeholder="25" value={values.protein} />
			</div>

			<label for="sugar">Added sugar</label>
			<select id="sugar" name="sugar" value={values.sugar}>
				<option value="">Any declaration</option>
				<option value="unlisted">No listed added sugar</option>
				<option value="listed">Added sugar listed</option>
			</select>

			<label for="palm">Palm oil</label>
			<select id="palm" name="palm" value={values.palm}>
				<option value="">Any declaration</option>
				<option value="unlisted">No listed palm oil</option>
				<option value="listed">Palm oil listed</option>
			</select>

			<fieldset>
				<legend>Sale prices</legend>
				<label for="budget">Maximum budget (₹ per kg)</label>
				<input id="budget" name="budget" type="number" min="0.01" max="1000000" step="0.01" placeholder="500" value={values.budget} />

				<label for="scope">Price location</label>
				<select id="scope" name="scope" bind:value={scope}>
					<option value="national">India-wide</option>
					<option value="city">City</option>
					<option value="postal_code">PIN code</option>
				</select>
				{#if scope === 'city'}
					<div class="field-pair">
						<div>
							<label for="city">City</label>
							<input id="city" name="city" maxlength="80" placeholder="Bengaluru" value={values.city} />
						</div>
						<div>
							<label for="state">State code</label>
							<input id="state" name="state" maxlength="2" pattern="[A-Za-z]{2}" placeholder="KA" value={values.state} />
						</div>
					</div>
				{:else if scope === 'postal_code'}
					<label for="pin">PIN code</label>
					<input id="pin" name="code" inputmode="numeric" maxlength="6" pattern="[1-9][0-9]{5}" value={values.code} />
				{/if}

				<label for="age">Maximum price age (days)</label>
				<input id="age" name="age" type="number" min="1" max="30" step="1" value={values.age} />
			</fieldset>

			{#if form?.message}<p role="alert" class="error">{form.message}</p>{/if}
			<button class="button">Preview products</button>
		</form>

		<section class="results" aria-labelledby="results-title">
			<h2 id="results-title" class="section-title">Preview results</h2>
			{#if preview}
				{#if preview.price_context}
					<p class="context">Prices for {locationName(preview.price_context.location_scope)} · Within {preview.price_context.max_age_days} days</p>
				{/if}
				{#if preview.candidates.length}
					<p class="count">{preview.candidates.length} {preview.candidates.length === 1 ? 'product' : 'products'} checked on this page</p>
					{#each preview.candidates as { product, evaluation } (product.id)}
						<article>
							<div class="product-header">
								<div>
									<h3><a href={resolve('/(catalog)/products/[id]', { id: product.id })}>{product.brand} {product.family}</a></h3>
									<p>{product.variant} · {packLabel(product)}</p>
								</div>
								<span class={['badge', evaluation.state]}>{outcome[evaluation.state]}</span>
							</div>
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
															{result.price.retailer} · {locationName(result.price.location)} · {observationAge(result.price.age_seconds)}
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
					{/each}
				{:else}
					<p>No published products in this preview page.</p>
				{/if}
				{#if preview.next_cursor}
					<form method="POST">
						{#each Object.entries(values) as [key, value] (key)}
							<input type="hidden" name={key} {value} />
						{/each}
						<button class="button secondary" name="cursor" value={preview.next_cursor}>Next products →</button>
					</form>
				{/if}
			{:else}
				<p>Set a requirement to see which products qualify and where evidence is missing.</p>
			{/if}
		</section>
	</div>
</div>

<style>
	.specs { padding-top: clamp(1.6rem, 5vw, 3.4rem); }
	header h1 { margin: 0; font: 500 clamp(2.6rem, 5.8vw, 4.6rem)/1 var(--display); letter-spacing: -.055em; }
	p { line-height: 1.45; color: var(--muted); margin: .5rem 0; }
	header p { margin: .75rem 0 1.5rem; }
	.workspace { display: grid; grid-template-columns: minmax(17rem, 23rem) minmax(0, 1fr); gap: clamp(1rem, 4vw, 2.5rem); align-items: start; }
	.editor, article { border: 1px solid var(--edge); border-radius: .85rem; background: #fffdf8; padding: clamp(.85rem, 2vw, 1.3rem); }
	.editor, fieldset { display: grid; gap: .45rem; }
	.editor label, fieldset label { display: block; margin-top: .35rem; font-size: .9rem; font-weight: 650; }
	select, input:not([type='hidden']) { min-height: 2.75rem; border: 1px solid var(--edge); border-radius: .45rem; background: white; width: 100%; min-width: 0; padding: .45rem .55rem; color: var(--ink); font: inherit; }
	.field-pair { display: grid; gap: .5rem; grid-template-columns: minmax(0, 1.25fr) minmax(0, 1fr); }
	fieldset { min-width: 0; margin: .8rem 0 .5rem; padding: .6rem .7rem .75rem; border: 1px solid var(--edge); border-radius: .55rem; }
	legend { padding: 0 .3rem; color: var(--green); font-weight: 700; }
	.results > p { margin-block: .5rem .85rem; }
	.count, .context, small, .label-link { font-size: .85rem; }
	.context { background: var(--pale); border-radius: .4rem; padding: .55rem .65rem; }
	article, .results form { margin: .75rem 0; min-width: 0; }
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
	.error { color: #842c22; }
	@media (max-width: 46rem) { .workspace { grid-template-columns: minmax(0, 1fr); } }
</style>
