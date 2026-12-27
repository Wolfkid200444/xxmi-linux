import { launchers, packageName, useApp } from "../store";

export default function ProgressStrip() {
  const { installing, progress, running, state, navigate } = useApp();
  if (!installing && !running) return null;
  const binding = running && state.bindings[running];
  const phase = progress?.phase ?? "checking";
  const label = running
    ? `Launching ${packageName(running)}${binding ? " via " + launchers[binding.launcher] : ""}…`
    : `${phase[0].toUpperCase() + phase.slice(1)} ${packageName(progress?.id ?? installing!)}…`;
  return (
    <div className="relative z-30 shrink-0 bg-black/80 backdrop-blur-sm border-t border-white/10">
      <div className="between px-5 py-1.5 text-xs text-[#f0f0f0]">
        <span role="status">{label}</span>
        {running ? (
          <button className="hover:underline" onClick={() => navigate("logs")}>
            View Logs
          </button>
        ) : (
          <span>{progress?.percent ?? 0}%</span>
        )}
      </div>
      <div className="h-[5px] w-full overflow-hidden bg-[#1f262d]">
        {running || phase === "checking" ? (
          <div className="h-full bg-gold shimmer" />
        ) : (
          <div
            className="h-full bg-gold transition-all duration-150"
            style={{ width: progress?.percent + "%" }}
          />
        )}
      </div>
    </div>
  );
}
