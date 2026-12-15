import { expect, test } from '@playwright/test';

const origin = process.env.LABELDIFF_STAGE_ORIGIN;
const key = process.env.LABELDIFF_STAGE_FIXTURE_KEY;

test.use({
	baseURL: origin,
	ignoreHTTPSErrors: true,
	launchOptions: { executablePath: process.env.LABELDIFF_CHROMIUM || undefined }
});

test('loads the TLS staging SSR page and calls the API with the browser session', async ({ page }) => {
	test.skip(!origin || !key, 'Run from the disposable staging fixture');
	await page.goto('/contributions/sign-in?next=%2Fwatchlist');
	await page.getByLabel('Account key').fill(key ?? '');
	const [signIn] = await Promise.all([
		page.waitForResponse((response) => response.request().method() === 'POST'),
		page.getByRole('button', { name: 'Sign in', exact: true }).click()
	]);
	expect(signIn.status()).toBe(303);
	await expect(page.getByRole('heading', { name: 'Saved specs and watchlist' })).toBeVisible();
	await expect(page.getByRole('link', { name: 'Restored private spec' })).toBeVisible();
	const status = await page.evaluate(async () => (await fetch('/v1/notifications')).status);
	expect(status).toBe(200);
	const cookies = await page.context().cookies();
	expect(cookies.some((cookie) => cookie.name === 'labeldiff_consumer' && cookie.secure && cookie.httpOnly)).toBe(true);
});
