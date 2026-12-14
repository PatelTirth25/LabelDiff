import { fetchConsumerImage } from '../../../../../../lib/server/consumer';
import { isUuid } from '../../../../../../lib/server/reviewer';
import type { RequestHandler } from './$types';

export const GET: RequestHandler = async (event) => {
	const { id, image } = event.params;
	const headers = { 'cache-control': 'private, no-store', 'x-content-type-options': 'nosniff' };
	if (!isUuid(id) || !isUuid(image)) return new Response('Image unavailable', { status: 404, headers });
	const result = await fetchConsumerImage(event, `/v1/contributions/${id}/images/${image}`).catch(() => null);
	if (result?.ok && result.headers.get('content-type') === 'image/png') {
		return new Response(result.body, { headers: { ...headers, 'content-type': 'image/png' } });
	}
	await result?.body?.cancel();
	const status = result?.status === 401 || result?.status === 404 ? result.status : 503;
	return new Response('Image unavailable', { status, headers });
};
