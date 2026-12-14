<script lang="ts">
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
</script>

<svelte:head><title>{page.status === 404 ? 'Page unavailable' : 'Catalog request interrupted'} · LabelDiff</title></svelte:head>
<section class="wrap">
	<h1 class="section-title">{page.status === 404 ? 'Page unavailable' : 'Couldn’t open this page'}</h1>
	<p>{page.error?.message}</p>
	<div>
		{#if page.status === 503}<form method="GET"><button class="button">Try again</button></form>{/if}
		<a class="button secondary" href={resolve('/(catalog)/search')}>Browse the catalog</a>
	</div>
</section>

<style>
	section { padding-block: clamp(2.75rem, 9vw, 6rem); }
	div { display: flex; flex-wrap: wrap; gap: .65rem; }
	p { color: var(--muted); }
</style>
