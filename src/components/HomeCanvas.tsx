import { useState } from "react";
import { Eye, EyeOff } from "lucide-react";
import { useApp } from "../store";
import { version } from "../../package.json";

export default function HomeCanvas() {
  const a = useApp();
  const [showHidden, setShowHidden] = useState(false);
  const hiddenCount = a.state.hiddenImporters.length;
  const games = showHidden ? a.state.importers : a.visibleImporters;
  return (
    <section className="relative z-10 flex-1 flex flex-col justify-end px-8 pb-7">
      <div className="between mb-4">
        <h1 className="font-display font-bold text-[22px] text-white tracking-tight drop-shadow-[0_2px_8px_rgba(0,0,0,0.85)]">
          Select Games To Mod:
        </h1>
        {hiddenCount > 0 && (
          <button
            className="h-7 px-2.5 rounded-md bg-black/45 hover:bg-black/65 border border-white/15 text-[12px] text-white/70 hover:text-white inline-flex items-center gap-1.5 cursor-pointer"
            aria-pressed={showHidden}
            onClick={() => setShowHidden(!showHidden)}
          >
            {showHidden ? (
              <EyeOff className="size-3.5" />
            ) : (
              <Eye className="size-3.5" />
            )}
            {showHidden ? "Hide unused" : "Show hidden"} ({hiddenCount})
          </button>
        )}
      </div>
      <div className="grid grid-cols-3 min-[1060px]:grid-cols-6 gap-3.5">
        {games.map(({ id, name }) => {
          const status = a.status(id);
          const ready = status === "Ready" || status === "Running";
          const hidden = a.state.hiddenImporters.includes(id);
          const toggleLabel = (hidden ? "Show " : "Hide ") + name;
          return (
            <div
              key={id}
              className="group relative aspect-[180/100] transition-transform duration-150 hover:scale-[1.03]"
            >
              <button
                title={name}
                onClick={() => a.select(id)}
                className={`tile absolute inset-0 size-full rounded-[10px] overflow-hidden border border-white/20 shadow-[0_6px_20px_rgba(0,0,0,0.55)] transition-all duration-150 group-hover:border-white/70 ${hidden ? "opacity-50 grayscale" : ""}`}
              >
                <img
                  src={`/theme/tiles/game-tile-${id}.png`}
                  alt=""
                  className="size-full object-cover brightness-85 group-hover:brightness-105 transition-all"
                />
                <span className="absolute inset-x-0 bottom-0 h-10 bg-linear-to-t from-black/85 to-transparent flex items-end justify-between px-2.5 pb-1.5 font-display">
                  <span className="font-bold text-xs tracking-wide text-white">
                    {id.toUpperCase()}
                  </span>
                  <span
                    className={`row gap-1 text-[10px] ${ready ? "good" : status === "Install" ? "text-white/55" : "warn"}`}
                  >
                    {ready && <span className="dot bg-ready" />}
                    {status === "Update" && <span className="dot bg-gold" />}
                    {status}
                  </span>
                </span>
              </button>
              <button
                title={toggleLabel}
                aria-label={toggleLabel}
                disabled={a.saving}
                onClick={(event) => {
                  event.stopPropagation();
                  if (hidden && hiddenCount === 1) setShowHidden(false);
                  void a.toggleVisibility(id);
                }}
                className={`absolute top-1.5 right-1.5 grid place-items-center size-6 rounded-md bg-black/65 hover:bg-black/85 border border-white/15 text-white/75 hover:text-white transition-opacity ${hidden ? "" : "opacity-0 group-hover:opacity-100 focus:opacity-100"}`}
              >
                {hidden ? (
                  <Eye className="size-3.5" />
                ) : (
                  <EyeOff className="size-3.5" />
                )}
              </button>
            </div>
          );
        })}
      </div>
      <footer className="mt-5 between text-[11px] font-mono text-white/55">
        <span>LAUNCHER v{version}</span>
        <button
          className="hover:text-white"
          onClick={() => a.navigate("launchers")}
        >
          {a.detected.size} Linux{" "}
          {a.detected.size === 1 ? "Launcher" : "Launchers"} Detected
        </button>
      </footer>
    </section>
  );
}
