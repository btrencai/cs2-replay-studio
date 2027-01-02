import { useState, useEffect, useDeferredValue, useMemo, useRef } from "react";
import {
  Sticker as StickerIcon,
  Pencil,
  Plus,
  X,
  Check,
  Undo2,
} from "lucide-react";
import { invoke } from "@tauri-apps/api/core";
import { type Sticker } from "./model";
import { SearchBox, Picture, Modal, Numeric } from "./common";
type Row = [number, string, string, string];
let data: Promise<Row[]> | undefined;
type StickerIndex = { search: string[]; byId: Map<number, Row> };
let indexCache: { rows: Row[]; index: StickerIndex } | undefined;
function stickerIndex(rows: Row[]): StickerIndex {
  if (indexCache?.rows === rows) return indexCache.index;
  const index: StickerIndex = {
    search: rows.map((x) => x.join(" ").toLowerCase()),
    byId: new Map(rows.map((x) => [x[0], x] as const)),
  };
  indexCache = { rows, index };
  return index;
}
function stickerList() {
  data ??= window.__TAURI_INTERNALS__
    ? invoke<string>("sticker_catalog").then((raw) => {
        const rows: unknown = JSON.parse(raw);
        if (!Array.isArray(rows)) throw new Error("贴纸目录格式无效");
        return rows as Row[];
      })
    : // Vite's dev server serves project-root static files directly.
      fetch("/assets/stickers.json").then(async (res) => {
        if (!res.ok) throw new Error(`贴纸目录读取失败（HTTP ${res.status}）`);
        const rows: unknown = await res.json();
        if (!Array.isArray(rows)) throw new Error("贴纸目录格式无效");
        return rows as Row[];
      });
  return data;
}
function useRows(enabled: boolean) {
  const [rows, setRows] = useState<Row[]>([]);
  const [failed, setFailed] = useState(false);
  useEffect(() => {
    if (!enabled) return;
    let active = true;
    setFailed(false);
    stickerList()
      .then((value) => {
        if (active) setRows(value);
      })
      .catch(() => {
        data = undefined;
        if (active) setFailed(true);
      });
    return () => {
      active = false;
    };
  }, [enabled]);
  return { rows, failed };
}
function concise(s: string) {
  return s
    .replace("Natus Vincere", "NAVI")
    .replace(/年(.*)锦标赛/, " $1")
    .replace(/\s*（/g, "（")
    .replace(/\s*\|\s*/g, " · ");
}
function StickerPicker({
  noIcons,
  current,
  slot,
  onSave,
  close,
}: {
  noIcons: boolean;
  current?: Sticker;
  slot: number;
  onSave: (s: Sticker) => void;
  close: () => void;
}) {
  const { rows, failed } = useRows(true);
  const [query, setQuery] = useState("");
  const [visible, setVisible] = useState(60);
  const [choice, select] = useState<Sticker>(
    current ?? { slot, id: 0, rotation: 0, wear: 0 },
  );
  const q = useDeferredValue(query);
  const galleryRef = useRef<HTMLDivElement>(null);
  useEffect(() => {
    galleryRef.current?.scrollTo(0, 0);
  }, [q]);
  const index = useMemo(() => stickerIndex(rows), [rows]);
  const options = useMemo(() => {
    const terms = q.toLowerCase().trim().split(/\s+/).filter(Boolean);
    if (!terms.length) return rows;
    return rows.filter((_, i) =>
      terms.every((term) => index.search[i].includes(term)),
    );
  }, [rows, index, q]);
  const selected = choice.id ? index.byId.get(choice.id) : undefined;
  return (
    <Modal title={"印花槽位 " + (slot + 1)} close={close} styleName="picker">
      <SearchBox
        hint="搜索印花、战队、年份或编号"
        auto
        value={query}
        change={(value) => {
          setQuery(value);
          setVisible(60);
        }}
      />
      <div
        className={"sticker-gallery scroll" + (noIcons ? " names" : "")}
        aria-busy={!rows.length && !failed}
        ref={galleryRef}
      >
        {options.slice(0, visible).map(([id, cn, en]) => (
          <button
            key={id}
            className={choice.id === id ? "picked" : ""}
            aria-pressed={choice.id === id}
            aria-label={`${cn}，编号 ${id}`}
            title={cn + " · #" + id + "  " + en}
            onClick={() => select({ ...choice, id })}
          >
            {!noIcons && <Picture asset={"s" + id} lazy />}
            <span>{concise(cn)}</span>
            {noIcons && <small>#{id}</small>}
          </button>
        ))}
        {options.length > visible && (
          <button className="btn more" onClick={() => setVisible(visible + 60)}>
            加载更多 · 共 {options.length.toLocaleString()} 枚
          </button>
        )}
        {!options.length && (
          <p className="empty" role={failed ? "alert" : "status"}>
            {failed
              ? "印花目录读取失败，请关闭后重试。"
              : rows.length
                ? "没有匹配的印花"
                : "正在读取印花目录…"}
          </p>
        )}
      </div>
      <div className="sticker-edit">
        <div className="summary">
          {selected ? (
            <>
              {!noIcons && <Picture asset={"s" + selected[0]} />}
              <strong>
                {selected[1]} · #{choice.id}
              </strong>
            </>
          ) : (
            "选择印花后，可调整磨损和旋转角度。"
          )}
        </div>
        <div className="line">
          <label>印花磨损</label>
          <input
            type="range"
            aria-label="印花磨损滑杆"
            min="0"
            max="1"
            step="0.001"
            value={choice.wear}
            onChange={(e) =>
              select({ ...choice, wear: Number(e.target.value) })
            }
          />
          <Numeric
            label="印花磨损"
            step={0.001}
            value={choice.wear}
            min={0}
            max={1}
            change={(wear) => select({ ...choice, wear })}
          />
        </div>
        <div className="line">
          <label>旋转角度</label>
          <input
            type="range"
            aria-label="旋转角度滑杆"
            min="-180"
            max="180"
            value={choice.rotation}
            onChange={(e) =>
              select({ ...choice, rotation: Number(e.target.value) })
            }
          />
          <Numeric
            label="旋转角度"
            step={0.1}
            value={choice.rotation}
            min={-180}
            max={180}
            change={(rotation) => select({ ...choice, rotation })}
          />
        </div>
        <button
          className="btn primary"
          disabled={!selected}
          onClick={() => onSave(choice)}
        >
          <Check />
          应用印花
        </button>
      </div>
    </Modal>
  );
}
export function Stickers({
  noIcons,
  items,
  original,
  update,
}: {
  noIcons: boolean;
  items: Sticker[] | null;
  original: Sticker[];
  update: (items: Sticker[] | null) => void;
}) {
  const [slot, edit] = useState<number | null>(null);
  const list = items ?? original;
  const { rows } = useRows(!!list.length);
  const byId = useMemo(() => stickerIndex(rows).byId, [rows]);
  const remove = (s: number) => list.filter((x) => x.slot !== s);
  return (
    <>
      <div className="section-title">
        <h2>
          <StickerIcon />
          印花
        </h2>
        <span className="count">{list.length} / 5</span>
        {!original.length ? (
          <span className="push" />
        ) : items === null ? (
          <span className="push subtle">保留原印花</span>
        ) : (
          <button
            className="text push"
            title="恢复回放中原有的印花"
            onClick={() => update(null)}
          >
            <Undo2 />
            恢复原印花
          </button>
        )}
        <button
          className="text"
          disabled={!list.length}
          title="移除这把武器上的全部印花"
          onClick={() => update([])}
        >
          清空
        </button>
      </div>
      <div className="slots">
        {[0, 1, 2, 3, 4].map((i) => {
          const x = list.find((s) => s.slot === i);
          if (!x) return null;
          const name = byId.get(x.id)?.[1];
          return (
            <div className="slot filled" key={i}>
              <button
                className="slot-main"
                aria-label={"编辑印花 " + (i + 1)}
                title={name ?? "选择印花"}
                onClick={() => edit(i)}
              >
                <span className="sticker">
                  {noIcons ? i + 1 : <Picture asset={"s" + x.id} />}
                </span>
                <span className="slot-name">
                  <strong>{name ? concise(name) : "#" + x.id}</strong>
                  <small>
                    磨损 {x.wear.toFixed(3)}
                    {x.rotation !== 0 ? " · " + x.rotation + "°" : ""}
                  </small>
                </span>
                <Pencil />
              </button>
              <button
                aria-label={"移除印花 " + (i + 1)}
                className="icon"
                onClick={() => update(remove(i))}
              >
                <X />
              </button>
            </div>
          );
        })}
        {[0, 1, 2, 3, 4].some((i) => !list.some((s) => s.slot === i)) && (
          <div className="empty-slots" role="group" aria-label="空印花槽位">
            {[0, 1, 2, 3, 4]
              .filter((i) => !list.some((s) => s.slot === i))
              .map((i) => (
                <button
                  key={i}
                  type="button"
                  className="empty-slot"
                  style={{ gridColumn: i + 1 }}
                  aria-label={"添加印花 " + (i + 1)}
                  title={"添加印花 " + (i + 1)}
                  onClick={() => edit(i)}
                >
                  <Plus aria-hidden="true" />
                  <span>{i + 1}</span>
                </button>
              ))}
          </div>
        )}
      </div>
      {items?.length === 0 && original.length > 0 && (
        <p className="hint sticker-empty-hint">导出时将移除本枪全部印花。</p>
      )}
      {slot !== null && (
        <StickerPicker
          noIcons={noIcons}
          current={list.find((x) => x.slot === slot)}
          slot={slot}
          close={() => edit(null)}
          onSave={(x) => {
            update([...remove(x.slot), x]);
            edit(null);
          }}
        />
      )}
    </>
  );
}
