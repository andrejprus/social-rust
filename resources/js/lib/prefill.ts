/**
 * Carries the typed address from the login form to the reset form in memory, so it never enters a
 * URL or history. Written only from a click, so it stays empty during server rendering.
 */
let email = '';

export const carryEmail = (value: string) => {
    email = value.includes('@') ? value.trim() : '';
};

export const carriedEmail = () => email;

export const dropCarriedEmail = () => {
    email = '';
};
