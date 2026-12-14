import { catalogError, publicCatalog } from '../../../../lib/server/catalog';
import type { PageServerLoad } from './$types';

export const load: PageServerLoad = async ({ request, params, url }) => {
	const client = publicCatalog(request);
	const id = params.id;
	const version = url.searchParams.get('version') ?? undefined;
	const cursor = url.searchParams.get('version_cursor') ?? undefined;
	const [product, candidates] = await Promise.all([
		client.GET('/v1/products/{id}', { params: { path: { id } } }).catch(() => null),
		client.GET('/v1/products/{id}/versions', {
			params: { path: { id }, query: { active_only: true, limit: 20, cursor } }
		}).catch(() => null)
	]);
	if (!product?.data) catalogError(product?.response.status ?? 503);
	if (!candidates?.data) catalogError(candidates?.response.status ?? 503);
	const versionId = version ?? candidates.data.versions[0]?.id;
	const detail = versionId ? await client.GET('/v1/products/{id}/versions/{version_id}', {
		params: { path: { id, version_id: versionId } }
	}).catch(() => null) : null;
	if (versionId && !detail?.data) catalogError(detail?.response.status ?? 503);

	return { product: product.data, label: detail?.data ?? null, versions: candidates.data.versions,
		nextCursor: candidates.data.next_cursor, continued: Boolean(cursor), canonical: url.origin + url.pathname };
};
