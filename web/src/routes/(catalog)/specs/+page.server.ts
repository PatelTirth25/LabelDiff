import { fail } from '@sveltejs/kit';
import type { components } from '../../../lib/api.generated';
import { publicCatalog } from '../../../lib/server/catalog';
import type { Actions, PageServerLoad } from './$types';

type Spec = components['schemas']['PurchaseSpec'];
type Rule = components['schemas']['Requirement'];
type Location = components['schemas']['LocationScope'];

const initial = {
	category: 'peanut_butter', texture: '', protein: '', protein_op: 'gte',
	palm: '', sugar: '', budget: '', scope: 'national', state: '', city: '', code: '', age: '7'
};

export const load: PageServerLoad = ({ request, setHeaders }) => {
	if (request.method !== 'POST') setHeaders({ 'cache-control': 'private, no-store' });
	return { initial };
};

function read(form: FormData, name: string, fallback = '') {
	const value = form.get(name);
	return typeof value === 'string' ? value.trim() : fallback;
}

function valuesFrom(form: FormData) {
	const values = { ...initial };
	for (const key of Object.keys(initial) as (keyof typeof initial)[]) {
		values[key] = read(form, key, initial[key]);
	}
	return values;
}

function locationFor(values: typeof initial): Location | null {
	switch (values.scope) {
		case 'national':
			return { scope: 'national' };
		case 'city':
			return /^[A-Z]{2}$/i.test(values.state) && values.city
				? { scope: 'city', state: values.state, city: values.city } : null;
		case 'postal_code':
			return /^[1-9][0-9]{5}$/.test(values.code) ? { scope: 'postal_code', code: values.code } : null;
		default:
			return null;
	}
}

function specification(values: typeof initial): Spec | string {
	const { category, texture, protein, protein_op, sugar, palm, budget, age } = values;
	if (category !== 'peanut_butter' && category !== 'protein_bars') return 'Choose a supported product category.';
	const requirements: Rule[] = [];
	if (category === 'peanut_butter' && texture) {
		if (texture !== 'crunchy' && texture !== 'smooth') return 'Choose crunchy or smooth texture.';
		requirements.push({ id: 'texture', field: 'variant.texture', op: 'eq', value: texture });
	}
	if (protein) {
		if (!/^\d{1,3}(?:\.\d{1,3})?$/.test(protein) || Number(protein) > 100 ||
			(protein_op !== 'gte' && protein_op !== 'lte')) {
			return 'Enter a protein limit between 0 and 100 g per 100 g, with up to three decimal places.';
		}
		requirements.push({ id: 'protein', field: 'nutrition.protein_per_100g_g', op: protein_op, value: protein });
	}
	if (sugar) {
		if (sugar !== 'listed' && sugar !== 'unlisted') return 'Choose a listed added sugar rule.';
		requirements.push({ id: 'sugar', field: 'ingredients.listed_added_sugar', op: 'eq', value: sugar === 'listed' });
	}
	if (palm) {
		if (palm !== 'listed' && palm !== 'unlisted') return 'Choose a listed palm oil rule.';
		requirements.push({ id: 'palm', field: 'ingredients.listed_palm_oil', op: 'eq', value: palm === 'listed' });
	}
	const spec: Spec = { schema_version: 1, name: 'PurchaseSpec preview', category, requirements };
	if (budget) {
		const location = locationFor(values);
		if (!location) return 'Enter a valid city and state code or a six-digit PIN code.';
		if (!/^\d{1,7}(?:\.\d{1,2})?$/.test(budget) || Number(budget) < 0.01 || Number(budget) > 1000000) {
			return 'Enter a budget between ₹0.01 and ₹1,000,000 per kg, with up to two decimal places.';
		}
		if (!/^(?:[1-9]|[12]\d|30)$/.test(age)) return 'Enter a price age from 1 to 30 days.';
		const [rupees, remainder = ''] = budget.split('.');
		const paise = Number(rupees + remainder.padEnd(2, '0'));
		requirements.push({ id: 'budget', field: 'price.per_kg_paise', op: 'lte', value: paise });
		spec.price_context = { currency: 'INR', market: 'IN', location_scope: location, max_age_days: Number(age) };
	}
	return requirements.length ? spec : 'Set at least one requirement to preview products.';
}

export const actions: Actions = {
	default: async ({ request, setHeaders }) => {
		setHeaders({ 'cache-control': 'private, no-store' });
		const fields = await request.formData().catch(() => null);
		if (!fields) return fail(400, { values: initial, message: 'Submit the preview form again.' });
		const values = valuesFrom(fields);
		const cursor = read(fields, 'cursor') || undefined;
		if (Object.values(values).some((value) => value.length > 128) || (cursor?.length ?? 0) > 128) {
			return fail(400, { values: initial, message: 'Check the length of the preview fields.' });
		}
		const spec = specification(values);
		if (typeof spec === 'string') return fail(400, { values, message: spec });
		const response = await publicCatalog(request).POST('/v1/specs/preview', { body: { spec, cursor, limit: 12 } }).catch(() => null);
		if (!response?.data) {
			return fail(response?.response.status ?? 503, {
				values, message: response?.error?.message ?? 'Preview is temporarily unavailable.'
			});
		}
		return { values, spec, preview: response.data };
	}
};
