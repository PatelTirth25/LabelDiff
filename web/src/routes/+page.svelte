<script lang="ts">
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();
</script>

<svelte:head>
	<title>LabelDiff</title>
</svelte:head>

<main>
	<h1>LabelDiff</h1>
	<p role="status" class:unavailable={data.apiStatus === 'unavailable'}>
		{#if data.apiStatus === 'ok'}
			Axum API is reachable.
		{:else}
			Axum API is unavailable. Check that the API is running and reload the page.
		{/if}
	</p>
</main>

<style>
	:global(body) {
		margin: 0;
		background: #f5f7f6;
		color: #182822;
		font-family: system-ui, sans-serif;
	}

	main {
		max-width: 36rem;
		margin-inline: auto;
		padding: clamp(2rem, 8vw, 5rem) 1.25rem;
	}

	h1 {
		margin: 0 0 1rem;
		font-size: clamp(2rem, 5vw, 3rem);
	}

	p {
		margin: 0;
		padding: 0.875rem 1rem;
		border-radius: 0.5rem;
		background: #e3f2e9;
		color: #21523a;
		line-height: 1.5;
	}

	p.unavailable {
		background: #faeae3;
		color: #742c18;
	}
</style>
