import { Link, useForm } from '@inertiajs/react';

import { AppIcon } from '../../components/AppIcon';
import { Form } from '../../components/Form';
import { Button, buttonClass } from '../../components/ui';
import { useT } from '../../lib/i18n';
import { inGuest } from '../../layouts/frames';

/** What the link in the mail to a left address opens. Nothing happens until the button. */
export default function DisputeChange({ newEmail, url }: { newEmail: string | null; url: string }) {
    const t = useT();
    const form = useForm({});

    return (
        <>
            {newEmail ? (
                <Form
                    title={t('credentials.dispute_title')}
                    level={1}
                    intro={
                        <>
                            <p className="break-words">{t('credentials.dispute_text', { email: newEmail })}</p>
                            <p className="muted">{t('credentials.dispute_effect')}</p>
                        </>
                    }
                    action={url}
                    onSubmit={() => form.post(url)}
                >
                    <Button icon="shield" variant="danger" busy={form.processing} className="w-full">
                        {t('credentials.dispute_button')}
                    </Button>
                </Form>
            ) : (
                <>
                    <div className="text-center">
                        <AppIcon name="error" size="lg" className="mx-auto block" />
                        <h1 className="title-page mt-2">{t('credentials.dispute_over_title')}</h1>
                    </div>
                    <p className="muted">{t('credentials.dispute_over_text')}</p>
                    <Link href="/account-recovery" className={`${buttonClass('secondary')} w-full`}>
                        {t('credentials.recovery')}
                    </Link>
                </>
            )}
        </>
    );
}

DisputeChange.layout = inGuest((_, t) => ({ title: t('credentials.dispute_title'), variant: 'focused' }));
