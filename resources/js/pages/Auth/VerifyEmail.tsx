import { Link, router, useForm, usePage } from '@inertiajs/react';

import { Button } from '../../components/ui';
import { AppIcon } from '../../components/AppIcon';
import GuestLayout from '../../layouts/GuestLayout';
import { useT } from '../../lib/i18n';

export default function VerifyEmail() {
    const t = useT();
    const user = usePage().props.user!;
    const form = useForm({});

    return (
        <GuestLayout title={t('verify.title')} variant="focused">
            <h1 className="title-page">{t('verify.title')}</h1>
            <p className="muted break-words">{t('verify.text', { email: user.email })}</p>
            <form
                noValidate
                onSubmit={(event) => {
                    event.preventDefault();
                    form.post('/verify-email');
                }}
            >
                <Button icon="send" disabled={form.processing} className="w-full">
                    {t('verify.resend')}
                </Button>
            </form>
            <div className="flex flex-wrap justify-between gap-2">
                <Link href="/settings/security" className="link">
                    <AppIcon name="edit" />
                    {t('verify.change_email')}
                </Link>
                <Button type="button" variant="link" icon="logout" onClick={() => router.post('/logout')}>
                    {t('auth.logout')}
                </Button>
            </div>
        </GuestLayout>
    );
}
