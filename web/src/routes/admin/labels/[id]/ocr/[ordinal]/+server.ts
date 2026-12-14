import { error } from '@sveltejs/kit';
import { fetchReviewImage, isUuid, requireSession, reviewResponse } from '../../../../../../lib/server/reviewer';
import type { RequestHandler } from './$types';

export const GET: RequestHandler = async (event) => {
	requireSession(event);
	const { id, ordinal } = event.params;
	if (!isUuid(id) || !/^\d{1,2}$/.test(ordinal)) error(400, 'Invalid crop link');
	const path = `/admin/v1/label-reviews/${id}/ocr/${ordinal}/crop`;
	const response = await fetchReviewImage(event, path).catch(() => null);
	if (!response) error(503, 'Evidence service unavailable');
	if (response.status === 422) error(422, 'Crop is outside the source image');
	reviewResponse(event, response.status);
	return new Response(response.body, { headers: {
		'content-type': 'image/png', 'cache-control': 'private, no-store', 'x-content-type-options': 'nosniff'
	} });
};
