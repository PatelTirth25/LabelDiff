<script lang="ts">
	let { title, description, canonical }: { title: string; description: string; canonical: string } = $props();
</script>

<svelte:head>
	<title>{title}</title>
	<meta name="description" content={description} />
	<link rel="canonical" href={canonical} />
</svelte:head>
