import { SEASON_TAGS } from "./tags";

export function planTagImport(description: string, tags: string[]) {
  const seen = new Set(tags.map(tag => tag.trim().toLowerCase()));
  let season = SEASON_TAGS.find(tag => seen.has(tag.toLowerCase()));
  const additions: string[] = [];
  const conflicts: string[] = [];
  let found = false;
  for (const line of description.split(/\r\n?|\n/)) {
    const match = /^\s*Tags:(.*)$/i.exec(line);
    if (!match) continue;
    for (const part of match[1].split(",")) {
      const tag = part.trim();
      if (!tag) continue;
      found = true;
      const key = tag.toLowerCase();
      if (seen.has(key)) continue;
      seen.add(key);
      const canonical = SEASON_TAGS.find(value => value.toLowerCase() === key);
      if (canonical) {
        if (season) {
          conflicts.push(canonical);
          continue;
        }
        season = canonical;
      }
      additions.push(canonical ?? tag);
    }
  }
  return { additions, conflicts, found };
}
