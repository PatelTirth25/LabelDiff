<script lang="ts">
	import { resolve } from '$app/paths';
	import type { LayoutProps } from './$types';
	let { children }: LayoutProps = $props();
</script>

<svelte:head><meta name="robots" content="noindex" /></svelte:head>

<div class="wrap account-page">
	<nav aria-label="Contributions"><a href={resolve('/(catalog)/contributions')}>My contributions</a></nav>
	{@render children()}
</div>

<style>
	.account-page { max-width: 49rem; padding-top: clamp(1.55rem, 5vw, 3rem); }
	nav { font-size: .9rem; }
	.account-page :global(h1) { margin: .75rem 0 .6rem; font: 500 clamp(2.4rem, 6vw, 4.35rem)/1 var(--display); letter-spacing: -.05em; }
	.account-page :global(.subtle) { color: var(--muted); line-height: 1.5; }
	.account-page :global(.card) { margin: 1rem 0; border: 1px solid var(--edge); border-radius: .8rem; background: #fffdf8; padding: clamp(.8rem, 3vw, 1.3rem); }
	.account-page :global(.stack) { display: grid; gap: .55rem; justify-items: start; }
	.account-page :global(.stack label) { font-size: .94rem; font-weight: 650; }
	.account-page :global(input:not([type='checkbox'])), .account-page :global(textarea), .account-page :global(select) {
		min-height: 2.75rem; width: 100%; border: 1px solid var(--edge); border-radius: .45rem; padding: .5rem .6rem;
		font: inherit; color: var(--ink); background: white;
	}
	.account-page :global(p) { overflow-wrap: anywhere; }
	.account-page :global(.actions) { display: flex; flex-wrap: wrap; gap: .6rem; align-items: center; }
</style>
