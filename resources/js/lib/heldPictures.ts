/**
 * Pictures chosen for a reply not yet sent. A file cannot be written into history, so it is
 * held here while the form is folded away, and forgotten once nobody is signed in.
 */
const held = new Map<string, File>();

export const heldPicture = (key: string) => held.get(key) ?? null;

export function holdPicture(key: string, picture: File | null): void {
    if (picture) held.set(key, picture);
    else held.delete(key);
}

export const forgetHeldPictures = () => held.clear();
