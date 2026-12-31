// The server's rule for the ends of a name, so that the field shows what will be kept. The
// server's `trim` goes by Unicode White_Space, which differs from JavaScript's `trim` in
// U+0085 (a space) and U+FEFF (not one).
const ENDS = /^\p{White_Space}+|\p{White_Space}+$/gu;

export const trimName = (name: string): string => name.replace(ENDS, '');
