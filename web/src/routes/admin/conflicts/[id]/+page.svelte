<script lang="ts">
	import { resolve } from '$app/paths';
	import type { PageProps } from './$types';
	import type { components } from '../../../../lib/api.generated';
	let { data, form }: PageProps = $props();
	let conflict = $derived(data.conflict);
</script>

{#snippet facts(item: components['schemas']['IdentityFacts'])}
	<dl>
		<div><dt>Brand</dt><dd>{item.brand}</dd></div>
		<div><dt>Family</dt><dd>{item.family}</dd></div>
		<div><dt>Variant</dt><dd>{item.variant}</dd></div>
		<div><dt>Market</dt><dd>{item.market}</dd></div>
		<div><dt>Pack</dt><dd>{item.pack_count} × {item.each_amount} {item.each_unit}</dd></div>
	</dl>
{/snippet}

<svelte:head><title>Barcode conflict · LabelDiff</title></svelte:head>
<main>
	<a href={resolve('/admin')}>Review inbox</a>
	<h1>Barcode conflict</h1>
	<p><code>{conflict.gtin}</code> · {conflict.open ? 'Awaiting review' : 'Reviewed'}</p>
	{#if form?.message}<p role="status">{form.message}</p>{/if}
	<div class="comparison">
		<section><h2>Current mapping</h2>{#if conflict.current}{@render facts(conflict.current)}{:else}<p>Mapping unavailable.</p>{/if}</section>
		<section><h2>Submitted claim</h2>{@render facts(conflict.proposed)}<p>Source {conflict.source}</p></section>
	</div>
	{#if conflict.publication_hold}<p role="status">{conflict.publication_hold}</p>{/if}
	{#if conflict.open}
		<h2>Find a candidate</h2>
		<form method="GET" class="search"><label for="query">Brand or product name</label><input name="query" id="query" value={data.query} maxlength="256" /><button>Search</button></form>
		<form method="POST" class="decision">
			<fieldset><legend>Candidate trade item</legend>
				{#each conflict.candidates as item (item.id)}
					<label class="candidate"><input type="radio" name="target" value={item.id} disabled={!item.compatible || !!conflict.publication_hold} />
						<span>{item.brand} · {item.family} · {item.variant}<br />{item.pack_count} × {item.each_amount} {item.each_unit} · {item.compatible ? 'Compatible' : 'Identity differs'}</span>
					</label>
				{:else}<p>No candidates found.</p>{/each}
			</fieldset>
			<label for="reason">Decision reason</label><textarea name="reason" id="reason" required maxlength="2048"></textarea>
			<div class="buttons"><button name="action" value="dismiss">Keep items separate</button>
				<button name="action" value="reassign" disabled={!!conflict.publication_hold || !conflict.candidates.some((item) => item.compatible)}>Link barcode to candidate</button></div>
		</form>
	{:else if conflict.can_undo}
		<form method="POST" class="decision"><label for="reason">Reversal reason</label><textarea id="reason" name="reason" required maxlength="2048"></textarea><div><button name="action" value="undo">Undo barcode reassignment</button></div></form>
	{/if}
	<h2>Decision history</h2>
	{#if conflict.history.length}
		<ol>{#each conflict.history as entry (entry.id)}<li><strong>{entry.action}</strong> · {entry.reviewer} · <time datetime={entry.decided_at}>{entry.decided_at}</time><p>{entry.reason}</p>
			{#if entry.from_item && entry.to_item}<p class="mapping">{entry.from_item} → {entry.to_item}</p>{/if}
		</li>{/each}</ol>
	{:else}<p>Awaiting the first decision.</p>{/if}
</main>

<style>
	main { max-width: 65rem; margin: 2rem auto; padding: 0 1.25rem; font-family: system-ui, sans-serif; }
	a { color: #285046; } h2 { font-size: 1.15rem; }
	.comparison { display: grid; grid-template-columns: repeat(auto-fit, minmax(16rem, 1fr)); gap: 1rem; }
	section, fieldset { border: 1px solid #ccd7d2; border-radius: .35rem; padding: .8rem; }
	dl { display: grid; gap: .4rem; } dt { font-weight: 600; } dd { margin: 0; }
	.search, .buttons { display: flex; flex-wrap: wrap; align-items: center; gap: .65rem; }
	.decision { display: grid; gap: .65rem; margin-block: 1rem; }
	.candidate { display: flex; align-items: start; gap: .55rem; margin-block: .5rem; }
	input, button, textarea { font: inherit; padding: .45rem; } button { cursor: pointer; }
	.mapping { overflow-wrap: anywhere; }
</style>
