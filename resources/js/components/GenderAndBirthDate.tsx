import { useId } from 'react';

import { useT } from '../lib/i18n';
import { ErrorText, Field, inputClass } from './ui';

interface Props {
    birthDate: string;
    gender: string;
    errors: { birth_date?: string; gender?: string };
    onBirthDate: (value: string) => void;
    onGender: (value: string) => void;
}

export function GenderAndBirthDate({ birthDate, gender, errors, onBirthDate, onGender }: Props) {
    const t = useT();
    const id = useId();

    return (
        <div className="grid gap-3 sm:grid-cols-2">
            <Field
                label={t('field.birth_date_optional')}
                type="date"
                autoComplete="bday"
                min="1900-01-01"
                value={birthDate}
                onChange={(event) => onBirthDate(event.target.value)}
                error={errors.birth_date}
            />
            <div>
                <label htmlFor={id} className="mb-1 block text-sm font-medium">
                    {t('field.gender_optional')}
                </label>
                <select
                    id={id}
                    className={inputClass}
                    value={gender}
                    onChange={(event) => onGender(event.target.value)}
                >
                    <option value="">{t('gender.unspecified')}</option>
                    <option value="female">{t('gender.female')}</option>
                    <option value="male">{t('gender.male')}</option>
                    <option value="custom">{t('gender.custom')}</option>
                </select>
                <ErrorText>{errors.gender}</ErrorText>
            </div>
        </div>
    );
}
