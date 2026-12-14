<script lang="ts">
	import { resolve } from '$app/paths';
	import type { PageProps } from './$types';
	let { form }: PageProps = $props();
</script>

<svelte:head><title>Reviewer sign-in · LabelDiff</title></svelte:head>
<main>
	<a href={resolve('/(catalog)')}>LabelDiff</a>
	<h1>Reviewer sign-in</h1>
	<form method="POST">
		<label for="token">Reviewer token</label>
		<input id="token" name="token" type="password" autocomplete="current-password" required maxlength="256" />
		<button type="submit">Sign in</button>
	</form>
	{#if form?.message}<p role="alert">{form.message}</p>{/if}
</main>

<style>
	main { max-width: 27rem; margin: 4rem auto; padding: 0 1.25rem; font-family: system-ui, sans-serif; }
	a { color: #285046; } form { display: grid; gap: .75rem; }
	input, button { font: inherit; padding: .65rem; } button { background: #21483e; color: white; border: 0; border-radius: .35rem; }
</style>
