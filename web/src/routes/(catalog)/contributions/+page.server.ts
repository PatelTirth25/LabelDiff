import { fail, redirect } from '@sveltejs/kit';
import { assertConsumerOrigin, clearSession, consumerClient, consumerError, requireConsumer } from '../../../lib/server/consumer';
import type { Actions, PageServerLoad } from './$types';

export const load: PageServerLoad = async (event) => {
	requireConsumer(event);
	const before = event.url.searchParams.get('before') ?? undefined;
	const result = await consumerClient(event).GET('/v1/contributions', { params: { query: { before } } }).catch(() => null);
	if (!result?.data) consumerError(event, result?.response.status ?? 503);
	return { ...result.data, before };
};

export const actions: Actions = {
	logout: async (event) => {
		assertConsumerOrigin(event);
		const result = await consumerClient(event).DELETE('/v1/consumer/session').catch(() => null);
		if (result?.response.status !== 204) return fail(503, { message: 'Sign-out is temporarily unavailable.' });
		clearSession(event);
		redirect(303, '/');
	}
};
