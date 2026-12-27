import { useState } from "react";
import { open as pickFolder } from "@tauri-apps/plugin-dialog";
import { FolderOpen, FolderSearch, RefreshCw } from "lucide-react";
import { backend } from "../backend";
import { useApp } from "../store";
import { OverlayShell, SearchField, Segments, Switch } from "./ui";

export default function ModsOverlay() {
  const {
    id,
    code,
    saved,
    mods,
    modsDir,
    setModsDir,
    loadingMods,
    refreshMods,
    saving,
    fail,
  } = useApp();
  async function chooseFolder() {
    try {
      const path = await pickFolder({
        directory: true,
        title: `Choose ${code} mods folder`,
      });
      if (path) await setModsDir(path);
    } catch (e) {
      fail(e);
    }
  }
  const [search, setSearch] = useState("");
  const [filter, setFilter] = useState<"all" | "enabled" | "disabled">("all");
  const list = mods?.mods.filter(
    (m) =>
      (filter === "all" || m.enabled === (filter === "enabled")) &&
      m.folder.toLowerCase().includes(search.toLowerCase()),
  );
  const count = mods?.count ?? 0,
    enabled = mods?.enabled ?? 0;
  const open = (
    <button
      className="btn"
      onClick={() => backend.openFolder("mods", id).catch(fail)}
    >
      <FolderOpen />
      Open Mods Folder
    </button>
  );
  return (
    <OverlayShell
      title={code + " Mods"}
      className="w-[820px] h-[560px]"
      action={
        <>
          <span className="badge secondary">
            {enabled} / {count} enabled
          </span>
          <button
            className="ghost"
            disabled={loadingMods}
            onClick={() => refreshMods()}
          >
            <RefreshCw className={loadingMods ? "animate-spin" : ""} />
            Refresh
          </button>
          {open}
        </>
      }
    >
      <div className="row shrink-0 px-5 pt-3">
        <code className="path flex-1" title={modsDir}>
          {modsDir}
        </code>
        <button
          className="btn"
          disabled={saving || loadingMods}
          onClick={chooseFolder}
        >
          <FolderSearch />
          Change Folder
        </button>
        {saved.modsDir && (
          <button
            className="ghost"
            disabled={saving || loadingMods}
            onClick={() => setModsDir(null)}
          >
            Reset
          </button>
        )}
      </div>
      <div className="between px-5 py-3 border-b border-white/[0.06]">
        <SearchField
          id="mod-search"
          value={search}
          change={setSearch}
          placeholder="Search mods…"
        />
        <Segments<typeof filter>
          label="Mod status"
          value={filter}
          change={setFilter}
          choices={[
            ["all", `All (${count})`],
            ["enabled", `Enabled (${enabled})`],
            ["disabled", `Disabled (${count - enabled})`],
          ]}
        />
      </div>
      <section className="flex-1 overflow-y-auto px-5 py-3 space-y-1.5">
        {list?.length ? (
          <>
            {list.map((m) => (
              <div
                key={m.folder}
                className="between px-3.5 py-2.5 rounded-[10px] bg-section hover:bg-[#34363c] transition-colors group"
              >
                <div className="row min-w-0 gap-3">
                  <Switch
                    label={m.name}
                    checked={m.enabled}
                    disabled={loadingMods || saving}
                    change={(v) => refreshMods(m.folder, v)}
                  />
                  <div className="min-w-0">
                    <div
                      className={
                        "truncate " +
                        (m.enabled
                          ? ""
                          : "muted line-through decoration-white/20")
                      }
                    >
                      {m.name}
                    </div>
                    <div className="row mt-0.5">
                      <code className="path" title={m.folder}>
                        {m.folder}/
                      </code>
                      {!m.enabled && (
                        <span className="badge muted font-mono text-[10px]">
                          DISABLED_
                        </span>
                      )}
                    </div>
                  </div>
                </div>
                <div className="row shrink-0">
                  <button
                    className="ghost opacity-0 group-hover:opacity-100 focus:opacity-100"
                    title="Open mod folder"
                    onClick={() =>
                      backend.openImporterItem(id, m.folder).catch(fail)
                    }
                  >
                    <FolderOpen />
                  </button>
                  <span
                    className="badge secondary font-mono"
                    title="Top-level .ini files"
                  >
                    {m.iniCount} ini
                  </span>
                </div>
              </div>
            ))}
          </>
        ) : (
          <div className="text-center space-y-3 py-12">
            <FolderSearch className="size-5 mx-auto secondary" />
            {!mods ? (
              <h2>{loadingMods ? "Scanning mods…" : "Mods unavailable"}</h2>
            ) : count ? (
              <>
                <h2>No mods match your filter</h2>
                <button
                  className="btn"
                  onClick={() => {
                    setSearch("");
                    setFilter("all");
                  }}
                >
                  Clear Search &amp; Filters
                </button>
              </>
            ) : (
              <>
                <h2>No mods found in this folder</h2>
                <p>Place each mod in its own folder, then refresh the list.</p>
                <div>{open}</div>
              </>
            )}
          </div>
        )}
      </section>
    </OverlayShell>
  );
}
