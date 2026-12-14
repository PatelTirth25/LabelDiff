<script lang="ts">
	import { resolve } from '$app/paths';
	import { contributionStatus } from '../../../lib/catalog/contributions';
	import { recordedLabel } from '../../../lib/catalog/label-display';
	import type { PageProps } from './$types';
	let { data, form }: PageProps = $props();
</script>

<svelte:head><title>My contributions · LabelDiff</title></svelte:head>

<h1>My contributions</h1>
{#if form?.message}<p role="alert">{form.message}</p>{/if}
{#if data.contributions.length}
	<ul class="card submissions">
		{#each data.contributions as entry (entry.id)}
			<li>
				<a href={resolve('/(catalog)/contributions/[id]', { id: entry.id })}>{entry.title}</a>
				<p class="subtle">{entry.version_id ? 'Correction request' : 'Label submission'} · {recordedLabel(entry.submitted_at)} · {contributionStatus(entry.status)}</p>
			</li>
		{/each}
	</ul>
{:else}
	<p class="subtle">Your submissions will appear here. Open a product to contribute a label or request a correction.</p>
{/if}

<div class="actions">
	<a class="button" href={resolve('/(catalog)/search')}>Find a product</a>
	{#if data.before}<a class="button secondary" href={resolve('/(catalog)/contributions')}>First page</a>{/if}
	{#if data.next}<a class="button secondary" href={resolve(`/(catalog)/contributions?before=${data.next}`)}>Older submissions</a>{/if}
	<form method="POST" action="?/logout"><button class="button secondary">Sign out</button></form>
</div>

<style>
	.submissions { list-style: none; }
	li + li { border-top: 1px solid var(--edge); margin-top: .75rem; padding-top: .75rem; }
	li p { margin: .35rem 0 0; }
</style>
