import { useT } from '../../lib/i18n';
import { Dialog } from '../Dialog';
import type { Branch } from './types';

/** Picks the branch that speaks of the same thing. */
export function LinkDialog({
    from,
    branches,
    onPick,
    onClose,
}: {
    /** The branch being linked. */
    from: number | null;
    branches: Branch[];
    onPick: (to: number) => void;
    onClose: () => void;
}) {
    const t = useT();
    const others = branches
        .filter((branch) => branch.id !== from)
        .flatMap((branch) => branch.nodes.filter((node) => node.id === branch.id && !node.gone));

    return (
        <Dialog open={from !== null} title={t('comments.link_title')} icon="link" onClose={onClose}>
            {others.length === 0 ? (
                <p className="muted">{t('comments.link_none')}</p>
            ) : (
                <ul className="form-stack">
                    {others.map((node) => (
                        <li key={node.id}>
                            <button type="button" className="quote-line" onClick={() => onPick(node.id)}>
                                <span className="font-semibold">
                                    {node.anonymous ? t('comments.anonymous_name') : node.author?.name}
                                </span>{' '}
                                {node.body.slice(0, 120)}
                            </button>
                        </li>
                    ))}
                </ul>
            )}
        </Dialog>
    );
}
