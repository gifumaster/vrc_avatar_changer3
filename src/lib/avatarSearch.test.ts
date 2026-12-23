import { expect, it } from "vitest";
import { createAvatarSearch, uniqueAvatars } from "./avatarSearch";

const avatars = [
  { id: "1", name: "Marycia", description: "", tags: ["Winter"] },
  { id: "2", name: "Misaki", description: "Summer", tags: [] },
  { id: "3", name: "Shinra", description: "", tags: [] },
];

it("matches any selected saved search and additionally applies the text input", () => {
  const terms = [" Marycia ", "misaki"];
  expect(avatars.filter(createAvatarSearch("", terms))).toEqual(avatars.slice(0, 2));
  expect(avatars.filter(createAvatarSearch("winter", terms))).toEqual([avatars[0]]);
  expect(avatars.filter(createAvatarSearch("Summer", terms))).toEqual([avatars[1]]);
  expect(avatars.filter(createAvatarSearch("Shinra", terms))).toEqual([]);
  expect(avatars.filter(createAvatarSearch("", []))).toEqual(avatars);
});

it("keeps the first record per ID in order, including avatars with identical names", () => {
  const other = { ...avatars[0], id: "4" };
  expect(uniqueAvatars([...avatars, { ...avatars[0], name: "duplicate" }, other])).toEqual([...avatars, other]);
});
