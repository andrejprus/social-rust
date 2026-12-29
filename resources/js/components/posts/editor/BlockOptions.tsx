import type { Node } from 'prosemirror-model';
import type { EditorState, Transaction } from 'prosemirror-state';
import { useState } from 'react';

import { useT, type Key } from '../../../lib/i18n';
import { Checkbox, Switch } from '../../Choice';
import { IconButton } from '../../IconButton';
import { Select } from '../../Select';
import { Button, Field } from '../../ui';
import { codeLanguages } from '../blocks';
import { indent, placeOf, setColumnCount, toggleChecked } from './commands';

/** Every order the columns can be read in. */
export function orders(count: number): number[][] {
    if (count === 0) return [[]];

    return Array.from({ length: count }, (_, first) =>
        orders(count - 1).map((rest) => [first, ...rest.map((other) => (other >= first ? other + 1 : other))]),
    ).flat();
}

/** The columns the caret is inside, if any. */
function columnsAt(state: EditorState): { node: Node; pos: number } | null {
    const { $from } = state.selection;
    for (let depth = $from.depth; depth > 0; depth -= 1) {
        const node = $from.node(depth);
        if (node.type.name === 'columns') return { node, pos: $from.before(depth) };
    }

    return null;
}

/** What can be set on the block the caret is in: a quote's source, a list, code or columns. */
export function BlockOptions({ state, dispatch }: { state: EditorState; dispatch: (tr: Transaction) => void }) {
    const t = useT();
    const [copied, setCopied] = useState<Node | null>(null);
    const place = placeOf(state.selection.$from);
    const columns = columnsAt(state);
    if (!place) return null;
    const { node, pos } = place;
    const set = (at: number, attrs: Record<string, unknown>, of: Node = node) =>
        dispatch(state.tr.setNodeMarkup(at, undefined, { ...of.attrs, ...attrs }));
    const checked = state.selection.$from.parent.attrs.checked === true;
    // These fields stand inside the composer's form; Enter must not publish.
    const stay = (event: React.KeyboardEvent) => {
        if (event.key === 'Enter') event.preventDefault();
    };

    return (
        <>
            {node.type.name === 'quote' && (
                <div className="editor-options">
                    <Field
                        label={t('block.quote_source')}
                        icon="user"
                        maxLength={200}
                        value={node.attrs.source as string}
                        onKeyDown={stay}
                        onChange={(event) => set(pos, { source: event.target.value })}
                    />
                </div>
            )}
            {node.type.name === 'list' && (
                <div className="editor-options">
                    <IconButton icon="indent" label={t('block.indent')} onClick={() => indent(1)(state, dispatch)} />
                    <IconButton icon="outdent" label={t('block.outdent')} onClick={() => indent(-1)(state, dispatch)} />
                    {node.attrs.style === 'check' && (
                        <Checkbox
                            label={t('block.item_done')}
                            checked={checked}
                            onChange={() => toggleChecked(state, dispatch)}
                        />
                    )}
                    {node.attrs.style === 'ordered' && (
                        <>
                            <Checkbox
                                label={t('block.continue_numbering')}
                                checked={node.attrs.continues as boolean}
                                onChange={(event) => set(pos, { continues: event.target.checked, start: 1 })}
                            />
                            {!node.attrs.continues && (
                                <Field
                                    label={t('block.start_number')}
                                    icon="list-numbers"
                                    inputMode="numeric"
                                    maxLength={4}
                                    value={String(node.attrs.start)}
                                    onKeyDown={stay}
                                    onChange={(event) => {
                                        const start = Number(event.target.value.replace(/\D/g, ''));
                                        set(pos, { start: Math.min(Math.max(start, 1), 9999) });
                                    }}
                                />
                            )}
                        </>
                    )}
                </div>
            )}
            {node.type.name === 'codeBlock' && (
                <div className="editor-options">
                    <Select
                        label={t('block.code_language')}
                        icon="code-block"
                        value={node.attrs.language as string}
                        options={codeLanguages.map((language) => ({
                            value: language,
                            label: t(`code_language.${language}` as Key),
                            icon: 'code-block',
                        }))}
                        onChange={(language) => set(pos, { language })}
                    />
                    <Switch
                        label={t('block.line_numbers')}
                        icon="list-numbers"
                        checked={node.attrs.lineNumbers as boolean}
                        onChange={(event) => set(pos, { lineNumbers: event.target.checked })}
                    />
                    <Button
                        type="button"
                        variant="secondary"
                        icon="copy"
                        onClick={() => void navigator.clipboard.writeText(node.textContent).then(() => setCopied(node))}
                    >
                        {t('posts.copy_code')}
                    </Button>
                    <p role="status" className="muted">
                        {copied === node && t('posts.code_copied')}
                    </p>
                </div>
            )}
            {columns && (
                <div className="editor-options">
                    <Select
                        label={t('block.column_count')}
                        icon="columns"
                        value={String(columns.node.childCount)}
                        options={[2, 3].map((count) => ({
                            value: String(count),
                            label: t('block.columns_of', { count }),
                            icon: 'columns',
                        }))}
                        onChange={(count) => {
                            const tr = setColumnCount(state, columns.pos, Number(count));
                            if (tr) dispatch(tr);
                        }}
                    />
                    <Select
                        label={t('block.ratio')}
                        icon="columns"
                        value={columns.node.attrs.ratio as string}
                        options={['even', 'first_wide', 'last_wide'].map((ratio) => ({
                            value: ratio,
                            label: t(`block.ratio_${ratio}` as Key),
                            icon: 'columns',
                        }))}
                        onChange={(ratio) => set(columns.pos, { ratio }, columns.node)}
                    />
                    <Select
                        label={t('block.phone_order')}
                        icon="list-numbers"
                        value={(
                            ((columns.node.attrs.mobileOrder as number[]).length === columns.node.childCount
                                ? columns.node.attrs.mobileOrder
                                : orders(columns.node.childCount)[0]) as number[]
                        ).join(',')}
                        options={orders(columns.node.childCount).map((order) => ({
                            value: order.join(','),
                            label: t('block.order_of', { order: order.map((place) => place + 1).join(', ') }),
                            icon: 'list-numbers',
                        }))}
                        onChange={(order) =>
                            set(columns.pos, { mobileOrder: order.split(',').map(Number) }, columns.node)
                        }
                    />
                </div>
            )}
        </>
    );
}
