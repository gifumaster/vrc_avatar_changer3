export const SEASON_TAGS = ["Spring", "Summer", "Fall", "Winter"] as const;

export type MultiTagMode = "all" | "any";
export const TAG_SOURCES = { all: "すべて", vrchat: "VRChat", local: "Local" } as const;
export type TagSource = keyof typeof TAG_SOURCES;

export function isSeasonTag(tag: string): boolean {
  return SEASON_TAGS.includes(tag as (typeof SEASON_TAGS)[number]);
}

export function splitTags(tags: string[]) {
  const unique = [...new Set(tags.map((tag) => tag.trim()).filter(Boolean))];
  const seasonTag = unique.find(isSeasonTag) ?? null;
  const multiTags = unique.filter((tag) => !isSeasonTag(tag));

  return { seasonTag, multiTags };
}

export function setSeasonTag(tags: string[], nextSeasonTag: string | null): string[] {
  const { multiTags } = splitTags(tags);
  return nextSeasonTag ? [nextSeasonTag, ...multiTags] : multiTags;
}

export function addMultiTag(tags: string[], newTag: string): string[] {
  const normalized = newTag.trim();
  if (!normalized) {
    return tags;
  }

  if (isSeasonTag(normalized)) {
    return setSeasonTag(tags, normalized);
  }

  const { seasonTag, multiTags } = splitTags(tags);
  if (multiTags.includes(normalized)) {
    return tags;
  }

  return seasonTag ? [seasonTag, ...multiTags, normalized] : [...multiTags, normalized];
}

export function removeTag(tags: string[], target: string): string[] {
  return tags.filter((tag) => tag !== target);
}

export function searchTags(suggestions: string[], query: string) {
  const key = query.trim().toLowerCase();
  const matches = suggestions.filter((tag) => tag.toLowerCase().includes(key));
  const exact = matches.find((tag) => tag === query.trim())
    ?? matches.find((tag) => tag.toLowerCase() === key)
    ?? SEASON_TAGS.find((tag) => tag.toLowerCase() === key);
  return { matches, exact };
}

// Build a display-only copy. The original tags remain the editable local values.
export function withSyncedTags<T extends { tags: string[]; vrchatTags?: string[] | null }>(
  avatars: T[], source: TagSource = "all",
) {
  const labels = new Map<string, string>();
  for (const tag of SEASON_TAGS) labels.set(tag.toLowerCase(), tag);
  for (const avatar of avatars) {
    for (const tag of avatar.tags) {
      const key = tag.toLowerCase();
      if (!labels.has(key)) labels.set(key, tag);
    }
  }
  return avatars.map(avatar => {
    const display = (tag: string) => labels.get(tag.toLowerCase()) ?? tag;
    const vrchatTags = (avatar.vrchatTags ?? []).map(display);
    const local = avatar.tags.map(display);
    const scoped = source === "local" ? local : source === "vrchat" ? vrchatTags : [...local, ...vrchatTags];
    const tags = [...new Set(scoped)];
    // Older caches have no VRChat tag data. Only an explicit [] confirms absence.
    const tagsKnown = source === "local" || avatar.vrchatTags != null || tags.length > 0;
    return { ...avatar, tags, vrchatTags, tagsKnown };
  });
}
