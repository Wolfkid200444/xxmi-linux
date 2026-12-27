import { useEffect, useMemo, useRef, useState } from "react";
import { Trash2 } from "lucide-react";
import { backend } from "../backend";
import { useApp } from "../store";
import { OverlayShell, CopyButton, Segments, Switch } from "./ui";

type Stream = "CMD" | "SYS" | "ERR" | "OUT";
type Entry = { time: number; stream: Stream; text: string };
const colors = { CMD: "info", SYS: "good", ERR: "bad", OUT: "secondary" };
const clock = new Intl.DateTimeFormat(undefined, {
  hour: "2-digit",
  minute: "2-digit",
  second: "2-digit",
  hour12: false,
});
function parse(line: string): Entry {
  const m = /^\[(\d+(?:\.\d+)?)\] (.*)$/.exec(line);
  const text = m ? m[2] : line;
  return {
    text,
    time: m ? Number(m[1]) * 1000 : Date.now(),
    stream: text.startsWith("Error:") ? "ERR" : "SYS",
  };
}
export default function LogsOverlay() {
  const {
    overlay,
    runningIds,
    launching,
    exit,
    preview,
    previewError,
    setUnread,
    fail,
  } = useApp();
  const running = runningIds.length > 0;
  const logs = overlay === "logs";
  const [filter, setFilter] = useState<"All" | Stream>("All");
  const [auto, setAuto] = useState(true);
  const [history, setHistory] = useState<Entry[]>([]);
  const [live, setLive] = useState<Entry[]>([]);
  const viewport = useRef<HTMLDivElement>(null);
  const expanded = useRef(logs);
  expanded.current = logs;
  const queue = useRef<Entry[]>([]);
  useEffect(() => {
    let mounted = true,
      changed = false;
    const output = backend.onOutput(([stream, chunk]) => {
      if (!mounted) return;
      const time = Date.now();
      for (const text of chunk.split(/[\r\n]+/))
        if (text) queue.current.push({ time, stream, text });
      if (stream === "ERR" && !expanded.current) setUnread(true);
    });
    const historySub = backend.onHistory((lines) => {
      if (!mounted) return;
      changed = true;
      const entries = lines.map(parse);
      setHistory(entries);
      if (!expanded.current && entries.at(-1)?.stream === "ERR")
        setUnread(true);
    });
    backend.getLogs().then((lines) => {
      if (mounted && !changed) setHistory(lines.map(parse));
    }, fail);
    const timer = setInterval(() => {
      if (!queue.current.length) return;
      const batch = queue.current.splice(0);
      setLive((old) => old.concat(batch).slice(-1000));
    }, 125);
    for (const sub of [historySub, output]) void sub.catch(fail);
    return () => {
      mounted = false;
      clearInterval(timer);
      for (const sub of [historySub, output])
        void sub.then(
          (stop) => stop(),
          () => {},
        );
    };
  }, [fail, setUnread]);
  useEffect(() => {
    if (launching && preview)
      queue.current.push({ time: Date.now(), stream: "CMD", text: preview });
  }, [launching]);
  const entries = useMemo(
    () =>
      [...history, ...live]
        .sort((a, b) => a.time - b.time)
        .filter((e) => filter === "All" || filter === e.stream),
    [history, live, filter],
  );
  useEffect(() => {
    if (logs && auto && viewport.current)
      viewport.current.scrollTop = viewport.current.scrollHeight;
  }, [entries, logs, auto]);
  async function clear() {
    try {
      await backend.clearLogs();
      queue.current = [];
      setHistory([]);
      setLive([]);
    } catch (e) {
      fail(e);
    }
  }
  if (!logs) return null;
  return (
    <OverlayShell
      title="Activity & Injection Logs"
      className="bg-rail w-[900px] h-[540px]"
      action={
        <>
          <span
            className={
              "badge " +
              (running
                ? "info"
                : exit === "Idle" || exit === "Stopped"
                  ? "muted"
                  : exit === "Exit 0"
                    ? "good"
                    : "bad")
            }
          >
            {running
              ? "Running " + runningIds.join(", ").toUpperCase() + "…"
              : exit}
          </span>
          <Segments<typeof filter>
            label="Log stream"
            value={filter}
            change={setFilter}
            choices={[
              ["All", "All"],
              ["OUT", "OUT"],
              ["ERR", "ERR"],
            ]}
          />
          <span className="row text-xs secondary">
            <Switch label="Auto-scroll" checked={auto} change={setAuto} />
            Auto-scroll
          </span>
          <CopyButton
            title="Copy logs"
            text={entries
              .map((e) => `[${clock.format(e.time)}] ${e.stream} ${e.text}`)
              .join("\n")}
          />
          <button className="ghost" onClick={clear} title="Clear log history">
            <Trash2 />
            Clear
          </button>
        </>
      }
    >
      <div className="row gap-3 px-4 py-2 shrink-0 bg-surface border-b border-white/[0.06]">
        <span className="badge secondary font-mono text-[10px]">NEXT CMD</span>
        <code
          className={`path flex-1 ${previewError ? "text-[#ff3636]" : ""}`}
          title={preview || previewError}
        >
          {preview || previewError || "Resolving command…"}
        </code>
        <CopyButton text={preview} />
      </div>
      <div
        className="flex-1 overflow-auto bg-terminal py-3 px-4 font-mono text-[12px] leading-5 select-text"
        ref={viewport}
      >
        {!entries.length && (
          <span className="muted">No activity in this stream.</span>
        )}
        {entries.map((e, i) => (
          <div key={i} className="flex gap-2">
            <span className="muted">[{clock.format(e.time)}]</span>
            <span className={colors[e.stream]}>{e.stream}</span>
            <span
              className={
                "break-all whitespace-pre-wrap " +
                (e.stream === "ERR" ? "text-[#ff5c5c]" : "text-[#ccc]")
              }
            >
              {e.text}
            </span>
          </div>
        ))}
      </div>
    </OverlayShell>
  );
}
