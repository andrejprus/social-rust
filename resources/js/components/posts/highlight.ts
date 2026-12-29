/** Colours a piece of code. Only the languages offered are bundled. */

import hljs from 'highlight.js/lib/core';
import bash from 'highlight.js/lib/languages/bash';
import css from 'highlight.js/lib/languages/css';
import javascript from 'highlight.js/lib/languages/javascript';
import json from 'highlight.js/lib/languages/json';
import python from 'highlight.js/lib/languages/python';
import rust from 'highlight.js/lib/languages/rust';
import sql from 'highlight.js/lib/languages/sql';
import typescript from 'highlight.js/lib/languages/typescript';
import xml from 'highlight.js/lib/languages/xml';

for (const [name, language] of Object.entries({ bash, css, javascript, json, python, rust, sql, typescript, xml })) {
    hljs.registerLanguage(name, language);
}

export interface Token {
    text: string;
    className: string;
}

const entities: Record<string, string> = { '&amp;': '&', '&lt;': '<', '&gt;': '>', '&quot;': '"', '&#x27;': "'" };

/**
 * The code cut into coloured pieces. The highlighter's markup is read back into data, so that
 * no markup is ever put into the page.
 */
export function highlight(code: string, language: string): Token[] {
    if (!hljs.getLanguage(language)) return [{ text: code, className: '' }];
    const html = hljs.highlight(code, { language, ignoreIllegals: true }).value;
    const open: string[] = [];
    const tokens: Token[] = [];
    for (const [part, className] of html.matchAll(/<span class="([^"]*)">|<\/span>|[^<]+/g)) {
        if (className !== undefined) open.push(className);
        else if (part === '</span>') open.pop();
        else {
            tokens.push({
                text: part.replace(/&(amp|lt|gt|quot|#x27);/g, (entity) => entities[entity]),
                className: open.join(' '),
            });
        }
    }

    return tokens;
}

/** The pieces line by line. */
export function lines(tokens: Token[]): Token[][] {
    const found: Token[][] = [[]];
    for (const token of tokens) {
        token.text.split('\n').forEach((text, index) => {
            if (index > 0) found.push([]);
            if (text !== '') found[found.length - 1].push({ text, className: token.className });
        });
    }

    return found;
}
