import { catalogError, publicCatalog } from '../../../../../lib/server/catalog';
import type { RequestHandler } from './$types';

export const GET: RequestHandler = async ({ request, params }) => {
	const result = await publicCatalog(request).GET('/v1/evidence/{image}/preview', {
		params: { path: { image: params.image } },
		parseAs: 'stream'
	}).catch(() => null);
	if (!result?.response.ok || !result.response.body) catalogError(result?.response.status ?? 503, 'This image is unavailable.');
	return new Response(result.response.body, { headers: {
		'content-type': 'image/jpeg',
		'cache-control': 'no-store',
		'x-content-type-options': 'nosniff'
	} });
};
