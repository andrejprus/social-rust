import { Link, router } from '@inertiajs/react';

import { AppIcon } from '../../components/AppIcon';
import { Button, buttonClass } from '../../components/ui';
import { useAction } from '../../lib/action';
import { useT } from '../../lib/i18n';
import { inGuest } from '../../layouts/frames';

/** A reset link opened by somebody who is signed in. */
export default function ResetSignedIn({ name }: { name: string }) {
    const t = useT();
    const action = useAction();

    const logout = () => {
        // The secret sits after the `#`. It is held here and never sent, and the link is opened
        // afresh once nobody is signed in.
        const link = window.location.href;
        router.post('/logout', {}, action.track('logout', { onSuccess: () => window.location.assign(link) }));
    };

    return (
        <>
            <h1 className="title-page label-icon">
                <AppIcon name="key" />
                {t('password.signed_in_title')}
            </h1>
            <p className="muted break-words">{t('password.signed_in_text', { name })}</p>
            <Button type="button" icon="logout" className="w-full" busy={action.running !== null} onClick={logout}>
                {t('password.signed_in_logout')}
            </Button>
            <Link href="/" className={`${buttonClass('secondary')} w-full`}>
                <AppIcon name="clear" />
                {t('common.cancel')}
            </Link>
        </>
    );
}

ResetSignedIn.layout = inGuest((_, t) => ({ title: t('password.signed_in_title'), variant: 'focused' }));
