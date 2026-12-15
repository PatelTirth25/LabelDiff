import { defineEnvVars } from '@sveltejs/kit/env';

export const variables = defineEnvVars({
	APP_ENV: { schema: (value) => value ?? 'production' },
	API_INTERNAL_ORIGIN: {
		schema: (value) => value ?? 'http://127.0.0.1:8080'
	}
});
