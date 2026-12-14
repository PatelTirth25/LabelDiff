import type { components } from '../api.generated';

type Spec = components['schemas']['PurchaseSpec'];
type Rule = components['schemas']['Requirement'];
type Location = components['schemas']['LocationScope'];

export const initial = {
	name: '',
	category: 'peanut_butter', texture: '', protein: '', protein_op: 'gte',
	palm: '', sugar: '', budget: '', scope: 'national', state: '', city: '', code: '', age: '7'
};

export function read(form: FormData, name: string, fallback = '') {
	const value = form.get(name);
	return typeof value === 'string' ? value.trim() : fallback;
}

export function valuesFrom(form: FormData) {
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

export function specification(values: typeof initial): Spec | string {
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
	const spec: Spec = { schema_version: 1, name: values.name || 'PurchaseSpec preview', category, requirements };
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

export type SpecValues = typeof initial;

export function editableRules(spec: Spec) {
	return new Set(spec.requirements.map(({ field }) => field)).size === spec.requirements.length;
}

export function valuesFor(spec: Spec): SpecValues {
	const values = { ...initial, name: spec.name, category: spec.category };
	for (const rule of spec.requirements) {
		switch (rule.field) {
			case 'variant.texture':
				values.texture = rule.value;
				break;
			case 'nutrition.protein_per_100g_g':
				values.protein = rule.value;
				values.protein_op = rule.op;
				break;
			case 'ingredients.listed_added_sugar':
				values.sugar = rule.value ? 'listed' : 'unlisted';
				break;
			case 'ingredients.listed_palm_oil':
				values.palm = rule.value ? 'listed' : 'unlisted';
				break;
			case 'price.per_kg_paise': {
				const digits = String(rule.value).padStart(3, '0');
				values.budget = `${digits.slice(0, -2)}.${digits.slice(-2)}`;
				break;
			}
		}
	}
	if (spec.price_context) {
		values.age = String(spec.price_context.max_age_days);
		const location = spec.price_context.location_scope;
		values.scope = location.scope;
		if (location.scope === 'city') {
			values.city = location.city;
			values.state = location.state;
		} else if (location.scope === 'postal_code') {
			values.code = location.code;
		}
	}
	return values;
}

export function reviseSpecification(previous: Spec, values: SpecValues): Spec | string {
	if (!values.name) return 'Enter a name for this specification.';
	if (!editableRules(previous)) return { ...previous, name: values.name };
	const updated = specification(values);
	if (typeof updated === 'string') return updated;
	const identities = new Map(previous.requirements.map((rule) => [rule.field, rule.id]));
	const used = new Set(identities.values());
	for (const rule of updated.requirements) {
		const existing = identities.get(rule.field);
		if (existing) {
			rule.id = existing;
			continue;
		}
		const base = rule.id;
		let suffix = 1;
		while (used.has(rule.id)) rule.id = `${base}-${suffix++}`;
		used.add(rule.id);
	}
	return updated;
}
