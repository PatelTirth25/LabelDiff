import type { components } from '../api.generated';

type Reason = components['schemas']['EvaluationReason'];
type State = components['schemas']['MatchState'];
type Rule = components['schemas']['Requirement'];
type RuleValue = components['schemas']['RuleValue'];
type Location = components['schemas']['LocationScope'];

export const outcome: Record<State, string> = {
	match: 'Matches',
	mismatch: 'Does not match',
	unknown: 'Unknown'
};

export const explanation: Record<Reason, string> = {
	requirement_met: 'Meets this requirement.',
	value_differs: 'The reviewed declaration differs from the requirement.',
	below_minimum: 'Below the minimum.',
	above_maximum: 'Above the limit.',
	missing_declaration: 'The reviewed label has no declaration for this field.',
	missing_evidence: 'The catalog has no reviewed evidence for this value.',
	unreviewed_evidence: 'The evidence is awaiting review.',
	source_assertion: 'The available information comes from an imported source record.',
	unsupported_texture: 'The label does not identify a supported texture.',
	incompatible_nutrition_basis: 'The protein declaration uses a different unit or basis.',
	invalid_nutrition_value: 'The protein declaration is outside the supported range.',
	incomplete_ingredient_panel: 'The evidence does not establish a complete ingredient list.',
	ambiguous_ingredient: 'The ingredient list contains a term the taxonomy cannot resolve.',
	price_evidence_required: 'A sale-price context is needed.',
	missing_net_quantity: 'The reviewed label has no net quantity.',
	unsupported_pack_unit: 'This budget needs a pack quantity measured by weight.',
	invalid_net_quantity: 'The net quantity cannot be used for a per-kilogram calculation.',
	missing_sale_price: 'There is no mapped sale price for the selected location.',
	stale_sale_price: 'The latest sale observation is older than the selected limit.',
	offer_unavailable: 'The latest sale observation records the pack as unavailable.',
	offer_availability_unknown: 'Availability is unknown for the latest sale observation.',
	conditional_offer: 'The latest sale price requires a promotion or other condition.',
	offer_limit_exceeded: 'Too many listings are available to confirm a price on this preview.',
	label_limit_exceeded: 'Too many reviewed labels coexist to confirm a result on this preview.',
	all_rules_match: 'This reviewed label meets every requirement.',
	rule_mismatch: 'At least one requirement fails for this label.',
	rule_unknown: 'At least one requirement needs more evidence.',
	all_versions_match: 'Every evaluated label meets the requirements.',
	all_versions_mismatch: 'Every evaluated label fails at least one requirement.',
	competing_versions: 'The active labels give different outcomes.',
	no_versions: 'The catalog has no active reviewed label for this product.'
};

const indianNumber = new Intl.NumberFormat('en-IN');

export function rupees(paise: number | string) {
	const digits = String(paise).padStart(3, '0');
	return `₹${indianNumber.format(BigInt(digits.slice(0, -2)))}.${digits.slice(-2)}`;
}

export function ruleLabel(rule: Rule) {
	switch (rule.field) {
		case 'variant.texture':
			return `${rule.value === 'crunchy' ? 'Crunchy' : 'Smooth'} texture`;
		case 'nutrition.protein_per_100g_g':
			return `${rule.op === 'gte' ? 'At least' : 'At most'} ${rule.value} g protein per 100 g`;
		case 'ingredients.listed_added_sugar':
			return rule.value ? 'Added sugar listed' : 'No listed added sugar';
		case 'ingredients.listed_palm_oil':
			return rule.value ? 'Palm oil listed' : 'No listed palm oil';
		case 'price.per_kg_paise':
			return `Budget up to ${rupees(rule.value)}/kg`;
	}
}

export function observedValue(rule: Rule, value: RuleValue) {
	if (typeof value === 'boolean') return value ? 'Listed' : 'Not listed in the reviewed declaration';
	if (rule.field === 'nutrition.protein_per_100g_g') return `${value} g per 100 g`;
	return value === 'crunchy' ? 'Crunchy' : 'Smooth';
}

export function locationName(location: Location) {
	switch (location.scope) {
		case 'national': return 'India-wide';
		case 'city': return `${location.city.replace(/\b\p{L}/gu, (letter) => letter.toUpperCase())}, ${location.state}`;
		case 'postal_code': return `PIN ${location.code}`;
	}
}

export function observationAge(seconds: number) {
	const amount = seconds >= 86400 ? Math.floor(seconds / 86400) : Math.floor(seconds / 3600);
	const unit = seconds >= 86400 ? 'day' : 'hour';
	if (!amount) return 'Less than an hour old';
	return `${amount} ${unit}${amount === 1 ? '' : 's'} old`;
}
