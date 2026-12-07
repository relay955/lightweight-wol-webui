import adapter from '@sveltejs/adapter-static';
import { vitePreprocess } from '@sveltejs/vite-plugin-svelte';

const outputDir = process.env.WOL_FRONTEND_OUTPUT_DIR ?? 'static';

/** @type {import('@sveltejs/kit').Config} */
const config = {
	// Consult https://svelte.dev/docs/kit/integrations
	// for more information about preprocessors
    preprocess: vitePreprocess(),
    kit: {
        adapter: adapter({
            pages: outputDir,
            assets: outputDir,
            fallback: 'index.html'
        })
    }
};

export default config;
