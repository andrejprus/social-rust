import { Link } from '@inertiajs/react';
import type { ReactNode } from 'react';

import type { PersonSummary } from '../types';
import { AppIcon } from './AppIcon';
import { Avatar } from './ui';

/** One person in a list: who, what there is to say about them, and what can be done. */
export function PersonRow({
    person,
    name = person.name,
    actions,
    children,
}: {
    person: PersonSummary;
    /** A private nickname replaces the name for its author. */
    name?: string;
    actions?: ReactNode;
    children?: ReactNode;
}) {
    return (
        <li className="row flex-wrap">
            <Avatar user={person} className="avatar-small" />
            <div className="min-w-0 flex-1 basis-40">
                <p className="font-semibold break-words">{name}</p>
                <Link href={`/u/${person.handle}`} className="link break-all">
                    <AppIcon name="at" />
                    {person.handle}
                </Link>
                {children}
            </div>
            {actions && <div className="flex flex-wrap gap-2">{actions}</div>}
        </li>
    );
}
