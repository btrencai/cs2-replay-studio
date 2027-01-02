import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  Check,
  Copy,
  Download,
  FolderOpen,
  FileUp,
  Save,
  Trash2,
  UserRound,
  ChevronsRight,
  CheckCircle2,
} from "lucide-react";
import {
  type Match,
  type Player,
  type Settings,
  type Plan,
  type Kind,
  loadoutSlots,
  original,
  sideName,
  other,
  readPlan,
  preset,
  setTeam,
  matches,
} from "./model";
import { Modal, SearchBox } from "./common";

type Close = { close: () => void };
export function Players({
  match,
  selected,
  select,
  close,
}: { match: Match; selected?: Player; select: (p: Player) => void } & Close) {
  const [q, find] = useState("");
  const options = match.info.players.filter((p) =>
    matches(p.name + " " + p.id, q),
  );
  const skinCount = (p: Player, side: 2 | 3) =>
    loadoutSlots(p, side).filter((slot) => original(p, side, slot)?.worn?.kit)
      .length;
  return (
    <Modal title="选择玩家" close={close} styleName="players">
      <p className="file-name" title={match.file}>
        {match.info.map} · {match.file}
      </p>
      <SearchBox hint="搜索昵称或 Steam ID" auto value={q} change={find} />
      <div className="roster scroll">
        {options.map((p) => (
          <button
            key={p.id}
            className={"option " + (p.id === selected?.id ? "picked" : "")}
            aria-pressed={p.id === selected?.id}
            onClick={() => select(p)}
          >
            <UserRound />
            <span className="player-identity">
              <strong>{p.name || "未命名玩家"}</strong>
              <small>{p.id}</small>
            </span>
            <span className="push team-label">
              <b> T </b>
              {loadoutSlots(p, 2).length}
              <em className="skin-count">皮肤 {skinCount(p, 2)}</em>　
              <b> CT </b>
              {loadoutSlots(p, 3).length}
              <em className="skin-count">皮肤 {skinCount(p, 3)}</em>
            </span>
            {p.id === selected?.id ? <Check /> : <ChevronsRight />}
          </button>
        ))}
        {!options.length && <p className="empty">没有匹配的玩家</p>}
      </div>
      <p className="hint">
        装备栏中「—」表示本场未持有，可预设涂装。缺少装备槽记录时显示阵营默认位。
      </p>
    </Modal>
  );
}
export function SavePlan({
  state,
  store,
  close,
}: { state: Settings; store: (name: string) => void } & Close) {
  const [name, rename] = useState("");
  const exists = state.saved.some((s) => s.name === name.trim());
  return (
    <Modal title="保存配置" close={close} styleName="small">
      <form
        onSubmit={(e) => {
          e.preventDefault();
          if (name.trim()) store(name.trim());
        }}
      >
        <div className="form-label">
          <label htmlFor="plan-name">配置名称</label>
          <span className="subtle">{name.length} / 42</span>
        </div>
        <input
          id="plan-name"
          className="name"
          autoFocus
          data-autofocus="true"
          autoComplete="off"
          required
          placeholder="输入配置名称"
          aria-label="配置名称"
          value={name}
          maxLength={42}
          onChange={(e) => rename(e.target.value)}
        />
        <p className={"hint" + (exists ? " overwrite-hint" : "")}>
          {exists
            ? "已有同名配置，继续将替换原配置。"
            : "保存双方的全部装备、印花和外观参数，其他回放也可以使用。"}
        </p>
        <div className="actions">
          <button type="button" className="btn" onClick={close}>
            取消
          </button>
          <button className="btn primary" disabled={!name.trim()}>
            <Save />
            {exists ? "覆盖保存" : "保存"}
          </button>
        </div>
      </form>
    </Modal>
  );
}
const styles: [string, Kind][] = [
  ["霓虹", "kit"],
  ["冰蓝", "ice"],
  ["赤红", "red"],
  ["赛事印花", "major"],
  ["全部保留", "keep"],
];
type LibraryProps = {
  state: Settings;
  apply: (draft: Plan, label: string) => void;
  remove: (name: string) => void;
  folder: () => void;
  result: (path: string) => void;
};
export function Library({
  state,
  apply,
  remove,
  folder,
  result,
  close,
}: LibraryProps & Close) {
  const [removeName, confirm] = useState("");
  const [error, warn] = useState("");
  const [pending, wait] = useState<"load" | "share" | null>(null);
  const operation = useRef(0);
  const deleteButtons = useRef<Record<string, HTMLButtonElement | null>>({});
  const listTitle = useRef<HTMLHeadingElement>(null);
  const { side, draft, saved } = state;
  const target = other(side);
  useEffect(
    () => () => {
      operation.current += 1;
    },
    [],
  );
  function cancelRemove(name: string) {
    confirm("");
    requestAnimationFrame(() => deleteButtons.current[name]?.focus());
  }
  function confirmRemove(name: string, index: number) {
    const remaining = saved.filter((x) => x.name !== name);
    const next = remaining[Math.min(index, remaining.length - 1)]?.name;
    remove(name);
    confirm("");
    requestAnimationFrame(() => {
      if (next) deleteButtons.current[next]?.focus();
      else listTitle.current?.focus();
    });
  }
  async function load() {
    if (pending) return;
    const id = ++operation.current;
    try {
      wait("load");
      warn("");
      const raw = await invoke<unknown>("load_plan");
      if (id === operation.current && raw) apply(readPlan(raw), "已导入配置");
    } catch (e) {
      if (id === operation.current)
        warn(e instanceof Error ? e.message : String(e));
    } finally {
      if (id === operation.current) wait(null);
    }
  }
  async function share() {
    if (pending) return;
    const id = ++operation.current;
    try {
      wait("share");
      warn("");
      const file = await invoke<string>("share_plan", {
        name: "loadout",
        plan: draft,
      });
      if (id === operation.current) result(file);
    } catch (e) {
      if (id === operation.current)
        warn(e instanceof Error ? e.message : String(e));
    } finally {
      if (id === operation.current) wait(null);
    }
  }
  return (
    <Modal title="配置库" close={close} styleName="library">
      <div className="library-body scroll" aria-busy={!!pending}>
        <h3>快捷方案</h3>
        <div className="presets">
          {styles.map(([label, style]) => (
            <button
              className="btn"
              key={style}
              disabled={!!pending}
              onClick={() => apply(preset(style), "已应用「" + label + "」")}
            >
              <i className={"swatch " + style} />
              {label}
            </button>
          ))}
        </div>
        <div className="library-title line">
          <h3 ref={listTitle} tabIndex={-1}>
            我的配置 <span className="count">{saved.length}</span>
          </h3>
          <button className="text push" disabled={!!pending} onClick={folder}>
            <FolderOpen />
            配置目录
          </button>
        </div>
        {!saved.length && (
          <div className="library-empty">
            <Save />
            <strong>还没有保存的配置</strong>
            <p className="hint">按 Ctrl + S，为当前搭配命名并保存在这里。</p>
          </div>
        )}
        {saved.map((s, index) => (
          <div className="option" key={s.name}>
            <span>
              <strong>{s.name}</strong>
              <small>
                <time dateTime={new Date(s.updated).toISOString()}>
                  {new Date(s.updated).toLocaleString("zh-CN", {
                    hour12: false,
                  })}
                </time>
              </small>
            </span>
            {removeName === s.name ? (
              <>
                <button
                  className="text push"
                  disabled={!!pending}
                  onClick={() => cancelRemove(s.name)}
                >
                  取消
                </button>
                <button
                  className="text danger"
                  aria-label={"确认删除 " + s.name}
                  autoFocus
                  disabled={!!pending}
                  onClick={() => confirmRemove(s.name, index)}
                >
                  确认删除
                </button>
              </>
            ) : (
              <>
                <button
                  className="btn push"
                  aria-label={"读取配置 " + s.name}
                  disabled={!!pending}
                  onClick={() => apply(s.plan, "已读取「" + s.name + "」")}
                >
                  读取
                </button>
                <button
                  className="icon"
                  aria-label={"删除 " + s.name}
                  disabled={!!pending}
                  ref={(element) => {
                    deleteButtons.current[s.name] = element;
                  }}
                  onClick={() => confirm(s.name)}
                >
                  <Trash2 />
                </button>
              </>
            )}
          </div>
        ))}
        <div className="library-title">
          <h3>批量操作</h3>
        </div>
        <div className="presets">
          <button
            className="btn"
            disabled={!!pending}
            onClick={() =>
              apply(setTeam(draft, target, draft.teams[side]), "已复制全部装备")
            }
          >
            <Copy />
            {sideName(side)}全部复制到{sideName(target)}
          </button>
          <button
            className="btn"
            disabled={!!pending}
            onClick={() =>
              apply(
                setTeam(draft, side, preset("keep").teams[side]),
                sideName(side) + "已全部保留",
              )
            }
          >
            {sideName(side)}全部保留原样
          </button>
        </div>
        <p className="hint">
          切换方案会更新双方草稿，按 Ctrl + Z
          可撤销。导入旧版方案时，两边使用相同配置。
        </p>
        {error && (
          <p className="danger" role="alert">
            {error}
          </p>
        )}
      </div>
      <div className="actions">
        <button className="btn" disabled={!!pending} onClick={load}>
          <FileUp />
          {pending === "load" ? "导入中…" : "导入 JSON"}
        </button>
        <button className="btn primary" disabled={!!pending} onClick={share}>
          <Download />
          {pending === "share" ? "导出中…" : "导出当前配置"}
        </button>
      </div>
    </Modal>
  );
}
export type Exported = { file: string; count?: number };
export function Result({
  result,
  close,
  folder,
}: { result: Exported; folder: () => void } & Close) {
  const isDemo = result.count !== undefined;
  const command = isDemo ? 'playdemo "' + result.file + '"' : result.file;
  const [label, set] = useState(isDemo ? "复制播放命令" : "复制路径");
  return (
    <Modal title={isDemo ? "已导出 DEM" : "已导出配置"} close={close}>
      <div className="line success" role="status">
        <CheckCircle2 />
        {isDemo
          ? "已回读校验，处理了 " + result.count + " 项阵营装备。"
          : "可在配置库中导入此文件。"}
      </div>
      <button
        type="button"
        className="command"
        title="点击全选"
        aria-label={isDemo ? "全选播放命令" : "全选文件路径"}
        aria-description={command}
        onClick={(e) => {
          const r = document.createRange();
          r.selectNodeContents(e.currentTarget);
          window.getSelection()?.removeAllRanges();
          window.getSelection()?.addRange(r);
        }}
      >
        <code>{command}</code>
      </button>
      {isDemo && (
        <p className="hint">
          可在 CS2 控制台粘贴上方命令。配套的同名 JSON 已保存，原回放保持不变。
        </p>
      )}
      <div className="actions">
        <button className="btn" onClick={folder}>
          <FolderOpen />
          打开目录
        </button>
        <button
          className="btn primary"
          onClick={async () => {
            try {
              await navigator.clipboard.writeText(command);
              set("已复制");
            } catch {
              set("请选中文本复制");
            }
          }}
        >
          <Copy />
          <span aria-live="polite">{label}</span>
        </button>
      </div>
    </Modal>
  );
}
