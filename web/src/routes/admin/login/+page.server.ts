import { fail, redirect } from '@sveltejs/kit';
import { assertSameOrigin, cookieName, cookiePath, reviewClient, sessionMaxAge } from '../../../lib/server/reviewer';
import type { Actions, PageServerLoad } from './$types';

export const load: PageServerLoad = ({ setHeaders }) => {
	setHeaders({ 'cache-control': 'private, no-store' });
};

export const actions: Actions = {
	default: async (event) => {
		assertSameOrigin(event);
		const token = (await event.request.formData()).get('token');
		if (typeof token !== 'string' || !/^[!-~]{32,256}$/.test(token)) {
			return fail(400, { message: 'Enter your local reviewer token.' });
		}
		const result = await reviewClient(event, token).POST('/admin/v1/session').catch(() => null);
		if (result?.response.status === 401) return fail(401, { message: 'The reviewer token is invalid.' });
		const header = result?.response.headers.get('set-cookie') ?? '';
		const value = /^labeldiff_reviewer=([A-Za-z0-9_-]{22})(?:;|$)/.exec(header)?.[1];
		if (result?.response.status !== 204 || !value) return fail(503, { message: 'Reviewer sign-in is unavailable.' });
		event.cookies.set(cookieName, value, {
			path: cookiePath, httpOnly: true, sameSite: 'strict', secure: event.url.protocol === 'https:', maxAge: sessionMaxAge
		});
		redirect(303, '/admin');
	}
};
