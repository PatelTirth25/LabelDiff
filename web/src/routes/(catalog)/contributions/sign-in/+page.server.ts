import { fail, redirect } from '@sveltejs/kit';
import { assertConsumerOrigin, consumerClient, preserveSession } from '../../../../lib/server/consumer';
import type { Actions, PageServerLoad } from './$types';

function destination(value: FormDataEntryValue | null, origin: string) {
	if (typeof value !== 'string') return '/contributions';
	const url = URL.parse(value, origin);
	if (!url || url.origin !== origin || !/^\/(?:contributions(?:\/new|\/[\da-f-]{36})?|specs(?:\/[\da-f-]{36})?|watchlist|notifications)$/.test(url.pathname)) {
		return '/contributions';
	}
	return url.pathname + url.search;
}

export const load: PageServerLoad = ({ url }) => ({ next: destination(url.searchParams.get('next'), url.origin) });

export const actions: Actions = {
	login: async (event) => {
		assertConsumerOrigin(event);
		const form = await event.request.formData();
		const key = form.get('account_key');
		if (typeof key !== 'string' || !/^[\da-f]{64}$/i.test(key.trim())) {
			return fail(400, { message: 'Enter the 64-character key saved when you created your account.' });
		}
		const result = await consumerClient(event).POST('/v1/consumer/session', {
			body: { account_key: key.trim() }
		}).catch(() => null);
		if (result?.response.status === 401) return fail(401, { message: 'This account key did not match.' });
		if (!result || result.response.status !== 204 || !preserveSession(event, result.response)) {
			return fail(503, { message: 'Sign-in is temporarily unavailable.' });
		}
		redirect(303, destination(form.get('next'), event.url.origin));
	},
	register: async (event) => {
		assertConsumerOrigin(event);
		const form = await event.request.formData();
		const result = await consumerClient(event).POST('/v1/consumer/accounts').catch(() => null);
		if (!result?.data || !preserveSession(event, result.response)) {
			return fail(503, { message: 'Account creation is temporarily unavailable.' });
		}
		return { key: result.data.account_key, next: destination(form.get('next'), event.url.origin) };
	}
};
