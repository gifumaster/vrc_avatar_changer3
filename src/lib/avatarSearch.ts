import type { AvatarSummary } from "./commands";

export function uniqueAvatars<T extends { id: string }>(avatars: T[]): T[] {
  const seen = new Set<string>();
  return avatars.filter(({ id }) => {
    if (seen.has(id)) return false;
    seen.add(id);
    return true;
  });
}

export function createAvatarSearch(query: string, savedTerms: string[]) {
  const normalize = (term: string) => term.trim().toLowerCase();
  const input = normalize(query);
  const terms = savedTerms.map(normalize).filter(Boolean);

  return (avatar: Pick<AvatarSummary, "name" | "description" | "tags">) => {
    const text = `${avatar.name} ${avatar.description} ${avatar.tags.join(" ")}`.toLowerCase();
    return text.includes(input) && (!terms.length || terms.some((term) => text.includes(term)));
  };
}
