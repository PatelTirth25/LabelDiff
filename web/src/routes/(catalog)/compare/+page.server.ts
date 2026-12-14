import { error, redirect } from '@sveltejs/kit';
import { maxSelections, parseSelection } from '../../../lib/catalog/selection';
import { catalogError, publicCatalog } from '../../../lib/server/catalog';
import type { PageServerLoad } from './$types';

export const load: PageServerLoad = async ({ request, url }) => {
	const keys = url.searchParams.getAll('items');
	const prices = url.searchParams.getAll('price');
	const query = url.searchParams.get('q')?.trim() ?? '';
	const cursor = url.searchParams.get('cursor') ?? undefined;
	const chosenItem = url.searchParams.get('choose');
	if (keys.length > maxSelections || prices.length > keys.length) error(400, 'Choose up to four labels.');
	const selected = keys.map((key, index) => {
		const selection = parseSelection(key);
		if (!selection) error(400, 'Check the selected label versions.');
		const price_inr = prices[index]?.trim() || undefined;
		if (price_inr && (!/^\d+(\.\d{1,2})?$/.test(price_inr) || price_inr.length > 11)) {
			error(400, 'Enter a non-negative INR pack price with up to two decimal places.');
		}
		return { ...selection, price_inr };
	});
	if (new Set(selected.map(({ key }) => key)).size !== selected.length) error(400, 'Choose each label version once.');
	const add = url.searchParams.get('add');
	const remove = url.searchParams.get('remove');
	if (add !== null || remove !== null) {
		const remaining = selected.filter(({ key }) => key !== remove);
		if (add !== null) {
			const extra = parseSelection(add);
			if (!extra) error(400, 'Choose a label version to add.');
			if (!remaining.some(({ key }) => key === extra.key)) {
				if (remaining.length === maxSelections) error(400, 'Choose up to four labels.');
				remaining.push({ ...extra, price_inr: undefined });
			}
		}
		const params = new URLSearchParams();
		remaining.forEach(({ key }) => params.append('items', key));
		if (remaining.some(({ price_inr }) => price_inr)) remaining.forEach(({ price_inr }) => params.append('price', price_inr ?? ''));
		if (query) params.set('q', query);
		const search = params.toString();
		redirect(303, url.pathname + (search ? `?${search}` : ''));
	}

	const client = publicCatalog(request);
	const product = (id: string) => client.GET('/v1/products/{id}', { params: { path: { id } } }).catch(() => null);
	const one = selected.length === 1 ? selected[0] : null;
	const [comparison, chosenProduct, labels, matches, singleProduct, singleVersion] = await Promise.all([
		selected.length < 2 ? null : client.POST('/v1/compare', {
			body: { selections: selected.map(({ item_id, version_id, price_inr }) => ({ item_id, version_id, price_inr })) }
		}).catch(() => null),
		chosenItem ? product(chosenItem) : null,
		chosenItem ? client.GET('/v1/products/{id}/versions', {
			params: { path: { id: chosenItem }, query: { active_only: true, limit: 20 } }
		}).catch(() => null) : null,
		selected.length < maxSelections ? client.GET('/v1/products', {
			params: { query: { query: query || undefined, limit: 6, cursor } }
		}).catch(() => null) : null,
		one ? product(one.item_id) : null,
		one ? client.GET('/v1/products/{id}/versions/{version_id}', {
			params: { path: { id: one.item_id, version_id: one.version_id } }
		}).catch(() => null) : null
	]);
	if (selected.length >= 2 && !comparison?.data) {
		if (comparison?.response.status === 400) error(400, comparison.error?.message ?? 'Check the selected labels and prices.');
		catalogError(comparison?.response.status ?? 503);
	}
	if (chosenItem && (!chosenProduct?.data || !labels?.data)) {
		catalogError(chosenProduct?.response.status === 200 ? labels?.response.status ?? 503 : chosenProduct?.response.status ?? 503);
	}
	if (selected.length < maxSelections && !matches?.data) catalogError(matches?.response.status ?? 503);
	if (one && (!singleProduct?.data || !singleVersion?.data)) {
		catalogError(singleProduct?.response.status === 200 ? singleVersion?.response.status ?? 503 : singleProduct?.response.status ?? 503);
	}
	const entries = comparison?.data?.entries ?? (singleProduct?.data && singleVersion?.data
		? [{ product: singleProduct.data, version: singleVersion.data.version }] : []);
	return { selected, entries, comparison: comparison?.data, chosen: chosenProduct?.data, labels: labels?.data?.versions ?? [],
		matches: matches?.data?.products ?? [], nextCursor: matches?.data?.next_cursor, continued: Boolean(cursor), query,
		canonical: url.origin + url.pathname };
};
