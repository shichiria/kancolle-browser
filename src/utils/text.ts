const normalize = (text: string): string => text.normalize("NFKC").toLowerCase();

/**
 * True when a name contains every word of the query. Width and case do not
 * matter: "10cm" finds "１０ｃｍ" and "fletcher" finds "Fletcher".
 */
export function matchesName(name: string, query: string): boolean {
  const target = normalize(name);
  return normalize(query)
    .split(/\s+/)
    .every((word) => target.includes(word));
}
