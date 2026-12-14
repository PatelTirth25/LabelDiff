<script lang="ts">
	import { resolve } from '$app/paths';
	import PageMeta from '../../../../lib/catalog/PageMeta.svelte';
	import SearchForm from '../../../../lib/catalog/SearchForm.svelte';
	import ProductResults from '../../../../lib/catalog/ProductResults.svelte';
	import type { PageProps } from './$types';
	let { data }: PageProps = $props();
</script>

<PageMeta title={`${data.heading} · LabelDiff`} description={`Browse published labels for ${data.heading.toLowerCase()} in India.`} canonical={data.canonical} />

<section class="wrap listing">
	<a class="back" href={resolve('/(catalog)/search')}>← All products</a>
	<div class="category-intro">
		<div>
			<h1>{data.heading}</h1>
			<SearchForm query={data.query} category={data.category} />
		</div>
		<img src={data.image} width="800" height="533" alt="" />
	</div>
	<ProductResults products={data.products} cursor={data.next_cursor} query={data.query} category={data.category} continued={data.continued} categoryPage />
</section>

<style>
	.listing { padding-top: clamp(1.65rem, 5vw, 3.1rem); }
	.back { font-size: .9rem; text-underline-offset: .2em; }
	.category-intro { margin-top: .95rem; display: grid; grid-template-columns: 1.2fr 1fr; gap: 1.35rem 3.25rem; align-items: center; }
	.category-intro img { width: 100%; height: auto; aspect-ratio: 2.75; object-fit: cover; border-radius: .8rem; }
	h1 { margin: 0 0 1.15rem; font: 500 clamp(2.65rem, 6vw, 4.65rem)/1.05 var(--display); letter-spacing: -.055em; }
	@media (max-width: 43rem) { .category-intro { grid-template-columns: 1fr; } }
</style>
