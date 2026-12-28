import { useState } from "react";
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
            onClick={() => select(p)}
          >
            <UserRound />
            <span>
              <strong>{p.name || "未命名玩家"}</strong>
              <small>{p.id}</small>
            </span>
            <span className="push team-label">
              <b> T </b>
              {p.own[2]?.length ?? 0}　<b> CT </b>
              {p.own[3]?.length ?? 0}
            </span>
            {p.id === selected?.id ? <Check /> : <ChevronsRight />}
          </button>
        ))}
        {!options.length && <p className="empty">没有匹配的玩家</p>}
      </div>
      <p className="hint">数字为本场两个阵营各自拥有的装备种类，含刀和手套。</p>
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
        <input
          className="name"
          autoFocus
          placeholder="输入配置名称"
          aria-label="配置名称"
          value={name}
          maxLength={42}
          onChange={(e) => rename(e.target.value)}
        />
        <p className="hint">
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
  const [pending, wait] = useState(false);
  const { side, draft, saved } = state;
  const target = other(side);
  async function load() {
    try {
      wait(true);
      const raw = await invoke<unknown>("load_plan");
      if (raw) apply(readPlan(raw), "已导入配置");
    } catch (e) {
      warn(String(e));
    } finally {
      wait(false);
    }
  }
  async function share() {
    try {
      wait(true);
      result(
        await invoke<string>("share_plan", { name: "loadout", plan: draft }),
      );
    } catch (e) {
      warn(String(e));
    } finally {
      wait(false);
    }
  }
  return (
    <Modal title="配置库" close={close} styleName="library">
      <div className="library-body scroll">
        <h3>快捷方案</h3>
        <div className="presets">
          {styles.map(([label, style]) => (
            <button
              className="btn"
              key={style}
              onClick={() => apply(preset(style), "已应用「" + label + "」")}
            >
              <i className={"swatch " + style} />
              {label}
            </button>
          ))}
        </div>
        <div className="library-title line">
          <h3>
            我的配置 <span className="count">{saved.length}</span>
          </h3>
          <button className="text push" onClick={folder}>
            <FolderOpen />
            配置目录
          </button>
        </div>
        {!saved.length && (
          <p className="hint">
            点击「保存配置」或按 Ctrl + S，为当前搭配命名。
          </p>
        )}
        {saved.map((s) => (
          <div className="option" key={s.name}>
            <span>
              <strong>{s.name}</strong>
              <small>
                {new Date(s.updated).toLocaleString("zh-CN", { hour12: false })}
              </small>
            </span>
            {removeName === s.name ? (
              <>
                <button className="text push" onClick={() => confirm("")}>
                  取消
                </button>
                <button
                  className="text danger"
                  onClick={() => {
                    remove(s.name);
                    confirm("");
                  }}
                >
                  确认删除
                </button>
              </>
            ) : (
              <>
                <button
                  className="btn push"
                  onClick={() => apply(s.plan, "已读取「" + s.name + "」")}
                >
                  读取
                </button>
                <button
                  className="icon"
                  aria-label={"删除 " + s.name}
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
            onClick={() =>
              apply(setTeam(draft, target, draft.teams[side]), "已复制全部装备")
            }
          >
            <Copy />
            {sideName(side)}全部复制到{sideName(target)}
          </button>
          <button
            className="btn"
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
        {error && <p className="danger">{error}</p>}
      </div>
      <div className="actions">
        <button className="btn" disabled={pending} onClick={load}>
          <FileUp />
          导入 JSON
        </button>
        <button className="btn primary" disabled={pending} onClick={share}>
          <Download />
          导出当前配置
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
  const isDemo = !!result.count;
  const command = isDemo ? 'playdemo "' + result.file + '"' : result.file;
  const [label, set] = useState(isDemo ? "复制播放命令" : "复制路径");
  return (
    <Modal title={isDemo ? "已导出 DEM" : "已导出配置"} close={close}>
      <div className="line success">
        <CheckCircle2 />
        {isDemo
          ? "已回读校验，处理了 " + result.count + " 项阵营装备。"
          : "可在配置库中导入此文件。"}
      </div>
      <code
        className="command"
        onClick={(e) => {
          const r = document.createRange();
          r.selectNodeContents(e.currentTarget);
          window.getSelection()?.removeAllRanges();
          window.getSelection()?.addRange(r);
        }}
      >
        {command}
      </code>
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
          {label}
        </button>
      </div>
    </Modal>
  );
}
