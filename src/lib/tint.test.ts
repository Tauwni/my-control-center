import { describe, expect, it } from "vitest";
import { alertColors } from "./colors";
import { mainColor } from "./tint";

const px = (...c: [number, number, number, number][]) => c.flatMap(([r, g, b, n]) => Array.from({ length: n }, () => [r, g, b, 255]).flat());

describe("mainColor", () => {
  it("finds the vivid colour, not the black around it", () => {
    const [r, g, b] = mainColor(px([5, 5, 5, 800], [200, 20, 30, 200], [30, 60, 90, 24]))!;
    expect(r).toBeGreaterThan(g * 3);
    expect(r).toBeGreaterThan(b * 3);
  });
  it("darkens a bright colour and ignores a grey picture", () => {
    expect(mainColor(px([255, 240, 0, 1000]))![0]).toBeLessThan(150);
    expect(mainColor(px([120, 120, 122, 1000]))).toBeNull();
  });
});

describe("alertColors", () => {
  it("stays away from the main colour", () => {
    expect(alertColors("#ff3b5c").danger).not.toBe("#ef4444");
    expect(alertColors("#ff8a00").danger).toBe("#ef4444");
    expect(alertColors("#3b82f6").danger).toBe("#ef4444");
  });
});
