import inertia from '@inertiajs/vite';
import react from '@vitejs/plugin-react';
import laravel from 'laravel-vite-plugin';
import tailwindcss from '@tailwindcss/vite';
import { defineConfig, lazyPlugins, loadEnv } from 'vite-plus';

// Where the Vite dev server appears on the application's own host.
const devPath = '/__vite';
const devPort = 5273;

export default defineConfig(({ command, mode, isSsrBuild }) => {
    // Behind an HTTPS proxy the dev server is served from the same origin as the app,
    // so the browser never talks to another host.
    const appUrl = new URL(loadEnv(mode, process.cwd(), 'APP_').APP_URL ?? 'http://localhost');
    const proxied = command === 'serve' && appUrl.protocol === 'https:';

    return {
        base: proxied ? `${devPath}/` : undefined,
        lint: {
            ignorePatterns: ['public/**', 'bootstrap/ssr/**', 'storage/**', 'target/**'],
            options: { denyWarnings: true, typeAware: true, typeCheck: true },
        },
        fmt: {
            printWidth: 120,
            tabWidth: 4,
            singleQuote: true,
            ignorePatterns: ['**/*.md', 'resources/views/**'],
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
                input: ['resources/css/app.css', 'resources/js/app.tsx'],
                refresh: ['resources/views/**', 'lang/**'],
                detectTls: false,
            }),
            inertia(),
            react(),
            tailwindcss(),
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
