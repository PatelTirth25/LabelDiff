<script lang="ts">
	import type { SpecValues } from '../server/spec-form';

	let { values }: { values: SpecValues } = $props();
	let category = $derived(values.category);
	let scope = $derived(values.scope);
</script>

<div class="fields">
	<label for="spec-name">Specification name</label>
	<input id="spec-name" name="name" maxlength="128" value={values.name} />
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
</div>

<style>
	.fields, fieldset { display: grid; gap: .45rem; }
	label { display: block; margin-top: .35rem; font-size: .9rem; font-weight: 650; }
	select, input:not([type='hidden']) { min-height: 2.75rem; border: 1px solid var(--edge); border-radius: .45rem; background: white; width: 100%; min-width: 0; padding: .45rem .55rem; color: var(--ink); font: inherit; }
	.field-pair { display: grid; gap: .5rem; grid-template-columns: minmax(0, 1.25fr) minmax(0, 1fr); }
	fieldset { min-width: 0; margin: .8rem 0 .5rem; padding: .6rem .7rem .75rem; border: 1px solid var(--edge); border-radius: .55rem; }
	legend { padding: 0 .3rem; color: var(--green); font-weight: 700; }
</style>
