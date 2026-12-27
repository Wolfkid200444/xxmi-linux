import { useEffect, useState } from "react";
import { isTauri } from "@tauri-apps/api/core";
import { backend, type AppState } from "./backend";
import { Toast } from "./components/Toast";
import { Context, useController } from "./store";
import TopBar from "./components/TopBar";
import HomeCanvas from "./components/HomeCanvas";
import ImporterCanvas from "./components/ImporterCanvas";
import ProgressStrip from "./components/ProgressStrip";
import ModsOverlay from "./components/ModsOverlay";
import SettingsOverlay from "./components/SettingsOverlay";
import LaunchersOverlay from "./components/LaunchersOverlay";
import PackagesOverlay from "./components/PackagesOverlay";
import LogsOverlay from "./components/LogsOverlay";

export default function App() {
  const [data, setData] = useState<AppState>();
  const [error, setError] = useState("");
  function load() {
    setError("");
    if (!isTauri())
      return setError(
        "Open the AppImage or run npm run tauri -- dev to connect to your Linux launchers.",
      );
    backend.getAppState().then(setData, (e) => setError(String(e)));
  }
  useEffect(load, []);
  if (data) return <Workspace initial={data} />;
  return (
    <main className="grid h-screen place-items-center bg-[url('/theme/backgrounds/background-image-xxmi.webp')] bg-cover bg-center">
      {error && (
        <div className="space-y-3 max-w-md bg-rail rounded-xl p-5">
          <h1 className="font-display font-bold text-xl">XXMI Linux</h1>
          <p className="select-text">{error}</p>
          <button className="btn" onClick={load}>
            Retry
          </button>
        </div>
      )}
    </main>
  );
}

function Workspace({ initial }: { initial: AppState }) {
  const app = useController(initial);
  const { id, home, overlay, navigate, select } = app;
  const view = home ? "xxmi" : id;
  useEffect(() => {
    function key(e: KeyboardEvent) {
      if (!e.ctrlKey || e.altKey || e.metaKey) return;
      const k = e.key.toLowerCase();
      if (k === "r") {
        if (!app.loadingMods) app.reload();
      } else if (k === "f" && overlay === "mods") {
        document.getElementById("mod-search")?.focus();
      } else if (/^[0-6]$/.test(k)) {
        const game =
          k === "0" ? "xxmi" : app.visibleImporters[Number(k) - 1]?.id;
        if (game && (!overlay || navigate(null))) select(game);
      } else if (k === "m" || k === "l" || k === ",") {
        const target = k === "m" ? "mods" : k === "l" ? "logs" : "settings";
        if (!e.repeat) navigate(overlay === target ? null : target);
      } else return;
      e.preventDefault();
    }
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, [app, overlay, navigate, select]);

  return (
    <Context.Provider value={app}>
      <main className="relative flex flex-col h-screen w-screen overflow-hidden bg-[#121316]">
        <img
          alt=""
          draggable={false}
          src={`/theme/backgrounds/background-image-${view}.webp`}
          className="absolute inset-0 w-full h-full object-cover object-center pointer-events-none transition-opacity duration-300"
        />
        <div className="pointer-events-none absolute inset-x-0 top-0 h-28 bg-linear-to-b from-black/75 via-black/30 to-transparent" />
        <div className="pointer-events-none absolute inset-x-0 bottom-0 h-60 bg-linear-to-t from-black/88 via-black/45 to-transparent" />
        <TopBar />
        {home ? <HomeCanvas /> : <ImporterCanvas key={id} />}
        <ProgressStrip />
        {overlay === "mods" && <ModsOverlay />}
        {overlay === "settings" && <SettingsOverlay />}
        {overlay === "launchers" && <LaunchersOverlay />}
        {overlay === "packages" && <PackagesOverlay />}
        {/* Keep the process-output and history subscriptions alive between dialogs. */}
        <LogsOverlay key={app.state.dataDir} />
        {!overlay && <Toast />}
      </main>
    </Context.Provider>
  );
}
