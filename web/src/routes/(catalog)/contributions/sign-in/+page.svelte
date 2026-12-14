<script lang="ts">
	import type { PageProps } from './$types';
	let { data, form }: PageProps = $props();
	let contributing = $derived(data.next.startsWith('/contributions'));
</script>

<svelte:head><title>Account sign-in · LabelDiff</title></svelte:head>

{#if form?.key}
	<h1>Save your account key</h1>
	<div class="card">
		<p>Use this key to sign in again. It is shown once.</p>
		<label for="account-key">Your account key</label>
		<input id="account-key" type="text" value={form.key} readonly spellcheck="false" autocomplete="off" />
		<p class="subtle">Keep it in a password manager or another private place.</p>
		<!-- eslint-disable-next-line svelte/no-navigation-without-resolve -- The server validates the local account destination and its query. -->
		<a class="button" href={form.next}>Continue</a>
	</div>
{:else}
	<h1>{contributing ? 'Sign in to contribute' : 'Sign in to your account'}</h1>
	<p class="subtle">{contributing ? 'An account lets you send label details and check their review status.' : 'Sign in to save specifications, view past results, and watch products.'}</p>
	{#if form?.message}<p role="alert">{form.message}</p>{/if}
	<form method="POST" action="?/login" class="card stack">
		<input type="hidden" name="next" value={data.next} />
		<label for="key">Account key</label>
		<input id="key" type="password" name="account_key" autocomplete="current-password" required maxlength="64" />
		<button class="button">Sign in</button>
	</form>
	<form method="POST" action="?/register" class="card stack">
		<input type="hidden" name="next" value={data.next} />
		<p>Create an account with a private sign-in key.</p>
		<button class="button secondary">Create account</button>
	</form>
{/if}
