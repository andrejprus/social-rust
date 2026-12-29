import inertia from '@inertiajs/vite';
import react from '@vitejs/plugin-react';
import laravel from 'laravel-vite-plugin';
import tailwindcss from '@tailwindcss/postcss';
import { defineConfig, lazyPlugins, loadEnv } from 'vite-plus';

// Where the Vite dev server appears on the application's own host.
const devPath = '/__vite';
const devPort = 5273;

export default defineConfig(({ command, mode, isSsrBuild }) => {
    // Behind an HTTPS proxy the dev server is served from the same origin as the app,
    // so the browser never talks to another host.
    const env = loadEnv(mode, process.cwd(), ['APP_', 'INERTIA_']);
    const appUrl = new URL(env.APP_URL ?? 'http://localhost');
    const ssr = new URL(env.INERTIA_SSR_URL ?? 'http://127.0.0.1:13715');
    const proxied = command === 'serve' && appUrl.protocol === 'https:';

    return {
        base: proxied ? `${devPath}/` : undefined,
        // Sass compiles the single .scss file first, then Tailwind processes the result.
        css: { postcss: { plugins: [tailwindcss()] } },
        lint: {
            ignorePatterns: [
                'public/**',
                'bootstrap/ssr/**',
                'storage/**',
                'target/**',
                '.tools/**',
                'tests/.sandbox/**',
                'tests/reports/**',
            ],
            options: { denyWarnings: true, typeAware: true, typeCheck: true },
        },
        fmt: {
            printWidth: 120,
            tabWidth: 4,
            singleQuote: true,
            ignorePatterns: ['**/*.md', 'resources/views/**', '.tools/**', 'tests/.sandbox/**', 'tests/reports/**'],
        },
        plugins: lazyPlugins(() => [
            {
                // The server renders through `<hot URL>/__inertia_ssr`, which carries the
                // base path; Inertia registers its endpoint without it.
                name: 'ssr-endpoint-under-base',
                configureServer(server) {
                    server.middlewares.use((req, _res, next) => {
                        if (req.url === `${devPath}/__inertia_ssr`) req.url = '/__inertia_ssr';
                        next();
                    });
                },
            },
            laravel({
                input: ['resources/scss/app.scss', 'resources/js/app.tsx'],
                refresh: ['resources/views/**', 'lang/**'],
                detectTls: false,
            }),
            inertia({ ssr: { host: ssr.hostname, port: Number(ssr.port) } }),
            react(),
        ]),
        ssr: isSsrBuild ? { noExternal: true } : undefined,
        server: {
            host: '127.0.0.1',
            port: devPort,
            strictPort: true,
            origin: proxied ? appUrl.origin : undefined,
            allowedHosts: [appUrl.hostname],
            hmr: proxied ? { protocol: 'wss', host: appUrl.hostname, clientPort: 443 } : undefined,
            watch: { ignored: ['**/storage/**', '**/target/**'] },
        },
    };
});
