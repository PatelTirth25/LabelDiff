<script lang="ts">
	import { resolve } from '$app/paths';
	import type { PageProps } from './$types';

	let { data, form }: PageProps = $props();
</script>

<svelte:head>
	<title>Unsubscribe from the email digest · LabelDiff</title>
	<meta name="robots" content="noindex" />
</svelte:head>

<div class="wrap page">
	<h1>Unsubscribe from the email digest</h1>
	{#if form?.done}
		<p>Your unsubscribe request was processed.</p>
	{:else if data.token}
		<form method="POST">
			<input type="hidden" name="token" value={data.token} />
			<button class="button">Turn off email digest</button>
		</form>
	{:else}
		<p>Open the unsubscribe link from your email or manage the digest from Notifications.</p>
	{/if}
	{#if form?.message}<p role="alert">{form.message}</p>{/if}
	<p><a href={resolve('/(catalog)/notifications')}>Notifications</a></p>
</div>

<style>
	.page { padding-block: 2.5rem; }
	h1 { font: 500 clamp(2rem, 6vw, 3.35rem)/1.08 var(--display); }
</style>
