import { beforeEach, expect, it, vi } from "vitest";
import { canRetry, readAttempt, saveAttempt } from "./update";

beforeEach(() => {
  const m = new Map<string, string>();
  vi.stubGlobal("localStorage", { getItem: (k: string) => m.get(k) ?? null, setItem: (k: string, v: string) => m.set(k, v) });
});

it("tries a version once by itself, then a newer one", () => {
  expect(canRetry("0.4.1")).toBe(true);
  saveAttempt({ version: "0.4.1", minimized: true });
  expect(canRetry("0.4.1")).toBe(false);
  expect(canRetry("0.4.2")).toBe(true);
  expect(readAttempt()?.minimized).toBe(true);
});

it("ignores a damaged memory", () => {
  localStorage.setItem("mcc:update", "{oops");
  expect(readAttempt()).toBeNull();
});
