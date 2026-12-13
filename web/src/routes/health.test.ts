import { afterEach, expect, test, vi } from 'vitest';
import { load } from './+page.server';

vi.mock('$app/env/private', () => ({ API_INTERNAL_ORIGIN: 'http://127.0.0.1:18080' }));
afterEach(() => vi.unstubAllGlobals());

test('checks the configured API and returns only its status', async () => {
	const fetchHealth = vi.fn().mockResolvedValue(Response.json({ status: 'ok', internal: 'hidden' }));
	vi.stubGlobal('fetch', fetchHealth);

	await expect(load()).resolves.toEqual({ apiStatus: 'ok' });
	expect(fetchHealth).toHaveBeenCalledWith(
		new URL('http://127.0.0.1:18080/healthz'),
		expect.objectContaining({ redirect: 'error' })
	);
});

test('reports unavailability when the API cannot be reached', async () => {
	vi.stubGlobal('fetch', vi.fn().mockRejectedValue(new TypeError('connection failed')));

	await expect(load()).resolves.toEqual({ apiStatus: 'unavailable' });
});

test('reports unavailability for an unexpected health response', async () => {
	vi.stubGlobal('fetch', vi.fn().mockResolvedValue(Response.json({ status: 'error' })));

	await expect(load()).resolves.toEqual({ apiStatus: 'unavailable' });
});
