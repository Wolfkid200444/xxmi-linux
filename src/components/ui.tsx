import { useEffect, useRef, useState, type ReactNode } from "react";
import { Check, Copy, FolderOpen, Search, X } from "lucide-react";
import { Toast } from "./Toast";
import { useApp } from "../store";
import { open } from "@tauri-apps/plugin-dialog";

export function Switch({
  label,
  checked,
  change,
  disabled,
}: {
  label: string;
  checked: boolean;
  change: (value: boolean) => void;
  disabled?: boolean;
}) {
  return (
    <button
      type="button"
      role="switch"
      aria-label={label}
      aria-checked={checked}
      disabled={disabled}
      onClick={() => change(!checked)}
      className="inline-flex h-5 w-9 shrink-0 items-center rounded-full p-0.5 transition-colors"
      style={{ background: checked ? "var(--xxmi-gold)" : "#4a4d50" }}
    >
      <span
        className={`block size-4 rounded-full transition-transform ${checked ? "translate-x-4 bg-terminal" : "bg-[#d5d9de]"}`}
      />
    </button>
  );
}

export function Segments<T extends string | number>({
  label,
  value,
  choices,
  change,
}: {
  label: string;
  value: T;
  choices: ReadonlyArray<readonly [T, string]>;
  change: (v: T) => void;
}) {
  return (
    <div
      role="group"
      aria-label={label}
      className="inline-flex bg-terminal border border-white/5 rounded-lg p-0.5"
    >
      {choices.map(([v, text]) => (
        <button
          key={v}
          type="button"
          aria-pressed={v === value}
          onClick={() => change(v)}
          className={`rounded-md text-xs px-2.5 py-1 border whitespace-nowrap ${v === value ? "bg-section border-white/10 shadow-xs" : "secondary hover:text-white border-transparent"}`}
        >
          {text}
        </button>
      ))}
    </div>
  );
}

export function SearchField({
  value,
  change,
  placeholder,
  id,
}: {
  value: string;
  change: (v: string) => void;
  placeholder: string;
  id?: string;
}) {
  return (
    <div className="relative w-64">
      <Search className="absolute left-3 top-2 muted" />
      <input
        id={id}
        aria-label={placeholder}
        className="pl-9 pr-9 h-8 bg-terminal border-[#565b5e]/60"
        value={value}
        placeholder={placeholder}
        onChange={(e) => change(e.target.value)}
      />
      {value && (
        <button
          aria-label="Clear search"
          className="ghost absolute right-0 top-0"
          onClick={() => change("")}
        >
          <X />
        </button>
      )}
    </div>
  );
}

async function copyText(text: string) {
  try {
    await navigator.clipboard.writeText(text);
  } catch {
    const area = document.createElement("textarea");
    area.value = text;
    area.style.cssText = "position:fixed;opacity:0;top:0";
    const prev = document.activeElement;
    (document.querySelector("dialog[open]") ?? document.body).append(area);
    area.select();
    try {
      if (!document.execCommand("copy"))
        throw new Error("Clipboard access failed");
    } finally {
      area.remove();
      if (prev instanceof HTMLElement) prev.focus();
    }
  }
}
export function CopyButton({
  text,
  label = "Copy",
  className = "ghost",
  title = "Copy command",
}: {
  text: string;
  label?: ReactNode;
  className?: string;
  title?: string;
}) {
  const [state, setState] = useState<"idle" | "copied" | "error">("idle");
  useEffect(() => {
    setState("idle");
  }, [text]);
  useEffect(() => {
    if (state !== "idle") {
      const timer = setTimeout(() => setState("idle"), 1800);
      return () => clearTimeout(timer);
    }
  }, [state]);
  return (
    <button
      className={className + (state === "copied" ? " text-ready" : "")}
      title={title}
      aria-label={title}
      disabled={!text}
      onClick={() =>
        copyText(text).then(
          () => setState("copied"),
          () => setState("error"),
        )
      }
    >
      {state === "copied" ? (
        <>
          <Check className="good" />
          {label && "Copied"}
        </>
      ) : state === "error" ? (
        <span className="bad">Copy failed</span>
      ) : (
        <>
          <Copy />
          {label}
        </>
      )}
    </button>
  );
}

export function PathField({
  label,
  directory = false,
  value,
  change,
  placeholder,
  children,
}: {
  label: string;
  directory?: boolean;
  value: string | null;
  change: (v: string | null) => void;
  placeholder?: string;
  children?: ReactNode;
}) {
  const [error, setError] = useState("");
  async function browse() {
    setError("");
    try {
      const path = await open({ directory, multiple: false, title: label });
      if (path) change(path);
    } catch (e) {
      setError(String(e));
    }
  }
  return (
    <div className="space-y-1.5">
      <label className="block text-xs secondary">{label}</label>
      <div className="row">
        <input
          className="font-mono text-xs"
          aria-label={label}
          placeholder={placeholder ?? "/absolute/path"}
          value={value ?? ""}
          onChange={(e) => change(e.target.value || null)}
        />
        <button className="btn" type="button" onClick={browse}>
          <FolderOpen />
          Browse
        </button>
        {children}
      </div>
      {error && <p className="bad">{error}</p>}
    </div>
  );
}

export function OverlayShell({
  title,
  children,
  action,
  subtitle,
  className,
  split = false,
}: {
  title: string;
  children: ReactNode;
  action?: ReactNode;
  subtitle?: ReactNode;
  className: string;
  split?: boolean;
}) {
  const ref = useRef<HTMLDialogElement>(null);
  const { navigate, installing } = useApp();
  useEffect(() => {
    const dialog = ref.current!;
    dialog.showModal();
    return () => dialog.close();
  }, []);
  const close = (
    <button
      aria-label="Close"
      className={`ghost ${split ? "absolute right-3.5 top-3.5 z-10" : ""}`}
      onClick={() => navigate(null)}
    >
      <X />
    </button>
  );
  return (
    <dialog
      ref={ref}
      aria-label={title}
      onCancel={(e) => {
        e.preventDefault();
        if (!installing) navigate(null);
      }}
      onClick={(e) => {
        if (e.target === ref.current && !installing) navigate(null);
      }}
      className={`fixed max-h-[calc(100vh-80px)] max-[1039px]:max-h-[calc(100vh-64px)] max-w-[calc(100vw-48px)] rounded-2xl border border-white/10 shadow-2xl overflow-hidden bg-surface open:flex ${split ? "" : "flex-col"} ${className}`}
    >
      {split ? (
        close
      ) : (
        <header className="between shrink-0 bg-rail px-5 py-4 border-b border-white/[0.06]">
          <div className="min-w-0">
            <h2 className="font-display text-white font-bold text-[18px]">
              {title}
            </h2>
            {subtitle}
          </div>
          <div className="row shrink-0">
            {action}
            {close}
          </div>
        </header>
      )}
      {children}
      <Toast />
    </dialog>
  );
}
