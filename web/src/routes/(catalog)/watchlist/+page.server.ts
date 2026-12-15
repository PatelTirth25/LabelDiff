import { fail, redirect } from '@sveltejs/kit';
import { publicCatalog } from '../../../lib/server/catalog';
import { assertConsumerOrigin, clearSession, consumerClient, consumerError, preventConsumerCaching, requireConsumer } from '../../../lib/server/consumer';
import { isUuid } from '../../../lib/server/reviewer';
import type { Actions, PageServerLoad } from './$types';

export const load: PageServerLoad = async (event) => {
	if (event.request.method !== 'POST') preventConsumerCaching(event);
	requireConsumer(event);
	const item = event.url.searchParams.get('item');
	const itemCursor = event.url.searchParams.get('items') || undefined;
	const specCursor = event.url.searchParams.get('specs') || undefined;
	const client = consumerClient(event);
	const [watchlist, saved, target] = await Promise.all([
		client.GET('/v1/watchlist', { params: { query: { cursor: itemCursor } } }).catch(() => null),
		client.GET('/v1/specs', { params: { query: { cursor: specCursor } } }).catch(() => null),
		isUuid(item) ? publicCatalog(event.request).GET('/v1/products/{id}', { params: { path: { id: item } } }).catch(() => null) : null
	]);
	if (!watchlist?.data) consumerError(event, watchlist?.response.status ?? 503);
	if (!saved?.data) consumerError(event, saved?.response.status ?? 503);
	const product = target?.data;
	return { watchlist: watchlist.data, saved: saved.data, product, itemUnavailable: !!item && !product, itemCursor, specCursor };
};

export const actions: Actions = {
	default: async (event) => {
		preventConsumerCaching(event);
		assertConsumerOrigin(event);
		requireConsumer(event);
		const fields = await event.request.formData();
		const intent = fields.get('intent');
		const client = consumerClient(event);
		if (intent === 'erase') {
			if (fields.get('confirm') !== 'yes') return fail(400, { message: 'Confirm account deletion to continue.' });
			const response = await client.DELETE('/v1/consumer/account').catch(() => null);
			if (response?.response.status === 401) consumerError(event, 401);
			if (response?.response.status !== 204) return fail(503, { message: 'Account deletion is temporarily unavailable.' });
			clearSession(event);
			redirect(303, '/');
		}
		if (intent === 'logout') {
			const response = await client.DELETE('/v1/consumer/session').catch(() => null);
			if (response?.response.status !== 204) return fail(503, { message: 'Sign-out is temporarily unavailable.' });
			clearSession(event);
			redirect(303, '/');
		}
		const item = fields.get('item');
		if (!isUuid(item) || (intent !== 'add' && intent !== 'remove')) {
			return fail(400, { message: 'Choose a product to update.' });
		}
		const params = { path: { item } };
		const response = await (intent === 'add'
			? client.PUT('/v1/watchlist/{item}', { params })
			: client.DELETE('/v1/watchlist/{item}', { params })
		).catch(() => null);
		if (response?.response.status === 401) consumerError(event, 401);
		if (response?.response.status !== 204) {
			return fail(response?.response.status ?? 503,
				{ message: response?.error?.message ?? 'The watchlist is temporarily unavailable.' });
		}
		redirect(303, '/watchlist');
	}
};
