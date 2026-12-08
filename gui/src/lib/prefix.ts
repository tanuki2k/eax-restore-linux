/** Case and outer spaces are forgiven; anything looser would take the thought out of deleting. */
export const nameMatches = (typed: string, name: string): boolean => typed.trim().toLowerCase() === name.trim().toLowerCase();
