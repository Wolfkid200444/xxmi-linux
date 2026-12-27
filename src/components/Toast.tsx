import { AlertCircle, CheckCircle2, X } from "lucide-react";
import { useApp } from "../store";
export function Toast() {
  const { notice, setNotice, overlay } = useApp();
  if (!notice) return null;
  return (
    <div
      role={notice.error ? "alert" : "status"}
      className={`row fixed left-1/2 -translate-x-1/2 z-50 bg-section rounded-lg border border-white/15 shadow-xl ${overlay ? "top-0.5 max-w-[80vw] px-2 py-0.5" : "top-14 max-w-lg px-3 py-1.5"}`}
    >
      {notice.error ? (
        <AlertCircle className="bad" />
      ) : (
        <CheckCircle2 className="good" />
      )}
      <div className="select-text break-words max-h-40 overflow-auto">
        {notice.text}
      </div>
      <button
        aria-label="Dismiss"
        className="ghost h-6 min-w-6 px-1"
        onClick={() => setNotice(null)}
      >
        <X />
      </button>
    </div>
  );
}
