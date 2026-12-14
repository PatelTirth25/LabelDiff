import { error } from '@sveltejs/kit';
import { categories } from '../../../../lib/catalog/categories';
import { catalogPage } from '../../../../lib/server/catalog';
import type { PageServerLoad } from './$types';

export const load: PageServerLoad = async (event) => {
	const category = categories.find(({ slug }) => slug === event.params.slug);
	if (!category) error(404, 'This category is unavailable.');
	return { ...await catalogPage(event, category.id), heading: category.name, image: category.image,
		canonical: event.url.origin + event.url.pathname };
};
