import { useApp } from "../store";
import { version } from "../../package.json";

export default function HomeCanvas() {
  const a = useApp();
  return (
    <section className="relative z-10 flex-1 flex flex-col justify-end px-8 pb-7">
      <h1 className="font-display font-bold text-[22px] text-white tracking-tight drop-shadow-[0_2px_8px_rgba(0,0,0,0.85)] mb-4">
        Select Games To Mod:
      </h1>
      <div className="grid grid-cols-3 min-[1060px]:grid-cols-6 gap-3.5">
        {a.state.importers.map(({ id, name }) => {
          const status = a.status(id);
          const ready = status === "Ready" || status === "Running";
          return (
            <button
              key={id}
              title={name}
              onClick={() => a.select(id)}
              className="tile group relative aspect-[180/100] rounded-[10px] overflow-hidden border border-white/20 shadow-[0_6px_20px_rgba(0,0,0,0.55)] transition-all duration-150 hover:scale-[1.03] hover:border-white/70"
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
                  {status}
                </span>
              </span>
            </button>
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
