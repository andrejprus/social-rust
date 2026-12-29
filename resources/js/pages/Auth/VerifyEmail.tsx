import { Link, router, useForm, usePage } from '@inertiajs/react';

import { Button } from '../../components/ui';
import GuestLayout from '../../layouts/GuestLayout';
import { useT } from '../../lib/i18n';

export default function VerifyEmail() {
    const t = useT();
    const user = usePage().props.user!;
    const form = useForm({});

    return (
        <GuestLayout title={t('verify.title')}>
            <h1 className="text-xl font-bold">{t('verify.title')}</h1>
            <p className="muted break-words">{t('verify.text', { email: user.email })}</p>
            <form
                onSubmit={(event) => {
                    event.preventDefault();
                    form.post('/verify-email');
                }}
            >
                <Button disabled={form.processing} className="w-full">
                    {t('verify.resend')}
                </Button>
            </form>
            <div className="flex flex-wrap justify-between gap-2">
                <Link href="/settings/security" className="link">
                    {t('verify.change_email')}
                </Link>
                <button type="button" onClick={() => router.post('/logout')} className="link">
                    {t('auth.logout')}
                </button>
            </div>
        </GuestLayout>
    );
}
