<script lang="ts">
	import { resolve } from '$app/paths';
	import type { PageProps } from './$types';

	let { data, form }: PageProps = $props();
	let label = $derived(data.label);
	let comparison = $derived(label.comparisons.find((entry) => entry.observation_id === data.compare));
	let comparisonQuery = $derived(data.compare ? `&compare=${encodeURIComponent(data.compare)}` : '');
	let hasIngredients = $derived(label.claims.some((claim) => claim.field === 'ingredients' && claim.observation_id === label.id));
	let hasNutrition = $derived(label.claims.some((claim) => claim.field.startsWith('nutrient:') && claim.observation_id === label.id));
	const panelNames = {
		front: 'Front', gtin: 'Barcode', ingredients: 'Ingredients', nutrition: 'Nutrition', pack_details: 'Pack details'
	};

	function fieldName(field: string) {
		return field.startsWith('nutrient:') ? field.split(':')[1].replaceAll('_', ' ') : field.replaceAll('_', ' ');
	}

	function panelFor(field: string) {
		return field.startsWith('nutrient:') ? 'nutrition' : field === 'ingredients' ? 'ingredients' : 'pack_details';
	}

	function formatValue(value: unknown): string {
		if (Array.isArray(value)) return value.length ? value.map(formatValue).join(', ') : 'Empty list';
		if (typeof value === 'string') return value;
		if (typeof value === 'number' || typeof value === 'boolean') return String(value);
		if (typeof value !== 'object' || value === null) return 'Unknown';
		if ('value' in value && 'unit' in value && 'basis' in value) {
			const basis = value.basis as { reference: string; preparation: string };
			return `${formatValue(value.value)} ${formatValue(value.unit)} · ${basis.reference.replaceAll('_', ' ')} · ${basis.preparation.replaceAll('_', ' ')}`;
		}
		if ('count' in value && 'each' in value) {
			const each = value.each as { amount: string; unit: string };
			return `${formatValue(value.count)} × ${each.amount} ${each.unit}`;
		}
		return JSON.stringify(value);
	}
</script>

