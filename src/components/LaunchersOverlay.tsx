import { useState } from "react";
import { Link2, Plus, RefreshCw } from "lucide-react";
import type { Launcher } from "../backend";
import {
  launcherIds,
  launcherNames,
  launchers,
  runnerName,
  useApp,
} from "../store";
import { OverlayShell, PathField } from "./ui";

export default function LaunchersOverlay() {
  const a = useApp();
  const [custom, setCustom] = useState(false);
  return (
    <OverlayShell
      title="Launchers & Game Binding"
      className="w-[860px]"
      subtitle={
        <p>
          Attach XXMI Linux to your existing Steam, AAGL, Lutris, Heroic,
          Bottles, or custom Wine/Proton installs.
        </p>
      }
      action={
        <>
          <button className="btn" disabled={a.scanning} onClick={a.rescan}>
            <RefreshCw className={a.scanning ? "animate-spin" : ""} />
            Rescan All
          </button>
          <button className="btn" onClick={() => setCustom(!custom)}>
            <Plus />
            Custom Prefix
          </button>
        </>
      }
    >
      <div
        className="flex-1 overflow-y-auto p-5 space-y-5"
        key={String(custom)}
      >
        {custom ? (
          <Custom cancel={() => setCustom(false)} />
        ) : (
          <>
            {!a.home && <Binding />}
            <Launchers />
          </>
        )}
      </div>
    </OverlayShell>
  );
}

function Binding() {
  const a = useApp();
  const [all, setAll] = useState(false);
  const detected = a.scan.installs.filter((i) => i.id !== a.bound?.id);
  const matches = detected.filter((i) => i.importerId === a.id);
  const others = detected.filter((i) => i.importerId !== a.id);
  const choices = [
    ...(a.bound ? [a.bound] : []),
    ...matches,
    ...(all ? others : []),
  ];
  return (
    <section className="space-y-2.5">
      <div className="between">
        <h3 className="font-display font-semibold text-base">
          Bind Installation for {a.code}
        </h3>
        <label className="row secondary text-xs">
          <input
            type="checkbox"
            checked={all}
            onChange={(e) => setAll(e.target.checked)}
          />
          Show all detected installs ({others.length} more)
        </label>
      </div>
      {!choices.length && (
        <p>
          {a.scanning
            ? "Scanning launchers…"
            : "No matching installation found. Show all detected installs or add a custom prefix."}
        </p>
      )}
      {choices.map((i) => {
        const selected = i.id === a.bound?.id;
        return (
          <div
            key={i.id}
            className={`between rounded-[10px] border transition-colors pr-3.5 ${selected ? "border-gold bg-gold/10" : "border-transparent bg-section hover:border-white/30"}`}
          >
            <label className="row gap-3 p-3.5 cursor-pointer flex-1 min-w-0">
              <input
                type="radio"
                name="installation"
                checked={selected}
                disabled={a.binding}
                onChange={() => a.bind(i)}
              />
              <span className="min-w-0 flex-1">
                <span className="row mb-1">
                  <strong>{launchers[i.launcher]}</strong>
                  {i.flatpak && <span className="badge">Flatpak</span>}
                  <span className="truncate">{i.name}</span>
                  <span className="text-[11px] rounded-md px-2 py-0.5 bg-black/20 truncate">
                    {runnerName(i.runner)}
                  </span>
                </span>
                <code className="path" title={i.gamePath ?? ""}>
                  Game · {i.gamePath || i.exe || "—"}
                </code>
                <code className="path" title={i.prefix ?? ""}>
                  Prefix · {i.prefix || "—"}
                </code>
              </span>
              {selected ? (
                <span className="badge warn">Bound</span>
              ) : (
                <span className="secondary">Select</span>
              )}
            </label>
            {selected && (
              <button
                className="ghost"
                disabled={a.binding}
                onClick={() => a.bind()}
              >
                Unbind
              </button>
            )}
          </div>
        );
      })}
    </section>
  );
}

