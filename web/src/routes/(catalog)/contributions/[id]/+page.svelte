<script lang="ts">
	import { resolve } from '$app/paths';
	import { panels, contributionStatus } from '../../../../lib/catalog/contributions';
	import { recordedLabel } from '../../../../lib/catalog/label-display';
	import type { PageProps } from './$types';
	let { data, form }: PageProps = $props();
	let entry = $derived(data.submission);
	let open = $derived(entry.status === 'pending' || entry.status === 'needs_evidence');
	let remaining = $derived(Object.entries(panels).filter(([key]) => !entry.images.some((image) => image.panel === key)));
</script>

<svelte:head><title>Contribution status · LabelDiff</title></svelte:head>

<h1>{entry.version_id ? 'Correction request' : 'Label submission'}</h1>
<p><a href={resolve('/(catalog)/products/[id]', { id: entry.item_id })}>{entry.title}</a></p>
<div class="card">
	<p><strong>{contributionStatus(entry.status)}</strong> · Submitted {recordedLabel(entry.submitted_at)}</p>
	{#if entry.notes}<p class="notes">{entry.notes}</p>{/if}
	{#if entry.status === 'needs_evidence'}<p class="subtle">Attach a clear photo of the affected panel for the reviewer.</p>{/if}
</div>

<section class="card" aria-labelledby="photos">
	<h2 id="photos" class="section-title">Private label photos</h2>
	{#if entry.images.length}
		<ul>
			{#each entry.images as image (image.id)}
				<li><a href={resolve('/(catalog)/contributions/[id]/images/[image]', { id: entry.id, image: image.id })}>{panels[image.panel]} image</a></li>
			{/each}
		</ul>
	{:else}
		<p class="subtle">No photos attached.</p>
	{/if}
	{#if form?.message}<p role="status">{form.message}</p>{/if}
	{#if open && remaining.length}
		<form method="POST" action="?/upload" enctype="multipart/form-data" class="stack">
			<label for="panel">Label panel</label>
			<select name="panel" id="panel">
				{#each remaining as [value, name] (value)}<option {value}>{name}</option>{/each}
			</select>
			<label for="image">JPEG or PNG, up to 5 MiB</label>
			<input id="image" name="image" type="file" accept="image/jpeg,image/png" required />
			<button class="button secondary">Attach private photo</button>
		</form>
	{/if}
</section>

<style>
	.notes { white-space: pre-wrap; }
</style>
