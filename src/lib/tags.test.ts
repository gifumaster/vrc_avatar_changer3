import { describe, expect, it } from "vitest";

import { addMultiTag, removeTag, searchTags, setSeasonTag, splitTags, withSyncedTags } from "@/lib/tags";

it("distinguishes missing tags from unknown VRChat data for each source", () => {
  const avatars = [
    { tags: ["Street"], vrchatTags: [] },
    { tags: [], vrchatTags: ["street", "winter"] },
    { tags: [], vrchatTags: [] },
    { tags: [], vrchatTags: null },
    { tags: [] },
  ];
  const missing = (source: "all" | "local" | "vrchat") =>
    withSyncedTags(avatars, source).flatMap((a, i) => a.tagsKnown && !a.tags.length ? [i] : []);
  expect(missing("all")).toEqual([2]);
  expect(missing("local")).toEqual([1, 2, 3, 4]);
  expect(missing("vrchat")).toEqual([0, 2]);
  expect(withSyncedTags(avatars, "vrchat")[1].tags).toEqual(["Street", "Winter"]);
  expect(withSyncedTags(avatars, "local")[1].tags).toEqual([]);
});

describe("tags helpers", () => {
  it("deduplicates and separates season tags", () => {
    expect(splitTags(["Spring", " cute ", "cute", ""])).toEqual({
      seasonTag: "Spring",
      multiTags: ["cute"],
    });
  });

  it("replaces the season tag when a new season tag is added", () => {
    expect(addMultiTag(["Spring", "cute"], "Winter")).toEqual(["Winter", "cute"]);
  });

  it("adds a regular multi tag without duplicating existing tags", () => {
    expect(addMultiTag(["Spring", "cute"], "cool")).toEqual(["Spring", "cute", "cool"]);
    expect(addMultiTag(["Spring", "cute"], "cute")).toEqual(["Spring", "cute"]);
  });

  it("updates season tag explicitly", () => {
    expect(setSeasonTag(["Spring", "cute"], "Fall")).toEqual(["Fall", "cute"]);
    expect(setSeasonTag(["Spring", "cute"], null)).toEqual(["cute"]);
  });

  it("removes only the requested tag", () => {
    expect(removeTag(["Spring", "cute", "cool"], "cute")).toEqual(["Spring", "cool"]);
  });
});

it("searches beyond the first 30 tags and reuses existing spelling", () => {
  const tags = [...Array.from({ length: 30 }, (_, i) => String(i)), "Dress", "冬服"];
  expect(searchTags(tags, " DRESS ").exact).toBe("Dress");
  expect(searchTags(tags, "冬").matches).toEqual(["冬服"]);
  expect(searchTags(tags, "winter").exact).toBe("Winter");
  expect(searchTags(tags, "new").exact).toBeUndefined();
});

it("combines SDK and local tags without editing the local tags", () => {
  const original = [
    { tags: ["RoomWear", "Street"] },
    { tags: ["Street", "Spring"], vrchatTags: ["street", "roomwear", "winter", "黒髪", "black_jacket"] },
  ];
  const result = withSyncedTags(original);
  expect(result[1].tags).toEqual(["Street", "Spring", "RoomWear", "Winter", "黒髪", "black_jacket"]);
  expect(original[1].tags).toEqual(["Street", "Spring"]);
  expect(result[0].tags).toEqual(original[0].tags);
});
