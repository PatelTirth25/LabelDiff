import { fail } from '@sveltejs/kit';
import { assertConsumerOrigin, consumerClient, preventConsumerCaching } from '../../../../lib/server/consumer';
import { isUuid } from '../../../../lib/server/reviewer';
import type { Actions, PageServerLoad } from './$types';

export const load: PageServerLoad = (event) => {
	if (event.request.method !== 'POST') preventConsumerCaching(event);
	event.setHeaders({ 'referrer-policy': 'strict-origin' });
	const token = event.url.searchParams.get('token');
	return { token: isUuid(token) ? token : null };
};

export const actions: Actions = {
	default: async (event) => {
		assertConsumerOrigin(event);
		preventConsumerCaching(event);
		const fields = await event.request.formData();
		const token = fields.get('token');
		if (!isUuid(token)) return fail(400, { message: 'Open the unsubscribe link from your email.' });
		const result = await consumerClient(event).POST('/v1/notifications/digest/unsubscribe', { body: { token } }).catch(() => null);
		if (result?.response.status !== 204) return fail(503, { message: 'Unsubscribe is temporarily unavailable.' });
		return { done: true };
	}
};
