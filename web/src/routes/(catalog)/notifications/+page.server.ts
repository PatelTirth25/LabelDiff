import { fail, redirect } from '@sveltejs/kit';
import { assertConsumerOrigin, consumerClient, consumerError, preventConsumerCaching, requireConsumer } from '../../../lib/server/consumer';
import { isUuid } from '../../../lib/server/reviewer';
import type { Actions, PageServerLoad } from './$types';

export const load: PageServerLoad = async (event) => {
	if (event.request.method !== 'POST') preventConsumerCaching(event);
	requireConsumer(event);
	const cursor = event.url.searchParams.get('cursor') || undefined;
	const result = await consumerClient(event).GET('/v1/notifications', { params: { query: { cursor } } }).catch(() => null);
	if (!result?.data) consumerError(event, result?.response.status ?? 503);
	return { inbox: result.data, cursor };
};

export const actions: Actions = {
	default: async (event) => {
		preventConsumerCaching(event);
		assertConsumerOrigin(event);
		requireConsumer(event);
		const fields = await event.request.formData();
		const id = fields.get('id');
		if (!isUuid(id)) return fail(400, { message: 'Choose a notification.' });
		const result = await consumerClient(event).PUT('/v1/notifications/{id}/read', { params: { path: { id } } }).catch(() => null);
		if (result?.response.status === 401) consumerError(event, 401);
		if (result?.response.status !== 204) {
			return fail(result?.response.status ?? 503, { message: result?.error?.message ?? 'Notifications are temporarily unavailable.' });
		}
		redirect(303, event.url.pathname + event.url.search);
	}
};
