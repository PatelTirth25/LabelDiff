<script lang="ts">
	import { resolve } from '$app/paths';
	import { categories, type Category } from './categories';

	let { query = '', category, filters = false }: { query?: string; category?: Category; filters?: boolean } = $props();
</script>

<form method="GET" action={resolve('/(catalog)/search')} role="search" aria-label="Catalog search">
	<div class="input-group">
		<label class="sr-only" for="catalog-query">Product name</label>
		<span class="search-mark" aria-hidden="true"></span>
		<input type="search" name="q" id="catalog-query" maxlength="256" value={query} placeholder="Search by brand or product" />
	</div>
	{#if filters}
		<label class="sr-only" for="catalog-category">Category</label>
		<select name="category" id="catalog-category" value={category ?? ''}>
			<option value="">All categories</option>
			{#each categories as option (option.id)}
				<option value={option.id}>{option.name}</option>
			{/each}
		</select>
	{:else if category}
		<input type="hidden" name="category" value={category} />
	{/if}
	<button class="button">Search</button>
</form>

<style>
	form { display: flex; gap: .48rem; flex-wrap: wrap; }
	.input-group { position: relative; flex: 1 1 12rem; }
	input[type='search'], select {
		border: 1px solid #becbbd; border-radius: .45rem; background: #fff;
		color: var(--ink); font: inherit; min-height: 2.95rem;
	}
	input[type='search'] { width: 100%; padding: .65rem .7rem .65rem 2.35rem; }
	input::placeholder { color: #53655b; }
	select { padding: .55rem 2rem .55rem .65rem; }
	.search-mark { position: absolute; pointer-events: none; width: .74rem; height: .74rem; top: 1.01rem; left: .88rem; border: 1.8px solid var(--green); border-radius: 50%; }
	.search-mark::after { content: ''; position: absolute; width: .37rem; height: 1.7px; background: var(--green); transform: rotate(45deg); top: .62rem; left: .47rem; }
	@media (max-width: 28rem) {
		form:has(select) .input-group { flex-basis: 100%; }
		select { flex: 1; }
	}
</style>
