import { describe, expect, it } from "vitest";
import type { GameAgg } from "./api";
import { adviseGame } from "../pages/GamePerformance";
import { applyCap, undoCap } from "./advice";

const afmf = { id: "afmf", field: "enabled", value: 1 };
const off = { id: "frtc", field: "enabled", value: 0 };
const g = (x: Partial<GameAgg>) => ({ game_id: "a", name: "a", crashes: 0, avg_fps: null, low_fps: null, ...x }) as GameAgg;
const ctx = { vendor: "amd", vramMb: 16000, hz: 165 };

describe("FPS limit", () => {
  it("keeps the other settings, and undo restores only the limiter", () => {
    const on = applyCap([afmf, off], 162);
    expect(on).toEqual([afmf, { id: "frtc", field: "enabled", value: 1 }, { id: "frtc", field: "value", value: 162 }]);
    const sharp = { id: "sharpening", field: "enabled", value: 1 };
    expect(undoCap([...on, sharp], [afmf, off])).toEqual([afmf, sharp, off]);
    expect(undoCap(on, undefined)).toEqual([afmf]);
  });
  it("is proposed once, just under the screen frequency", () => {
    expect(adviseGame(g({ avg_fps: 295, low_fps: 74, max_hotspot: 101 }), ctx).filter((a) => a.cap).map((a) => a.cap)).toEqual([162]);
    expect(adviseGame(g({ avg_fps: 150, low_fps: 60 }), ctx).map((a) => a.cap)).toEqual([142]);
    expect(adviseGame(g({ avg_fps: 150, low_fps: 120 }), ctx).some((a) => a.cap)).toBe(false);
  });
});
