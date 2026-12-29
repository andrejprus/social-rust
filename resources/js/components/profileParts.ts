import type { Key } from '../lib/i18n';
import type { ProfilePart } from '../types';
import type { IconName } from './AppIcon';

/** The parts of a profile that have an audience of their own. */
export const profileParts: Record<ProfilePart, { label: Key; icon: IconName }> = {
    card: { label: 'audience.card', icon: 'user' },
    bio: { label: 'field.bio', icon: 'about' },
    birth_date: { label: 'field.birth_date', icon: 'birthday' },
    gender: { label: 'field.gender', icon: 'gender' },
};

export const profilePartNames = Object.keys(profileParts) as ProfilePart[];
