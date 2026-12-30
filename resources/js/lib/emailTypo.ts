/** Providers people mistype. A domain on this list is taken to be meant. */
const COMMON = [
    'gmail.com',
    'ymail.com',
    'yahoo.com',
    'hotmail.com',
    'outlook.com',
    'live.com',
    'icloud.com',
    'proton.me',
    'protonmail.com',
    'aol.com',
    'gmx.com',
    'mail.com',
];

/** Whether one letter added, dropped, changed or swapped with its neighbour turns `a` into `b`. */
function oneSlip(a: string, b: string) {
    if (a === b || Math.abs(a.length - b.length) > 1) return false;
    let start = 0;
    while (start < a.length && a[start] === b[start]) start++;
    let end = 0;
    while (end < a.length - start && end < b.length - start && a[a.length - 1 - end] === b[b.length - 1 - end]) end++;
    const left = a.slice(start, a.length - end);
    const right = b.slice(start, b.length - end);

    return (
        (left.length <= 1 && right.length <= 1) ||
        (left.length === 2 && right.length === 2 && left[0] === right[1] && left[1] === right[0])
    );
}

/** The address that was probably meant, or `null`. Decided here; nothing is asked of anyone. */
export function suggestEmail(email: string) {
    const at = email.lastIndexOf('@');
    if (at < 1) return null;
    const domain = email
        .slice(at + 1)
        .trim()
        .toLowerCase();
    if (domain === '' || COMMON.includes(domain)) return null;
    const meant = COMMON.find((known) => oneSlip(domain, known));

    return meant ? `${email.slice(0, at)}@${meant}` : null;
}
