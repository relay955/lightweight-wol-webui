import adapter from '@sveltejs/adapter-static';
import { vitePreprocess } from '@sveltejs/vite-plugin-svelte';

const outputDir = process.env.WOL_FRONTEND_OUTPUT_DIR ?? 'build';
// The server and client builds can load the config separately. Share one version across both.
const buildVersion = (process.env.WOL_FRONTEND_BUILD_VERSION ??= Date.now().toString());

/** @type {import('@sveltejs/kit').Config} */
const config = {
	// Consult https://svelte.dev/docs/kit/integrations
	// for more information about preprocessors
    preprocess: vitePreprocess(),
    kit: {
        version: { name: buildVersion },
        adapter: adapter({
            pages: outputDir,
            assets: outputDir,
            fallback: 'index.html'
        })
    }
};

export default config;