<svelte:head><title>Label review · LabelDiff</title></svelte:head>
<main>
	<a href={resolve('/admin')}>Review inbox</a>
	<h1>Label review</h1>
	<p>{label.source} · {label.source_kind.replaceAll('_', ' ')} · {label.observed_on ?? label.observed_at ?? 'Observation date unknown'}</p>
	<p class="reference">{label.raw_record_ref}</p>
	{#if form?.message}<p role="status">{form.message}</p>{/if}
	{#if label.publication_hold}<p role="status">{label.publication_hold}</p>{/if}
	{#if label.contribution}
		<h2>Consumer submission</h2>
		{#if label.contribution.notes}<p class="ocr-text">{label.contribution.notes}</p>{/if}
		{#if label.contribution.reference_observation_id}
			<a href={resolve(`/admin/labels/[id]?compare=${label.contribution.reference_observation_id}`, { id: label.id })}>Compare with the reported label</a>
		{/if}
		<p>Label details are submitted for review. Attached photos are private.</p>
	{/if}
	{#if !hasIngredients || !hasNutrition}
		<p>This observation has no direct {!hasIngredients && !hasNutrition ? 'ingredient or nutrition' : !hasIngredients ? 'ingredient' : 'nutrition'} claim.</p>
	{/if}
	{#if label.partial_flag}
		<p><strong>Flagged for missing evidence</strong> · {label.partial_flag.reviewer} · {label.partial_flag.reason}</p>
	{/if}
	{#if label.decision}
		<p><strong>{label.decision.action === 'correct' ? 'Transcription corrected' : label.decision.action}</strong> · {label.decision.reviewer} · {label.decision.reason}</p>
		{#if label.decision.replaces_observation_id}
			<a href={resolve('/admin/labels/[id]', { id: label.decision.replaces_observation_id })}>Replaced observation</a>
		{/if}
	{/if}

	{#if label.comparisons.length}
		<form method="GET" class="compare">
			<label for="compare">Compare with a reviewed observation</label>
			<select id="compare" name="compare" value={data.compare ?? ''}>
				<option value="">Choose a version</option>
				{#each label.comparisons as prior (prior.observation_id)}
					<option value={prior.observation_id}>{prior.recorded_at} · {prior.version_id.slice(0, 8)}</option>
				{/each}
			</select>
			<button>Compare</button>
		</form>
	{/if}
	{#if data.compare}
		<p>{label.changed_fields?.length ? `Changed fields: ${label.changed_fields.join(', ')}` : 'No differences in normalized label values.'}</p>
	{/if}

	<h2>Label claims</h2>
	{#if label.claims.length}
		<div class="table-scroll">
			<table>
				<thead><tr><th scope="col">Field</th><th scope="col">Original claim</th><th scope="col">Normalized</th>
					{#if data.compare}<th scope="col">Reviewed value</th>{/if}<th scope="col">Evidence</th></tr></thead>
				<tbody>
					{#each label.claims as claim (claim.field)}
						<tr>
							<th scope="row">{fieldName(claim.field)}</th>
							<td>{formatValue(claim.raw)}</td>
							<td>{formatValue(claim.normalized)}</td>
							{#if data.compare}<td>{formatValue(claim.previous)}</td>{/if}
							<td>
								{#if claim.observation_id !== label.id}
									<a href={resolve('/admin/labels/[id]', { id: claim.observation_id })}>Inherited from earlier observation</a>
								{:else}
									{claim.record_ref}
									{#each (label.images ?? []).filter((image) => image.panel === panelFor(claim.field)) as image (image.id)}
										<div><a href={resolve('/admin/labels/[id]/images/[image]', { id: label.id, image: image.id })}>{panelNames[image.panel]} image</a></div>
									{/each}
								{/if}
								{#each claim.evidence as evidence (evidence.reference)}
									<div>{evidence.reference} · {evidence.rights}</div>
								{/each}
							</td>
						</tr>
					{/each}
					{#each label.previous_only ?? [] as claim (claim.field)}
						<tr><th scope="row">{fieldName(claim.field)}</th><td>Unknown</td><td>Unknown</td>
							<td>{formatValue(claim.value)}</td><td>Earlier observation</td></tr>
					{/each}
				</tbody>
			</table>
		</div>
	{:else}<p>No label claims recorded.</p>{/if}

	{#if !label.decision}
		<h2>Review decision</h2>
		<form method="POST" action={`?/decide${comparisonQuery}`} class="stack">
			<input type="hidden" name="previous" value={data.compare ?? ''} />
			<label for="reason">Reason</label>
			<textarea name="reason" id="reason" required maxlength="2048"></textarea>
			<div class="buttons">
				<button name="action" value="accept" disabled={!!label.publication_hold || !label.version_id}>Approve</button>
				<button name="action" value="reject">{label.contribution ? 'Close without publishing' : 'Reject'}</button>
				{#if !label.partial_flag}<button name="action" value="flag_partial">Flag missing evidence</button>{/if}
				<button name="action" value="correct" disabled={!!label.publication_hold || !comparison || comparison.version_id === label.version_id}>Record transcription correction</button>
			</div>
		</form>
	{/if}

	{#if label.ocr_candidates?.length}
		<h2>OCR evidence</h2>
		{#each label.ocr_candidates as extraction (extraction.ordinal)}
			<article>
				<h3>{fieldName(extraction.field)}</h3>
				<p>{extraction.field} · {extraction.engine}{extraction.confidence == null ? '' : ` · ${extraction.confidence}% OCR confidence`}</p>
				<p class="ocr-text">{extraction.raw_text || 'No text recognized'}</p>
				{#if extraction.ambiguous}<p>Ambiguous extraction. Inspect the crop before entering a value.</p>{/if}
				{#if extraction.edit_note}<p>Transcription edit · {extraction.edit_note}</p>{/if}
				<img loading="lazy" src={resolve('/admin/labels/[id]/ocr/[ordinal]', { id: label.id, ordinal: String(extraction.ordinal) })}
					alt={`Label crop for ${fieldName(extraction.field)}`} />
				<p>Image {extraction.image_id} · x {extraction.crop.x}, y {extraction.crop.y}, {extraction.crop.width} × {extraction.crop.height} px</p>
			</article>
		{/each}
	{/if}

	<h2>Label images</h2>
	<form method="POST" action={`?/upload${comparisonQuery}`} enctype="multipart/form-data" class="stack">
		<label for="panel">Label panel</label>
		<select id="panel" name="panel">
			{#each Object.entries(panelNames) as [panel, name] (panel)}<option value={panel}>{name}</option>{/each}
		</select>
		<label for="image">JPEG or PNG, up to 5 MiB</label>
		<input id="image" name="image" type="file" accept="image/jpeg,image/png" required />
		<div><button>Attach privately</button></div>
	</form>
	<ul class="images">
		{#each label.images ?? [] as image (image.id)}
			<li>
				<a href={resolve('/admin/labels/[id]/images/[image]', { id: label.id, image: image.id })}>{panelNames[image.panel]}</a>
				· {image.public ? 'Public preview available' : 'Private'}
				{#if image.publication_approved || image.publishable}
					<form method="POST" action={`?/publication${comparisonQuery}`} class="stack">
						<input type="hidden" name="image" value={image.id} />
						<label for={`rights-${image.id}`}>Document image rights and permission to publish the preview</label>
						<input name="reason" id={`rights-${image.id}`} maxlength="2048" required />
						<div class="buttons">
							{#if image.publishable && !image.publication_approved}<button name="approval" value="approve">Approve public preview</button>{/if}
							{#if image.publication_approved}<button name="approval" value="revoke">Revoke public preview</button>{/if}
						</div>
					</form>
				{/if}
			</li>
		{/each}
	</ul>
</main>

<style>
	main { max-width: 72rem; margin: 2rem auto; padding: 0 1.25rem; font-family: system-ui, sans-serif; }
	a { color: #285046; }
	h2 { margin-top: 2rem; font-size: 1.2rem; }
	.reference, td { overflow-wrap: anywhere; }
	.table-scroll { overflow-x: auto; }
	table { border-collapse: collapse; width: 100%; }
	th, td { padding: .65rem; border-block-end: 1px solid #ccd7d2; vertical-align: top; text-align: start; }
	thead { background: #f4f7f5; }
	.compare, .buttons { display: flex; flex-wrap: wrap; gap: .6rem; align-items: center; }
	.stack { display: grid; gap: .5rem; max-width: 43rem; }
	button, select, input, textarea { font: inherit; padding: .4rem; }
	textarea { min-height: 3.5rem; }
	.images { display: grid; gap: 1rem; }
	article { border-block-start: 1px solid #ccd7d2; padding-block: .6rem; }
	article img { display: block; max-width: 100%; height: auto; }
	.ocr-text { white-space: pre-wrap; overflow-wrap: anywhere; }
</style>
