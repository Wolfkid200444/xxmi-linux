import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useRef,
  useState,
} from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  backend,
  type AppPreferences,
  type AppState,
  type AppUpdate,
  type ImporterId,
  type Install,
  type Launcher,
  type ModList,
  type OnLaunch,
  type PackageId,
  type Progress,
  type Scan,
  type Settings,
  type Update,
  type View,
} from "./backend";

export const launchers: Record<Launcher, string> = {
  steam: "Steam",
  aagl: "AAGL",
  thrl: "THRL",
  honkers: "Honkers",
  sleepy: "Sleepy",
  wavey: "Wavey",
  lutris: "Lutris",
  heroic: "Heroic",
  bottles: "Bottles",
  faugus: "Faugus",
  custom: "Custom",
};
export const launcherNames: Record<Launcher, string> = {
  ...launchers,
  aagl: "An Anime Game Launcher",
  thrl: "The Honkers Railway Launcher",
  honkers: "Honkers Launcher",
  sleepy: "Sleepy Launcher",
  wavey: "Wavey Launcher",
  heroic: "Heroic Games Launcher",
  faugus: "Faugus Launcher",
  custom: "Custom Wine / Proton",
};
export const launcherIds = Object.keys(launchers).filter((k): k is Launcher =>
  Object.hasOwn(launchers, k),
);
export function runnerName(runner: string | null) {
  if (!runner) return "Launcher default";
  const parts = runner.split("/");
  const end = parts.at(-1);
  if (end === "proton" && parts.at(-2)) return parts.at(-2);
  if (parts.at(-2) === "bin" && parts.length > 4) return parts.at(-3);
  return end;
}
export const packageName = (id: PackageId) =>
  id === "3dmloader"
    ? "3dmloader"
    : id === "xxmi-libs"
      ? "xxmi-libs"
      : id.toUpperCase();
export const version = (v?: string | null) => v?.replace(/^(?=\d)/, "v") ?? "—";
export type Overlay = "settings" | "mods" | "launchers" | "packages" | "logs";
export type SettingsTab = "general" | "importer" | "wrapper" | "advanced";
export type Draft = Omit<Required<Settings>, "env"> & {
  variables: [string, string][];
  override: boolean;
};
export function makeDraft({ env, ...s }: Required<Settings>): Draft {
  return {
    ...s,
    variables: Object.entries(env),
    override: !!(s.prefix || s.runner || s.exe),
  };
}
export const defaults: Required<Settings> = {
  mode: "auto",
  dx11: true,
  hunting: 0,
  showWarnings: false,
  muteWarnings: true,
  enforceRendering: true,
  dumpShaders: false,
  overwriteIni: true,
  initDelay: 0,
  configureGame: true,
  unlockFps: false,
  windowMode: "default",
  useGamemode: false,
  useMangohud: false,
  preLaunch: null,
  postLoad: null,
  cacheShaders: true,
  modsDir: null,
  prefix: null,
  runner: null,
  exe: null,
  directLaunch: false,
  extraArgs: [],
  env: {},
};
export type Notice = { text: string; error: boolean };
function readPreference(key: string) {
  try {
    return localStorage.getItem(key);
  } catch {
    return null;
  }
}
function initialView(initial: AppState): View | null {
  for (const view of [initial.lastView, readPreference("lastView")]) {
    if (view === "home") return view;
    const importer = initial.importers.find((i) => i.id === view);
    if (importer)
      return initial.hiddenImporters.includes(importer.id)
        ? "home"
        : importer.id;
  }
  if (initial.hiddenImporters.includes("gimi")) return "home";
  return initial.bindings.gimi ? "gimi" : null;
}

