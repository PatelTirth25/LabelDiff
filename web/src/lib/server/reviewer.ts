import { API_INTERNAL_ORIGIN } from '$app/env/private';
import { error, redirect, type RequestEvent } from '@sveltejs/kit';
import createClient from 'openapi-fetch';
import type { paths } from '../api.generated';

export const cookieName = 'labeldiff_reviewer';
export const cookiePath = '/admin';
export const sessionMaxAge = 8 * 60 * 60;

export function assertSameOrigin(event: RequestEvent) {
	if (event.request.headers.get('origin') !== event.url.origin) error(403, 'Use the same-origin reviewer form');
}

export function reviewClient(event: RequestEvent, credential?: string) {
	const headers = new Headers({ 'x-labeldiff-review': '1' });
	const session = event.cookies.get(cookieName);
	if (credential) headers.set('Authorization', `Bearer ${credential}`);
	if (session && /^[A-Za-z0-9_-]{22}$/.test(session)) headers.set('Cookie', `${cookieName}=${session}`);
	return createClient<paths>({
		baseUrl: API_INTERNAL_ORIGIN,
		headers,
		fetch: (request) => fetch(request, { redirect: 'error', signal: AbortSignal.timeout(5000) })
	});
}

export function requireSession(event: RequestEvent) {
	if (!event.cookies.get(cookieName)) redirect(303, '/admin/login');
}

export function reviewResponse(event: RequestEvent, status: number) {
	if (status === 401) {
		event.cookies.delete(cookieName, { path: cookiePath });
		redirect(303, '/admin/login');
	}
	if (status === 404) error(404, 'Review task unavailable');
	if (status === 400) error(400, 'Invalid review request');
	if (status >= 400) error(503, 'Reviewer service unavailable');
}

export function readableClaim(details: unknown, key: string): string {
	if (typeof details !== 'object' || details === null) return '';
	const value = (details as Record<string, unknown>)[key];
	return typeof value === 'string' ? value : '';
}
