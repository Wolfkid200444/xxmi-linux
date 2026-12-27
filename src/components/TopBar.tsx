import { openUrl } from "@tauri-apps/plugin-opener";
import {
  ArrowUpRight,
  Gamepad2,
  Package,
  Settings,
  Terminal,
} from "lucide-react";
import { useApp } from "../store";
import { version } from "../../package.json";

export default function TopBar() {
  const a = useApp();
  const { appUpdate } = a;
  return (
    <header className="relative z-20 h-12 shrink-0 px-4 bg-black/50 backdrop-blur-[6px] border-b border-white/[0.07] between">
      <nav aria-label="Games" className="row min-w-0">
        <button
          title="XXMI Home — Select Game"
          aria-pressed={a.home}
          onClick={() => a.select("xxmi")}
          className={`h-8 px-2.5 rounded-md font-display font-bold tracking-wider transition-all border ${a.home ? "bg-white/15 text-white border-white/25" : "text-white/75 hover:text-white hover:bg-white/10 border-transparent"}`}
        >
          XXMI
        </button>
        {a.visibleImporters.length > 0 && (
          <span className="h-5 w-px bg-white/15 mx-0.5" />
        )}
        {a.visibleImporters.map(({ id, name }) => {
          const selected = !a.home && id === a.id;
          const status = a.status(id);
          const label =
            id.toUpperCase() +
            " — " +
            name +
            (status === "Running" ? " · Running" : "");
          return (
            <button
              key={id}
              title={label}
              aria-label={label}
              aria-pressed={selected}
              onClick={() => a.select(id)}
              className={`tile relative w-[54px] h-[30px] rounded-[5px] overflow-hidden border transition-all shrink-0 ${selected ? "border-gold brightness-105 ring-1 ring-gold/60 shadow-[0_0_12px_rgba(240,185,60,0.35)]" : "border-white/15 opacity-70 brightness-75 hover:opacity-100 hover:brightness-100 hover:border-white/45"}`}
            >
              <img
                alt=""
                src={`/theme/tiles/game-tile-${id}.png`}
                className="size-full object-cover"
              />
              {status === "Running" ? (
                <span className="absolute top-1 right-1 size-2 rounded-full bg-ready ring-1 ring-black/70 shadow-[0_0_6px_#34d399]">
                  <span className="absolute inset-0 rounded-full bg-ready motion-safe:animate-ping" />
                </span>
              ) : (
                status !== "Install" && (
                  <span
                    className={`absolute top-0.5 right-0.5 size-1.5 rounded-full shadow ${status === "Ready" ? "bg-ready" : status === "Update" ? "bg-gold" : "border border-gold bg-black/70"}`}
                  />
                )
              )}
            </button>
          );
        })}
      </nav>
      {!a.home && a.dxWarn && (
        <button
          className="bad font-display text-xs hover:underline"
          onClick={() => {
            a.setSettingsTab("importer");
            a.navigate("settings");
          }}
        >
          DX11 Flag Off
        </button>
      )}
      <div className="row gap-1.5 shrink-0">
        {appUpdate ? (
          <button
            className="h-7 px-2.5 rounded-full bg-gold/15 hover:bg-gold/25 border border-gold/50 text-gold font-mono text-[11px] font-medium inline-flex items-center gap-1.5 transition-colors cursor-pointer"
            title="Open the latest XXMI Linux release"
            onClick={() => openUrl(appUpdate.url).catch(a.fail)}
          >
            <ArrowUpRight className="size-3" />v{appUpdate.version} available
          </button>
        ) : (
          <span className="font-mono text-[11px] text-white/45 mr-1.5 hidden min-[1040px]:inline">
            v{version}
          </span>
        )}
        <button
          className="utility"
          title="Packages / Updates"
          onClick={() => a.navigate("packages")}
        >
          <Package />
          {a.updates.some((u) => a.available(u.id)) && (
            <span className="dot absolute top-1 right-1 bg-gold" />
          )}
        </button>
        <button
          className="utility"
          title="Launchers"
          aria-label={`Launchers (${a.detected.size})`}
          onClick={() => a.navigate("launchers")}
        >
          <Gamepad2 />
          <span className="font-mono text-[11px] text-white/70">
            {a.detected.size}
          </span>
        </button>
        <button
          className="utility"
          title="Live Logs"
          onClick={() => a.navigate("logs")}
        >
          <Terminal />
          {(a.unread || a.running) && (
            <span
              className={`dot absolute top-1 right-1 ${a.unread ? "bg-[#ff3636]" : "bg-info animate-pulse"}`}
            />
          )}
        </button>
        <button
          className="utility"
          title="Settings"
          onClick={() => a.navigate("settings")}
        >
          <Settings />
        </button>
      </div>
    </header>
  );
}
