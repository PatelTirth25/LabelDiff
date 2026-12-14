import { publicCatalog } from '../../lib/server/catalog';
import type { PageServerLoad } from './$types';

export const load: PageServerLoad = async ({ request, url }) => {
	const result = await publicCatalog(request).GET('/v1/products', {
		params: { query: { limit: 4 } }
	}).catch(() => null);
	return { products: result?.data?.products ?? [], unavailable: !result?.data, canonical: url.origin + '/' };
};
