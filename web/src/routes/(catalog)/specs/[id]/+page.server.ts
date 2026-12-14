import { fail, redirect } from '@sveltejs/kit';
import { resolve } from '$app/paths';
import { assertConsumerOrigin, consumerClient, consumerError, preventConsumerCaching, requireConsumer } from '../../../../lib/server/consumer';
import { isUuid } from '../../../../lib/server/reviewer';
import { editableRules, read, reviseSpecification, valuesFor, valuesFrom, type SpecValues } from '../../../../lib/server/spec-form';
import type { Actions, PageServerLoad } from './$types';

type SavedFormError = {
	message: string;
	values?: SpecValues;
	baseVersion?: string;
	submissionKey?: string;
	evaluationKey?: string;
};

function failed(status: number, data: SavedFormError) {
	return fail(status, data);
}

export const load: PageServerLoad = async (event) => {
	if (event.request.method !== 'POST') preventConsumerCaching(event);
	requireConsumer(event);
	const id = event.params.id;
	const version = event.url.searchParams.get('version') || undefined;
	const evaluation = event.url.searchParams.get('evaluation') || undefined;
	const prior = event.url.searchParams.get('before');
	const before_revision = prior ? Number(prior) : undefined;
	const client = consumerClient(event);
	const detail = await client.GET('/v1/specs/{id}', {
		params: { path: { id }, query: { version, before_revision } }
	}).catch(() => null);
	if (!detail?.data) consumerError(event, detail?.response.status ?? 503);
	const saved = detail.data;
	const matches = await client.GET('/v1/specs/{id}/matches', {
		params: { path: { id }, query: { version: saved.version_id, evaluation } }
	}).catch(() => null);
	if (!matches?.data) consumerError(event, matches?.response.status ?? 503);
	return {
		saved, results: matches.data, before: prior,
		initial: valuesFor(saved.spec), editableRules: editableRules(saved.spec),
		revisionKey: crypto.randomUUID(), evaluationKey: crypto.randomUUID()
	};
};

export const actions: Actions = {
	revise: async (event) => {
		preventConsumerCaching(event);
		assertConsumerOrigin(event);
		requireConsumer(event);
		const id = event.params.id;
		const fields = await event.request.formData();
		const values = valuesFrom(fields);
		const baseVersion = read(fields, 'base');
		const submissionKey = read(fields, 'key');
		if (!isUuid(baseVersion) || !isUuid(submissionKey)) return failed(400, { message: 'Reload this specification and try again.' });
		if (Object.values(values).some((value) => value.length > 128)) return failed(400, { message: 'Check the length of the fields.' });

		const client = consumerClient(event);
		const latest = await client.GET('/v1/specs/{id}', { params: { path: { id }, query: { version: baseVersion } } }).catch(() => null);
		if (!latest?.data) consumerError(event, latest?.response.status ?? 503);
		const spec = reviseSpecification(latest.data.spec, values);
		if (typeof spec === 'string') return failed(400, { values, baseVersion, submissionKey, message: spec });
		const response = await client.PATCH('/v1/specs/{id}', {
			params: { path: { id } }, body: { spec, base_version_id: baseVersion, submission_key: submissionKey }
		}).catch(() => null);
		if (response?.response.status === 401) consumerError(event, 401);
		if (!response?.data) {
			return failed(response?.response.status ?? 503,
				{ values, baseVersion, submissionKey, message: response?.error?.message ?? 'Saving is temporarily unavailable.' });
		}
		redirect(303, resolve('/(catalog)/specs/[id]', { id }));
	},
	evaluate: async (event) => {
		preventConsumerCaching(event);
		assertConsumerOrigin(event);
		requireConsumer(event);
		const id = event.params.id;
		const fields = await event.request.formData();
		const version = read(fields, 'version');
		const key = read(fields, 'key');
		if (!isUuid(version) || !isUuid(key)) return failed(400, { message: 'Reload this specification and try again.' });
		const response = await consumerClient(event).POST('/v1/specs/{id}/matches', {
			params: { path: { id } }, body: { version_id: version, submission_key: key }
		}).catch(() => null);
		if (response?.response.status === 401) consumerError(event, 401);
		if (!response?.data) {
			return failed(response?.response.status ?? 503,
				{ evaluationKey: key, message: response?.error?.message ?? 'Evaluation is temporarily unavailable.' });
		}
		redirect(303, resolve('/(catalog)/specs/[id]', { id }));
	},
	retire: async (event) => {
		preventConsumerCaching(event);
		assertConsumerOrigin(event);
		requireConsumer(event);
		const response = await consumerClient(event).DELETE('/v1/specs/{id}', {
			params: { path: { id: event.params.id } }
		}).catch(() => null);
		if (response?.response.status === 401) consumerError(event, 401);
		if (response?.response.status !== 204) {
			return failed(response?.response.status ?? 503,
				{ message: response?.error?.message ?? 'Deletion is temporarily unavailable.' });
		}
		redirect(303, resolve('/(catalog)/watchlist'));
	}
};
