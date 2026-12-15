import { fail, redirect } from '@sveltejs/kit';
import { resolve } from '$app/paths';
import { publicCatalog } from '../../../lib/server/catalog';
import { assertConsumerOrigin, clearSession, consumerClient, preventConsumerCaching } from '../../../lib/server/consumer';
import { isUuid } from '../../../lib/server/reviewer';
import { initial, read, specification, valuesFor, valuesFrom } from '../../../lib/server/spec-form';
import type { Actions, PageServerLoad } from './$types';

export const load: PageServerLoad = (event) => {
	if (event.request.method !== 'POST') preventConsumerCaching(event);
	return { initial, submissionKey: crypto.randomUUID() };
};

export const actions: Actions = {
	default: async (event) => {
		preventConsumerCaching(event);
		const fields = await event.request.formData().catch(() => null);
		if (!fields) return fail(400, { values: initial, message: 'Submit the preview form again.' });
		if (fields.get('intent') === 'draft') {
			assertConsumerOrigin(event);
			const text = read(fields, 'shopping');
			if (!text || new TextEncoder().encode(text).length > 1200) {
				return fail(400, { values: initial, draftMessage: 'Enter shopping requirements within the input limit.' });
			}
			const result = await consumerClient(event, 9000).POST('/v1/specs/draft', { body: { text } }).catch(() => null);
			if (!result?.data) {
				return fail(result?.response.status ?? 503, {
					values: initial, draftSignIn: result?.response.status === 401,
					draftMessage: result?.response.status === 401 ? 'Sign in to draft from a description.' :
						result?.error?.message ?? 'Assisted drafting is unavailable. Use the typed editor.'
				});
			}
			return { values: valuesFor(result.data), draftMessage: 'Review and edit the proposed rules before saving.' };
		}
		const saving = fields.get('intent') === 'save';
		if (saving) assertConsumerOrigin(event);
		const values = valuesFrom(fields);
		const cursor = read(fields, 'cursor') || undefined;
		if (Object.values(values).some((value) => value.length > 128) || (cursor?.length ?? 0) > 128) {
			return fail(400, { values: initial, message: 'Check the length of the specification fields.' });
		}
		const spec = specification(values);
		if (typeof spec === 'string') return fail(400, { values, message: spec });
		if (saving) {
			const submissionKey = read(fields, 'key');
			if (!isUuid(submissionKey)) return fail(400, { values, message: 'Submit the save form again.' });
			if (!values.name) return fail(400, { submissionKey, values, message: 'Enter a name for this specification.' });
			const response = await consumerClient(event).POST('/v1/specs', { body: { spec, submission_key: submissionKey } }).catch(() => null);
			if (response?.response.status === 401) {
				clearSession(event);
				return fail(401, { submissionKey, values, signIn: true, message: 'Sign in to save this specification.' });
			}
			if (!response?.data) {
				return fail(response?.response.status ?? 503, {
					submissionKey, values, message: response?.error?.message ?? 'Saving is temporarily unavailable.'
				});
			}
			redirect(303, resolve('/(catalog)/specs/[id]', { id: response.data.id }));
		}
		const response = await publicCatalog(event.request).POST('/v1/specs/preview', { body: { spec, cursor, limit: 12 } }).catch(() => null);
		if (!response?.data) {
			return fail(response?.response.status ?? 503, {
				values, message: response?.error?.message ?? 'Preview is temporarily unavailable.'
			});
		}
		return { values, spec, preview: response.data };
	}
};
