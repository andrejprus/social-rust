import { useState } from 'react';

import { useT } from '../lib/i18n';
import { Button } from './ui';

/** Copies the address of a page of this site. */
export function CopyLink({ path }: { path: string }) {
    const t = useT();
    const [result, setResult] = useState<'handle.copied' | 'handle.copy_failed' | null>(null);

    return (
        <div>
            <Button
                type="button"
                icon="copy"
                variant="secondary"
                onClick={() => {
                    const url = new URL(path, window.location.origin).href;
                    Promise.resolve()
                        .then(() => navigator.clipboard.writeText(url))
                        .then(
                            () => setResult('handle.copied'),
                            () => setResult('handle.copy_failed'),
                        );
                }}
            >
                {t('handle.copy_link')}
            </Button>
            <p role="status" className="muted">
                {result && t(result)}
            </p>
        </div>
    );
}
