import { Link, useForm } from '@inertiajs/react';

import { AppIcon } from '../../components/AppIcon';
import { Form } from '../../components/Form';
import { Button, buttonClass, Field } from '../../components/ui';
import { useAttempt } from '../../lib/attempt';
import { useDesktopFocus } from '../../lib/focus';
import { useHydrated } from '../../lib/hydrated';
import { useT } from '../../lib/i18n';
import { inGuest } from '../../layouts/frames';

export default function ChangeAddress({ address, version }: { address: string; version: number }) {
    const t = useT();
    const form = useForm({ email: '' });
    const attempt = useAttempt();
    const hydrated = useHydrated();
    useDesktopFocus('email');

    return (
        <Form
            title={t('verify.change_title')}
            level={1}
            action="/email/address"
            onSubmit={() => {
                form.transform((data) => ({ ...data, version, attempt: attempt.take() }));
                form.patch('/email/address', {
                    onSuccess: () => attempt.settle(),
                    onError: () => attempt.settle(),
                });
            }}
        >
            <p className="muted break-words">{t('verify.change_current', { email: address })}</p>
            <p className="muted">{t('verify.change_effect')}</p>
            <Field
                label={t('field.new_email')}
                name="email"
                icon="edit"
                type="email"
                inputMode="email"
                autoComplete="email"
                required
                value={form.data.email}
                onChange={(event) => {
                    // Another address is another intention.
                    attempt.settle();
                    form.setData('email', event.target.value);
                }}
                error={form.errors.email}
            />
            <Button icon="check" busy={form.processing} disabled={!hydrated} className="w-full">
                {t('verify.change_save')}
            </Button>
            <Link href="/email/verify" className={`${buttonClass('secondary')} w-full`}>
                <AppIcon name="clear" />
                {t('common.cancel')}
            </Link>
        </Form>
    );
}

ChangeAddress.layout = inGuest((_, t) => ({ title: t('verify.change_title'), variant: 'focused' }));
