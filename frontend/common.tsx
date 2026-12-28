import { convertFileSrc } from "@tauri-apps/api/core";
import { useEffect, useId, useRef, useState, type ReactNode } from "react";
import { ImageOff, Search, X } from "lucide-react";
import { clamp } from "./model";

export function Picture({
  asset,
  label = "",
  lazy = false,
}: {
  asset: string;
  label?: string;
  lazy?: boolean;
}) {
  const [failed, setFailed] = useState("");
  if (!window.__TAURI_INTERNALS__ || failed === asset)
    return (
      <span className="fallback" title="本地游戏中未找到预览图">
        <ImageOff />
        {label}
      </span>
    );
  return (
    <img
      loading={lazy ? "lazy" : "eager"}
      draggable={false}
      alt=""
      src={convertFileSrc(asset, "gear")}
      onError={() => setFailed(asset)}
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
  return (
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
  function commit(v: string) {
    const n = Number(v);
    if (v.trim() !== "" && Number.isFinite(n))
      change(
        clamp(step === 1 ? Math.round(n) : Number(n.toFixed(6)), min, max),
      );
    setEdit(null);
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
      onChange={(e) => setEdit(e.target.value)}
      onBlur={(e) => {
        if (edit !== null) commit(e.target.value);
      }}
      onKeyDown={(e) => {
        if (e.key === "Enter") e.currentTarget.blur();
        if (e.key === "Escape" && edit !== null) {
          e.preventDefault();
          e.stopPropagation();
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
