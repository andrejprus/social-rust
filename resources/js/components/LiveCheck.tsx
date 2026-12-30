import { useT } from '../lib/i18n';
import { Pending } from './Loading';

/** A live check refused until the password is typed again says nothing; sending the form asks for it. */
export const quietly = { onLocked: () => undefined };

/** Says that what was just typed is being checked by the server. Submitting checks it all again. */
export function LiveCheck({ busy }: { busy: boolean }) {
    const t = useT();

    return <Pending busy={busy} label={t('state.checking')} />;
}
