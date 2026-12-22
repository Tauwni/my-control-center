import { describe, expect, it } from "vitest";
import type { GameSession, PowerCfg, Snapshot } from "./api";
import { compareSettings, liveWatts, priceOutdated, validRange } from "./power";

const cfg = { base_w: 45, psu_efficiency: 90 } as PowerCfg;
const snap = (cpu: number | null, gpu: number | null) => ({ cpu: { power: cpu }, gpu: { power: gpu } }) as unknown as Snapshot;
const s = (amd: string | null, fps: number, fps_n = 400) => ({ end: 1, amd, avg_fps: fps, low_fps: fps / 2, avg_gpu_temp: 60, avg_w: 200, fps_n }) as GameSession;

describe("liveWatts", () => {
  it("adds the estimated part, or says nothing", () => {
    expect(liveWatts(snap(65, 160), cfg)?.total).toBeCloseTo(300);
    expect(liveWatts(snap(null, 160), cfg)).toBeNull();
  });
});

describe("compareSettings", () => {
  const A = '{"frtc":0}', B = '{"frtc":177}';
  it("compares the sessions around the last change", () => {
    const r = compareSettings([s(B, 170), s(B, 174), s(null, 5), s(A, 250), s(A, 260), s('{"frtc":60}', 60)]);
    expect(r).toMatchObject({ state: "ok", changes: ["frtc"], sure: true, before: { fps: 255, sessions: 2 }, after: { fps: 172 } });
  });
  it("refuses to compare too little data", () => {
    expect(compareSettings([s(B, 170, 20), s(A, 250)]).state).toBe("short");
    expect(compareSettings([s(B, 170), s(A, 250)])).toMatchObject({ state: "ok", sure: false });
    expect(compareSettings([s(A, 170), s(A, 250)]).state).toBe("none");
  });
});

it("checks hours and the date of the price", () => {
  expect(validRange({ from: "22:00", to: "06:00" })).toBe(true);
  expect(validRange({ from: "25:00", to: "06:00" })).toBe(false);
  expect(priceOutdated("2026-12-01", new Date(2027, 0, 31))).toBe(false);
  expect(priceOutdated("2026-12-01", new Date(2027, 1, 1))).toBe(true);
});
