<script lang="ts">
	import { resolve } from '$app/paths';
	import { recordedLabel } from '../../../../lib/catalog/label-display';
	import { packLabel } from '../../../../lib/catalog/categories';
	import type { PageProps } from './$types';
	let { data, form }: PageProps = $props();
	let item = $derived(data.product);
</script>

<svelte:head><title>{data.reference ? 'Request a correction' : 'Contribute a label'} · LabelDiff</title></svelte:head>

<h1>{data.reference ? 'Request a correction' : 'Contribute a label'}</h1>
<p>
	<a href={data.reference
		? resolve(`/(catalog)/products/[id]?version=${data.reference.id}`, { id: item.id })
		: resolve('/(catalog)/products/[id]', { id: item.id })}>{item.brand} {item.family} · {item.variant}</a>
	· {packLabel(item)}
	{#if data.reference} · Label recorded {recordedLabel(data.reference.recorded_at)}{/if}
</p>
<p class="subtle">
	{data.reference
		? 'Describe the issue or enter corrected values as printed on the pack.'
		: 'Enter what you observed on this pack.'}
	You can attach private label photos after submitting.
</p>

{#if form?.message}<p role="alert">{form.message}</p>{/if}
<form class="card stack" method="POST">
	<input type="hidden" name="key" value={form?.values?.key ?? data.key} />
	<label for="observed">Date you saw the pack (optional)</label>
	<input id="observed" name="observed" type="date" value={form?.values?.observed ?? ''} />
	<label for="quantity">Net quantity (optional)</label>
	<input id="quantity" name="quantity" type="text" placeholder="350 g" maxlength="128" value={form?.values?.quantity ?? ''} />
	<label for="ingredients">Full ingredient list in label order (optional)</label>
	<textarea id="ingredients" name="ingredients" rows="4" placeholder="One ingredient per line" maxlength="4096">{form?.values?.ingredients ?? ''}</textarea>
	<label for="notes">Notes for the reviewer</label>
	<textarea id="notes" name="notes" rows="4" maxlength="2048" aria-describedby="notes-help">{form?.values?.notes ?? ''}</textarea>
	<small id="notes-help">Include a note or a label value. Keep contact details, receipts and other personal information out of the submission.</small>
	<label class="consent">
		<input name="consent" type="checkbox" checked={form?.values?.consent ?? false} required />
		I have permission to share these label details and any photos I attach. Reviewers may use them to check the catalog. Approved label facts can appear publicly. Photos and notes stay private.
	</label>
	<button class="button">Submit for review</button>
</form>

<style>
	small { color: var(--muted); }
	.consent { display: flex; align-items: start; gap: .55rem; margin: .45rem 0; line-height: 1.45; }
	.consent input { margin-top: .26rem; width: 1.1rem; height: 1.1rem; flex: none; }
</style>
