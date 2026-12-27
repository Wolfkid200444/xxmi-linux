// Tauri wire contract. Paths are absolute Linux paths. An unmatched install can
// still be bound to any importer. Never stringify or shell-split extraArgs.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

export type ImporterId = "gimi" | "srmi" | "wwmi" | "zzmi" | "himi" | "efmi";
export type View = ImporterId | "home";
export type PackageId = ImporterId | "3dmloader" | "xxmi-libs";
export type Mode = "auto" | "inject" | "hook";
export type Launcher =
  | "steam"
  | "aagl"
  | "thrl"
  | "honkers"
  | "sleepy"
  | "wavey"
  | "lutris"
  | "heroic"
  | "bottles"
  | "faugus"
  | "custom";
export interface Importer {
  id: ImporterId;
  name: string;
  repo: string;
  target: string;
  defaultMode: Exclude<Mode, "auto">;
  dx11Args: string[];
  steamId: string | null;
}
export interface Install {
  id: string;
  launcher: Launcher;
  name: string;
  flatpak: boolean;
  importerId: ImporterId | null;
  gamePath: string | null;
  exe: string | null;
  prefix: string | null;
  runner: string | null;
  appId: string | null;
  slug: string | null;
  uri: string | null;
}
export interface Scan {
  launchers: { kind: Launcher; root: string; flatpak: boolean }[];
  installs: Install[];
}
export type OnLaunch = "keep" | "minimize" | "close";
export type WindowMode = "default" | "borderless" | "fullscreen" | "windowed";
export interface AppPreferences {
  hiddenImporters: ImporterId[];
  checkUpdatesOnStartup: boolean;
  onLaunch: OnLaunch;
}
export interface SteamLaunchStatus {
  hasWrapper: boolean;
  currentOptions: string | null;
  vdfPaths: string[];
}
export interface AppUpdate {
  version: string;
  url: string;
}
export interface SystemTools {
  gamemode: boolean;
  mangohud: boolean;
}
export interface Settings {
  // Legacy drafts can omit these. Rust fills them in when loading or saving.
  muteWarnings?: boolean;
  enforceRendering?: boolean;
  dumpShaders?: boolean;
  overwriteIni?: boolean;
  initDelay?: number;
  configureGame?: boolean;
  unlockFps?: boolean;
  windowMode?: WindowMode;
  useGamemode?: boolean;
  useMangohud?: boolean;
  preLaunch?: string | null;
  postLoad?: string | null;
  mode: Mode;
  dx11: boolean;
  hunting: 0 | 1 | 2;
  showWarnings: boolean;
  cacheShaders: boolean;
  modsDir: string | null;
  directLaunch: boolean;
  prefix: string | null;
  runner: string | null;
  exe: string | null;
  extraArgs: string[];
  env: Record<string, string>;
}
export interface AppState extends AppPreferences {
  systemTools: SystemTools;
  lastView: string | null;
  dataDir: string;
  defaultDataDir: string;
  customDataDir: string | null;
  dataDirFromEnv: boolean;
  configPath: string;
  importers: Importer[];
  settings: Record<ImporterId, Required<Settings>>;
  bindings: Partial<Record<ImporterId, Install>>;
  prefixReady: Record<ImporterId, boolean>;
  versions: Partial<Record<PackageId, string>>;
  installed: Record<PackageId, boolean>;
}
export interface ModList {
  count: number;
  enabled: number;
  mods: {
    name: string;
    folder: string;
    iniCount: number;
    enabled: boolean;
    modified: number | null;
  }[];
}
export interface Update {
  id: PackageId;
  installed: string | null;
  latest: string | null;
  updateAvailable: boolean;
  error: string | null;
}
export interface Progress {
  id: PackageId;
  phase: "checking" | "downloading" | "installing" | "complete";
  percent: number;
}
export type Folder = "mods" | "importer" | "data" | "config" | "bin";
export const backend = {
  getAppState: () => invoke<AppState>("get_app_state"),
  saveAppPreferences: (
    hiddenImporters: ImporterId[],
    checkUpdatesOnStartup: boolean,
    onLaunch: OnLaunch,
  ) =>
    invoke<AppState>("save_app_preferences", {
      hiddenImporters,
      checkUpdatesOnStartup,
      onLaunch,
    }),
  getSteamLaunchStatus: (id: ImporterId) =>
    invoke<SteamLaunchStatus>("get_steam_launch_status", { id }),
  applySteamLaunchOptions: (id: ImporterId) =>
    invoke<SteamLaunchStatus>("apply_steam_launch_options", { id }),
  removeSteamLaunchOptions: (id: ImporterId) =>
    invoke<SteamLaunchStatus>("remove_steam_launch_options", { id }),
  checkAppUpdate: () => invoke<AppUpdate | null>("check_app_update"),
  setLastView: (view: View) => invoke<void>("set_last_view", { view }),
  getRunningImporters: () => invoke<ImporterId[]>("get_running_importers"),
  stopImporter: (id: ImporterId) => invoke<void>("stop_importer", { id }),
  setDataDir: (path: string | null) =>
    invoke<AppState>("set_data_dir", { path }),
  scanLaunchers: () => invoke<Scan>("scan_launchers"),
  bindInstall: (id: ImporterId, install: Install) =>
    invoke<void>("bind_install", { id, install }),
  unbindInstall: (id: ImporterId) => invoke<void>("unbind_install", { id }),
  saveImporterSettings: (id: ImporterId, settings: Settings) =>
    invoke<void>("save_importer_settings", { id, settings }),
  installOrUpdatePackage: (id: PackageId) =>
    invoke<string>("install_or_update_package", { id }),
  checkUpdates: () => invoke<Update[]>("check_updates"),
  listMods: (id: ImporterId) => invoke<ModList>("list_mods", { id }),
  toggleMod: (id: ImporterId, folder: string, enabled: boolean) =>
    invoke<ModList>("toggle_mod", { id, folder, enabled }),
  openFolder: (folder: Folder, id?: ImporterId) =>
    invoke<void>("open_folder", { folder, id }),
  launchImporter: (id: ImporterId) => invoke<number>("launch_importer", { id }),
  getWrapCommand: (id: ImporterId) =>
    invoke<string>("get_wrap_command", { id }),
  openImporterItem: (id: ImporterId, folder?: string) =>
    invoke<void>("open_importer_item", { id, folder }),
  launchPreview: (id: ImporterId) => invoke<string>("launch_preview", { id }),
  clearLogs: () => invoke<void>("clear_logs"),
  onHistory: (fn: (lines: string[]) => void) =>
    listen<string[]>("log-history", ({ payload }) => fn(payload)),
  onOutput: (fn: (chunk: ["OUT" | "ERR", string]) => void) =>
    listen<["OUT" | "ERR", string]>("process-output", ({ payload }) =>
      fn(payload),
    ),
  getLogs: () => invoke<string[]>("get_logs"),
  onProgress: (fn: (p: Progress) => void) =>
    listen<Progress>("package-progress", ({ payload }) => fn(payload)),
};
