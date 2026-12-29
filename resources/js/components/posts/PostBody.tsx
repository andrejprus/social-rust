import { useState, type ReactNode } from 'react';

import { misleading } from './links';
import { useT, type Key } from '../../lib/i18n';
import { AppIcon } from '../AppIcon';
import { Checkbox } from '../Choice';
import { Button } from '../ui';
import { segments } from './blocks';
import { highlight, lines } from './highlight';
import { PollCard } from './PollCard';
import type { Item, ListStyle, Mark, PostBlock } from './types';

/**
 * A person's name: a link for whoever is allowed one, and the reader's own stands out. In the
 * author's own preview it opens beside the text being written.
 */
function Mention({ mark, children }: { mark: Mark; children: ReactNode }) {
    const t = useT();
    const own = mark.seen?.me ? ' mention-me' : '';
    const you = mark.seen?.me && <span className="sr-only"> {t('posts.mention_you')}</span>;
    const href = mark.seen ? mark.seen.href : mark.user ? `/profiles/${mark.user}` : null;

    return href ? (
        <a href={href} className={`link mention${own}`} {...(mark.user ? { target: '_blank', rel: 'noopener' } : {})}>
            {children}
            {you}
        </a>
    ) : (
        <span className={`mention${own}`}>
            {children}
            {you}
        </span>
    );
}

/** A text with its formatting. */
/** Says where a link really goes when its words name another place. */
function Elsewhere({ host }: { host: string }) {
    const t = useT();

    return (
        <span className="status status-warn">
            <AppIcon name="error" />
            {t('link_card.goes_to', { host })}
        </span>
    );
}

function Marked({ text, marks }: { text: string; marks?: Mark[] }) {
    return segments(text, marks).map((segment) => {
        let node: ReactNode = segment.text;
        for (const mark of segment.marks) {
            if (mark.type === 'bold') node = <strong>{node}</strong>;
            if (mark.type === 'italic') node = <em>{node}</em>;
            if (mark.type === 'strike') node = <s>{node}</s>;
            if (mark.type === 'highlight') node = <mark>{node}</mark>;
            if (mark.type === 'code') node = <code className="inline-code">{node}</code>;
            if (mark.type === 'mention') node = <Mention mark={mark}>{node}</Mention>;
            if (mark.type === 'link') {
                node = (
                    <a href={mark.href} className="link" target="_blank" rel="noopener noreferrer nofollow">
                        {node}
                    </a>
                );
            }
        }

        // Said once, after the last piece of the link.
        const link = segment.marks.find((mark) => mark.type === 'link');
        const host =
            link?.href && segment.start + segment.text.length === link.to
                ? misleading(text.slice(link.from, link.to), link.href)
                : null;

        return (
            <span key={segment.start}>
                {node}
                {host && <Elsewhere host={host} />}
            </span>
        );
    });
}

interface Line {
    item: Item;
    at: number;
    below: Line[];
}

/** The lines of a list as a tree, by their depth. */
function nested(items: Item[]): Line[] {
    const top: Line[] = [];
    const open: Line[] = [];
    items.forEach((item, at) => {
        const line: Line = { item, at, below: [] };
        open.length = Math.min(open.length, item.depth);
        (open.length > 0 ? open[open.length - 1].below : top).push(line);
        open.push(line);
    });

    return top;
}

function List({ style, start, lines: found }: { style: ListStyle; start?: number; lines: Line[] }) {
    const Tag = style === 'ordered' ? 'ol' : 'ul';

    return (
        <Tag className={`post-list post-list-${style}`} start={style === 'ordered' ? start : undefined}>
            {found.map(({ item, at, below }) => (
                <li key={at}>
                    {style === 'check' ? (
                        <span className="post-check">
                            {/* Shown, not to be changed: the name is the line itself. */}
                            <Checkbox label="" aria-label={item.text} checked={item.checked} disabled readOnly />
                            <span>
                                <Marked text={item.text} marks={item.marks} />
                            </span>
                        </span>
                    ) : (
                        <Marked text={item.text} marks={item.marks} />
                    )}
                    {below.length > 0 && <List style={style} lines={below} />}
                </li>
            ))}
        </Tag>
    );
}

