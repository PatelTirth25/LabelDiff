import { APP_ENV } from '$app/env/private';
import { error } from '@sveltejs/kit';
import type { Handle } from '@sveltejs/kit/hooks';

export const handle: Handle = ({ event, resolve }) => {
	const route = event.route.id;
	if ((route === '/admin' || route?.startsWith('/admin/')) && APP_ENV !== 'local' && APP_ENV !== 'test') {
		error(404, 'Page not found');
	}
	return resolve(event);
};
