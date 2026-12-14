import { error } from '@sveltejs/kit';
import { categories } from '../../../lib/catalog/categories';
import { catalogPage } from '../../../lib/server/catalog';
import type { PageServerLoad } from './$types';

export const load: PageServerLoad = async (event) => {
	const choice = event.url.searchParams.get('category');
	const category = categories.find(({ id }) => id === choice);
	if (choice && !category) error(400, 'Choose one of the available categories.');
	return { ...await catalogPage(event, category?.id), canonical: event.url.origin + event.url.pathname };
};
