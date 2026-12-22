import { useState } from "react";
import { Play } from "lucide-react";
import { imgSrc, type Game } from "../lib/api";
import { t } from "../lib/i18n";

/** Game cover, or icon + name on a neutral background when the store gives none. */
export function GameArt({ g, className = "" }: { g: Game; className?: string }) {
  const [broken, setBroken] = useState(false);
  if (g.cover && !broken) {
    // Xbox gives a square logo, not a cover
    const fit = g.platform === "Xbox" ? "bg-gradient-to-b from-[#262b39] to-[#141720] object-contain p-[16%]" : "object-cover";
    return <img src={imgSrc(g.cover)} alt="" onError={() => setBroken(true)} draggable={false} loading="lazy" className={`${className} ${fit}`} />;
  }
  return (
    <div className={`${className} flex flex-col items-center justify-center gap-3 bg-gradient-to-b from-[#262b39] to-[#141720] p-3 text-center`}>
      {g.icon && <img src={imgSrc(g.icon)} alt="" className="w-1/2 object-contain" draggable={false} />}
      <span className="font-display font-semibold">{g.name}</span>
    </div>
  );
}

/** Round launch button placed over a cover (next to the cover button, never inside it). */
export function PlayDot({ g, onPlay, className = "" }: { g: Game; onPlay: () => void; className?: string }) {
  return (
    <button onClick={onPlay} aria-label={t("Jouer à {0}", g.name)} title={t("Jouer à {0}", g.name)} className={`grid h-12 w-12 place-items-center rounded-full bg-primary text-white opacity-0 shadow-lg transition duration-200 hover:scale-110 focus-visible:opacity-100 group-hover:opacity-100 ${className}`}>
      <Play size={19} className="ml-0.5 fill-white" />
    </button>
  );
}
