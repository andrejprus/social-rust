// Runs every check of the project. `node tools/verify.mjs --setup` first installs the browsers
// and cargo tools into the project folder. The test suite is read from tests/.
import { spawnSync } from 'node:child_process';
import { existsSync } from 'node:fs';
import { homedir } from 'node:os';
import { delimiter, join } from 'node:path';

const env = {
    ...process.env,
    PLAYWRIGHT_BROWSERS_PATH: '0',
    PATH: [process.env.PATH, join(homedir(), '.cargo', 'bin')].join(delimiter),
};
const run = (command, args, quiet = false) =>
    spawnSync(command, args, { stdio: quiet ? 'ignore' : 'inherit', env }).status === 0;
const bin = (name) => join('node_modules', '.bin', name);

if (process.argv.includes('--setup')) {
    const ok =
        run(bin('playwright'), ['install', 'chromium', 'firefox', 'webkit']) &&
        run('cargo', ['install', '--locked', '--root', '.tools', 'cargo-audit', 'cargo-deny']);
    process.exit(ok ? 0 : 1);
}

const tests = existsSync('tests/web');
const results = [];
const step = (name, command, args) => {
    console.log(`\n=== ${name} ===`);
    results.push([name, run(command, args) ? 'pass' : 'FAIL']);
};
const skip = (name, why) => results.push([name, `SKIPPED: ${why}`]);
const starts = (browser) =>
    run(
        process.execPath,
        ['-e', `require('playwright-core').${browser}.launch().then(b=>b.close(),()=>process.exit(1))`],
        true,
    );

step('rustfmt', 'cargo', ['fmt', '--check']);
step('clippy', 'cargo', ['clippy', '--all-targets', '--', '-D', 'warnings']);
step('Rust tests', 'cargo', ['test']);
if (existsSync('.tools/bin/cargo-audit')) step('cargo audit', '.tools/bin/cargo-audit', ['audit']);
else skip('cargo audit', 'run node tools/verify.mjs --setup');
if (existsSync('.tools/bin/cargo-deny') && tests) {
    step('cargo deny', '.tools/bin/cargo-deny', ['check', '--config', 'tests/deny.toml', 'bans', 'sources']);
} else skip('cargo deny', 'needs tests/ and node tools/verify.mjs --setup');
step('npm audit', 'npm', ['audit']);
step('TypeScript', bin('tsc'), ['--noEmit']);
if (tests) step('TypeScript (tests)', bin('tsc'), ['--noEmit', '-p', 'tests/tsconfig.json']);
step('lint and format', bin('vp'), ['check']);
step('production build and SSR bundle', 'npm', ['run', 'build:ssr']);
step('changelog', process.execPath, ['tools/changelog.mjs', '--check']);

if (tests) {
    step('unit and project rule tests', bin('vp'), ['test', 'run', '-c', 'tests/web/vitest.config.ts']);
    step('debug binary for browser tests', 'cargo', ['build']);
    const projects = ['chromium', 'webkit', 'firefox'].filter((browser) => {
        if (starts(browser)) return true;
        skip(`browser tests (${browser})`, 'the browser does not start on this machine');
        return false;
    });
    if (run('curl', ['-fsS', '-o', '/dev/null', 'https://social-rust.test/up'], true)) projects.push('live');
    else skip('browser tests (live site)', 'https://social-rust.test is not running');
    step(`browser tests (${projects.join(', ')})`, bin('playwright'), [
        'test',
        '-c',
        'tests/e2e/playwright.config.ts',
        ...projects.flatMap((project) => ['--project', project]),
    ]);
} else {
    results.push(['unit, rule and browser tests', 'FAIL: no tests/ folder found']);
}

console.log('\nSummary');
for (const [name, result] of results) console.log(`  ${result.padEnd(6)} ${name}`);
process.exit(results.some(([, result]) => result.startsWith('FAIL')) ? 1 : 0);
