import { error, fail, redirect } from '@sveltejs/kit';
import { assertSameOrigin, cookieName, cookiePath, readableClaim, requireSession, reviewClient, reviewResponse } from '../../lib/server/reviewer';
import type { Actions, PageServerLoad } from './$types';

export const load: PageServerLoad = async (event) => {
	event.setHeaders({ 'cache-control': 'private, no-store' });
	requireSession(event);
	const cursor = event.url.searchParams.get('cursor') ?? undefined;
	const result = await reviewClient(event).GET('/admin/v1/review-tasks', { params: { query: { cursor } } }).catch(() => null);
	if (!result) error(503, 'Reviewer service unavailable');
	reviewResponse(event, result.response.status);
	if (!result.data) error(503, 'Reviewer inbox unavailable');
	return {
		...result.data,
		tasks: result.data.tasks.map((task) => ({ ...task, source: readableClaim(task.details, 'source'),
			reference: readableClaim(task.details, 'raw_record_ref'), gtin: readableClaim(task.details, 'gtin'),
			flagged: typeof task.details === 'object' && task.details !== null &&
				'flagged_partial' in task.details && task.details.flagged_partial === true }))
	};
};

export const actions: Actions = {
	logout: async (event) => {
		assertSameOrigin(event);
		const result = await reviewClient(event).DELETE('/admin/v1/session').catch(() => null);
		if (result?.response.status !== 204 && result?.response.status !== 401) {
			return fail(503, { message: 'Could not end the session. Try again.' });
		}
		event.cookies.delete(cookieName, { path: cookiePath });
		redirect(303, '/admin/login');
	}
};
