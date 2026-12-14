<script lang="ts">
	import { resolve } from '$app/paths';
	import { categories } from '../../lib/catalog/categories';
	import PageMeta from '../../lib/catalog/PageMeta.svelte';
	import ProductCard from '../../lib/catalog/ProductCard.svelte';
	import SearchForm from '../../lib/catalog/SearchForm.svelte';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();
</script>

<PageMeta title="LabelDiff · Explore food labels" description="Look up ingredients, nutrition and sources for packaged foods in India." canonical={data.canonical} />

<div class="wrap home">
	<section class="hero" aria-labelledby="home-title">
		<div class="hero-copy">
			<h1 id="home-title">Know what’s<br />on the label<span>.</span></h1>
			<p>Find ingredients, nutrition and evidence for packaged foods in India.</p>
			<SearchForm />
		</div>
		<div class="hero-image">
			<img src="/catalog/hero.webp" srcset="/catalog/hero-small.webp 700w, /catalog/hero.webp 1200w"
				sizes="(max-width: 768px) 92vw, min(46vw, 38rem)" alt="" fetchpriority="high" width="1200" height="900" />
		</div>
	</section>
	<section class="categories" aria-labelledby="categories-title">
		<div class="section-heading">
			<h2 class="section-title" id="categories-title">Browse by category</h2>
			<a href={resolve('/(catalog)/search')}>View all products <span aria-hidden="true">↗</span></a>
		</div>
		<div class="category-grid">
			{#each categories as category (category.id)}
				<a class="category-card" href={resolve('/(catalog)/category/[slug]', { slug: category.slug })}>
					<img src={category.image} alt="" width="800" height="533" decoding="async" />
					<div><h3>{category.name}</h3><span aria-hidden="true">↗</span></div>
				</a>
			{/each}
		</div>
	</section>
	<section class="catalog" aria-labelledby="catalog-title">
		<h2 class="section-title" id="catalog-title">From the catalog</h2>
		{#if data.unavailable}
			<p role="status">The catalog is temporarily unavailable. <a href={resolve('/(catalog)/search')}>Try browsing again</a>.</p>
		{:else if !data.products.length}
			<p>Products appear here after their label evidence is reviewed and published.</p>
		{:else}
			<div class="published">
				{#each data.products as product (product.id)}<ProductCard {product} />{/each}
			</div>
		{/if}
	</section>
</div>

<style>
	.home { padding-top: clamp(1.35rem, 4vw, 3.3rem); }
	.hero { display: grid; grid-template-columns: .9fr 1fr; gap: clamp(1.1rem, 4vw, 4.05rem); align-items: center; }
	.hero-copy { padding: clamp(.35rem, 2vw, 1.35rem) 0; }
	h1 { font: 500 clamp(3.15rem, 6.6vw, 6.4rem)/.96 var(--display); letter-spacing: -.073em; margin: 0; }
	h1 span { color: #a85730; }
	.hero-copy p { color: var(--muted); max-width: 31ch; font-size: clamp(1rem, 1.6vw, 1.16rem); line-height: 1.6; margin: 1.35rem 0 1.6rem; }
	.hero-image { background: #dfe9d9; overflow: hidden; border-radius: 1rem; aspect-ratio: 1.5; }
	.hero-image img { display: block; width: 100%; height: 100%; object-fit: cover; }
	.categories, .catalog { margin-top: clamp(2rem, 5vw, 4.4rem); }
	.section-heading { display: flex; align-items: end; justify-content: space-between; column-gap: 1rem; row-gap: .45rem; flex-wrap: wrap; margin-bottom: 1rem; }
	.section-heading a { text-underline-offset: .23em; font-size: .9rem; font-weight: 640; }
	.category-grid { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: clamp(.75rem, 2vw, 1.25rem); }
	.category-card { display: block; border-radius: .8rem; overflow: hidden; background: #fffdf8; color: var(--ink); border: 1px solid var(--edge); text-decoration: none; }
	.category-card:hover { border-color: var(--green); }
	.category-card img { display: block; width: 100%; aspect-ratio: 2.95; height: auto; object-fit: cover; }
	.category-card div { display: flex; align-items: center; justify-content: space-between; padding: .8rem 1.05rem; }
	h3 { font: 500 clamp(1.2rem, 2.5vw, 1.55rem)/1.2 var(--display); letter-spacing: -.035em; margin: 0; }
	.category-card span { color: var(--green); font-size: 1.25rem; }
	.catalog p { color: var(--muted); }
	.published { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(100%, 15rem), 1fr)); gap: 1rem; margin-top: 1rem; }
	@media (max-width: 48rem) {
		.hero { grid-template-columns: 1fr; }
		.hero-copy { max-width: 33rem; }
		.hero-image { aspect-ratio: 1.75; }
		.category-card img { aspect-ratio: 1.6; }
		.category-card div { padding: .65rem .72rem; }
	}
</style>
