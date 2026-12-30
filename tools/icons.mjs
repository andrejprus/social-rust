// Stops the build when an icon key is used that the registry does not have, or when a screen
// of the application has no icon. TypeScript checks the keys written in components; this also
// reads the keys the server sends and the list of routes.
import { readdir, readFile } from 'node:fs/promises';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import ts from 'typescript';

// Not `new URL(…, import.meta.url)`, which a bundler reads as the address of an asset.
const root = join(dirname(fileURLToPath(import.meta.url)), '..', '/');
const read = (path) => readFile(join(root, path), 'utf8');

async function walk(directory) {
    const entries = await readdir(join(root, directory), { withFileTypes: true });
    const found = await Promise.all(
        entries.map((entry) => {
            const path = join(directory, entry.name);
            return entry.isDirectory() ? walk(path) : [path];
        }),
    );
    return found.flat();
}

const parse = async (path) =>
    ts.createSourceFile(path, await read(path), ts.ScriptTarget.Latest, true, ts.ScriptKind.TSX);

function each(node, visit) {
    visit(node);
    ts.forEachChild(node, (child) => each(child, visit));
}

/** The keys of the `...Icons` objects of the registry, and the objects named `routeIcons`. */
async function objectsNamed(path, matches) {
    const entries = [];
    each(await parse(path), (node) => {
        if (
            ts.isVariableDeclaration(node) &&
            matches(node.name.getText()) &&
            node.initializer &&
            ts.isObjectLiteralExpression(node.initializer)
        ) {
            for (const property of node.initializer.properties) {
                if (ts.isPropertyAssignment(property)) {
                    const name = property.name;
                    entries.push([ts.isStringLiteral(name) ? name.text : name.getText(), property.initializer]);
                }
            }
        }
    });
    return entries;
}

/** The string literals an expression can stand for. */
function literals(node) {
    if (!node) return [];
    if (ts.isStringLiteral(node)) return [node.text];
    if (ts.isJsxExpression(node) || ts.isParenthesizedExpression(node)) return literals(node.expression);
    if (ts.isConditionalExpression(node)) return [...literals(node.whenTrue), ...literals(node.whenFalse)];
    return [];
}

export async function problems() {
    const registry = await objectsNamed('resources/js/components/AppIcon.tsx', (name) => name.endsWith('Icons'));
    const known = new Set(registry.map(([key]) => key));
    // `theme` is the icon that follows the colour theme, drawn from two keys of the registry.
    known.add('theme');
    const found = [];
    const need = (key, where) => known.has(key) || found.push(`${where}: unknown icon "${key}"`);

    for (const file of (await walk('resources/js')).filter((f) => /\.tsx?$/.test(f))) {
        each(await parse(file), (node) => {
            if (ts.isJsxAttribute(node)) {
                const name = node.name.getText();
                const onIcon = node.parent.parent.tagName?.getText() === 'AppIcon';
                if (name === 'icon' || (name === 'name' && onIcon)) {
                    literals(node.initializer).forEach((key) => need(key, file));
                }
            } else if (ts.isPropertyAssignment(node) && node.name.getText() === 'icon') {
                literals(node.initializer).forEach((key) => need(key, file));
            }
        });
    }

    for (const file of (await walk('src')).filter((f) => f.endsWith('.rs'))) {
        for (const [, key] of (await read(file)).matchAll(/\bicon:\s*"([^"]*)"/g)) need(key, file);
    }

    const map = await objectsNamed('resources/js/lib/routes.ts', (name) => name === 'routeIcons');
    map.forEach(([, value]) => literals(value).forEach((key) => need(key, 'resources/js/lib/routes.ts')));
    const mapped = new Set(map.map(([route]) => route));
    const silent = await read('resources/js/lib/routes.ts');
    const data = silent.match(/dataRoutes = \[([^\]]*)\]/)?.[1] ?? '';
    for (const [, route] of (await read('src/routes/web.rs')).matchAll(/[.\s]get\(\s*"([^"]+)"/g)) {
        if (!mapped.has(route) && !data.includes(`'${route}'`)) {
            found.push(`src/routes/web.rs: the route ${route} has no icon in resources/js/lib/routes.ts`);
        }
    }

    return found;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
    const found = await problems();
    if (found.length > 0) {
        console.error(found.join('\n'));
        process.exit(1);
    }
}
