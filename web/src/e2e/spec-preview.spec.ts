import { devices, expect, test } from '@playwright/test';

const origin = process.env.LABELDIFF_PREVIEW_ORIGIN;
if (!origin) throw new Error('Run this test with make test-m4-e2e.');

test.use({
	...devices['Pixel 7'],
	viewport: { width: 375, height: 820 },
	baseURL: origin,
	launchOptions: { executablePath: process.env.LABELDIFF_CHROMIUM || undefined }
});

test('changes typed label and price filters and reads explanations on mobile', async ({ page }) => {
	await page.goto('/');
	await page.getByRole('link', { name: 'PurchaseSpec' }).click();
	await page.getByLabel('Protein (g per 100 g)').fill('25');
	await page.getByLabel('Maximum budget (₹ per kg)').fill('500');
	await page.getByRole('button', { name: 'Preview products' }).click();

	const exact = page.getByRole('article').filter({ hasText: 'Exact budget' });
	const expensive = page.getByRole('article').filter({ hasText: 'One paise above' });
	const stale = page.getByRole('article').filter({ hasText: 'Stale offer' });
	await expect(exact).toContainText('Every evaluated label meets the requirements.');
	await expect(exact).toContainText('₹500.00/kg');
	await expect(expensive).toContainText('Above the limit.');
	await expect(expensive).toContainText('≈₹500.03/kg');
	await expect(stale).toContainText('The latest sale observation is older');
	await expect(exact.getByRole('link', { name: 'Open reviewed label' })).toHaveAttribute('href', /\?version=/);

	await page.getByLabel('Maximum budget (₹ per kg)').fill('501');
	await page.getByRole('button', { name: 'Preview products' }).click();
	await expect(expensive).toContainText('Every evaluated label meets the requirements.');
	await page.getByLabel('Protein (g per 100 g)').fill('29');
	await page.getByRole('button', { name: 'Preview products' }).click();
	await expect(exact).toContainText('Below the minimum.');

	await page.getByLabel('Product category').selectOption('protein_bars');
	await expect(page.getByLabel('Texture', { exact: true })).toHaveCount(0);
	await page.getByLabel('Protein (g per 100 g)').fill('25');
	await page.getByLabel('Maximum budget (₹ per kg)').fill('');
	await page.getByRole('button', { name: 'Preview products' }).click();
	await expect(page.getByRole('article')).toHaveCount(1);
	await expect(page.getByRole('article')).toContainText('Fixture bar');
	await expect(page.getByRole('article')).toContainText('Every evaluated label meets the requirements.');
	expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(375);
	const protein = page.getByLabel('Protein (g per 100 g)');
	await protein.fill('101');
	expect(await protein.evaluate((input: HTMLInputElement) => input.validity.rangeOverflow)).toBe(true);
});
