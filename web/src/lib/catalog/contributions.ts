export const panels = {
	front: 'Front',
	gtin: 'Barcode',
	ingredients: 'Ingredients',
	nutrition: 'Nutrition',
	pack_details: 'Pack details'
};

const statuses: Record<string, string> = {
	pending: 'Pending review',
	needs_evidence: 'Needs more evidence',
	accepted: 'Accepted',
	corrected: 'Correction accepted',
	closed: 'Closed without publication'
};

export function contributionStatus(code: string) {
	return statuses[code] ?? 'Status unavailable';
}
