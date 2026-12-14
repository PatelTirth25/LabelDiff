import { redirect } from '@sveltejs/kit';
import { resolve } from '$app/paths';
import { publicCatalog } from '../../../lib/server/catalog';
import type { PageServerLoad } from './$types';

export const load: PageServerLoad = async ({ request, url }) => {
	const raw = url.searchParams.get('gtin');
	const canonical = url.origin + url.pathname;
	if (raw === null) return { gtin: '', issue: null, canonical };
	const gtin = raw.trim().slice(0, 15);
	if (!/^(?:[0-9]{8}|[0-9]{12,14})$/.test(gtin)) return { gtin, issue: 'invalid' as const, canonical };
	const result = await publicCatalog(request).GET('/v1/products/by-gtin/{gtin}', {
		params: { path: { gtin } }
	}).catch(() => null);
	if (result?.data) redirect(303, resolve('/(catalog)/products/[id]', { id: result.data.id }));
	const issue = {
		400: 'invalid',
		404: 'missing',
		409: 'review'
	} as const;
	const status = result?.response.status;
	return { gtin, issue: status === 400 || status === 404 || status === 409 ? issue[status] : 'unavailable' as const, canonical };
};
