<script lang="ts">
	import { resolve } from '$app/paths';
	import { navigating, page } from '$app/state';
	import { categories } from '../../lib/catalog/categories';
	import type { LayoutProps } from './$types';

	let { data, children }: LayoutProps = $props();
</script>

<div class="catalog-shell">
	<a class="skip" href="#main-content">Skip to content</a>
	<header class="site-header">
		<div class="wrap header-inner">
			<a class="wordmark" href={resolve('/(catalog)')}><span class="mark" aria-hidden="true">L</span>LabelDiff<span class="wordmark-dot" aria-hidden="true">.</span></a>
			<nav aria-label="Main navigation">
				<a href={resolve('/(catalog)/search')} aria-current={page.route.id === '/(catalog)/search' ? 'page' : undefined}>Browse all</a>
				{#each categories as category (category.id)}
					{@const href = resolve('/(catalog)/category/[slug]', { slug: category.slug })}
					<a {href} aria-current={page.route.id === '/(catalog)/category/[slug]' && page.params.slug === category.slug ? 'page' : undefined}>{category.name}</a>
				{/each}
				<a href={resolve('/(catalog)/compare')} aria-current={page.route.id === '/(catalog)/compare' ? 'page' : undefined}>Compare</a>
				<a href={resolve('/(catalog)/scan')} aria-current={page.route.id === '/(catalog)/scan' ? 'page' : undefined}>Scan</a>
				<a href={resolve('/(catalog)/specs')} aria-current={page.route.id === '/(catalog)/specs' ? 'page' : undefined}>PurchaseSpec</a>
			</nav>
		</div>
		{#if navigating.to}<span class="progress" role="status"><span class="sr-only">Loading page</span></span>{/if}
	</header>
	<main id="main-content" tabindex="-1">
		{@render children()}
	</main>
	<footer>
		<div class="wrap footer-inner">
			<a href={resolve('/(catalog)')} class="footer-name">LabelDiff</a>
			<a href={resolve('/(catalog)/contributions')}>My contributions</a>
			<a href={resolve('/(catalog)/watchlist')}>Watchlist</a>
			<a href={resolve('/(catalog)/notifications')}>Notifications</a>
		{#if data.reviewerAvailable}<a href={resolve('/admin')}>Reviewer sign-in</a>{/if}
		</div>
	</footer>
</div>

<style>
	.catalog-shell {
		--paper: #f8f7f2;
		--ink: #142c24;
		--green: #194d3a;
		--muted: #4e6158;
		--edge: #daddd2;
		--pale: #e6eee4;
		--display: Georgia, 'Times New Roman', serif;
		min-height: 100dvh;
		display: flex;
		flex-direction: column;
		background: var(--paper);
		color: var(--ink);
		font-family: system-ui, sans-serif;
	}
	.catalog-shell :global(*) { box-sizing: border-box; }
	.catalog-shell :global(.wrap) { width: min(76rem, calc(100% - clamp(2rem, 8vw, 7rem))); margin-inline: auto; }
	.catalog-shell :global(.sr-only) { position: absolute; width: 1px; height: 1px; margin: -1px; padding: 0; overflow: hidden; clip-path: inset(50%); white-space: nowrap; }
	.catalog-shell :global(:focus-visible) { outline: 3px solid #9a4b23; outline-offset: 4px; }
	.catalog-shell :global(a) { color: var(--green); }
	.catalog-shell :global(.button) {
		border: 1px solid var(--green); border-radius: .45rem; min-height: 2.75rem;
		padding: .62rem 1rem; font: inherit; font-weight: 650; text-decoration: none;
		color: white; background: var(--green); cursor: pointer; display: inline-flex; align-items: center; justify-content: center;
	}
	.catalog-shell :global(.button:hover) { background: #113729; }
	.catalog-shell :global(.button.secondary) { background: transparent; color: var(--green); }
	.catalog-shell :global(.button.secondary:hover) { background: var(--pale); }
	.catalog-shell :global(.section-title) { font: 500 clamp(1.85rem, 4vw, 2.75rem)/1.08 var(--display); letter-spacing: -.045em; margin: 0; }
	.skip { position: absolute; top: .5rem; left: .5rem; z-index: 5; transform: translateY(-160%); background: white; padding: .65rem; }
	.skip:focus { transform: translateY(0); }
	main { flex: 1; }
	.site-header { position: relative; border-bottom: 1px solid var(--edge); background: #fbfaf6; }
	.header-inner { display: flex; gap: 1.25rem 3.5rem; flex-wrap: wrap; align-items: center; min-height: 4.35rem; padding-block: .7rem; }
	.wordmark { display: inline-flex; align-items: center; font-size: 1.32rem; font-weight: 760; letter-spacing: -.07em; text-decoration: none; color: var(--ink); }
	.mark { display: inline-grid; place-items: center; background: var(--green); color: #fff6de; width: 2rem; height: 2rem; border-radius: .55rem; transform: rotate(-6deg); font: italic 1.4rem/1 var(--display); margin-right: .62rem; }
	.wordmark-dot { color: #91491f; }
	nav { display: flex; align-items: center; flex-wrap: wrap; gap: .15rem clamp(.6rem, 3vw, 1.9rem); }
	nav a { font-size: .9rem; font-weight: 600; text-decoration: none; padding: .55rem 0; color: var(--muted); }
	nav a:hover, nav a[aria-current] { color: var(--green); text-decoration: underline; text-underline-offset: .34em; }
	footer { border-top: 1px solid var(--edge); margin-top: clamp(2.5rem, 5vw, 4.75rem); }
	.footer-inner { display: flex; justify-content: space-between; flex-wrap: wrap; gap: 1rem; padding-block: 1.45rem; font-size: .88rem; }
	.footer-name { font-weight: 750; text-decoration: none; }
	.progress { position: absolute; inset: auto 0 0; height: 2px; background: #b16438; }
	@media (max-width: 40rem) { .header-inner { gap: .24rem 1rem; } nav { column-gap: 1rem; } nav a { font-size: .84rem; } }
</style>
