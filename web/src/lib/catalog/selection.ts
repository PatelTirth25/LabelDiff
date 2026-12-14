export const maxSelections = 4;
const uuid = /^[\da-f]{8}(?:-[\da-f]{4}){3}-[\da-f]{12}$/i;

export function selectionKey(itemId: string, versionId: string) {
	return `${itemId}.${versionId}`;
}

export function parseSelection(key: string) {
	const [item_id, version_id, extra] = key.split('.');
	if (extra !== undefined || !uuid.test(item_id ?? '') || !uuid.test(version_id ?? '')) return null;
	return { key: selectionKey(item_id.toLowerCase(), version_id.toLowerCase()), item_id: item_id.toLowerCase(),
		version_id: version_id.toLowerCase() };
}
