<script lang="ts">
	import { resolve } from '$app/paths';
	import { explanation, outcome } from '../../../lib/catalog/spec-display';
	import type { PageProps } from './$types';

	let { data, form }: PageProps = $props();
	const date = new Intl.DateTimeFormat('en-IN', { dateStyle: 'medium', timeZone: 'Asia/Kolkata' });
	const time = new Intl.DateTimeFormat('en-IN', { dateStyle: 'medium', timeStyle: 'short', timeZone: 'Asia/Kolkata' });
	const titles: Record<string, string> = {
		match_gained: 'New match',
		match_lost: 'Match lost',
		became_unknown: 'Match status is now unknown',
		became_mismatch: 'Reviewed evidence shows a mismatch',
		price_crossed: 'Observed price crossed your budget',
		evidence_corrected: 'Evidence corrected',
		evidence_retracted: 'Evidence withdrawn'
	};

	function resultLabel(state: string) {
		if (state === 'match' || state === 'mismatch' || state === 'unknown') return outcome[state];
		return '';
	}
</script>

<svelte:head>
	<title>Notifications · LabelDiff</title>
	<meta name="robots" content="noindex" />
</svelte:head>

<div class="wrap page">
	<header>
		<h1>Notifications</h1>
		<a href={resolve('/(catalog)/watchlist')}>Open watchlist</a>
	</header>
	{#if form?.message}<p class="error" role="alert">{form.message}</p>{/if}
	{#if data.digest?.delivery_configured || data.digest?.enabled}
		<details class="digest">
			<summary>Email digest {data.digest.enabled ? '· On' : '· Off'}</summary>
			{#if data.digest.enabled}
				<p>A daily email goes to {data.digest.email} when there are new notifications.</p>
				<form method="POST">
					<button class="button secondary" name="intent" value="digest">Turn off email digest</button>
				</form>
			{:else}
				<form method="POST">
					<label for="digest-email">Email address</label>
					<input id="digest-email" name="email" type="email" autocomplete="email" maxlength="254" required />
					<input type="hidden" name="enabled" value="yes" />
					<button class="button secondary" name="intent" value="digest">Turn on email digest</button>
				</form>
			{/if}
		</details>
	{/if}
	{#if data.inbox.items.length}
		<ul class="inbox">
			{#each data.inbox.items as item (item.id)}
				<li class:unread={!item.read_at}>
					<div class="entry-header">
						<h2>{titles[item.kind] ?? 'Saved spec updated'}</h2>
						<time datetime={item.created_at}>{time.format(new Date(item.created_at))} IST</time>
					</div>
					<p><strong>{item.product_name ?? 'Product unavailable'}</strong> · {item.spec_name}</p>
					{#if item.state}
						<p>{item.previous_state && item.previous_state !== item.state ? `${resultLabel(item.previous_state)} → ` : ''}{resultLabel(item.state)}</p>
					{/if}
					{#if item.reason && Object.hasOwn(explanation, item.reason)}
						<p>{explanation[item.reason as keyof typeof explanation]}</p>
					{/if}
					{#if item.kind === 'evidence_retracted'}<p>The evidence for this result is no longer available.</p>{/if}
					{#if item.price_crossing}
						<p>The observed unit price moved {item.price_crossing === 'within_budget' ? 'within' : 'above'} your budget.</p>
					{/if}
					{#if item.observed_on}
						<p class="muted">Evidence observed <time datetime={item.observed_on}>{date.format(new Date(item.observed_on))}</time></p>
					{/if}
					<div class="entry-actions">
						{#if item.evaluation_id}
							<a href={resolve(`/(catalog)/specs/[id]?version=${item.spec_version_id}&evaluation=${item.evaluation_id}#saved-results`, { id: item.spec_id })}>View evaluation evidence</a>
						{/if}
						{#if !item.read_at}
							<form method="POST">
								<input type="hidden" name="id" value={item.id} />
								<button class="button secondary">Mark as read</button>
							</form>
						{:else}
							<span class="muted">Read</span>
						{/if}
					</div>
				</li>
			{/each}
		</ul>
	{:else}
		<p>No notifications on this page.</p>
	{/if}
	<nav aria-label="Notification pages">
		{#if data.cursor}<a href={resolve('/(catalog)/notifications')}>Latest notifications</a>{/if}
		{#if data.inbox.next_cursor}
			<a href={resolve(`/(catalog)/notifications?cursor=${encodeURIComponent(data.inbox.next_cursor)}`)}>Older notifications</a>
		{/if}
	</nav>
</div>

<style>
	.page { max-width: 56rem; padding-block: clamp(2rem, 6vw, 4rem); }
	header, .entry-header, .entry-actions, nav { display: flex; flex-wrap: wrap; align-items: baseline; gap: .75rem 1.25rem; }
	header, .entry-header { justify-content: space-between; }
	h1 { margin: 0 0 1rem; font: 500 clamp(2.3rem, 6vw, 3.6rem)/1.1 var(--display); letter-spacing: -.045em; }
	h2 { margin: 0; font: 500 1.45rem/1.25 var(--display); }
	.inbox { list-style: none; margin: 1.3rem 0; padding: 0; display: grid; gap: .85rem; }
	li { padding: 1rem 1.15rem; border: 1px solid var(--edge); border-radius: .65rem; background: white; }
	li.unread { border-inline-start: .25rem solid var(--green); padding-inline-start: calc(1.15rem - .25rem + 1px); }
	li p { margin: .55rem 0; }
	.muted, .entry-header time { color: var(--muted); font-size: .9rem; }
	.entry-actions { margin-top: .85rem; }
	.error { color: #8e331a; }
	.digest { margin-block: 1rem; border-bottom: 1px solid var(--edge); padding-bottom: .8rem; }
	.digest summary { cursor: pointer; }
	.digest form { display: flex; flex-wrap: wrap; gap: .6rem; align-items: center; margin-top: .75rem; }
	.digest input[type="email"] { padding: .55rem; font: inherit; border: 1px solid var(--edge); border-radius: .4rem; }
</style>
