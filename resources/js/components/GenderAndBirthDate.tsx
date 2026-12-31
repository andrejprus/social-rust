import { useT } from '../lib/i18n';
import { DatePicker } from './DatePicker';
import { Select } from './Select';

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

    return (
        <div className="form-pair">
            <DatePicker
                icon="birthday"
                label={t(birthDateRequired ? 'field.birth_date' : 'field.birth_date_optional')}
                name="birth_date"
                autoComplete="bday"
                value={birthDate}
                onChange={onBirthDate}
                error={errors.birth_date}
            />
            <GenderSelect value={gender} onChange={onGender} error={errors.gender} />
        </div>
    );
}

export function GenderSelect({
    value,
    error,
    onChange,
}: {
    value: string;
    error?: string;
    onChange: (value: string) => void;
}) {
    const t = useT();

    return (
        <Select
            label={t('field.gender_optional')}
            name="gender"
            icon="gender"
            value={value}
            options={[
                { value: '', label: t('gender.unspecified'), icon: 'genderless' },
                { value: 'female', label: t('gender.female'), icon: 'female' },
                { value: 'male', label: t('gender.male'), icon: 'male' },
                { value: 'custom', label: t('gender.custom'), icon: 'gender' },
            ]}
            onChange={onChange}
            error={error}
        />
    );
}
