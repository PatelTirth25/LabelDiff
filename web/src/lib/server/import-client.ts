import createClient from 'openapi-fetch';
import type { paths } from '../api.generated';

/** Use only from local server-side tooling with an explicit machine token. */
export function createImportClient(baseUrl: string, token: string) {
	return createClient<paths>({ baseUrl, headers: { Authorization: `Bearer ${token}` } });
}
