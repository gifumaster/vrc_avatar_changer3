import { expect, it } from "vitest";
import { planTagImport } from "./tagImport";

it("only reads marked lines and preserves manual spelling and order", () => {
  const tags = ["白", "Casual"];
  const result = planTagImport("plain,text\r\nOther Tags: X\n Tags: shinra, casual, ,白\r\ntags: SHINRA, パーカー", tags);
  expect(result.additions).toEqual(["shinra", "パーカー"]);
  expect(tags).toEqual(["白", "Casual"]);
  expect(planTagImport("Tags: shinra, Casual,パーカー", [...tags, ...result.additions]).additions).toEqual([]);
});

it("keeps an existing season, otherwise uses the first season", () => {
  const description = "Tags: winter,Summer,Summer,Dress";
  expect(planTagImport(description, ["Spring"])).toEqual({
    additions: ["Dress"], conflicts: ["Winter", "Summer"], found: true,
  });
  expect(planTagImport(description, []).additions).toEqual(["Winter", "Dress"]);
});

it("ignores empty, unmarked and embedded lists and accepts one marked tag", () => {
  expect(planTagImport("a,b\nTags: , ,\nText Tags: abc", []).found).toBe(false);
  expect(planTagImport("Tags: 海", []).additions).toEqual(["海"]);
});
