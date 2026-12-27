import { useEffect, useRef, useState } from "react";
import {
  ArrowUpCircle,
  ChevronDown,
  Download,
  FileCode2,
  FolderOpen,
  Link2,
  Loader2,
  Play,
  Puzzle,
  Radar,
  RefreshCw,
  Square,
  Terminal,
  Wrench,
} from "lucide-react";
import { backend } from "../backend";
import { launchers, packageName, runnerName, useApp, version } from "../store";
import { version as appVersion } from "../../package.json";
import { CopyButton } from "./ui";

export default function ImporterCanvas() {
  const a = useApp();
  const { id, code, state, bound, navigate, mods } = a;
  return (
    <section className="relative z-10 flex-1 flex flex-col justify-end px-7 pb-6">
      <div className="mb-5">
        <h1 className="flex items-baseline gap-3 font-display">
          <span className="font-bold text-[32px] leading-none text-white drop-shadow-[0_2px_10px_rgba(0,0,0,0.9)]">
            {code}
          </span>
          <span className="font-medium text-[15px] text-white/80 drop-shadow-[0_1px_6px_rgba(0,0,0,0.9)]">
            {a.meta.name}
          </span>
        </h1>
        <button
          onClick={() => navigate("launchers")}
          className="mt-2.5 inline-flex max-w-full items-center gap-2 h-8 px-3 rounded-md bg-black/60 hover:bg-black/75 backdrop-blur-sm border border-white/15 hover:border-white/35 text-[12.5px] transition-all"
        >
          <span
            className={`dot ${bound && state.prefixReady[id] ? "bg-ready" : "bg-gold"}`}
          />
          <span className="truncate">
            {bound
              ? `${launchers[bound.launcher]} · ${runnerName(a.saved.runner || bound.runner)}`
              : "Select Launcher…"}
          </span>
          <ChevronDown className="size-3.5 text-white/50" />
        </button>
        <button
          title="Open Packages"
          onClick={() => navigate("packages")}
          className="mt-2 row gap-4 font-mono text-[11px] text-white/55 hover:text-white"
        >
          <span>LAUNCHER v{appVersion}</span>
          <span>XXMI {version(state.versions["xxmi-libs"])}</span>
          <span>
            {code} {version(state.versions[id])}
          </span>
        </button>
      </div>
      <div className="between gap-4">
        <div className="row">
          <button className="quick" onClick={() => navigate("mods")}>
            <Puzzle />
            Mods{" "}
            <span className="tabular-nums">
              ({mods ? mods.enabled + "/" + mods.count : "…"})
            </span>
          </button>
          <CopyButton
            className="quick"
            title="Copy Wrapper"
            label="Wrapper"
            text={a.wrapper}
          />
          <button
            className="quick w-10 px-0 text-white/80 hover:text-white"
            title="Open Importer Folder"
            onClick={() => backend.openFolder("importer", id).catch(a.fail)}
          >
            <FolderOpen />
          </button>
        </div>
        <div className="row relative">
          {a.activeUpdates.length > 0 && (
            <button
              className="size-[52px] rounded-lg bg-gold/15 hover:bg-gold/25 border border-gold text-gold grid place-items-center shadow-[0_0_14px_rgba(240,185,60,0.28)] transition-all"
              title={`Update ${a.activeUpdates.map(packageName).join(", ")}`}
              disabled={!a.canInstall}
              onClick={() => a.install(...a.activeUpdates)}
            >
              <ArrowUpCircle className="size-[22px]" />
            </button>
          )}
          <Tools />
          <LaunchButton />
        </div>
      </div>
    </section>
  );
}

