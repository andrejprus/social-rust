// The update history. CHANGELOG.md is the source; the README "Changelog" section is generated from it.
//   node tools/changelog.mjs --add "Module" "Change" ["Another change"]
//   node tools/changelog.mjs --check
//   node tools/changelog.mjs              rewrites both files after a manual edit
import { readFile, writeFile } from 'node:fs/promises';

const changelogFile = new URL('../CHANGELOG.md', import.meta.url);
const readmeFile = new URL('../README.md', import.meta.url);
const [mode, module, ...changes] = process.argv.slice(2);

const today = new Intl.DateTimeFormat('sv-SE', { timeZone: 'Europe/Vilnius' }).format(new Date());

function fail(message) {
    console.error(`changelog: ${message}`);
    process.exit(1);
}

function parse(text) {
    const days = [];

    for (const line of text.split('\n')) {
        let match;
        if ((match = line.match(/^## (\d{4}-\d{2}-\d{2})$/))) {
            days.push({ date: match[1], sections: [] });
        } else if ((match = line.match(/^### (.+)$/))) {
            if (!days.length) fail(`module "${match[1]}" has no date above it`);
            days.at(-1).sections.push({ title: match[1], entries: [] });
        } else if ((match = line.match(/^- \*\*(\d{2}\.\d{2})\*\* · (.+)$/))) {
            const section = days.at(-1)?.sections.at(-1);
            if (!section) fail(`entry ${match[1]} has no date and module above it`);
            section.entries.push({ version: match[1], text: match[2] });
        } else if (line && !line.startsWith('# ') && !line.startsWith('**Current version ')) {
            fail(`unexpected line: ${line}`);
        }
    }

    return days;
}

// A version is a whole number of hundredths, so no float is ever rounded.
const hundredths = (version) => Number(version.replace('.', ''));
const format = (number) => {
    const digits = String(number).padStart(4, '0');
    return `${digits.slice(0, 2)}.${digits.slice(2)}`;
};
const latest = (days) =>
    Math.max(99, ...days.flatMap((d) => d.sections.flatMap((s) => s.entries.map((e) => hundredths(e.version)))));

function validate(days) {
    let previousDate;
    let ceiling = Infinity;
    const versions = new Set();

    for (const { date, sections } of days) {
        if (date > today || (previousDate && date >= previousDate))
            fail(`dates must appear once, newest first (${date})`);
        previousDate = date;
        if (!sections.length) fail(`${date} has no modules`);

        const names = new Set();
        let oldest = ceiling;
        let previousTop = ceiling;
        for (const { title, entries } of sections) {
            if (names.has(title.toLowerCase())) fail(`merge the two "${title}" modules of ${date}`);
            names.add(title.toLowerCase());
            if (!entries.length) fail(`"${title}" of ${date} is empty`);

            let previous = Infinity;
            for (const { version, text } of entries) {
                const number = hundredths(version);
                if (number < 100 || versions.has(number) || number >= previous || number >= ceiling)
                    fail(`version ${version} is repeated, too low or out of order`);
                if (/claude|anthropic|\bAI\b|[а-яё]/i.test(text))
                    fail(`entries are English and name no tools: ${version}`);
                versions.add(number);
                previous = number;
                oldest = Math.min(oldest, number);
            }
            if (hundredths(entries[0].version) >= previousTop) fail(`the newest module of ${date} comes first`);
            previousTop = hundredths(entries[0].version);
        }
        ceiling = oldest;
    }
}

function add(days) {
    if (!module || !changes.length) fail('use --add "Module" "Change"');
    let day = days[0];
    if (day?.date !== today) {
        day = { date: today, sections: [] };
        days.unshift(day);
    }

    const index = day.sections.findIndex((s) => s.title.toLowerCase() === module.trim().toLowerCase());
    const section = index < 0 ? { title: module.trim(), entries: [] } : day.sections.splice(index, 1)[0];
    let number = latest(days.length ? [...days, { sections: [section] }] : []);

    for (const change of changes) {
        const text = change.trim().replace(/\s+/g, ' ');
        if (section.entries.some((e) => e.text === text)) continue;
        if (++number > 9999) fail('the XX.XX format is full');
        section.entries.unshift({ version: format(number), text });
    }
    day.sections.unshift(section);
}

const body = (days, level) =>
    days
        .map(({ date, sections }) =>
            [
                `${level} ${date}`,
                ...sections.map(
                    ({ title, entries }) =>
                        `${level}# ${title}\n\n${entries.map((e) => `- **${e.version}** · ${e.text}`).join('\n')}`,
                ),
            ].join('\n\n'),
        )
        .join('\n\n');

const header = (days) => `**Current version ${format(latest(days))}**`;

const source = await readFile(changelogFile, 'utf8').catch(() => '');
const readme = await readFile(readmeFile, 'utf8');
const days = parse(source);
validate(days);

if (mode === '--add') {
    add(days);
    validate(days);
} else if (mode && mode !== '--check') {
    fail('use --add or --check');
}
if (!days.length) fail('the history is empty');

const changelog = `# Changelog\n\n${header(days)}\n\n${body(days, '##')}\n`;
// The changelog is the last section of the README.
const before = readme.split(/^## Changelog$/m)[0].trimEnd();
const nextReadme = `${before}\n\n## Changelog\n\n${header(days)}\n\n${body(days, '###')}\n`;

if (mode === '--check') {
    if (source !== changelog || readme !== nextReadme) fail('files are out of sync; run node tools/changelog.mjs');
} else {
    await writeFile(changelogFile, changelog);
    await writeFile(readmeFile, nextReadme);
}
console.log(`changelog synchronized · ${format(latest(days))}`);
