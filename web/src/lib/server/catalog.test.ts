import { afterEach, expect, test, vi } from 'vitest';
import { catalogPage, publicCatalog } from './catalog';

vi.mock('$app/env/private', () => ({ API_INTERNAL_ORIGIN: 'http://127.0.0.1:18080' }));
afterEach(() => vi.unstubAllGlobals());

test('keeps shopper credentials out of the private API call', async () => {
	const transport = vi.fn<(request: Request, options?: RequestInit) => Promise<Response>>()
		.mockResolvedValue(Response.json({ products: [], next_cursor: null }));
	vi.stubGlobal('fetch', transport);
	const request = new Request('https://catalog.test/search?q=Peanut', {
		headers: { Cookie: 'session=private', Authorization: 'Bearer private' }
	});
	await expect(publicCatalog(request).GET('/v1/products', {
		params: { query: { query: 'Peanut' } }
	})).resolves.toMatchObject({ data: { products: [] } });

	const outbound: Request = transport.mock.calls[0][0];
	expect(outbound.url).toBe('http://127.0.0.1:18080/v1/products?query=Peanut');
	expect(outbound.headers.has('cookie')).toBe(false);
	expect(outbound.headers.has('authorization')).toBe(false);
	expect(transport).toHaveBeenCalledWith(outbound, expect.objectContaining({ redirect: 'error', credentials: 'omit' }));
});

test('treats transport failure as unavailable rather than empty results', async () => {
	vi.stubGlobal('fetch', vi.fn().mockRejectedValue(new TypeError('private upstream unavailable')));
	const url = new URL('https://catalog.test/search');
	await expect(catalogPage({ url, request: new Request(url) })).rejects.toMatchObject({
		status: 503,
		body: { message: 'The catalog is temporarily unavailable. Try again in a moment.' }
	});
});
