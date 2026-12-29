import type { CircleColor, CircleSymbol } from '../types';
import { AppIcon, type IconName } from './AppIcon';

export const circleSymbols: Record<CircleSymbol, IconName> = {
    friends: 'friends',
    star: 'star',
    heart: 'heart',
    home: 'house',
    briefcase: 'briefcase',
    school: 'school',
};

export const circleColors: Record<CircleColor, string> = {
    blue: 'circle-blue',
    green: 'circle-green',
    teal: 'circle-teal',
    violet: 'circle-violet',
    red: 'circle-red',
    amber: 'circle-amber',
};

/** A circle's sign in its color. The name always stands beside it. */
export function CircleMark({ color, symbol }: { color: CircleColor; symbol: CircleSymbol }) {
    return (
        <span className={circleColors[color]}>
            <AppIcon name={circleSymbols[symbol]} />
        </span>
    );
}
