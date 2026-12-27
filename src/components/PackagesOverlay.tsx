import { CheckCircle2, Download, Package, RefreshCw } from "lucide-react";
import type { PackageId } from "../backend";
import { packageName, useApp, version } from "../store";
import { OverlayShell } from "./ui";

export default function PackagesOverlay() {
  const a = useApp();
  return (
    <OverlayShell
      title="XXMI Packages & Runtime"
      className="w-[740px]"
      action={
        <button className="btn" disabled={a.checking} onClick={a.check}>
          <RefreshCw className={a.checking ? "animate-spin" : ""} />
          {a.checking ? "Checking…" : "Check Updates"}
        </button>
      }
    >
      <div className="p-5 space-y-4 overflow-y-auto">
        <Packages label="Runtime" ids={["3dmloader", "xxmi-libs"]} />
        <Packages
          label="Model Importers"
          ids={a.state.importers.map((i) => i.id)}
        />
      </div>
    </OverlayShell>
  );
}
function Packages({ ids, label }: { ids: PackageId[]; label: string }) {
  const a = useApp();
  return (
    <div className="bg-section rounded-[10px] divide-y divide-[#3d3f44]">
      <div className="grid grid-cols-[1fr_120px_120px_115px] px-4 py-2 secondary text-xs">
        <span>{label}</span>
        <span>Installed</span>
        <span>Latest</span>
        <span />
      </div>
      {ids.map((id) => {
        const installed = a.state.installed[id];
        const result = a.updates.find((u) => u.id === id);
        const progress = a.progress?.id === id ? a.progress : null;
        const busy = (a.progress?.id ?? a.installing) === id;
        const update = a.available(id);
        const current = installed ? a.state.versions[id] : null;
        return (
          <div key={id} className="px-4 py-2 space-y-2">
            <div className="grid grid-cols-[1fr_120px_120px_115px] items-center">
              <div className="row">
                {id === "3dmloader" || id === "xxmi-libs" ? (
                  <span className="grid place-items-center size-7 secondary bg-rail rounded-md">
                    <Package />
                  </span>
                ) : (
                  <img
                    className="w-9 h-5 object-cover rounded"
                    alt=""
                    src={`/theme/tiles/game-tile-${id}.png`}
                  />
                )}
                <span>{packageName(id)}</span>
                {installed && current && result?.latest === current && (
                  <CheckCircle2 className="good" aria-label="Up to date" />
                )}
              </div>
              <code className="truncate" title={current ?? ""}>
                {installed ? (current ? version(current) : "Installed") : "—"}
              </code>
              <code
                className={"truncate " + (update ? "warn" : "secondary")}
                title={result?.latest ?? ""}
              >
                {result?.error ? "Unavailable" : version(result?.latest)}
              </code>
              <button
                disabled={!a.canInstall}
                className={"btn " + (update ? "text-gold" : "")}
                onClick={() => a.install(id)}
              >
                {busy ? (
                  <>
                    <RefreshCw className="animate-spin" />
                    {progress ? progress.percent + "%" : "Queued"}
                  </>
                ) : (
                  <>
                    <Download />
                    {installed ? (update ? "Update" : "Reinstall") : "Install"}
                  </>
                )}
              </button>
            </div>
            {progress && (
              <div className="row text-xs info capitalize">
                {progress.phase}
                <progress
                  aria-label={packageName(id)}
                  max={100}
                  value={progress.percent}
                  className="flex-1 h-1.5 accent-info"
                />
              </div>
            )}
            {result?.error && (
              <p className="bad select-text break-words">{result.error}</p>
            )}
          </div>
        );
      })}
    </div>
  );
}
