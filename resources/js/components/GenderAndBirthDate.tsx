import { useId } from 'react';

import { useT } from '../lib/i18n';
import { Icon } from './icons';
import { ErrorText, Field } from './ui';

interface Props {
    birthDate: string;
    gender: string;
    errors: { birth_date?: string; gender?: string };
    birthDateRequired?: boolean;
    onBirthDate: (value: string) => void;
    onGender: (value: string) => void;
}

export function GenderAndBirthDate({ birthDate, gender, errors, onBirthDate, onGender, birthDateRequired }: Props) {
    const t = useT();
    const id = useId();

    return (
        <div className="form-pair">
            <Field
                label={t(birthDateRequired ? 'field.birth_date' : 'field.birth_date_optional')}
                type="date"
                name="birth_date"
                autoComplete="bday"
                min="1900-01-01"
                value={birthDate}
                onChange={(event) => onBirthDate(event.target.value)}
                error={errors.birth_date}
            />
            <div>
                <label htmlFor={id} className="label">
                    {t('field.gender_optional')}
                </label>
                <div className="select">
                    <select id={id} className="input" value={gender} onChange={(event) => onGender(event.target.value)}>
                        <option value="">{t('gender.unspecified')}</option>
                        <option value="female">{t('gender.female')}</option>
                        <option value="male">{t('gender.male')}</option>
                        <option value="custom">{t('gender.custom')}</option>
                    </select>
                    <Icon name="chevron-down" />
                </div>
                <ErrorText>{errors.gender}</ErrorText>
            </div>
        </div>
    );
}
