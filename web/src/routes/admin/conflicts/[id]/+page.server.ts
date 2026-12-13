import { error, fail } from '@sveltejs/kit';
import { assertSameOrigin, requireSession, reviewClient, reviewResponse } from '../../../../lib/server/reviewer';
import type { components } from '../../../../lib/api.generated';
import type { Actions, PageServerLoad } from './$types';

export const load: PageServerLoad = async (event) => {
	event.setHeaders({ 'cache-control': 'private, no-store' });
	requireSession(event);
	const query = event.url.searchParams.get('query') ?? '';
	const result = await reviewClient(event).GET('/admin/v1/identity-conflicts/{id}', {
		params: { path: { id: event.params.id }, query: { query } }
	}).catch(() => null);
	if (!result) error(503, 'Reviewer service unavailable');
	reviewResponse(event, result.response.status);
	if (!result.data) error(503, 'Conflict details unavailable');
	return { conflict: result.data, query };
};

export const actions: Actions = {
	default: async (event) => {
		assertSameOrigin(event);
		requireSession(event);
		const form = await event.request.formData();
		const action = form.get('action');
		const reason = form.get('reason');
		const target = form.get('target');
		if (typeof reason !== 'string' || !reason.trim() || new TextEncoder().encode(reason).length > 2048) {
			return fail(400, { message: 'Enter a reason up to 2048 bytes.' });
		}
		let body: components['schemas']['DecisionInput'];
		if (action === 'reassign' && typeof target === 'string' && /^[\da-f]{8}(?:-[\da-f]{4}){3}-[\da-f]{12}$/i.test(target)) {
			body = { action, reason, target_trade_item_id: target };
		} else if (action === 'dismiss' || action === 'undo') {
			body = { action, reason };
		} else {
			return fail(400, { message: 'Choose a compatible entry or a different decision.' });
		}
		const result = await reviewClient(event).POST('/admin/v1/review-tasks/{id}/decision', {
			params: { path: { id: event.params.id } }, body
		}).catch(() => null);
		if (!result) return fail(503, { message: 'Reviewer service unavailable.' });
		if (result.response.status === 401) reviewResponse(event, 401);
		if (result.error) return fail(result.response.status, { message: result.error.message });
		return { message: 'Decision recorded.' };
	}
};
