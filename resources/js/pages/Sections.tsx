import { Link, usePage } from '@inertiajs/react';

import { AppIcon } from '../components/AppIcon';
import { IconButton } from '../components/IconButton';
import { PinButton } from '../components/PinButton';
import { MAX_PINS, useArrangement } from '../lib/arrangement';
import { useT, type Key } from '../lib/i18n';
import { inApp } from '../layouts/frames';

/** Every module the account may open, with the pins and their order. */
export default function Sections() {
    const t = useT();
    const { modules, pinned } = usePage().props.navigation;
    const { running, move } = useArrangement();
    const words = (key: string) => t(`nav.${key}` as Key);

    return (
        <>
            <h1 className="title-page">{t('nav.sections')}</h1>
            <p className="muted">{t('sections.text')}</p>

            <section className="card-body" aria-labelledby="pinned-title">
                <h2 id="pinned-title" className="title-card">
                    {t('sidebar.pinned')}
                </h2>
                <p className="muted">{t('sidebar.pinned_hint', { max: MAX_PINS })}</p>
                {pinned.length === 0 ? (
                    <p className="muted mt-2">{t('sidebar.pinned_empty')}</p>
                ) : (
                    <ol className="rows">
                        {pinned.map((item, index) => (
                            <li key={item.key} className="row">
                                <AppIcon name={item.icon} />
                                <Link href={item.path} className="link min-w-0 flex-1">
                                    {words(item.key)}
                                </Link>
                                <IconButton
                                    icon="move-up"
                                    label={t('sidebar.move_up', { name: words(item.key) })}
                                    disabled={index === 0}
                                    busy={running === `move:${item.key}:up`}
                                    onClick={() => move(item.key, 'up')}
                                />
                                <IconButton
                                    icon="move-down"
                                    label={t('sidebar.move_down', { name: words(item.key) })}
                                    disabled={index === pinned.length - 1}
                                    busy={running === `move:${item.key}:down`}
                                    onClick={() => move(item.key, 'down')}
                                />
                                <PinButton module={item.key} />
                            </li>
                        ))}
                    </ol>
                )}
            </section>

            <ul className="sections-grid">
                {modules.map((module) => (
                    <li key={module.key} className="card flex items-center">
                        <Link href={module.path} className="nav-row min-w-0 flex-1">
                            <AppIcon name={module.icon} />
                            <span className="truncate">{words(module.key)}</span>
                        </Link>
                        <PinButton module={module.key} />
                    </li>
                ))}
            </ul>
        </>
    );
}

Sections.layout = inApp((_, t) => ({ title: t('nav.sections'), sidebars: false }));
