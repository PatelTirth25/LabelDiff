import { fail } from '@sveltejs/kit';
import { panels } from '../../../../lib/catalog/contributions';
import { assertConsumerOrigin, consumerClient, consumerError, fetchConsumerImage, maxImageBytes, requireConsumer } from '../../../../lib/server/consumer';
import { isUuid } from '../../../../lib/server/reviewer';
import type { Actions, PageServerLoad } from './$types';

export const load: PageServerLoad = async (event) => {
	requireConsumer(event);
	const result = await consumerClient(event).GET('/v1/contributions/{id}', { params: { path: { id: event.params.id } } }).catch(() => null);
	if (!result?.data) consumerError(event, result?.response.status ?? 503);
	return { submission: result.data };
};

export const actions: Actions = {
	upload: async (event) => {
		assertConsumerOrigin(event);
		requireConsumer(event);
		const id = event.params.id;
		if (!isUuid(id)) return fail(400, { message: 'Invalid contribution ID.' });
		const size = event.request.headers.get('content-length');
		if (!size || !/^\d+$/.test(size)) return fail(411, { message: 'Upload an image with a known size.' });
		if (Number(size) > maxImageBytes + 16 * 1024) return fail(413, { message: 'Choose an image of 5 MiB or smaller.' });
		const form = await event.request.formData().catch(() => null);
		const image = form?.get('image');
		const panel = Object.keys(panels).find((key) => key === form?.get('panel'));
		if (!panel || !(image instanceof File) || !image.size || !['image/jpeg', 'image/png'].includes(image.type)) {
			return fail(400, { message: 'Choose a JPEG or PNG and its label panel.' });
		}
		if (image.size > maxImageBytes) return fail(413, { message: 'Choose an image of 5 MiB or smaller.' });
		const result = await fetchConsumerImage(event, `/v1/contributions/${id}/images/panels/${panel}`, image).catch(() => null);
		if (result?.status === 401) consumerError(event, 401);
		if (!result?.ok) {
			const problem: unknown = await result?.json().catch(() => null);
			const message = problem && typeof problem === 'object' && 'message' in problem && typeof problem.message === 'string'
				? problem.message : 'The image could not be attached.';
			return fail(result?.status ?? 503, { message });
		}
		await result.body?.cancel();
		return { message: 'Private image attached.' };
	}
};
