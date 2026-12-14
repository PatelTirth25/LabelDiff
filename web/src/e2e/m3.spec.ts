import { devices, expect, test } from '@playwright/test';

type Fixture = {
	origin: string;
	label: string;
	imported: string;
	historyItem: string;
	publicImage: string;
	gtin: string;
	image: string;
	barcode: string;
};

const configuredFixture = process.env.LABELDIFF_M3_FIXTURE;
if (!configuredFixture) throw new Error('Run the mobile tests with make test-m3-e2e.');
const fixture = JSON.parse(configuredFixture) as Fixture;

test.use({
	...devices['Pixel 7'],
	viewport: { width: 375, height: 820 },
	baseURL: fixture.origin,
	launchOptions: { executablePath: process.env.LABELDIFF_CHROMIUM || undefined }
});

test('finds and compares reviewed products, opens evidence and history, and submits a private correction', async ({ page, browser }) => {
	await page.goto('/search');
	await page.getByLabel('Product name').fill('groundnut butter');
	await page.getByRole('button', { name: 'Search' }).click();
	await expect(page.getByText('12 products on this page')).toBeVisible();
	const product = page.locator(`a[href="/products/${fixture.label}"]`);
	await product.click();
	await expect(page.getByRole('heading', { name: 'Peanut Butter', exact: true })).toBeVisible();
	const evidence = page.locator(`a[href="/v1/evidence/${fixture.publicImage}/preview"]`);
	await expect(evidence).toBeVisible();
	const preview = await page.request.get(`/v1/evidence/${fixture.publicImage}/preview`);
	expect(preview.headers()['content-type']).toBe('image/jpeg');

	await page.getByRole('link', { name: 'Compare this label' }).click();
	await page.getByLabel('Brand or product').fill('Protein Bar');
	await page.getByRole('button', { name: 'Search', exact: true }).click();
	await expect(page).toHaveURL(/q=Protein\+Bar/);
	await page.locator(`button[name="choose"][value="${fixture.imported}"]`).click();
	const version = page.locator(`#add-label option[value^="${fixture.imported}."]`);
	const selected = await version.getAttribute('value');
	expect(selected?.startsWith(`${fixture.imported}.`)).toBe(true);
	await page.locator('#add-label').selectOption(selected ?? '');
	await page.getByRole('button', { name: 'Add label' }).click();
	const table = page.getByRole('table');
	await expect(table).toContainText('70 g');
	await expect(table).toContainText('Pack price missing');
	await page.locator('#price-0').fill('140');
	await page.getByRole('button', { name: 'Update prices' }).click();
	await expect(table).toContainText('₹2');
	await page.reload();
	await expect(table).toContainText('₹2');
	expect(new URL(page.url()).searchParams.getAll('items')).toHaveLength(2);
	expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(375);

	await page.goto(`/products/${fixture.historyItem}`);
	await page.getByRole('link', { name: 'Label history' }).click();
	await expect(page.getByText('First observed 10 Dec 2026')).toBeVisible();
	await page.getByRole('link', { name: 'See transcription correction' }).click();
	await expect(page.getByText('The second label corrects the transcription of the first.')).toBeVisible();

	await page.goto(`/products/${fixture.label}`);
	await page.getByRole('link', { name: 'Request a correction' }).click();
	await page.getByRole('button', { name: 'Create account' }).click();
	const key = await page.getByLabel('Your account key').inputValue();
	expect(key).toMatch(/^[a-f0-9]{64}$/);
	await page.getByRole('link', { name: 'Continue' }).click();
	await expect(page.getByRole('heading', { name: 'Request a correction' })).toBeVisible();
	await page.getByLabel('Full ingredient list in label order').fill('Roasted peanuts\nFixture sea salt');
	await page.getByLabel('Notes for the reviewer').fill('Private mobile fixture note');
	await page.getByRole('checkbox').check();
	await page.getByRole('button', { name: 'Submit for review' }).click();
	await expect(page.getByText('Pending review')).toBeVisible();
	const privatePage = page.url();
	await page.getByLabel('Label panel', { exact: true }).selectOption('ingredients');
	await page.getByLabel('JPEG or PNG, up to 5 MiB').setInputFiles(fixture.image);
	await page.getByRole('button', { name: 'Attach private photo' }).click();
	await expect(page.getByText('Private image attached.')).toBeVisible();
	const photo = await page.getByRole('link', { name: 'Ingredients image' }).getAttribute('href');
	expect(photo).toBeTruthy();
	const owned = await page.request.get(photo ?? '');
	expect(owned.status()).toBe(200);
	expect(owned.headers()['cache-control']).toBe('private, no-store');

	const outsider = await browser.newPage({ baseURL: fixture.origin });
	try {
		await outsider.goto('/contributions/sign-in');
		await outsider.getByRole('button', { name: 'Create account' }).click();
		await outsider.getByRole('link', { name: 'Continue' }).click();
		await expect(outsider.getByText('Your submissions will appear here.')).toBeVisible();
		expect((await outsider.goto(privatePage))?.status()).toBe(404);
		expect((await outsider.request.get(photo ?? '')).status()).toBe(404);
	} finally {
		await outsider.close();
	}

	await page.getByRole('link', { name: 'My contributions' }).first().click();
	await expect(page.getByText('Pending review')).toBeVisible();
	await page.getByRole('button', { name: 'Sign out' }).click();
	await page.goto(privatePage);
	await page.getByLabel('Account key', { exact: true }).fill(key);
	await page.getByRole('button', { name: 'Sign in', exact: true }).click();
	await expect(page).toHaveURL(privatePage);
	await expect(page.getByRole('link', { name: 'Ingredients image' })).toBeVisible();
	await page.goto(`/products/${fixture.label}`);
	await expect(page.getByText('Fixture sea salt')).toHaveCount(0);
	await expect(page.getByText('Private mobile fixture note')).toHaveCount(0);
});

