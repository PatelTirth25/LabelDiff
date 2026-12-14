import { error } from '@sveltejs/kit';
import { catalogError, publicCatalog } from '../../../../../lib/server/catalog';
import type { PageServerLoad } from './$types';

export const load: PageServerLoad = async ({ request, params, url }) => {
	const client = publicCatalog(request);
	const id = params.id;
	const cursor = url.searchParams.get('cursor') ?? undefined;
	const [product, history] = await Promise.all([
		client.GET('/v1/products/{id}', { params: { path: { id } } }).catch(() => null),
		client.GET('/v1/products/{id}/versions', { params: { path: { id }, query: { cursor, limit: 12 } } }).catch(() => null)
	]);
	if (!product?.data) catalogError(product?.response.status ?? 503);
	if (!history?.data) catalogError(history?.response.status ?? 503);

	const explicitBefore = url.searchParams.get('before');
	const explicitAfter = url.searchParams.get('after');
	if (Boolean(explicitBefore) !== Boolean(explicitAfter)) error(400, 'Choose both label versions.');
	const before = explicitBefore || history.data.versions[1]?.id;
	const after = explicitAfter || history.data.versions[0]?.id;
	const diff = before && after ? await client.GET('/v1/products/{id}/label-diff', {
		params: { path: { id }, query: { before, after } }
	}).catch(() => null) : null;
	if (before && after && !diff?.data) {
		if (diff?.response.status === 400) error(400, diff.error?.message ?? 'Choose two different label versions.');
		catalogError(diff?.response.status ?? 503);
	}
	return { product: product.data, versions: history.data.versions, cursor,
		nextCursor: history.data.next_cursor, before, after, diff: diff?.data,
		canonical: url.origin + url.pathname };
};
