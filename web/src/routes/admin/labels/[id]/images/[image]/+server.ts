import { error } from '@sveltejs/kit';
import { fetchReviewImage, isUuid, requireSession, reviewResponse } from '../../../../../../lib/server/reviewer';
import type { RequestHandler } from './$types';

export const GET: RequestHandler = async (event) => {
	requireSession(event);
	const { id, image } = event.params;
	if (!isUuid(id) || !isUuid(image)) error(400, 'Invalid image link');
	const response = await fetchReviewImage(event, `/admin/v1/label-reviews/${id}/images/${image}`).catch(() => null);
	if (!response) error(503, 'Evidence service unavailable');
	reviewResponse(event, response.status);
	return new Response(response.body, { headers: {
		'content-type': 'image/png',
		'cache-control': 'private, no-store',
		'x-content-type-options': 'nosniff'
	} });
};