export function useController(initial: AppState) {
  const [state, setState] = useState(initial);
  const [restored] = useState(() => initialView(initial));
  const [id, setId] = useState<ImporterId>(
    restored && restored !== "home" ? restored : "gimi",
  );
  // Only let the startup scan choose a view when there is no saved choice.
  const [home, setHome] = useState<boolean | null>(
    restored ? restored === "home" : null,
  );
  const [overlay, setOverlay] = useState<Overlay | null>(null);
  const [settingsTab, setSettingsTab] = useState<SettingsTab>("general");
  function select(game: ImporterId | "xxmi") {
    if (game !== "xxmi") setId(game);
    setHome(game === "xxmi");
    const view = game === "xxmi" ? "home" : game;
    try {
      localStorage.setItem("lastView", view);
    } catch {
      // Storage can be unavailable in an embedded webview.
    }
    void backend.setLastView(view).catch(console.warn);
  }
  const [unread, setUnread] = useState(false);
  const [notice, setNotice] = useState<Notice | null>(null);
  const [fullPath, setFull] = useState(
    () => readPreference("fullPath") !== "false",
  );
  const [scan, setScan] = useState<Scan>({ installs: [], launchers: [] });
  const [scanning, setScanning] = useState(false);
  const [scanned, setScanned] = useState("");
  const [updates, setUpdates] = useState<Update[]>([]);
  const [appUpdate, setAppUpdate] = useState<AppUpdate | null>(null);
  const [checking, setChecking] = useState(false);
  const [progress, setProgress] = useState<Progress | null>(null);
  const [installing, setInstalling] = useState<PackageId | null>(null);
  const [listening, setListening] = useState(false);
  const [mods, setMods] = useState<ModList>();
  const [loadingMods, setLoadingMods] = useState(false);
  const [wrap, setWrap] = useState("");
  const [preview, setPreview] = useState("");
  const [previewError, setPreviewError] = useState("");
  const [runningIds, setRunningIds] = useState<ImporterId[]>([]);
  const [launching, setLaunching] = useState<ImporterId | null>(null);
  const [stopping, setStopping] = useState<ImporterId | null>(null);
  const stopped = useRef(new Set<ImporterId>());
  const launchActions = useRef(new Map<ImporterId, OnLaunch>());
  const runningSeq = useRef(0);
  const running = runningIds.length > 0 || !!launching || !!stopping;
  const [exit, setExit] = useState<string>("Idle");
  const [drafts, setDrafts] = useState<Partial<Record<ImporterId, Draft>>>({});
  const [saving, setSaving] = useState(false);
  const [binding, setBinding] = useState(false);
  const refreshSeq = useRef(0);
  const modSeq = useRef(0);
  const scanSeq = useRef(0);

  const visibleImporters = state.importers.filter(
    (i) => !state.hiddenImporters.includes(i.id),
  );
  const meta = state.importers.find((i) => i.id === id) ?? state.importers[0];
  const code = id.toUpperCase();
  const bound = state.bindings[id];
  const saved = state.settings[id];
  const modsDir =
    saved.modsDir ??
    `${state.dataDir.replace(/\/+$/, "")}/importers/${id}/Mods`;
  const draft = drafts[id] ?? makeDraft(saved);
  const dirty = JSON.stringify(draft) !== JSON.stringify(makeDraft(saved));
  const wrapper = fullPath ? wrap : `xxmi-linux --wrap ${id} -- %command%`;
  const custom = Object.values(state.bindings).filter(
    (i) => i.launcher === "custom",
  );
  const detected = new Set(scan.launchers.map((l) => l.kind));
  if (custom.length) detected.add("custom");
  const available = (key: PackageId) =>
    updates.some(
      (u) =>
        u.id === key &&
        u.updateAvailable &&
        state.installed[key] &&
        state.versions[key] !== u.latest,
    );
  const runtime: PackageId[] = ["3dmloader", "xxmi-libs"];
  const missingRuntime = runtime.filter((key) => !state.installed[key]);
  const runtimeUpdates = runtime.filter(available);
  const activeUpdates = available(id)
    ? [...runtimeUpdates, id]
    : runtimeUpdates;
  const dxWarn = !!meta.dx11Args.length && !saved.dx11;
  function status(key: ImporterId) {
    if (runningIds.includes(key)) return "Running";
    if (!state.installed[key]) return "Install";
    if (available(key) || runtimeUpdates.length) return "Update";
    if (!state.bindings[key]) return "Unbound";
    return state.prefixReady[key] && !missingRuntime.length ? "Ready" : "Bound";
  }
  const notify = useCallback(
    (text: string) => setNotice({ text, error: false }),
    [],
  );
  const fail = useCallback(
    (e: unknown) => setNotice({ text: String(e), error: true }),
    [],
  );
  useEffect(() => {
    if (notice) {
      const t = setTimeout(() => setNotice(null), notice.error ? 8000 : 3000);
      return () => clearTimeout(t);
    }
  }, [notice]);

  // Direct launches resolve on exit. Consume the requested action once the
  // game appears, or on a successful handoff if Steam returns first.
  const onStarted = useCallback(
    (key: ImporterId) => {
      const action = launchActions.current.get(key);
      if (!action) return;
      launchActions.current.delete(key);
      if (action === "minimize") void getCurrentWindow().minimize().catch(fail);
      if (action === "close") void getCurrentWindow().close().catch(fail);
    },
    [fail],
  );
  const refreshRunning = useCallback(async () => {
    const seq = ++runningSeq.current;
    try {
      const ids = await backend.getRunningImporters();
      if (seq !== runningSeq.current) return;
      ids.forEach(onStarted);
      setRunningIds((prev) =>
        prev.length === ids.length && prev.every((id, i) => id === ids[i])
          ? prev
          : ids,
      );
      setLaunching((prev) => (prev && ids.includes(prev) ? null : prev));
    } catch (error) {
      console.warn("Could not refresh running games", error);
    }
  }, [onStarted]);
  useEffect(() => {
    void refreshRunning();
    const timer = setInterval(refreshRunning, 1500);
    window.addEventListener("focus", refreshRunning);
    return () => {
      ++runningSeq.current;
      clearInterval(timer);
      window.removeEventListener("focus", refreshRunning);
    };
  }, [refreshRunning]);

  const refresh = useCallback(async () => {
    const seq = ++refreshSeq.current;
    const result = await backend.getAppState();
    if (seq === refreshSeq.current) setState(result);
  }, []);
  const rescan = useCallback(async () => {
    const seq = ++scanSeq.current;
    setScanning(true);
    try {
      const result = await backend.scanLaunchers();
      if (seq !== scanSeq.current) return;
      setScan(result);
      setHome(
        (current) =>
          current ?? !result.installs.some((i) => i.importerId === "gimi"),
      );
      setScanned(new Date().toLocaleTimeString());
      await refresh();
    } catch (e) {
      fail(e);
    } finally {
      if (seq === scanSeq.current) {
        setHome((current) => current ?? true);
        setScanning(false);
      }
    }
  }, [refresh, fail]);
  const refreshMods = useCallback(
    async (folder?: string, enabled = false) => {
      const seq = ++modSeq.current;
      setLoadingMods(true);
      try {
        const result = folder
          ? await backend.toggleMod(id, folder, enabled)
          : await backend.listMods(id);
        if (seq === modSeq.current) setMods(result);
      } catch (e) {
        fail(e);
      } finally {
        if (seq === modSeq.current) setLoadingMods(false);
      }
    },
    [id, fail],
  );
  useEffect(() => {
    void rescan();
  }, [rescan]);
  useEffect(() => {
    setMods(undefined);
    void refreshMods();
  }, [refreshMods, modsDir]);
  useEffect(() => {
    let active = true;
    const sub = backend.onProgress((p) => {
      if (active) setProgress(p);
    });
    sub.then(() => {
      if (active) setListening(true);
    }, fail);
    return () => {
      active = false;
      void sub.then(
        (stop) => stop(),
        () => {},
      );
    };
  }, [fail]);
  useEffect(() => {
    let active = true;
    setWrap("");
    backend.getWrapCommand(id).then((value) => {
      if (active) setWrap(value);
    }, fail);
    return () => {
      active = false;
    };
  }, [id, fail]);
  useEffect(() => {
    let active = true;
    setPreview("");
    setPreviewError("");
    backend.launchPreview(id).then(
      (value) => {
        if (active) setPreview(value);
      },
      (e) => {
        if (active) setPreviewError(String(e));
      },
    );
    return () => {
      active = false;
    };
  }, [id, state]);
  useEffect(() => {
    if (overlay === "logs") setUnread(false);
  }, [overlay]);
  function navigate(next: Overlay | null) {
    if (saving || binding) return false;
    if (overlay === "settings" && dirty && next !== "settings") {
      fail("Save or discard your changes before leaving Settings.");
      return false;
    }
    setOverlay(next);
    return true;
  }
  async function bind(install?: Install) {
    setBinding(true);
    try {
      if (install) await backend.bindInstall(id, install);
      else await backend.unbindInstall(id);
      await refresh();
      if (install) {
        select(id);
        setOverlay(null);
      }
      notify(install ? `${code} bound to ${install.name}` : `${code} unbound`);
    } catch (e) {
      fail(e);
    } finally {
      setBinding(false);
    }
  }
  const checkPackages = useCallback(
    async (silent: boolean) => {
      setChecking(true);
      try {
        const result = await backend.checkUpdates();
        setUpdates(result);
        if (silent) return;
        const errors = result.filter((u) => u.error);
        if (errors.length)
          fail(
            `Could not check ${errors.map((u) => packageName(u.id)).join(", ")}. See Packages for details.`,
          );
        else
          notify(
            `Checked ${result.length} ${result.length === 1 ? "package" : "packages"} for updates`,
          );
      } catch (e) {
        if (silent) console.warn("Package update check failed", e);
        else fail(e);
      } finally {
        setChecking(false);
      }
    },
    [fail, notify],
  );
  const checkedStartup = useRef(false);
  useEffect(() => {
    if (checkedStartup.current || !initial.checkUpdatesOnStartup) return;
    checkedStartup.current = true;
    void checkPackages(true);
    // Rust returns null unless the release is newer than this build.
    void backend.checkAppUpdate().then(setAppUpdate, console.warn);
  }, [initial.checkUpdatesOnStartup, checkPackages]);
  async function install(...targets: PackageId[]) {
    setProgress(null);
    try {
      for (const target of targets) {
        setInstalling(target);
        const tag = await backend.installOrUpdatePackage(target);
        notify(`${packageName(target)} ${tag} installed`);
      }
    } catch (e) {
      fail(e);
    } finally {
      await refresh().catch(fail);
      setInstalling(null);
      setProgress(null);
    }
  }
  async function launch() {
    stopped.current.delete(id);
    launchActions.current.set(id, state.onLaunch);
    setLaunching(id);
    setExit("Idle");
    try {
      const request = backend.launchImporter(id);
      void refreshRunning();
      const result = await request;
      if (stopped.current.has(id)) return;
      if (result === 0) onStarted(id);
      setExit("Exit " + result);
      if (result !== 0) fail(`${code} exited with status ${result}`);
    } catch (e) {
      setExit("Error");
      fail(e);
    } finally {
      launchActions.current.delete(id);
      await refreshRunning();
      setLaunching((prev) => (prev === id ? null : prev));
    }
  }
  async function stop() {
    stopped.current.add(id);
    launchActions.current.delete(id);
    setStopping(id);
    try {
      await backend.stopImporter(id);
      setExit("Stopped");
    } catch (e) {
      stopped.current.delete(id);
      fail(e);
    } finally {
      await refreshRunning();
      setStopping(null);
    }
  }
  function edit(next?: Draft) {
    setDrafts((old) => ({ ...old, [id]: next }));
  }
  async function savePreferences(changes: Partial<AppPreferences>) {
    const { hiddenImporters, checkUpdatesOnStartup, onLaunch } = {
      ...state,
      ...changes,
    };
    setSaving(true);
    try {
      const next = await backend.saveAppPreferences(
        hiddenImporters,
        checkUpdatesOnStartup,
        onLaunch,
      );
      ++refreshSeq.current;
      setState(next);
    } catch (e) {
      fail(e);
    } finally {
      setSaving(false);
    }
  }
  function toggleVisibility(key: ImporterId) {
    const hidden = state.hiddenImporters;
    return savePreferences({
      hiddenImporters: hidden.includes(key)
        ? hidden.filter((i) => i !== key)
        : [...hidden, key],
    });
  }
  async function setDataDir(path: string | null) {
    setSaving(true);
    try {
      const next = await backend.setDataDir(path);
      ++refreshSeq.current;
      setState(next);
      if (next.dataDir !== state.dataDir) {
        setUpdates([]);
        setUnread(false);
      }
      notify(
        next.dataDirFromEnv
          ? "Data directory preference saved"
          : "Data directory updated",
      );
      return true;
    } catch (e) {
      fail(e);
      return false;
    } finally {
      setSaving(false);
    }
  }
  async function setModsDir(path: string | null) {
    setSaving(true);
    try {
      await backend.saveImporterSettings(id, { ...saved, modsDir: path });
      await refresh();
      if (path === saved.modsDir) await refreshMods();
      notify(`${code} mods directory updated`);
    } catch (e) {
      fail(e);
    } finally {
      setSaving(false);
    }
  }
  async function save(dxOnly = false) {
    const { variables, override, ...fields } = draft;
    const settings = dxOnly
      ? { ...saved, dx11: true }
      : { ...fields, env: Object.fromEntries(variables) };
    if (!dxOnly) {
      settings.modsDir = settings.modsDir?.trim() || null;
      if (
        !Number.isInteger(settings.initDelay) ||
        settings.initDelay < 0 ||
        settings.initDelay > 60000
      )
        return fail(
          "Use a whole number from 0 to 60,000 ms for Injection Delay.",
        );
      if (
        variables.some(([k]) => !k.trim() || k.includes("=")) ||
        Object.keys(settings.env).length !== variables.length
      )
        return fail("Use unique, nonempty environment keys without ‘=’.");
      if (!override) settings.prefix = settings.runner = settings.exe = null;
      else if (![settings.prefix, settings.runner, settings.exe].some(Boolean))
        return fail("Choose at least one override path.");
      if (
        [settings.prefix, settings.runner, settings.exe].some(
          (p) => p && !p.startsWith("/"),
        )
      )
        return fail("Override paths must be absolute.");
    }
    setSaving(true);
    try {
      await backend.saveImporterSettings(id, settings);
      await refresh();
      if (!dxOnly) edit();
      else if (dirty) edit({ ...draft, dx11: true });
      notify(dxOnly ? "DirectX 11 enabled" : `${code} settings saved`);
    } catch (e) {
      fail(e);
    } finally {
      setSaving(false);
    }
  }
  function setFullPath(value: boolean) {
    localStorage.setItem("fullPath", String(value));
    setFull(value);
  }
  function reload() {
    void refresh().catch(fail);
    void refreshMods();
  }
  return {
    state,
    visibleImporters,
    savePreferences,
    toggleVisibility,
    id,
    home: home ?? true,
    select,
    overlay,
    navigate,
    settingsTab,
    setSettingsTab,
    unread,
    setUnread,
    notice,
    setNotice,
    fail,
    notify,
    scan,
    scanning,
    scanned,
    rescan,
    detected,
    custom,
    check: () => checkPackages(false),
    checking,
    updates,
    activeUpdates,
    appUpdate,
    available,
    install,
    installing,
    progress,
    canInstall: listening && !installing && !running,
    mods,
    modsDir,
    setModsDir,
    setDataDir,
    loadingMods,
    refreshMods,
    wrapper,
    fullPath,
    setFullPath,
    preview,
    previewError,
    running,
    runningIds,
    launching,
    stopping,
    stop,
    exit,
    launch,
    bind,
    binding,
    draft,
    dirty,
    saving,
    save,
    edit,
    reload,
    meta,
    code,
    bound,
    saved,
    status,
    missingRuntime,
    dxWarn,
  };
}
export const Context = createContext<ReturnType<typeof useController> | null>(
  null,
);
export function useApp() {
  const app = useContext(Context);
  if (!app) throw new Error("Missing app provider");
  return app;
}
