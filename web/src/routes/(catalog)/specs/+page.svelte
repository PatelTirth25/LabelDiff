<script lang="ts">
	import { resolve } from '$app/paths';
	import SpecFields from '../../../lib/catalog/SpecFields.svelte';
	import SpecResult from '../../../lib/catalog/SpecResult.svelte';
	import { locationName } from '../../../lib/catalog/spec-display';
	import type { PageProps } from './$types';

	let { data, form }: PageProps = $props();
	let values = $derived(form?.values ?? data.initial);
	let preview = $derived(form?.preview);
	let submissionKey = $derived(form && 'submissionKey' in form ? form.submissionKey : data.submissionKey);
	let needsSignIn = $derived(form && 'signIn' in form && form.signIn);
	let draftMessage = $derived(form && 'draftMessage' in form && form.draftMessage);
	let draftSignIn = $derived(form && 'draftSignIn' in form && form.draftSignIn);
</script>

<svelte:head>
	<title>PurchaseSpec preview · LabelDiff</title>
	<meta name="description" content="Check buying requirements against reviewed labels and recorded prices." />
</svelte:head>

<div class="wrap specs">
	<header>
		<h1>Preview a PurchaseSpec</h1>
		<p>Check your buying requirements against reviewed labels and recorded sale prices.</p>
		<a href={resolve('/(catalog)/watchlist')}>My saved specs and watchlist</a>
	</header>

	<details open={Boolean(draftMessage)} class="assistant">
		<summary>Describe what you’re looking for</summary>
		<form method="POST">
			<label for="shopping">Shopping requirements</label>
			<textarea id="shopping" name="shopping" rows="3" maxlength="1200" required
				placeholder="Crunchy peanut butter, at least 25 g per 100 g of protein, up to ₹500/kg"></textarea>
			<p>Drafting sends this description to OpenAI. Keep personal details out of it.</p>
			<button class="button secondary" name="intent" value="draft">Draft editable rules</button>
			{#if draftMessage}<p role="status">{draftMessage}</p>{/if}
			{#if draftSignIn}<a href={resolve('/(catalog)/contributions/sign-in?next=%2Fspecs')}>Sign in</a>{/if}
		</form>
	</details>

	<div class="workspace">
		<form class="editor" method="POST">
			<h2 class="section-title">Requirements</h2>
			<input type="hidden" name="key" value={submissionKey ?? data.submissionKey} />
			<SpecFields {values} />
			{#if form?.message}<p role="alert" class="error">{form.message}</p>{/if}
			{#if needsSignIn}
				<a href={resolve('/(catalog)/contributions/sign-in?next=%2Fspecs')} target="_blank" rel="noopener">Sign in in a new tab</a>
			{/if}
			<div class="actions">
				<button class="button">Preview products</button>
				<button class="button secondary" name="intent" value="save">Save specification</button>
			</div>
		</form>

		<section class="results" aria-labelledby="results-title">
			<h2 id="results-title" class="section-title">Preview results</h2>
			{#if preview}
				{#if preview.price_context}
					<p class="context">Prices for {locationName(preview.price_context.location_scope)} · Within {preview.price_context.max_age_days} days</p>
				{/if}
				{#if preview.candidates.length}
					<p class="count">{preview.candidates.length} {preview.candidates.length === 1 ? 'product' : 'products'} checked on this page</p>
					{#each preview.candidates as entry (entry.product.id)}
						<SpecResult {entry} rules={form?.spec?.requirements ?? []} />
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
	header { margin-bottom: 1.5rem; }
	.workspace { display: grid; grid-template-columns: minmax(17rem, 23rem) minmax(0, 1fr); gap: clamp(1rem, 4vw, 2.5rem); align-items: start; }
	.editor { border: 1px solid var(--edge); border-radius: .85rem; background: #fffdf8; padding: clamp(.85rem, 2vw, 1.3rem); display: grid; gap: .45rem; }
	.assistant { margin-bottom: 1.35rem; max-width: 36rem; border-bottom: 1px solid var(--edge); padding-bottom: .85rem; }
	.assistant summary { cursor: pointer; font-weight: 650; }
	.assistant form { padding-top: .8rem; }
	.assistant label, .assistant textarea { display: block; }
	.assistant textarea { width: 100%; margin-top: .3rem; padding: .55rem; font: inherit; border: 1px solid var(--edge); border-radius: .4rem; resize: vertical; }
	.actions { display: flex; flex-wrap: wrap; gap: .5rem; }
	.results > p { margin-block: .5rem .85rem; }
	.count, .context { font-size: .85rem; }
	.context { background: var(--pale); border-radius: .4rem; padding: .55rem .65rem; }
	.error { color: #842c22; }
	@media (max-width: 46rem) { .workspace { grid-template-columns: minmax(0, 1fr); } }
</style>
