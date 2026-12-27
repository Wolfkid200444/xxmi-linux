import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useRef,
  useState,
} from "react";
import {
  backend,
  type AppState,
  type ImporterId,
  type Install,
  type Launcher,
  type ModList,
  type PackageId,
  type Progress,
  type Scan,
  type Settings,
  type Update,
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
export type Draft = Omit<Settings, "env"> & {
  variables: [string, string][];
  override: boolean;
};
export function makeDraft({ env, ...s }: Settings): Draft {
  return {
    ...s,
    variables: Object.entries(env),
    override: !!(s.prefix || s.runner || s.exe),
  };
}
export const defaults: Settings = {
  hunting: 0,
  cacheShaders: true,
  modsDir: null,
  showWarnings: true,
  mode: "auto",
  dx11: true,
  extraArgs: [],
  env: {},
  prefix: null,
  runner: null,
  exe: null,
  directLaunch: false,
};
export type Notice = { text: string; error: boolean };
export function useController(initial: AppState) {
  const [state, setState] = useState(initial);
  const [id, setId] = useState<ImporterId>("gimi");
  // Only the startup scan may choose a view, and never over a manual choice.
  const [home, setHome] = useState<boolean | null>(
    initial.bindings.gimi ? false : null,
  );
  const [overlay, setOverlay] = useState<Overlay | null>(null);
  const [settingsTab, setSettingsTab] = useState<SettingsTab>("general");
  function select(game: ImporterId | "xxmi") {
    if (game !== "xxmi") setId(game);
    setHome(game === "xxmi");
  }
  const [unread, setUnread] = useState(false);
  const [notice, setNotice] = useState<Notice | null>(null);
  const [fullPath, setFull] = useState(
    () => localStorage.getItem("fullPath") !== "false",
  );
  const [scan, setScan] = useState<Scan>({ installs: [], launchers: [] });
  const [scanning, setScanning] = useState(false);
  const [scanned, setScanned] = useState("");
  const [updates, setUpdates] = useState<Update[]>([]);
  const [checking, setChecking] = useState(false);
  const [progress, setProgress] = useState<Progress | null>(null);
  const [installing, setInstalling] = useState<PackageId | null>(null);
  const [listening, setListening] = useState(false);
  const [mods, setMods] = useState<ModList>();
  const [loadingMods, setLoadingMods] = useState(false);
  const [wrap, setWrap] = useState("");
  const [preview, setPreview] = useState("");
  const [previewError, setPreviewError] = useState("");
  const [running, setRunning] = useState<ImporterId | null>(null);
  const [exit, setExit] = useState<string>("Idle");
  const [drafts, setDrafts] = useState<Partial<Record<ImporterId, Draft>>>({});
  const [saving, setSaving] = useState(false);
  const [binding, setBinding] = useState(false);
  const refreshSeq = useRef(0);
  const modSeq = useRef(0);
  const scanSeq = useRef(0);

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
  const missingRuntime: PackageId[] = [];
  if (!state.installed["3dmloader"]) missingRuntime.push("3dmloader");
  if (!state.installed["xxmi-libs"]) missingRuntime.push("xxmi-libs");
  const dxWarn = !!meta.dx11Args.length && !saved.dx11;
  function status(key: ImporterId) {
    if (!state.installed[key]) return "Install";
    if (available(key)) return "Update";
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
        setHome(false);
        setOverlay(null);
      }
      notify(install ? `${code} bound to ${install.name}` : `${code} unbound`);
    } catch (e) {
      fail(e);
    } finally {
      setBinding(false);
    }
  }
  async function check() {
    setChecking(true);
    try {
      const result = await backend.checkUpdates();
      setUpdates(result);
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
      fail(e);
    } finally {
      setChecking(false);
    }
  }
  async function install(pkg: PackageId, repairAll = false) {
    setProgress(null);
    setInstalling(pkg);
    try {
      for (const target of repairAll ? missingRuntime : [pkg]) {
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
    setRunning(id);
    setExit("Idle");
    try {
      const result = await backend.launchImporter(id);
      setExit("Exit " + result);
      if (result !== 0) fail(`${code} exited with status ${result}`);
    } catch (e) {
      setExit("Error");
      fail(e);
    } finally {
      setRunning(null);
    }
  }
  function edit(next?: Draft) {
    setDrafts((old) => ({ ...old, [id]: next }));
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
    check,
    checking,
    updates,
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
