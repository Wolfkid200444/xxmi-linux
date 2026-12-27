import { useState, type ReactNode } from "react";
import {
  FolderOpen,
  SquareTerminal,
  FileCode2,
  Plus,
  RotateCcw,
  Save,
  Trash2,
} from "lucide-react";
import { backend, type Folder, type Mode } from "../backend";
import {
  defaults,
  makeDraft,
  useApp,
  launchers,
  type SettingsTab,
  type Draft,
} from "../store";
import { CopyButton, OverlayShell, PathField, Segments, Switch } from "./ui";

function Row({
  label,
  detail,
  children,
}: {
  label: string;
  detail: string;
  children: ReactNode;
}) {
  return (
    <div className="between gap-4">
      <div>
        {label}
        <p>{detail}</p>
      </div>
      {children}
    </div>
  );
}
function Remove({ label, remove }: { label: string; remove: () => void }) {
  return (
    <button
      className="ghost hover:text-red-400"
      aria-label={"Remove " + label}
      onClick={remove}
    >
      <Trash2 />
    </button>
  );
}
function DataDirectory() {
  const { state, setDataDir, checking, installing, running, fail } = useApp();
  const { dataDir, customDataDir, defaultDataDir, dataDirFromEnv } = state;
  const [path, setPath] = useState(customDataDir);
  const busy = !!(checking || installing || running);
  async function apply(value: string | null) {
    if (await setDataDir(value)) setPath(value);
  }
  const next = path?.trim() || null;
  return (
    <section className="section">
      <div className="between">
        <div className="min-w-0">
          <h3>Data Directory</h3>
          <code className="path" title={dataDir}>
            {dataDir}
          </code>
        </div>
        <button
          className="btn"
          onClick={() => backend.openFolder("data").catch(fail)}
        >
          <FolderOpen />
          Open
        </button>
      </div>
      <p>
        XXMI stores packages, 3dmloader.exe and logs here. Changing the folder
        leaves existing files in place.
      </p>
      {dataDirFromEnv && (
        <p className="warn">
          XXMI_DATA_DIR overrides this setting. Unset it and restart to use the
          saved directory.
        </p>
      )}
      <PathField
        directory
        label="Custom data directory"
        value={path}
        placeholder={defaultDataDir}
        change={setPath}
      >
        <button
          className="primary"
          disabled={busy || next === customDataDir}
          onClick={() => apply(next)}
        >
          Apply
        </button>
        <button
          className="ghost"
          disabled={busy || (!customDataDir && !path)}
          onClick={() => apply(null)}
          title={defaultDataDir}
        >
          <RotateCcw />
          Reset
        </button>
      </PathField>
      {busy && (
        <p>Wait for the current task to finish before changing directories.</p>
      )}
    </section>
  );
}
export default function SettingsOverlay() {
  const a = useApp();
  const d = a.draft;
  function patch(fields: Partial<Draft>) {
    a.edit({ ...d, ...fields });
  }
  function changeEnv(i: number, col: 0 | 1, value: string) {
    const variables = d.variables.slice();
    variables[i] = [...variables[i]];
    variables[i][col] = value;
    patch({ variables });
  }
  const hunting = [
    "Enable shader hunting to use F10 reload.",
    "Enable the standard hunting overlay and F10 reload.",
    "Enable shader and frame dumping with the developer overlay.",
  ];
  const modes = {
    auto: "Uses " + a.meta.defaultMode + " for " + a.code + ".",
    hook: "Use the 3dmloader.exe process hook.",
    inject: "Inject the DLL into the game process.",
  };
  const tabs: [SettingsTab, string][] = [
    ["general", "General / Launcher"],
    ["importer", a.code + " (d3dx.ini)"],
    ["wrapper", "Wrapper"],
    ["advanced", "Advanced"],
  ];
  const directories: [Folder, string, string][] = [
    ["config", "Configuration", a.state.configPath],
    ["bin", "Shared Runtime", a.state.dataDir + "/bin"],
  ];
  return (
    <OverlayShell split title="Settings" className="w-[940px] h-[560px]">
      <aside className="w-[220px] shrink-0 bg-rail border-r border-white/[0.06] p-4 flex flex-col">
        <h2 className="text-[20px] text-[#888] px-2.5 mb-4">Settings</h2>
        {tabs.map(([tab, label]) => (
          <button
            key={tab}
            aria-pressed={tab === a.settingsTab}
            className={`h-[42px] px-3 rounded-[10px] text-left text-[14.5px] transition-colors ${tab === a.settingsTab ? "bg-section text-white font-medium" : "text-[#999] hover:text-white hover:bg-section/70"}`}
            onClick={() => a.setSettingsTab(tab)}
          >
            {label}
          </button>
        ))}
        <span className="mt-auto mx-2 text-xs secondary">
          {a.code} · {a.meta.name}
        </span>
        <button
          className="ghost mt-2 self-start"
          onClick={() => backend.openFolder("data").catch(a.fail)}
        >
          <FolderOpen />
          Open Data Folder
        </button>
      </aside>
      <div className="flex-1 flex flex-col min-w-0">
        <div key={a.settingsTab} className="flex-1 overflow-y-auto px-6 py-5">
          <fieldset disabled={a.saving} className="min-w-0 space-y-4">
            {a.settingsTab === "general" && (
              <>
                <section className="section">
                  <h3>Bound Installation</h3>
                  {a.bound ? (
                    <div className="space-y-1">
                      <div>
                        {launchers[a.bound.launcher]} · {a.bound.name}
                      </div>
                      {[
                        ["Runner", a.bound.runner],
                        ["Game", a.bound.gamePath],
                        ["Prefix", a.bound.prefix],
                      ].map(([label, path]) => (
                        <div key={label} className="row">
                          <span className="w-12 secondary">{label}</span>
                          <code className="path flex-1" title={path ?? ""}>
                            {path || "—"}
                          </code>
                        </div>
                      ))}
                    </div>
                  ) : (
                    <p>Choose an installation for {a.meta.name}.</p>
                  )}
                  <div className="row">
                    <button
                      className="btn"
                      onClick={() => {
                        if (a.navigate("launchers")) a.select(a.id);
                      }}
                    >
                      Change Launcher
                    </button>
                    {a.bound && (
                      <button
                        className="ghost"
                        disabled={a.binding}
                        onClick={() => a.bind()}
                      >
                        Unbind
                      </button>
                    )}
                  </div>
                  <Row
                    label="Direct Launch"
                    detail="Bypass Steam and launch with the selected runner. Other launchers always use direct launch."
                  >
                    <Switch
                      label="Direct launch"
                      checked={d.directLaunch}
                      change={(directLaunch) => patch({ directLaunch })}
                    />
                  </Row>
                </section>
                <DataDirectory key={a.state.customDataDir} />
                <section className="section">
                  <h3>Directories</h3>
                  {directories.map(([folder, label, path]) => (
                    <div className="between" key={folder}>
                      <div className="min-w-0">
                        {label}
                        <code className="path" title={path}>
                          {path}
                        </code>
                      </div>
                      <button
                        className="btn"
                        onClick={() => backend.openFolder(folder).catch(a.fail)}
                      >
                        <FolderOpen />
                        Open
                      </button>
                    </div>
                  ))}
                </section>
              </>
            )}
            {a.settingsTab === "importer" && (
              <>
                <section className="section">
                  <h3>Custom Mods Directory</h3>
                  <p>
                    XXMI creates a symlink from <code>{a.id}/Mods</code> to this
                    folder so 3DMigoto loads mods directly from it.
                  </p>
                  <PathField
                    directory
                    label={a.code + " mods folder"}
                    value={d.modsDir}
                    placeholder={`/mnt/Chunky/Mods/${a.code}/Skins`}
                    change={(modsDir) => patch({ modsDir })}
                  >
                    <button
                      className="ghost"
                      disabled={!d.modsDir}
                      onClick={() => patch({ modsDir: null })}
                    >
                      Clear
                    </button>
                  </PathField>
                </section>
                <section className="section">
                  <h3>d3dx.ini Runtime · 3DMigoto</h3>
                  <Row label="Hunting Mode" detail={hunting[d.hunting]}>
                    <Segments<0 | 1 | 2>
                      label="Hunting mode"
                      value={d.hunting}
                      choices={[
                        [0, "Off (0)"],
                        [1, "On (1)"],
                        [2, "Dev (2)"],
                      ]}
                      change={(hunting) => patch({ hunting })}
                    />
                  </Row>
                  <Row
                    label="Shader Cache"
                    detail="Keep compiled shaders to reduce stutter on subsequent launches."
                  >
                    <Switch
                      label="Shader cache"
                      checked={d.cacheShaders}
                      change={(cacheShaders) => patch({ cacheShaders })}
                    />
                  </Row>
                  <Row
                    label="Show Warnings"
                    detail="Display 3DMigoto overlay warnings in game."
                  >
                    <Switch
                      label="Show warnings"
                      checked={d.showWarnings}
                      change={(showWarnings) => patch({ showWarnings })}
                    />
                  </Row>
                </section>
                <section className="section">
                  <h3>Loader &amp; DirectX Injection</h3>
                  <Row label="Loader Mode" detail={modes[d.mode]}>
                    <Segments<Mode>
                      label="Loader mode"
                      value={d.mode}
                      choices={[
                        ["auto", "Auto"],
                        ["hook", "Hook"],
                        ["inject", "Inject"],
                      ]}
                      change={(mode) => patch({ mode })}
                    />
                  </Row>
                  <Row
                    label="Force DirectX 11"
                    detail={
                      a.meta.dx11Args.length
                        ? "Pass DX11 flags (" +
                          a.meta.dx11Args.join(" ") +
                          ") required by 3DMigoto."
                        : "This importer requires no additional DX11 flags."
                    }
                  >
                    <Switch
                      label="Force DirectX 11"
                      checked={d.dx11}
                      change={(dx11) => patch({ dx11 })}
                    />
                  </Row>
                </section>
                <div className="row">
                  <button
                    className="btn"
                    disabled={!a.state.installed[a.id]}
                    onClick={() => backend.openImporterItem(a.id).catch(a.fail)}
                  >
                    <FileCode2 />
                    Open Raw d3dx.ini
                  </button>
                  <button
                    className="ghost"
                    onClick={() => a.edit(makeDraft(defaults))}
                  >
                    <RotateCcw />
                    Reset to Defaults
                  </button>
                </div>
              </>
            )}
            {a.settingsTab === "wrapper" && <Wrapper />}
            {a.settingsTab === "advanced" && (
              <>
                <section className="section">
                  <div className="space-y-2">
                    <div>
                      <h3>Custom Launch Arguments</h3>
                      <p>
                        Use one field per argument. Spaces are preserved without
                        adding quotes.
                      </p>
                    </div>
                    {d.extraArgs.map((v, i) => (
                      <div className="row" key={i}>
                        <input
                          className="font-mono"
                          aria-label={"Argument " + (i + 1)}
                          value={v}
                          placeholder="-popupwindow"
                          onChange={(e) =>
                            patch({
                              extraArgs: d.extraArgs.map((x, j) =>
                                i === j ? e.target.value : x,
                              ),
                            })
                          }
                        />
                        <Remove
                          label={"argument " + (i + 1)}
                          remove={() =>
                            patch({
                              extraArgs: d.extraArgs.filter((_, j) => i !== j),
                            })
                          }
                        />
                      </div>
                    ))}
                    <button
                      className="btn"
                      onClick={() => patch({ extraArgs: [...d.extraArgs, ""] })}
                    >
                      <Plus />
                      Add Argument
                    </button>
                  </div>
                </section>
                <section className="section">
                  <div>
                    <h3>Environment Variables</h3>
                    <p>These values are stored in plain text in config.json.</p>
                  </div>
                  {d.variables.map(([key, value], i) => (
                    <div className="row font-mono" key={i}>
                      <input
                        className="max-w-48"
                        aria-label={"Key " + (i + 1)}
                        value={key}
                        placeholder="DXVK_HUD"
                        onChange={(e) => changeEnv(i, 0, e.target.value)}
                      />
                      =
                      <input
                        aria-label={"Value " + (i + 1)}
                        value={value}
                        placeholder="fps"
                        onChange={(e) => changeEnv(i, 1, e.target.value)}
                      />
                      <Remove
                        label={"variable " + (i + 1)}
                        remove={() =>
                          patch({
                            variables: d.variables.filter((_, j) => i !== j),
                          })
                        }
                      />
                    </div>
                  ))}
                  <button
                    className="btn"
                    onClick={() =>
                      patch({ variables: [...d.variables, ["", ""]] })
                    }
                  >
                    <Plus />
                    Add Variable
                  </button>
                </section>
                <section className="section">
                  <Row
                    label="Custom Prefix & Runner Override"
                    detail="Direct launches use these paths in place of detected values."
                  >
                    <Switch
                      label="Override paths"
                      checked={d.override}
                      change={(override) => patch({ override })}
                    />
                  </Row>
                  {d.override && (
                    <div className="space-y-3">
                      <PathField
                        directory
                        label="WINEPREFIX / Compatdata Path"
                        value={d.prefix}
                        placeholder={a.bound?.prefix ?? undefined}
                        change={(prefix) => patch({ prefix })}
                      />
                      <PathField
                        label="Wine / Proton Runner Executable"
                        value={d.runner}
                        placeholder={a.bound?.runner ?? undefined}
                        change={(runner) => patch({ runner })}
                      />
                      <PathField
                        label="Game Executable Override (optional)"
                        value={d.exe}
                        placeholder={a.bound?.exe ?? undefined}
                        change={(exe) => patch({ exe })}
                      />
                    </div>
                  )}
                </section>
              </>
            )}
          </fieldset>
        </div>
        {a.dirty && (
          <div className="shrink-0 between bg-rail border-t border-white/10 px-6 py-3">
            <span className="row">
              <span className="dot bg-gold" />
              Unsaved changes for {a.code}
            </span>
            <div className="row">
              <button
                className="ghost"
                disabled={a.saving}
                onClick={() => a.edit()}
              >
                Discard
              </button>
              <button
                className="primary"
                disabled={a.saving}
                onClick={() => a.save()}
              >
                <Save />
                {a.saving ? "Saving…" : "Save Changes"}
              </button>
            </div>
          </div>
        )}
      </div>
    </OverlayShell>
  );
}
const guides = {
  Steam: [
    "Open the game’s Properties → General.",
    "Paste the command into Launch Options.",
  ],
  Lutris: [
    "Right-click the game → Configure → System options.",
    "Paste the wrapper into Command prefix.",
  ],
  Heroic: [
    "Open game Settings → Advanced → Wrapper.",
    "Set the executable and its wrapper arguments, then save.",
  ],
  Bottles: [
    "Open the bottle → Program → Launch Options.",
    "Prepend the wrapper to the full Wine command.",
  ],
};
function Wrapper() {
  const a = useApp();
  const [guide, choose] = useState<keyof typeof guides>("Steam");
  const command =
    guide === "Steam" ? a.wrapper : a.wrapper.replace(/ %command%$/, "");
  return (
    <>
      <section className="section">
        <div className="between flex-wrap pr-5">
          <h3 className="row">
            <SquareTerminal className="secondary" />
            Launch Wrapper Command
          </h3>
          <label className="row text-xs secondary cursor-pointer">
            <input
              type="checkbox"
              checked={a.fullPath}
              onChange={(e) => a.setFullPath(e.target.checked)}
            />
            Use full AppImage path
          </label>
        </div>
        <div className="well row gap-1">
          <code
            className="flex-1 break-all whitespace-pre-wrap py-1"
            title={command}
          >
            {command}
          </code>
          <CopyButton text={command} />
        </div>
      </section>
      <section className="section">
        <h3>Launcher Setup Guides</h3>
        <Segments<keyof typeof guides>
          label="Launcher instructions"
          choices={[
            ["Steam", "Steam"],
            ["Lutris", "Lutris"],
            ["Heroic", "Heroic"],
            ["Bottles", "Bottles"],
          ]}
          value={guide}
          change={choose}
        />
        <ol className="list-decimal pl-4 secondary text-xs leading-relaxed font-normal">
          {guides[guide].map((step) => (
            <li key={step}>{step}</li>
          ))}
        </ol>
      </section>
      <section className="section">
        <h3>Resolved Launch Command Preview</h3>
        <div className="well row">
          <code className={`flex-1 break-all ${a.previewError ? "bad" : ""}`}>
            {a.preview || a.previewError || "Resolving command…"}
          </code>
          <CopyButton text={a.preview} title="Copy launch preview" />
        </div>
      </section>
    </>
  );
}
