import { usePage } from '@inertiajs/react';

import { useT } from '../lib/i18n';
import type { CircleColor, CircleSymbol } from '../types';
import { RadioGroup, Switch } from './Choice';
import { circleColors, circleSymbols } from './CircleMark';
import { Field } from './ui';

export interface CircleValues {
    [key: string]: string | boolean;
    name: string;
    color: CircleColor;
    symbol: CircleSymbol;
    restricted: boolean;
    include_new_friends: boolean;
    pinned: boolean;
}

export const emptyCircle: CircleValues = {
    name: '',
    color: 'blue',
    symbol: 'friends',
    restricted: false,
    include_new_friends: false,
    pinned: false,
};

/** What a circle is: asked when it is made and when it is changed. */
export function CircleFields({ values, onChange }: { values: CircleValues; onChange: (values: CircleValues) => void }) {
    const t = useT();
    const errors = usePage().props.errors;

    return (
        <>
            <Field
                label={t('circles.name')}
                name="name"
                icon="edit"
                autoComplete="off"
                maxLength={50}
                value={values.name}
                onChange={(event) => onChange({ ...values, name: event.target.value })}
                error={errors.name}
            />
            <RadioGroup
                label={t('circles.color')}
                name="color"
                value={values.color}
                options={(Object.keys(circleColors) as CircleColor[]).map((color) => ({
                    value: color,
                    label: t(`circles.color_${color}`),
                }))}
                onChange={(color) => onChange({ ...values, color: color as CircleColor })}
                error={errors.color}
            />
            <RadioGroup
                label={t('circles.symbol')}
                name="symbol"
                value={values.symbol}
                options={(Object.keys(circleSymbols) as CircleSymbol[]).map((symbol) => ({
                    value: symbol,
                    label: t(`circles.symbol_${symbol}`),
                    icon: circleSymbols[symbol],
                }))}
                onChange={(symbol) => onChange({ ...values, symbol: symbol as CircleSymbol })}
                error={errors.symbol}
            />
            <Switch
                label={t('circles.restricted')}
                icon="lock"
                name="restricted"
                checked={values.restricted}
                onChange={(event) => onChange({ ...values, restricted: event.target.checked })}
            />
            <p className="muted">{t('circles.restricted_hint')}</p>
            <Switch
                label={t('circles.include_new_friends')}
                icon="user-plus"
                name="include_new_friends"
                checked={values.include_new_friends}
                onChange={(event) => onChange({ ...values, include_new_friends: event.target.checked })}
            />
            <Switch
                label={t('circles.pinned')}
                icon="pin"
                name="pinned"
                checked={values.pinned}
                onChange={(event) => onChange({ ...values, pinned: event.target.checked })}
            />
        </>
    );
}