function Custom({ cancel }: { cancel: () => void }) {
  const a = useApp();
  const [name, setName] = useState(a.meta.name);
  const [gamePath, setGamePath] = useState(a.bound?.gamePath ?? null);
  const [prefix, setPrefix] = useState(a.bound?.prefix ?? null);
  const [exe, setExe] = useState(a.bound?.exe ?? null);
  const [runner, setRunner] = useState(a.bound?.runner ?? null);
  const valid =
    name.trim() &&
    (!gamePath || gamePath.startsWith("/")) &&
    [prefix, runner, exe].every((p) => p?.startsWith("/"));
  return (
    <form
      className="space-y-4"
      onSubmit={(e) => {
        e.preventDefault();
        if (!valid || !exe || !prefix || !runner) return;
        void a.bind({
          id: "custom:" + a.id + ":" + exe,
          launcher: "custom",
          name: name.trim(),
          importerId: a.id,
          flatpak: false,
          gamePath: gamePath || exe.slice(0, exe.lastIndexOf("/")) || "/",
          prefix,
          runner,
          exe,
          appId: null,
          slug: null,
          uri: null,
        });
      }}
    >
      <p>
        Select your existing prefix, runner and game executable using absolute
        Linux paths. Binding replaces the current selection for {a.code}.
      </p>
      <label className="block space-y-1.5">
        <span className="secondary text-xs">Name</span>
        <input value={name} onChange={(e) => setName(e.target.value)} />
      </label>
      <PathField
        directory
        label="Game Path"
        placeholder="Defaults to the executable’s directory"
        value={gamePath}
        change={setGamePath}
      />
      <PathField
        directory
        label="WINEPREFIX / Proton pfx"
        value={prefix}
        change={setPrefix}
      />
      <PathField
        label="Wine / Proton Runner"
        value={runner}
        change={setRunner}
        placeholder="/usr/bin/wine"
      />
      <PathField
        label="Game Executable"
        value={exe}
        change={setExe}
        placeholder={"/path/to/" + a.meta.target}
      />
      {(a.saved.prefix || a.saved.runner || a.saved.exe) && (
        <p className="warn">
          Saved path overrides in Settings still take precedence.
        </p>
      )}
      <div className="row justify-end">
        <button type="button" className="ghost" onClick={cancel}>
          Cancel
        </button>
        <button className="primary" disabled={a.binding || !valid}>
          <Link2 />
          Bind Launcher
        </button>
      </div>
    </form>
  );
}

function Launchers() {
  const a = useApp();
  const ordered = [...launcherIds].sort(
    (x: Launcher, y: Launcher) =>
      Number(a.detected.has(y)) - Number(a.detected.has(x)),
  );
  return (
    <>
      <div className="between">
        <h3 className="font-display font-semibold text-base">
          Supported Linux Launchers
        </h3>
        <span className="secondary text-xs">
          {a.detected.size} of {launcherIds.length} detected ·{" "}
          {a.scanning
            ? "Scanning…"
            : a.scanned
              ? "Last scanned " + a.scanned
              : "Scan unavailable"}
        </span>
      </div>
      <div className="grid grid-cols-1 sm:grid-cols-2 gap-2.5">
        {ordered.map((kind) => {
          const found = a.detected.has(kind);
          const roots = a.scan.launchers.filter((l) => l.kind === kind);
          const games =
            kind === "custom"
              ? a.custom
              : a.scan.installs.filter((i) => i.launcher === kind);
          const paths =
            kind === "custom"
              ? games.map((i) => i.prefix)
              : roots.map((r) => r.root);
          return (
            <section
              key={kind}
              className={
                "rounded-[10px] bg-section border p-3 space-y-1 min-w-0 " +
                (found ? "border-white/10" : "border-transparent opacity-65")
              }
            >
              <div className="between">
                <h2 className="text-[13px]">{launcherNames[kind]}</h2>
                <span className={"badge " + (found ? "good" : "secondary")}>
                  {found ? "Detected" : "Not Found"}
                </span>
              </div>
              <div className="row gap-1 flex-wrap text-xs secondary">
                {launcherNames[kind] !== launchers[kind] && (
                  <span className="badge">{launchers[kind]}</span>
                )}
                {kind === "custom" ? (
                  <span className="badge">Manual</span>
                ) : (
                  [
                    ...new Set(
                      roots.map((r) => (r.flatpak ? "Flatpak" : "Native")),
                    ),
                  ].map((s) => (
                    <span className="badge" key={s}>
                      {s}
                    </span>
                  ))
                )}
                {games.length} {games.length === 1 ? "install" : "installs"}
                {[...new Set(games.map((i) => i.importerId))].map(
                  (id) =>
                    id && (
                      <span
                        key={id}
                        data-importer={id}
                        className="badge warn uppercase"
                      >
                        {id}
                      </span>
                    ),
                )}
              </div>
              {paths.map((p, i) => (
                <code className="path" title={p ?? ""} key={i}>
                  {p}
                </code>
              ))}
            </section>
          );
        })}
      </div>
    </>
  );
}
