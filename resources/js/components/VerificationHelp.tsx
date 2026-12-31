import { Link } from '@inertiajs/react';
import { useId, useState } from 'react';

import { useT } from '../lib/i18n';
import { AppIcon } from './AppIcon';
import { Button } from './ui';

/** What every confirmation email comes from and leads to. */
export interface Sender {
    name: string;
    domain: string;
}

/**
 * What to do when the confirmation email has not come. For a guest it is the same whatever was
 * sent, so that it tells nothing about any account; the owner of an account is led to correct the
 * address or ask again.
 */
export function VerificationHelp({ sender, address, owner }: { sender: Sender; address?: string; owner: boolean }) {
    const t = useT();
    const id = useId();
    const [open, setOpen] = useState(false);

    return (
        <div>
            <Button
                type="button"
                variant="link"
                icon="help"
                busy={false}
                aria-expanded={open}
                aria-controls={id}
                onClick={() => setOpen(!open)}
            >
                {t('verify.help')}
            </Button>
            <div id={id} hidden={!open}>
                <ol className="muted list-decimal ps-5 break-words">
                    <li>
                        {address ? t('verify.help_address', { email: address }) : t('verify.help_address_unknown')}
                    </li>
                    <li>{t('verify.help_folders')}</li>
                    <li>{t('verify.help_search', { sender: sender.name })}</li>
                    <li>{t('verify.help_domain', { domain: sender.domain })}</li>
                    <li>{t(owner ? 'verify.help_next' : 'verify.help_next_guest')}</li>
                </ol>
                <p className="flex flex-wrap gap-3">
                    {owner && (
                        <Link href="/email/address" className="link">
                            <AppIcon name="edit" />
                            {t('verify.change_email')}
                        </Link>
                    )}
                    <Link href="/contact" className="link">
                        <AppIcon name="mail" />
                        {t('verify.help_contact')}
                    </Link>
                </p>
            </div>
        </div>
    );
}
