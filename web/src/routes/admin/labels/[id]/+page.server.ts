import { error, fail } from '@sveltejs/kit';
import type { components } from '../../../../lib/api.generated';
import { assertSameOrigin, fetchReviewImage, isUuid, requireSession, reviewClient, reviewResponse } from '../../../../lib/server/reviewer';
import type { Actions, PageServerLoad } from './$types';

const maxImageBytes = 5 * 1024 * 1024;
const panels = ['front', 'gtin', 'ingredients', 'nutrition', 'pack_details'] as const;

export const load: PageServerLoad = async (event) => {
	event.setHeaders({ 'cache-control': 'private, no-store' });
	requireSession(event);
	const compare = event.url.searchParams.get('compare') || undefined;
	const result = await reviewClient(event).GET('/admin/v1/label-reviews/{id}', {
		params: { path: { id: event.params.id }, query: { compare } }
	}).catch(() => null);
	if (!result) error(503, 'Reviewer service unavailable');
	reviewResponse(event, result.response.status);
	if (!result.data) error(503, 'Label review unavailable');
	return { label: result.data, compare };
};

function validReason(value: FormDataEntryValue | null): value is string {
	return typeof value === 'string' && Boolean(value.trim()) && new TextEncoder().encode(value).length <= 2048;
}

export const actions: Actions = {
	decide: async (event) => {
		assertSameOrigin(event);
		requireSession(event);
		const form = await event.request.formData();
		const action = form.get('action');
		const reason = form.get('reason');
		const previous = form.get('previous');
		if (!validReason(reason)) return fail(400, { message: 'Enter a reason up to 2048 bytes.' });
		let body: components['schemas']['DecisionInput'];
		if (action === 'correct' && isUuid(previous)) {
			body = { action, reason, replaces_observation_id: previous };
		} else if (action === 'accept' || action === 'reject' || action === 'flag_partial') {
			body = { action, reason };
		} else {
			return fail(400, { message: 'Select a review decision and a prior observation for corrections.' });
		}
		const result = await reviewClient(event).POST('/admin/v1/review-tasks/{id}/decision', {
			params: { path: { id: event.params.id } }, body
		}).catch(() => null);
		if (!result) return fail(503, { message: 'Reviewer service unavailable.' });
		if (result.response.status === 401) reviewResponse(event, 401);
		if (result.error) return fail(result.response.status, { message: result.error.message });
		return { message: action === 'flag_partial' ? 'Flagged for additional evidence.' : 'Decision recorded.' };
	},
	upload: async (event) => {
		assertSameOrigin(event);
		requireSession(event);
		const id = event.params.id;
		if (!isUuid(id)) return fail(400, { message: 'Invalid observation ID.' });
		const size = event.request.headers.get('content-length');
		if (!size || !/^\d+$/.test(size)) return fail(411, { message: 'Upload a file with a known size.' });
		if (Number(size) > maxImageBytes + 16 * 1024) return fail(413, { message: 'Images must be 5 MiB or smaller.' });
		const form = await event.request.formData().catch(() => null);
		const image = form?.get('image');
		const panel = panels.find((value) => value === form?.get('panel'));
		if (!(image instanceof File) || !image.size || !panel || !['image/jpeg', 'image/png'].includes(image.type)) {
			return fail(400, { message: 'Choose a JPEG or PNG and its label panel.' });
		}
		if (image.size > maxImageBytes) return fail(413, { message: 'Images must be 5 MiB or smaller.' });
		const response = await fetchReviewImage(event, `/admin/v1/label-reviews/${id}/images/panels/${panel}`, image).catch(() => null);
		if (!response) return fail(503, { message: 'Evidence service unavailable.' });
		if (response.status === 401) reviewResponse(event, 401);
		if (!response.ok) {
			const problem: unknown = await response.json().catch(() => null);
			const message = typeof problem === 'object' && problem && 'message' in problem && typeof problem.message === 'string'
				? problem.message : 'Upload failed.';
			return fail(response.status, { message });
		}
		await response.body?.cancel();
		return { message: 'Private image attached.' };
	},
	publication: async (event) => {
		assertSameOrigin(event);
		requireSession(event);
		const form = await event.request.formData();
		const image = form.get('image');
		const approval = form.get('approval');
		const reason = form.get('reason');
		if (!isUuid(image) || !validReason(reason) || (approval !== 'approve' && approval !== 'revoke')) {
			return fail(400, { message: 'Provide a reason for the image rights decision.' });
		}
		const result = await reviewClient(event).PUT('/admin/v1/label-reviews/{observation}/images/{image}/publication', {
			params: { path: { observation: event.params.id, image } },
			body: { approved: approval === 'approve', reason }
		}).catch(() => null);
		if (!result) return fail(503, { message: 'Evidence service unavailable.' });
		if (result.response.status === 401) reviewResponse(event, 401);
		if (result.error) return fail(result.response.status, { message: result.error.message });
		return { message: approval === 'approve' ? 'Public preview authorized.' : 'Public preview revoked.' };
	}
};
