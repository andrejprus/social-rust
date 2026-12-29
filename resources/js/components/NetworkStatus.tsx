import { useT } from '../lib/i18n';
import { useOnline } from '../lib/network';
import { AppIcon } from './AppIcon';
import { Tooltip } from './Tooltip';

/** The sign in the header that says whether there is a network. */
export function NetworkIndicator() {
    const t = useT();
    const online = useOnline();
    const text = t(online ? 'status.online' : 'status.offline');

    return (
        <Tooltip text={text} align="end" className="max-lg:hidden">
            <span role="status" className={`network ${online ? 'status-ok' : 'status-danger'}`}>
                <AppIcon name={online ? 'online' : 'offline'} />
                <span className="sr-only">{text}</span>
            </span>
        </Tooltip>
    );
}

/** The warning under the header while there is no network, on every screen size. */
export function OfflineBar() {
    const t = useT();
    const online = useOnline();

    return online ? null : (
        <p role="alert" className="offline-bar">
            <AppIcon name="offline" />
            {t('network.offline')}
        </p>
    );
}
