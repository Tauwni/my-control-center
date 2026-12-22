// FPS limit proposed by the advice, written in the AMD settings of one game.
import type { AmdSet } from "./api";

const without = (sets: AmdSet[]) => sets.filter((s) => s.id !== "frtc");

export const applyCap = (sets: AmdSet[], fps: number): AmdSet[] => [...without(sets), { id: "frtc", field: "enabled", value: 1 }, { id: "frtc", field: "value", value: fps }];

/** Only the limiter goes back to what it was: other settings changed since then are kept. */
export const undoCap = (sets: AmdSet[], before: AmdSet[] | undefined): AmdSet[] => [...without(sets), ...(before ?? []).filter((s) => s.id === "frtc")];
