// The pages shown when the application cannot draw its own error screen, built from the language
// file and the compiled stylesheet:
//   public/errors/unavailable.html   for the web server, while the application is down
//   resources/views/errors/*.html    for the framework, when the data every page shares fails
// Each holds everything it shows: nothing else can be relied on at that moment.
import { mkdir, readFile, writeFile } from 'node:fs/promises';
import { pathToFileURL } from 'node:url';

const root = new URL('../', import.meta.url);
const APP_NAME = process.env.VITE_APP_NAME ?? 'SocialRust';

// The same choice the application makes before its first paint.
const theme = `const theme = localStorage.getItem('theme');
document.documentElement.classList.toggle('dark', theme === 'dark' || (!theme && matchMedia('(prefers-color-scheme: dark)').matches));`;

const escape = (text) => text.replace(/[&<>"]/g, (c) => `&#${c.charCodeAt(0)};`);

/**
 * `code` is markup-safe text above the title. `retry` offers the address again, which only asks
 * for it and so repeats no submission.
 */
export function errorPage({ strings, locale, css, icon, title, text, code = '', retry }) {
    const t = (key) => escape(strings[key]);
    const home = `<a href="/" class="btn ${retry ? 'btn-secondary' : 'btn-primary'}">${t('nav.home')}</a>`;
    const again = retry ? `<a href="" class="btn btn-primary">${t('state.retry')}</a>` : '';
    const logo = icon.replace('<svg ', '<svg width="56" height="56" aria-hidden="true" ');

    return `<!DOCTYPE html>
<html lang="${locale.replace('_', '-')}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover">
<meta name="robots" content="noindex">
<title>${t(title)} | ${escape(APP_NAME)}</title>
<link rel="icon" href="data:image/svg+xml,${encodeURIComponent(icon.trim())}">
<script>${theme}</script>
<style>${css}</style>
</head>
<body>
<main class="guest-page guest-focused">
<div class="card-body guest-card">
<div class="error-page">
${logo}
<p class="error-code">${code || escape(APP_NAME)}</p>
<h1 class="title-page">${t(title)}</h1>
<p role="alert">${t(text)}</p>
<div class="error-actions">${again}${home}</div>
</div>
</div>
</main>
</body>
</html>
`;
}

async function build() {
    const read = (path) => readFile(new URL(path, root), 'utf8');
    // As the application does: a language that is not on offer falls back to English.
    const offered = JSON.parse(await read('lang/locales.json'));
    const locale = Object.hasOwn(offered, process.env.APP_LOCALE ?? '') ? process.env.APP_LOCALE : 'en';
    const strings = JSON.parse(await read(`lang/${locale}.json`));
    const manifest = JSON.parse(await read('public/build/manifest.json'));
    const css = await read(`public/build/${manifest['resources/scss/app.scss'].file}`);
    const icon = await read('public/favicon.svg');
    const shared = { strings, locale, css, icon };

    // Framework views are templates: the stylesheet and script must pass through untouched.
    const raw = (text) => `{% raw %}${text}{% endraw %}`;
    const view = (options) =>
        errorPage({
            ...shared,
            ...options,
            css: raw(css),
            code: escape(strings['error.code']).replace(':status', '{{ status }}'),
        });

    await mkdir(new URL('public/errors/', root), { recursive: true });
    await mkdir(new URL('resources/views/errors/', root), { recursive: true });
    await writeFile(
        new URL('public/errors/unavailable.html', root),
        errorPage({ ...shared, title: 'error.503_title', text: 'error.503', retry: true }),
    );
    await writeFile(
        new URL('resources/views/errors/4xx.html', root),
        view({ title: 'state.error_title', text: 'error.generic', retry: false }),
    );
    await writeFile(
        new URL('resources/views/errors/503.html', root),
        view({ title: 'error.503_title', text: 'error.503', retry: true }),
    );
    await writeFile(
        new URL('resources/views/errors/5xx.html', root),
        view({ title: 'error.500_title', text: 'error.500', retry: true }),
    );
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) await build();
