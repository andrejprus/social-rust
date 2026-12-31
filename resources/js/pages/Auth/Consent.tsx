import { Link, router, useForm } from '@inertiajs/react';
import { useEffect } from 'react';

import { AppIcon } from '../../components/AppIcon';
import { Checkbox } from '../../components/Choice';
import { Form } from '../../components/Form';
import { Button } from '../../components/ui';
import { useAction } from '../../lib/action';
import { useT } from '../../lib/i18n';
import { inGuest } from '../../layouts/frames';

/** Agreement asked for again after the terms changed. */
export default function Consent({ version }: { version: string }) {
    const t = useT();
    const form = useForm({ terms: false, terms_version: version });
    const action = useAction();
    useEffect(() => {
        form.setData({ terms: false, terms_version: version });
    }, [version]);

    return (
        <>
            <Form
                title={t('consent.title')}
                level={1}
                icon="shield"
                intro={<p className="muted">{t('consent.text')}</p>}
                onSubmit={() => form.post('/consent')}
            >
                <div>
                    <Checkbox
                        label={t('auth.accept_terms')}
                        name="terms"
                        checked={form.data.terms}
                        onChange={(event) => form.setData('terms', event.target.checked)}
                        error={form.errors.terms ?? form.errors.terms_version}
                    />
                    <p className="consent-links">
                        <a href="/terms" target="_blank" rel="noreferrer" className="link">
                            <AppIcon name="about" />
                            {t('document.terms')}
                        </a>
                        <a href="/privacy" target="_blank" rel="noreferrer" className="link">
                            <AppIcon name="shield" />
                            {t('document.privacy')}
                        </a>
                    </p>
                </div>
                <Button icon="check" busy={form.processing} className="w-full">
                    {t('consent.submit')}
                </Button>
            </Form>
            <div className="flex flex-wrap justify-between gap-2">
                <Link href="/settings/delete-account" className="link">
                    <AppIcon name="delete" />
                    {t('consent.delete')}
                </Link>
                <Button
                    type="button"
                    variant="link"
                    icon="logout"
                    busy={action.running !== null}
                    onClick={() => router.post('/logout', {}, action.track('logout'))}
                >
                    {t('auth.logout')}
                </Button>
            </div>
        </>
    );
}

Consent.layout = inGuest((_, t) => ({ title: t('consent.title'), variant: 'focused' }));
