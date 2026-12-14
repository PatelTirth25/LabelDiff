import { API_INTERNAL_ORIGIN } from '$app/env/private';
import type { PageServerLoad } from './$types';

export const load = (async () => {
	try {
		const response = await fetch(new URL('/healthz', API_INTERNAL_ORIGIN), {
			redirect: 'error',
			signal: AbortSignal.timeout(2000)
		});

		if (response.ok) {
			const health: unknown = await response.json();
			if (typeof health === 'object' && health !== null && 'status' in health && health.status === 'ok') {
				return { apiStatus: 'ok' as const };
			}
		}
	} catch {
		// Render the same unavailable state when the request or response fails.
	}

	return { apiStatus: 'unavailable' as const };
}) satisfies PageServerLoad;
