/**
 * Some password managers fill a field without saying so. Every secret field of a form is read
 * before any of them is applied: a re-render between two reads would write the old, empty state
 * back into the ones not yet read.
 */

/** What applies a field's value where the page holds another one than the state, else `null`. */
type Field = () => (() => void) | null;

const forms = new WeakMap<HTMLFormElement, Set<Field>>();

/** Whether anything had been filled without saying so; it has been applied by then. */
export function readSecrets(form: HTMLFormElement) {
    const found = [...(forms.get(form) ?? [])].map((field) => field()).filter((apply) => apply !== null);
    found.forEach((apply) => apply());

    return found.length > 0;
}

function onUse(event: Event) {
    readSecrets(event.currentTarget as HTMLFormElement);
}

/** Puts a field among those read when its form is used; the return value takes it out. */
export function holdSecret(form: HTMLFormElement, field: Field) {
    let fields = forms.get(form);
    if (!fields) {
        fields = new Set();
        forms.set(form, fields);
        form.addEventListener('pointerdown', onUse, true);
        form.addEventListener('keydown', onUse, true);
    }
    fields.add(field);

    return () => {
        fields.delete(field);
        if (fields.size > 0) return;
        forms.delete(form);
        form.removeEventListener('pointerdown', onUse, true);
        form.removeEventListener('keydown', onUse, true);
    };
}