test('decodes an EAN-13 from a media stream and stops capture', async ({ page }) => {
	await page.addInitScript((modules) => {
		Object.defineProperty(navigator.mediaDevices, 'getUserMedia', {
			value: () => {
				const canvas = document.createElement('canvas');
				canvas.width = 640;
				canvas.height = 360;
				const ctx = canvas.getContext('2d');
				if (!ctx) throw new Error('Canvas is unavailable.');
				const draw = () => {
					ctx.fillStyle = 'white';
					ctx.fillRect(0, 0, canvas.width, canvas.height);
					ctx.fillStyle = 'black';
					for (const [index, bit] of Array.from(modules).entries()) {
						if (bit === '1') ctx.fillRect(130 + index * 4, 75, 4, 210);
					}
				};
				draw();
				const stream = canvas.captureStream(15);
				const interval = window.setInterval(draw, 65);
				const [track] = stream.getVideoTracks();
				const stop = track.stop.bind(track);
				track.stop = () => {
					window.clearInterval(interval);
					stop();
					sessionStorage.setItem('labeldiff-fixture-camera-stopped', '1');
				};
				return Promise.resolve(stream);
			}
		});
	}, fixture.barcode);
	await page.goto('/scan');
	await page.getByRole('button', { name: 'Start camera' }).click();
	await expect(page).toHaveURL(`${fixture.origin}/products/${fixture.label}`, { timeout: 15000 });
	expect(await page.evaluate(() => sessionStorage.getItem('labeldiff-fixture-camera-stopped'))).toBe('1');
	await expect(page.getByRole('heading', { name: 'Peanut Butter', exact: true })).toBeVisible();
});

test('falls back to manual entry when camera permission is denied', async ({ page }) => {
	await page.addInitScript(() => {
		Object.defineProperty(navigator.mediaDevices, 'getUserMedia', {
			value: () => Promise.reject(new DOMException('Test camera denial', 'NotAllowedError'))
		});
	});
	await page.goto('/scan');
	await page.getByRole('button', { name: 'Start camera' }).click();
	const input = page.getByLabel('Barcode digits');
	await expect(page.getByText('Camera access was denied. Enter the barcode below.')).toBeVisible();
	await expect(input).toBeFocused();
	await input.fill('9990000000000');
	await page.getByRole('button', { name: 'Look up' }).click();
	await expect(page.getByText(/valid check digit/)).toBeVisible();
	await input.fill(fixture.gtin);
	await page.getByRole('button', { name: 'Look up' }).click();
	await expect(page).toHaveURL(`${fixture.origin}/products/${fixture.label}`);
});
