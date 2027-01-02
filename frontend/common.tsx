import { convertFileSrc } from "@tauri-apps/api/core";
import { useEffect, useId, useRef, useState, type ReactNode } from "react";
import { createPortal, flushSync } from "react-dom";
import { ImageOff, Search, X } from "lucide-react";
import { parseNumericInput } from "./numeric";

// Session-level cache of known-failed icon assets so switching weapons/cards
// back and forth never re-requests them. Cleared only by manual icon retry.
const failedPictureAssets = new Set<string>();

export function isPictureAssetFailed(asset: string) {
  return failedPictureAssets.has(asset);
}

export function clearFailedPictureCache() {
  failedPictureAssets.clear();
}

export function Picture({
  asset,
  label = "",
  lazy = false,
  variant = "default",
  onFail,
}: {
  asset: string;
  label?: string;
  lazy?: boolean;
  variant?: "default" | "compact" | "text";
  onFail?: () => void;
}) {
  const [failed, setFailed] = useState("");
  useEffect(() => {
    setFailed("");
  }, [asset]);
  if (variant === "text")
    return <span className="fallback fallback-text">{label}</span>;
  if (
    !asset ||
    !window.__TAURI_INTERNALS__ ||
    failed === asset ||
    failedPictureAssets.has(asset)
  )
    return (
      <span
        className={"fallback" + (variant === "compact" ? " compact" : "")}
        title="本地游戏中未找到预览图"
      >
        <ImageOff aria-hidden="true" />
        {label && <span>{label}</span>}
      </span>
    );
  return (
    <img
      loading={lazy ? "lazy" : "eager"}
      decoding="async"
      draggable={false}
      alt=""
      src={convertFileSrc(asset, "gear")}
      onError={() => {
        failedPictureAssets.add(asset);
        setFailed(asset);
        onFail?.();
      }}
    />
  );
}
export function SearchBox({
  value,
  change,
  hint,
  auto = false,
}: {
  value: string;
  change: (s: string) => void;
  hint: string;
  auto?: boolean;
}) {
  const input = useRef<HTMLInputElement>(null);
  function clear() {
    change("");
    input.current?.focus();
  }
  return (
    <div className="search" role="search">
      <Search aria-hidden="true" />
      <input
        ref={input}
        type="search"
        placeholder={hint}
        aria-label={hint}
        value={value}
        autoFocus={auto}
        data-autofocus={auto ? "true" : undefined}
        autoComplete="off"
        spellCheck={false}
        onChange={(e) => change(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === "Escape" && value) {
            e.preventDefault();
            clear();
          }
        }}
      />
      {value && (
        <button
          type="button"
          aria-label="清除搜索"
          title="清除搜索 · Esc"
          onClick={clear}
        >
          <X />
        </button>
      )}
    </div>
  );
}
export function Modal({
  title,
  close,
  children,
  styleName = "",
}: {
  title: string;
  close?: () => void;
  children: ReactNode;
  styleName?: string;
}) {
  const ref = useRef<HTMLDialogElement>(null);
  const titleId = useId();
  useEffect(() => {
    const d = ref.current!;
    const previous =
      document.activeElement instanceof HTMLElement
        ? document.activeElement
        : null;
    d.showModal();
    d.querySelector<HTMLElement>("[autofocus], [data-autofocus]")?.focus({
      preventScroll: true,
    });
    return () => {
      d.close();
      if (previous?.isConnected) previous.focus({ preventScroll: true });
    };
  }, []);
  const dialog = (
    <dialog
      aria-labelledby={titleId}
      ref={ref}
      className={"modal " + styleName}
      onCancel={(e) => {
        e.preventDefault();
        close?.();
      }}
      onClick={(e) => {
        if (e.target === e.currentTarget) close?.();
      }}
    >
      <section>
        <header>
          <h2 id={titleId}>{title}</h2>
          {close && (
            <button
              type="button"
              aria-label="关闭"
              title="关闭 · Esc"
              className="icon"
              onClick={close}
            >
              <X />
            </button>
          )}
        </header>
        {children}
      </section>
    </dialog>
  );
  // Render into .workspace (outside .details / panels that can be display:none
  // on narrow layouts) while staying under [data-theme] for CSS variables.
  return createPortal(
    dialog,
    document.querySelector(".workspace") ?? document.body,
  );
}
export function Numeric({
  value,
  min,
  max,
  step = 1,
  label,
  change,
}: {
  value: number;
  min: number;
  max: number;
  step?: number;
  label: string;
  change: (n: number) => void;
}) {
  const [edit, setEdit] = useState<string | null>(null);
  // Ref is the source of truth during commit so blur after Enter / Ctrl+S is a no-op.
  const editRef = useRef<string | null>(null);
  function commit(v: string) {
    if (editRef.current === null) return;
    editRef.current = null;
    const n = parseNumericInput(v, min, max, step);
    setEdit(null);
    if (n !== null && n !== value) change(n);
  }
  return (
    <input
      className="numeric"
      type="number"
      aria-label={label}
      title={`${label}，范围 ${min} – ${max}`}
      inputMode="decimal"
      min={min}
      max={max}
      step={step}
      value={edit ?? value}
      onChange={(e) => {
        editRef.current = e.target.value;
        setEdit(e.target.value);
      }}
      onBlur={(e) => {
        if (editRef.current !== null) commit(e.target.value);
      }}
      onKeyDownCapture={(e) => {
        if (
          (e.ctrlKey || e.metaKey) &&
          ["s", "o"].includes(e.key.toLowerCase()) &&
          editRef.current !== null
        ) {
          // Flush into App's state/ref before window's bubble Ctrl+S / Ctrl+O handler runs.
          const text = editRef.current;
          flushSync(() => commit(text));
        }
      }}
      onKeyDown={(e) => {
        if (e.key === "Enter") {
          e.preventDefault();
          commit(editRef.current ?? e.currentTarget.value);
          e.currentTarget.blur();
        }
        if (e.key === "Escape" && editRef.current !== null) {
          e.preventDefault();
          e.stopPropagation();
          editRef.current = null;
          setEdit(null);
        }
      }}
    />
  );
}
declare global {
  interface Window {
    __TAURI_INTERNALS__?: unknown;
  }
}
