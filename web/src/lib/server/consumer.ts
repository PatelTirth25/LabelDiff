import { API_INTERNAL_ORIGIN } from '$app/env/private';
import { error, redirect, type RequestEvent } from '@sveltejs/kit';
import createClient from 'openapi-fetch';
import type { paths } from '../api.generated';

export const cookieName = 'labeldiff_consumer';
const cookiePath = '/';
const legacyCookiePath = '/contributions';
const sessionAge = 8 * 60 * 60;
export const maxImageBytes = 5 * 1024 * 1024;

function consumerHeaders(event: RequestEvent) {
	const headers = new Headers({ 'x-labeldiff-consumer': '1' });
	const session = event.cookies.get(cookieName);
	if (session && /^[A-Za-z0-9_-]{22}$/.test(session)) headers.set('Cookie', `${cookieName}=${session}`);
	return headers;
}

export function consumerClient(event: RequestEvent, timeout = 5000) {
	return createClient<paths>({
		baseUrl: API_INTERNAL_ORIGIN,
		headers: consumerHeaders(event),
		fetch: (request) => fetch(request, { redirect: 'error', signal: AbortSignal.timeout(timeout) })
	});
}

export function fetchConsumerImage(event: RequestEvent, path: string, file?: File) {
	const headers = consumerHeaders(event);
	if (file) headers.set('Content-Type', file.type);
	return fetch(API_INTERNAL_ORIGIN + path, {
		headers, method: file ? 'PUT' : 'GET', body: file,
		redirect: 'error', signal: AbortSignal.timeout(15000)
	});
}

export function preserveSession(event: RequestEvent, response: Response) {
	const cookie = response.headers.get('set-cookie') ?? '';
	const value = /^labeldiff_consumer=([A-Za-z0-9_-]{22})(?:;|$)/.exec(cookie)?.[1];
	if (!value) return false;
	event.cookies.delete(cookieName, { path: legacyCookiePath });
	event.cookies.set(cookieName, value, {
		path: cookiePath, httpOnly: true, sameSite: 'strict', secure: event.url.protocol === 'https:', maxAge: sessionAge
	});
	return true;
}

export function clearSession(event: RequestEvent) {
	event.cookies.delete(cookieName, { path: cookiePath });
	event.cookies.delete(cookieName, { path: legacyCookiePath });
}

export function signIn(event: RequestEvent): never {
	clearSession(event);
	const qs = new URLSearchParams({ next: event.url.pathname + event.url.search });
	redirect(303, `/contributions/sign-in?${qs}`);
}

export function requireConsumer(event: RequestEvent) {
	if (!event.cookies.get(cookieName)) signIn(event);
}

export function consumerError(event: RequestEvent, status: number): never {
	if (status === 401) signIn(event);
	if (status === 400) error(400, 'Check the link and open it again.');
	if (status === 404) error(404, 'This item is unavailable.');
	error(503, 'Account features are temporarily unavailable. Try again in a moment.');
}

export function assertConsumerOrigin(event: RequestEvent) {
	if (event.request.headers.get('origin') !== event.url.origin) error(403, 'Use the same-origin account form.');
}

export function preventConsumerCaching(event: Pick<RequestEvent, 'setHeaders'>) {
	event.setHeaders({ 'cache-control': 'private, no-store' });
}
