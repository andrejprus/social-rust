import { useT } from '../lib/i18n';
import { Pending } from './Loading';

/** Says that what was just typed is being checked by the server. Submitting checks it all again. */
export function LiveCheck({ busy }: { busy: boolean }) {
    const t = useT();

    return <Pending busy={busy} label={t('state.checking')} />;
}