function Code({ language, numbered, text }: { language: string; numbered: boolean; text: string }) {
    const t = useT();
    const [copied, setCopied] = useState<'posts.code_copied' | 'posts.copy_failed' | null>(null);

    // The source itself is copied, so that no line number can come along.
    const copy = () =>
        Promise.resolve()
            .then(() => navigator.clipboard.writeText(text))
            .then(
                () => setCopied('posts.code_copied'),
                () => setCopied('posts.copy_failed'),
            );

    return (
        <figure className="code-block">
            <figcaption className="code-head">
                <span className="label-icon">
                    <AppIcon name="code-block" />
                    {t(`code_language.${language}` as Key)}
                </span>
                <Button type="button" variant="secondary" icon="copy" onClick={() => void copy()}>
                    {t('posts.copy_code')}
                </Button>
            </figcaption>
            <pre className={numbered ? 'code code-numbered' : 'code'} translate="no" tabIndex={0}>
                <code>
                    {lines(highlight(text, language)).map((line, index) => (
                        <span key={index} className="code-line">
                            {line.map((token, at) => (
                                <span key={at} className={token.className || undefined}>
                                    {token.text}
                                </span>
                            ))}
                            {'\n'}
                        </span>
                    ))}
                </code>
            </pre>
            <p role="status" className="muted">
                {copied && t(copied)}
            </p>
        </figure>
    );
}

const orders = ['sm:order-1', 'sm:order-2', 'sm:order-3'];
const ratios = { even: 'post-columns-even', first_wide: 'post-columns-first', last_wide: 'post-columns-last' };

function Block({ block, level, post }: { block: PostBlock; level: number; post?: string }) {
    switch (block.type) {
        case 'paragraph':
            return (
                <p className={block.align === 'center' ? 'post-text text-center' : 'post-text'}>
                    <Marked text={block.text} marks={block.marks} />
                </p>
            );
        case 'heading': {
            const Heading = `h${Math.min(block.level + level - 1, 6)}` as 'h2';

            return (
                <Heading className={block.level === 2 ? 'post-heading' : 'post-subheading'}>
                    <Marked text={block.text} marks={block.marks} />
                </Heading>
            );
        }
        case 'quote':
            return (
                <figure className="post-quote">
                    <blockquote className="post-text">
                        <Marked text={block.text} marks={block.marks} />
                    </blockquote>
                    {block.source && (
                        <figcaption className="muted">
                            <cite>{block.source}</cite>
                        </figcaption>
                    )}
                </figure>
            );
        case 'list':
            return <List style={block.style} start={block.start} lines={nested(block.items)} />;
        case 'code':
            return <Code language={block.language} numbered={block.line_numbers} text={block.text} />;
        case 'divider':
            return <hr className="post-divider" />;
        case 'card':
            return (
                <div className="post-card post-text">
                    <Marked text={block.text} marks={block.marks} />
                </div>
            );
        case 'columns': {
            // The page holds the columns in the order a phone reads them; wider screens put
            // them back where they stand.
            const order = block.mobile_order.length === block.columns.length ? block.mobile_order : null;

            return (
                <div
                    className={`post-columns ${ratios[block.ratio] ?? ratios.even} post-columns-${block.columns.length}`}
                >
                    {(order ?? block.columns.map((_, index) => index)).map((place) => (
                        <div key={place} className={`post-column ${orders[place]}`}>
                            {block.columns[place].blocks.map((inner) => (
                                <Block key={inner.key} block={inner} level={level} />
                            ))}
                        </div>
                    ))}
                </div>
            );
        }
        case 'poll':
            return <PollCard block={block} post={post} />;
        case 'image':
            return (
                <figure className={block.full_width ? 'post-cover' : undefined}>
                    <img
                        src={block.url}
                        alt={block.alt}
                        width={block.width}
                        height={block.height}
                        loading="lazy"
                        className="post-picture"
                    />
                    {block.caption && <figcaption className="muted">{block.caption}</figcaption>}
                </figure>
            );
    }
}

/** The blocks of a post as its readers see them. */
export function PostBody({
    blocks,
    language,
    level = 1,
    post,
}: {
    blocks: PostBlock[];
    language?: string;
    level?: 1 | 2 | 3;
    /** The post shown, where its polls take votes. */
    post?: string;
}) {
    return (
        <div className="post-body" lang={language}>
            {blocks.map((block) => (
                <Block key={block.key} block={block} level={level} post={post} />
            ))}
        </div>
    );
}
