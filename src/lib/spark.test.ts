import { expect, it } from "vitest";
import { buckets } from "./spark";

it("averages by slice, ignores missing values and old points", () => {
  const l = [{ ts: 1000, v: 99 as number | null }, ...Array.from({ length: 600 }, (_, i) => ({ ts: 1_000_000 + i * 1000, v: i < 5 ? null : 10 }))];
  const b = buckets(l, "v", 600_000, 120);
  expect(b.length).toBe(119);
  expect(b.every((p) => p.v === 10)).toBe(true);
  expect(buckets([], "v" as never, 1, 1)).toEqual([]);
});
