import { devices, expect, test } from '@playwright/test';

const origin = process.env.LABELDIFF_SAVED_ORIGIN;
const item = process.env.LABELDIFF_WATCH_ITEM;
if (!origin || !item) throw new Error('Run this test with make test-m4-e2e.');

test.use({
	...devices['Pixel 7'],
	viewport: { width: 375, height: 820 },
	baseURL: origin,
	launchOptions: { executablePath: process.env.LABELDIFF_CHROMIUM || undefined }
});

test('previews, saves, revises and watches with owner-scoped history on mobile', async ({ page, browser }) => {
	await page.goto('/contributions/sign-in?next=%2Fspecs');
	await page.getByRole('button', { name: 'Create account' }).click();
	await expect(page.getByLabel('Your account key')).toHaveValue(/^[\da-f]{64}$/);
	await page.getByRole('link', { name: 'Continue' }).click();
	await page.getByLabel('Specification name').fill('Mobile budget');
	await page.getByLabel('Protein (g per 100 g)').fill('25');
	await page.getByLabel('Maximum budget (₹ per kg)').fill('500');
	await page.getByRole('button', { name: 'Preview products' }).click();
	const exact = page.getByRole('article').filter({ hasText: 'Exact budget' });
	await expect(exact).toContainText('₹500.00/kg');
	await page.getByRole('button', { name: 'Save specification' }).click();
	const savedPage = page.url();
	await expect(page.getByRole('heading', { name: 'Mobile budget' })).toBeVisible();
	await expect(page.getByRole('heading', { name: 'Saved results' })).toBeVisible();
	await expect(exact).toContainText('At evaluation · Matches');
	await expect(page.getByRole('article').filter({ hasText: 'Stale offer' })).toContainText('Price evidence is stale.');

	await page.getByText('Edit specification', { exact: true }).click();
	await page.getByLabel('Specification name').fill('Mobile budget revised');
	await page.getByLabel('Protein (g per 100 g)').fill('29');
	await page.getByRole('button', { name: 'Save revision' }).click();
	await expect(page.getByRole('heading', { name: 'Mobile budget revised' })).toBeVisible();
	await expect(exact).toContainText('Below the minimum.');
	await page.getByRole('link', { name: /^Revision 1 ·/ }).click();
	await expect(page.getByRole('heading', { name: 'Mobile budget', exact: true })).toBeVisible();
	await expect(exact).toContainText('At evaluation · Matches');
	await page.getByRole('link', { name: 'Open current revision' }).click();
	await page.getByRole('button', { name: 'Evaluate again' }).click();
	await expect(page.getByText('Recent evaluations for this revision')).toBeVisible();

	await page.goto(`/products/${item}`);
	await page.getByRole('link', { name: 'Add to watchlist' }).click();
	await page.getByRole('button', { name: 'Watch this product' }).click();
	await expect(page.getByRole('heading', { name: 'Exact budget', exact: false })).toBeVisible();
	await expect(page.getByRole('link', { name: 'Result for Mobile budget revised' })).toBeVisible();
	expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(375);

	const outsider = await browser.newPage({ baseURL: origin });
	try {
		await outsider.goto('/contributions/sign-in?next=%2Fwatchlist');
		await outsider.getByRole('button', { name: 'Create account' }).click();
		await outsider.getByRole('link', { name: 'Continue' }).click();
		await expect(outsider.getByText('No saved specifications on this page.')).toBeVisible();
		await expect(outsider.getByText('No watched products on this page.')).toBeVisible();
		expect((await outsider.goto(savedPage))?.status()).toBe(404);
	} finally {
		await outsider.close();
	}

	await page.getByRole('link', { name: 'Result for Mobile budget revised' }).click();
	await page.getByText('Delete specification', { exact: true }).click();
	await page.getByRole('button', { name: 'Confirm deletion' }).click();
	await expect(page.getByText('No saved specifications on this page.')).toBeVisible();
	await expect(page.getByText('No saved evaluation for this product.')).toBeVisible();
	await page.getByRole('button', { name: 'Remove Exact budget' }).click();
	await expect(page.getByText('No watched products on this page.')).toBeVisible();
	await page.getByRole('button', { name: 'Sign out' }).click();
	await page.goto(savedPage);
	await expect(page).toHaveURL(/\/contributions\/sign-in\?next=/);
	await expect(page.getByRole('heading', { name: 'Sign in to your account' })).toBeVisible();
});