function LaunchButton() {
  const a = useApp();
  if (a.stopping === a.id)
    return (
      <button className="start" disabled>
        <Loader2 className="animate-spin" /> Stopping…
      </button>
    );
  if (a.runningIds.includes(a.id))
    return (
      <button
        className="start group bg-[#102e26] text-ready border border-ready/60 hover:bg-red-600 hover:border-red-400 hover:text-white focus-visible:bg-red-600 focus-visible:text-white"
        title={`Click to stop ${a.meta.name}`}
        aria-label={`Stop ${a.meta.name}`}
        onClick={a.stop}
        disabled={!!a.stopping}
      >
        <span className="row group-hover:hidden group-focus-visible:hidden">
          <span className="size-2.5 rounded-full bg-ready motion-safe:animate-pulse" />
          Running
        </span>
        <span className="hidden items-center gap-2 group-hover:flex group-focus-visible:flex">
          <Square fill="currentColor" /> Kill
        </span>
      </button>
    );
  if (a.installing)
    return (
      <button className="start" disabled>
        <Loader2 className="animate-spin" /> Installing…
      </button>
    );
  if (a.launching === a.id)
    return (
      <button className="start" onClick={() => a.navigate("logs")}>
        <Loader2 className="animate-spin" /> Launching…
      </button>
    );
  if (!a.state.installed[a.id] || a.missingRuntime.length)
    return (
      <button
        className="start"
        disabled={!a.canInstall}
        onClick={() =>
          a.state.installed[a.id]
            ? a.install(...a.missingRuntime)
            : a.install(a.id)
        }
      >
        <Download />
        Install
      </button>
    );
  if (!a.bound)
    return (
      <button className="start" onClick={() => a.navigate("launchers")}>
        <Link2 />
        Select Launcher
      </button>
    );
  return (
    <button className="start" onClick={a.launch} disabled={!!a.launching}>
      <Play fill="currentColor" />
      Start
    </button>
  );
}

function Tools() {
  const a = useApp();
  const [open, setOpen] = useState(false);
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!open) return;
    if (a.overlay) {
      setOpen(false);
      return;
    }
    function outside(e: PointerEvent) {
      if (!ref.current?.contains(e.target as Node)) setOpen(false);
    }
    function escape(e: KeyboardEvent) {
      if (e.key === "Escape") {
        setOpen(false);
        ref.current?.querySelector("button")?.focus();
      }
    }
    window.addEventListener("pointerdown", outside);
    window.addEventListener("keydown", escape);
    return () => {
      window.removeEventListener("pointerdown", outside);
      window.removeEventListener("keydown", escape);
    };
  }, [open, a.overlay]);
  return (
    <div ref={ref}>
      <button
        className="h-[52px] w-[46px] rounded-lg bg-[#1f2024]/90 hover:bg-section border border-white/15 hover:border-white/30 grid place-items-center shadow-lg transition-colors"
        title="Tools"
        aria-expanded={open}
        onClick={() => setOpen(!open)}
      >
        <Wrench className="size-[18px]" />
      </button>
      {open && (
        <div
          className="absolute bottom-[60px] right-0 w-[230px] rounded-xl bg-[#141518]/92 backdrop-blur-md border border-white/12 p-1.5 shadow-2xl z-30"
          onClick={() => setOpen(false)}
        >
          <button
            className="tool-item"
            disabled={!a.canInstall}
            onClick={() =>
              a.missingRuntime.length
                ? a.install(...a.missingRuntime)
                : a.install(a.id)
            }
          >
            <Wrench />
            Repair / Install 3dmloader
          </button>
          <button
            className="tool-item"
            onClick={() => backend.openImporterItem(a.id).catch(a.fail)}
          >
            <FileCode2 />
            Open d3dx.ini
          </button>
          <button
            className="tool-item"
            onClick={() => backend.openFolder("mods", a.id).catch(a.fail)}
          >
            <FolderOpen />
            Open Mods Folder
          </button>
          <button className="tool-item" disabled={a.checking} onClick={a.check}>
            <RefreshCw />
            Check for Updates
          </button>
          <button
            className="tool-item"
            onClick={() => {
              if (!a.scanning) void a.rescan();
              a.navigate("launchers");
            }}
          >
            <Radar />
            Scan Launchers
          </button>
          <button className="tool-item" onClick={() => a.navigate("logs")}>
            <Terminal />
            View Live Logs
          </button>
        </div>
      )}
    </div>
  );
}
