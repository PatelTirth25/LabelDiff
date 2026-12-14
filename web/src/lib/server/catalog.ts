import { API_INTERNAL_ORIGIN } from '$app/env/private';
import { error } from '@sveltejs/kit';
import createClient from 'openapi-fetch';
import type { paths } from '../api.generated';
import type { Category } from '../catalog/categories';

export function publicCatalog(request: Request) {
	return createClient<paths>({
		baseUrl: API_INTERNAL_ORIGIN,
		// Avoid SvelteKit's automatic cookie forwarding and response serialization.
		fetch: (outbound) => fetch(outbound, {
			credentials: 'omit',
			redirect: 'error',
			signal: AbortSignal.any([request.signal, AbortSignal.timeout(3500)])
		})
	});
}

export function catalogError(status: number, missing = 'Product or label version unavailable.'): never {
	if (status === 400) error(400, 'Check the search text or open the first page again.');
	if (status === 404) error(404, missing);
	error(503, 'The catalog is temporarily unavailable. Try again in a moment.');
}

export async function catalogPage(event: { url: URL; request: Request }, category?: Category) {
	const query = event.url.searchParams.get('q')?.trim() ?? '';
	const cursor = event.url.searchParams.get('cursor') ?? undefined;
	const result = await publicCatalog(event.request).GET('/v1/products', {
		params: { query: { query: query || undefined, category, cursor, limit: 12 } }
	}).catch(() => null);
	if (!result?.data) catalogError(result?.response.status ?? 503);
	return { ...result.data, query, category, continued: Boolean(cursor) };
}
