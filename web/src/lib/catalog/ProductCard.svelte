<script lang="ts">
	import { resolve } from '$app/paths';
	import { packLabel, type Product } from './categories';
	let { product }: { product: Product } = $props();
</script>

<article>
	<div class="entry">
		<span class="evidence">{product.reviewed_label ? 'Reviewed label' : 'Imported source record'}</span>
		<p class="brand">{product.brand}</p>
		<h3><a href={resolve('/(catalog)/products/[id]', { id: product.id })}>{product.family} · {product.variant}</a></h3>
		<p class="pack">{packLabel(product)}{product.ambiguous ? ' · Multiple label versions' : ''}</p>
	</div>
	<span class="arrow" aria-hidden="true">↗</span>
</article>

<style>
	article { position: relative; min-width: 0; background: #fffdf8; border: 1px solid var(--edge); border-radius: .85rem; padding: 1.25rem 2.55rem 1.25rem 1.25rem; }
	article:has(a:hover) { border-color: var(--green); }
	.evidence { display: inline-block; font-size: .75rem; font-weight: 650; color: var(--green); background: var(--pale); border-radius: 100px; padding: .28rem .59rem; }
	.brand { color: var(--muted); font-size: .82rem; font-weight: 600; margin: .9rem 0 .2rem; }
	h3 { font: 500 1.35rem/1.15 var(--display); letter-spacing: -.025em; margin: 0; overflow-wrap: anywhere; }
	h3 a { color: var(--ink); text-decoration: none; }
	h3 a:hover { text-decoration: underline; }
	h3 a::after { content: ''; position: absolute; inset: 0; }
	.pack { color: var(--muted); margin: .6rem 0 0; font-size: .86rem; }
	.arrow { position: absolute; top: 1rem; right: 1rem; color: var(--green); font-size: 1.25rem; }
</style>
