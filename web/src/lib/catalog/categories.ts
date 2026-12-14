import type { components } from '../api.generated';

export type Category = components['schemas']['ApiCategory'];
export type Product = components['schemas']['Product'];

export const categories = [
	{ id: 'peanut_butter', slug: 'peanut-butter', name: 'Peanut butter', image: '/catalog/peanut-butter.webp' },
	{ id: 'protein_bars', slug: 'protein-bars', name: 'Protein bars', image: '/catalog/protein-bars.webp' }
] as const satisfies readonly { id: Category; slug: string; name: string; image: string }[];

export function packLabel(product: Pick<Product, 'each_amount' | 'each_unit' | 'pack_count'>) {
	const size = `${product.each_amount} ${product.each_unit}`;
	return product.pack_count > 1 ? `${product.pack_count} × ${size}` : size;
}
