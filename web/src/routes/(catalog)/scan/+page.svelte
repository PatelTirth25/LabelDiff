<script lang="ts">
	import { onDestroy } from 'svelte';
	import { resolve } from '$app/paths';
	import PageMeta from '../../../lib/catalog/PageMeta.svelte';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();
	let form: HTMLFormElement;
	let input: HTMLInputElement;
	let video = $state<HTMLVideoElement>();
	let status = $state('');
	let scanning = $state(false);
	let attempt = 0;
	let stream: MediaStream | undefined;
	let stopDecoder: (() => void) | undefined;
	const issues = {
		invalid: 'Enter an 8-, 12-, 13-, or 14-digit barcode with a valid check digit.',
		missing: 'No reviewed product matches this barcode.',
		review: 'This barcode is under review. Try searching by product name.',
		unavailable: 'Barcode lookup is temporarily unavailable. Try again in a moment.'
	};

	function stop() {
		attempt += 1;
		stopDecoder?.();
		stopDecoder = undefined;
		stream?.getTracks().forEach((track) => track.stop());
		stream = undefined;
		scanning = false;
	}

	function fallback(message: string) {
		stop();
		status = message;
		input.focus();
	}

	async function start() {
		if (!window.isSecureContext) {
			fallback('Camera scanning needs HTTPS or localhost. Enter the barcode below.');
			return;
		}
		if (!navigator.mediaDevices?.getUserMedia) {
			fallback('Camera unavailable. Enter the barcode below.');
			return;
		}

		const current = ++attempt;
		scanning = true;
		status = 'Waiting for camera access…';
		try {
			const { readRetailBarcode } = await import('../../../lib/catalog/barcode-reader');
			if (current !== attempt) return;
			const camera = await navigator.mediaDevices.getUserMedia({
				audio: false, video: { facingMode: { ideal: 'environment' } }
			});
			if (current !== attempt) {
				camera.getTracks().forEach((track) => track.stop());
				return;
			}
			stream = camera;
			if (!video) {
				fallback('Camera unavailable. Enter the barcode below.');
				return;
			}
			status = 'Align the barcode inside the camera view.';
			const controls = await readRetailBarcode(camera, video, (code, stopReading) => {
				if (current !== attempt) return;
				stopDecoder ??= stopReading;
				stop();
				status = 'Looking up the barcode…';
				input.value = code;
				form.requestSubmit();
			});
			if (current === attempt) stopDecoder = () => controls.stop();
			else controls.stop();
		} catch (error) {
			if (current !== attempt) return;
			const denied = error instanceof DOMException && error.name === 'NotAllowedError';
			fallback(denied ? 'Camera access was denied. Enter the barcode below.' : 'Camera unavailable. Enter the barcode below.');
		}
	}

	function cancel() {
		fallback('Camera stopped. You can enter the barcode below.');
	}

	onDestroy(stop);
</script>

<svelte:window onpagehide={stop} />
<PageMeta title="Scan a barcode · LabelDiff" description="Find a reviewed product using its package barcode." canonical={data.canonical} />

<div class="wrap page">
	<h1>Scan a barcode</h1>
	<p>Use your camera or enter the digits printed under the barcode.</p>

	<section aria-label="Camera scanner">
		{#if scanning}
			<button type="button" class="button secondary" onclick={cancel}>Stop camera</button>
		{:else}
			<button type="button" class="button" onclick={start}>Start camera</button>
		{/if}
		{#if scanning}
			<video aria-label="Camera preview" bind:this={video} muted playsinline></video>
		{/if}
		<div role="status">{status}</div>
	</section>

	<form method="GET" bind:this={form} onsubmit={stop}>
		<label for="gtin">Barcode digits</label>
		<div class="entry">
			<input id="gtin" name="gtin" bind:this={input} type="text" inputmode="numeric" autocomplete="off"
				required maxlength="14" value={data.gtin} aria-invalid={data.issue === 'invalid' ? 'true' : undefined}
				aria-describedby={data.issue ? 'barcode-result' : undefined} />
			<button class="button">Look up</button>
		</div>
		{#if data.issue}
			<p id="barcode-result" role="status">{issues[data.issue]}</p>
		{/if}
	</form>

	<a href={resolve('/(catalog)/search')}>Search by product name</a>
</div>

<style>
	.page { max-width: 42rem; padding-top: clamp(1.7rem, 5vw, 3.3rem); }
	h1 { margin: 0; font: 500 clamp(2.7rem, 6vw, 4.6rem)/1 var(--display); letter-spacing: -.055em; }
	p, [role='status'] { color: var(--muted); }
	section, form { background: #fffdf8; border: 1px solid var(--edge); border-radius: .8rem; margin: 1.1rem 0; padding: clamp(.8rem, 3vw, 1.2rem); }
	[role='status']:not(:empty) { margin-top: .6rem; }
	video { width: 100%; max-height: 60dvh; background: var(--ink); border-radius: .45rem; margin-top: .75rem; }
	label { display: block; font-size: .9rem; font-weight: 650; margin-bottom: .35rem; }
	.entry { display: flex; flex-wrap: wrap; gap: .55rem; }
	input { flex: 1 1 11rem; min-width: 0; min-height: 2.75rem; border: 1px solid var(--edge); border-radius: .45rem; padding: .55rem .7rem; font: inherit; color: var(--ink); }
	form p { margin-bottom: 0; }
</style>
