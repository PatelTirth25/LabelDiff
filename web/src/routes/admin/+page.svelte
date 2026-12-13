<script lang="ts">
	import { resolve } from '$app/paths';
	import type { PageProps } from './$types';
	let { data, form }: PageProps = $props();
</script>

<svelte:head><title>Review inbox · LabelDiff</title></svelte:head>
<main>
	<header><h1>Review inbox</h1><form method="POST" action="?/logout"><button>Sign out</button></form></header>
	{#if form?.message}<p role="alert">{form.message}</p>{/if}
	{#if !data.tasks.length}<p>No pending review tasks.</p>{/if}
	{#each data.tasks as task (task.id)}
		<article>
			{#if task.kind === 'identity_conflict'}
				<h2><a href={resolve('/admin/conflicts/[id]', { id: task.id })}>Barcode conflict · {task.gtin}</a></h2>
			{:else}
				<h2>Pending label claims</h2>
				<p>{task.reference}</p>
				<details><summary>Claims and evidence</summary><pre>{JSON.stringify(task.details, null, 2)}</pre></details>
			{/if}
			<p>Source {task.source}</p>
		</article>
	{/each}
	{#if data.next_cursor}
		<form method="GET"><input type="hidden" name="cursor" value={data.next_cursor} /><button>Next page</button></form>
	{/if}
	{#if data.recent_conflicts.length}
		<h2>Recent conflict decisions</h2>
		<ul>{#each data.recent_conflicts as conflict (conflict.id)}
			<li><a href={resolve('/admin/conflicts/[id]', { id: conflict.id })}>{conflict.gtin}</a> · {conflict.action}</li>
		{/each}</ul>
	{/if}
</main>

<style>
	main { max-width: 65rem; margin: 2rem auto; padding: 0 1.25rem; font-family: system-ui, sans-serif; }
	header { display: flex; gap: 1rem; justify-content: space-between; align-items: center; }
	article { border-block-start: 1px solid #ccd7d2; padding: .8rem 0; } h2 { font-size: 1.15rem; }
	pre { white-space: pre-wrap; overflow-wrap: anywhere; background: #f4f7f5; padding: .75rem; }
	a { color: #285046; } button { font: inherit; }
</style>
