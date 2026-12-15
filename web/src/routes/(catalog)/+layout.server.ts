import { APP_ENV } from '$app/env/private';
import type { LayoutServerLoad } from './$types';

export const load: LayoutServerLoad = () => ({ reviewerAvailable: APP_ENV === 'local' || APP_ENV === 'test' });
