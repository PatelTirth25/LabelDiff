import type { components } from '../api.generated';

type Basis = components['schemas']['LabelBasis'];
type Source = components['schemas']['SourceSummary'];
type Pack = components['schemas']['LabelPack'];

const referenceNames: Record<string, string> = { per_100g: 'Per 100 g', per_100ml: 'Per 100 mL', per_serving: 'Per serving' };
const preparationNames: Record<string, string> = { as_sold: 'as sold', as_prepared: 'as prepared' };
const calendar = new Intl.DateTimeFormat('en-IN', { day: 'numeric', month: 'short', year: 'numeric', timeZone: 'UTC' });
const localCalendar = new Intl.DateTimeFormat('en-IN', { day: 'numeric', month: 'short', year: 'numeric', timeZone: 'Asia/Kolkata' });
const observedTime = new Intl.DateTimeFormat('en-IN', { day: 'numeric', month: 'short', year: 'numeric',
	hour: 'numeric', minute: '2-digit', timeZone: 'Asia/Kolkata', timeZoneName: 'short' });

export function fieldName(code: string) {
	const name = code.replaceAll('_', ' ');
	return name.charAt(0).toUpperCase() + name.slice(1);
}

export function displayUnit(unit: string) {
	return unit === 'kj' ? 'kJ' : unit === 'ml' ? 'mL' : unit === 'l' ? 'L' : unit;
}

export function basisLabel({ reference, preparation }: Basis) {
	return `${referenceNames[reference] ?? fieldName(reference)} · ${preparationNames[preparation] ?? fieldName(preparation)}`;
}

export function observedLabel(source: Source) {
	if (source.observed_on) return calendar.format(new Date(source.observed_on));
	if (source.observed_at) return observedTime.format(new Date(source.observed_at));
	return 'Unknown';
}

export function firstObserved(date: string | null | undefined) {
	return date ? calendar.format(new Date(date)) : 'Unknown';
}

export function recordedLabel(instant: string) {
	return localCalendar.format(new Date(instant));
}

export function sourceKind(source: Source) {
	return source.kind === 'label_transcription' ? 'Reviewed label transcription' : 'Imported source record';
}

export function labelPack(pack: Pack | null | undefined) {
	if (!pack) return 'Unknown';
	const each = `${pack.each.amount} ${displayUnit(pack.each.unit)}`;
	return pack.count > 1 ? `${pack.count} × ${each}` : each;
}
