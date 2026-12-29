import { useId, useState } from 'react';

import { useT, type Key } from '../../../lib/i18n';
import { AppIcon } from '../../AppIcon';
import { Dialog } from '../../Dialog';
import { Button, Field } from '../../ui';
import { PostBody } from '../PostBody';
import { sample, type Choosable, type Kind } from './palette';

/** The blocks one can put in: find one by name, look at an example, take it. */
export function BlockPalette({
    offer,
    frequent,
    onPick,
    onClose,
}: {
    offer: Kind[];
    frequent: string[];
    onPick: (kind: Choosable) => void;
    onClose: () => void;
}) {
    const t = useT();
    const id = useId();
    const [query, setQuery] = useState('');
    const [active, setActive] = useState(0);
    const name = (kind: Kind) => t(`block.${kind.id}` as Key);
    const found = offer.filter((kind) => name(kind).toLocaleLowerCase().includes(query.trim().toLocaleLowerCase()));
    const at = Math.min(active, Math.max(found.length - 1, 0));
    const current = found[at];
    const example = current ? sample(current.id, (key) => t(`block.sample_${key}` as Key)) : null;

    return (
        <Dialog open title={t('block.add')} icon="create" onClose={onClose}>
            <Field
                label={t('block.search')}
                icon="search"
                value={query}
                data-initial-focus
                role="combobox"
                aria-expanded="true"
                aria-controls={`${id}-list`}
                aria-activedescendant={current ? `${id}-${current.id}` : undefined}
                autoComplete="off"
                onChange={(event) => {
                    setQuery(event.target.value);
                    setActive(0);
                }}
                onKeyDown={(event) => {
                    if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
                        event.preventDefault();
                        const by = event.key === 'ArrowDown' ? 1 : -1;
                        setActive((at + by + found.length) % Math.max(found.length, 1));
                    }
                    if (event.key === 'Enter') {
                        event.preventDefault();
                        if (current) onPick(current.id);
                    }
                }}
            />
            <div className="palette">
                <ul id={`${id}-list`} role="listbox" aria-label={t('block.kinds')} className="palette-list">
                    {found.map((kind, index) => (
                        <li
                            key={kind.id}
                            id={`${id}-${kind.id}`}
                            role="option"
                            aria-selected={index === at}
                            className="palette-option"
                            onPointerEnter={() => setActive(index)}
                            onClick={() => setActive(index)}
                            onDoubleClick={() => onPick(kind.id)}
                        >
                            <AppIcon name={kind.icon} />
                            <span className="min-w-0 flex-1">{name(kind)}</span>
                            {frequent.includes(kind.type) && <span className="muted">{t('block.often')}</span>}
                        </li>
                    ))}
                </ul>
                <div className="palette-preview">
                    {current ? (
                        <>
                            <h3 className="label">{t('block.example', { name: name(current) })}</h3>
                            {example ? (
                                <div inert>
                                    <PostBody blocks={[example]} level={3} />
                                </div>
                            ) : (
                                <p className="muted label-icon">
                                    <AppIcon name="photo" />
                                    {t('block.sample_picture')}
                                </p>
                            )}
                        </>
                    ) : (
                        <p role="status" className="muted">
                            {t('block.none')}
                        </p>
                    )}
                </div>
            </div>
            <div className="flex justify-end">
                <Button type="button" icon="create" disabled={!current} onClick={() => current && onPick(current.id)}>
                    {t('block.insert')}
                </Button>
            </div>
        </Dialog>
    );
}
