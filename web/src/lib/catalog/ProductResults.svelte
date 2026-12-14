<script lang="ts">
	import { resolve } from '$app/paths';
	import ProductCard from './ProductCard.svelte';
	import type { Category, Product } from './categories';
	let { products, cursor, query, category, continued, categoryPage = false }: {
		products: Product[]; cursor?: string | null; query: string; category?: Category; continued: boolean; categoryPage?: boolean;
	} = $props();
</script>

{#if products.length}
	<p class="count" aria-live="polite">{products.length} {products.length === 1 ? 'product' : 'products'} on this page</p>
	<div class="results">
		{#each products as product (product.id)}<ProductCard {product} />{/each}
	</div>
{:else}
	<section class="empty" aria-labelledby="empty-title">
		<h2 id="empty-title">{query ? 'No matching products' : continued ? 'No more products' : 'No published products yet'}</h2>
		<p>{query ? 'Try another brand or a shorter product name.' : continued ? 'Go back to the first page to see the available products.' : 'Products appear here after their label evidence is reviewed and published.'}</p>
		{#if query || category}
			<a class="button secondary" href={resolve('/(catalog)/search')}>Browse all products</a>
		{/if}
	</section>
{/if}

{#if continued || cursor}
	<nav class="pagination" aria-label="Result pages">
		<form method="GET">
			{#if query}<input type="hidden" name="q" value={query} />{/if}
			{#if category && !categoryPage}<input type="hidden" name="category" value={category} />{/if}
			{#if continued}<button class="button secondary">First page</button>{/if}
			{#if cursor}<button class="button" name="cursor" value={cursor}>Next page →</button>{/if}
		</form>
	</nav>
{/if}

<style>
	.count { color: var(--muted); font-size: .9rem; margin: 1.4rem 0 .65rem; }
	.results { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(100%, 16rem), 1fr)); gap: 1rem; }
	.empty { margin-top: 1.55rem; border: 1px solid var(--edge); border-radius: .85rem; background: #fffdf8; padding: clamp(1.25rem, 4vw, 2rem); }
	.empty h2 { margin: 0; font: 500 1.5rem/1.2 var(--display); }
	.empty p { color: var(--muted); max-width: 43ch; line-height: 1.55; }
	.pagination form { display: flex; gap: .6rem; margin-top: 1.45rem; }
</style>
