import { error, fail, redirect } from '@sveltejs/kit';
import { resolve } from '$app/paths';
import { publicCatalog, catalogError } from '../../../../lib/server/catalog';
import { assertConsumerOrigin, consumerClient, consumerError, requireConsumer } from '../../../../lib/server/consumer';
import { isUuid } from '../../../../lib/server/reviewer';
import type { Actions, PageServerLoad } from './$types';

function target(url: URL) {
	const item = url.searchParams.get('item');
	const version = url.searchParams.get('version');
	if (!isUuid(item) || (version !== null && !isUuid(version))) error(400, 'Open a product or a reviewed label to contribute.');
	return { item, version };
}

export const load: PageServerLoad = async (event) => {
	requireConsumer(event);
	const { item, version } = target(event.url);
	const client = publicCatalog(event.request);
	const [product, reference] = await Promise.all([
		client.GET('/v1/products/{id}', { params: { path: { id: item } } }).catch(() => null),
		version ? client.GET('/v1/products/{id}/versions/{version_id}', {
			params: { path: { id: item, version_id: version } }
		}).catch(() => null) : null
	]);
	if (!product?.data) catalogError(product?.response.status ?? 503);
	if (version && !reference?.data) catalogError(reference?.response.status ?? 503);
	return { product: product.data, reference: reference?.data?.version, key: crypto.randomUUID() };
};

function text(form: FormData, name: string) {
	const value = form.get(name);
	return typeof value === 'string' ? value.trim() : '';
}

export const actions: Actions = {
	default: async (event) => {
		assertConsumerOrigin(event);
		requireConsumer(event);
		const { item, version } = target(event.url);
		const fields = await event.request.formData();
		const values = {
			key: text(fields, 'key'), observed: text(fields, 'observed'), quantity: text(fields, 'quantity'),
			ingredients: text(fields, 'ingredients'), notes: text(fields, 'notes'), consent: fields.has('consent')
		};
		if (!isUuid(values.key)) return fail(400, { values: { ...values, key: crypto.randomUUID() }, message: 'Submit the form again.' });
		const ingredients = values.ingredients.split(/\r?\n/).map((line) => line.trim()).filter(Boolean);
		const result = await consumerClient(event).POST('/v1/contributions', {
			body: { item_id: item, version_id: version, submission_key: values.key,
				observed_on: values.observed || undefined, quantity: values.quantity || undefined,
				ingredients: ingredients.length ? ingredients : undefined, notes: values.notes || undefined, consent: values.consent }
		}).catch(() => null);
		if (result?.response.status === 401) consumerError(event, 401);
		if (!result?.data) {
			return fail(result?.response.status ?? 503, { values, message: result?.error?.message ?? 'Submission temporarily unavailable.' });
		}
		redirect(303, resolve('/(catalog)/contributions/[id]', { id: result.data.id }));
	}
};
