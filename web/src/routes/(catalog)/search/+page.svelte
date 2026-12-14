<script lang="ts">
	import PageMeta from '../../../lib/catalog/PageMeta.svelte';
	import SearchForm from '../../../lib/catalog/SearchForm.svelte';
	import ProductResults from '../../../lib/catalog/ProductResults.svelte';
	import type { PageProps } from './$types';
	let { data }: PageProps = $props();
</script>

<PageMeta title="Search products · LabelDiff" description="Search the published catalog by brand, product name or category." canonical={data.canonical} />

<section class="wrap listing">
	<h1>Search products</h1>
	<SearchForm query={data.query} category={data.category} filters />
	<ProductResults products={data.products} cursor={data.next_cursor} query={data.query} category={data.category} continued={data.continued} />
</section>

<style>
	.listing { padding-block: clamp(2rem, 6vw, 4.15rem) 0; }
	h1 { margin: 0 0 1.2rem; font: 500 clamp(2.5rem, 6vw, 4.4rem)/1.05 var(--display); letter-spacing: -.055em; }
</style>
