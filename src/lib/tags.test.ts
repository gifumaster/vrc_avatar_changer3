import { describe, expect, it } from "vitest";

import { addMultiTag, removeTag, searchTags, setSeasonTag, splitTags } from "@/lib/tags";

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
