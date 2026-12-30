import { createRoot } from "react-dom/client";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { Channel, invoke } from "@tauri-apps/api/core";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import {
  ChevronDown,
  Download,
  Folder,
  Layers,
  Minus,
  Square,
  X,
  Sun,
  Moon,
  Save,
  ClipboardList,
  UsersRound,
  FolderOpen,
  Undo2,
  FileUp,
  CircleAlert,
  CheckCircle2,
  Copy as Restore,
} from "lucide-react";
import {
  initial,
  restore,
  put,
  equipped,
  owned,
  ownedSlots,
  loadoutSlots,
  guns,
  skin,
  type Side,
  sides,
  cleanWornStickers,
  firstOwned,
  original,
  applyWornSkins,
  other,
  sideName,
  type Settings,
  type Match,
  type Player,
  type Plan,
  type Choice,
  hasUnsavedDrafts,
} from "./model";
import { Inspector, Sidebar } from "./editor";
import { Gallery } from "./gallery";
import { Modal } from "./common";
import { SavePlan, Players, Library, Result, type Exported } from "./dialogs";
import { Logo } from "./Logo";
import { Updates } from "./updates";
import { Welcome } from "./welcome";
import {
  parentDirOf,
  pushRecentPath,
  readLastImportDir,
  readRecentPaths,
  writeLastImportDir,
  writeRecentPaths,
} from "./demoDirs";
import { previewMatch } from "./preview";
import "./style.css";
import "./panels.css";
import "./clean.css";

type Boot = { state: unknown; file: string | null; icons: number };
type Progress = { label: string; progress: number };
type Panel = "players" | "save" | "library" | "result" | "error" | null;
const native = !!window.__TAURI_INTERNALS__;
const bootTheme: Settings["theme"] = (() => {
  try {
    return localStorage.getItem("yingcai-theme") === "dark" ? "dark" : "light";
  } catch {
    return "light";
  }
})();

function WindowControls() {
  const [maximized, setMaximized] = useState(false);
  useEffect(() => {
    if (!native) return;
    const current = getCurrentWebviewWindow();
    const update = () => {
      void current
        .isMaximized()
        .then(setMaximized)
        .catch(() => {});
    };
    update();
    const unlisten = current.onResized(update);
    return () => {
      void unlisten.then((fn) => fn()).catch(() => {});
    };
  }, []);
  if (!native) return null;
  return (
    <div className="win-controls">
      <button
        type="button"
        className="win-btn"
        aria-label="最小化"
        title="最小化"
        onClick={() => {
          if (native) void getCurrentWebviewWindow().minimize();
        }}
      >
        <Minus />
      </button>
      <button
        type="button"
        className="win-btn"
        aria-label={maximized ? "还原窗口" : "最大化"}
        title={maximized ? "还原窗口" : "最大化"}
        onClick={() => {
          void getCurrentWebviewWindow().toggleMaximize();
        }}
      >
        {maximized ? <Restore /> : <Square />}
      </button>
      <button
        type="button"
        className="win-btn win-close"
        aria-label="关闭"
        title="关闭"
        onClick={() => {
          void getCurrentWebviewWindow().close();
        }}
      >
        <X />
      </button>
    </div>
  );
}

function App() {
  const [state, replace] = useState<Settings>(() => ({
    ...initial(),
    theme: bootTheme,
  }));
  const [ready, setReady] = useState(false);
  const [safe, setSafe] = useState(false);
  const [status, setStatus] = useState("读取配置中…");
  const [icons, setIcons] = useState(0);
  const [key, select] = useState(7);
  const [panel, show] = useState<Panel>(null);
  const [match, setMatch] = useState<Match>();
  const [progress, stage] = useState<Progress | null>(null);
  const [exported, setExported] = useState<Exported>();
  const [drag, dragging] = useState(false);
  const [notice, notify] = useState("");
  const [error, setError] = useState("");
  const history = useRef<Plan[]>([]);
  const pending = useRef(false);
  const saveBox = useRef({
    timer: undefined as number | undefined,
    seq: 0,
    chain: Promise.resolve() as Promise<void>,
    pending: null as Settings | null,
  });
  const mounted = useRef(true);
  const openSeq = useRef(0);
  const matchRef = useRef(match);
  const openRef = useRef<
    (path?: string | null, settings?: Settings) => Promise<void>
  >(async () => {});
  const { draft, side, favorites, theme } = state;
  // Native drop listeners are registered once, but preferences can change between imports.
  const currentSettings = useRef(state);
  useEffect(() => {
    currentSettings.current = state;
  }, [state]);
  useEffect(() => {
    matchRef.current = match;
  }, [match]);
  const team = draft.teams[side];
  const pick = equipped(team, key);
  const player = match?.info.players.find(
    (p) => p.id === state.preferredPlayer,
  );
  const scope = [match?.info.key, player?.id, side].join("-");
  const source = original(player, side, key);
  const baseline = useMemo(() => player && applyWornSkins(player), [player]);
  const initialItem = baseline ? equipped(baseline.teams[side], key) : pick;
  const item = pick.keep ? initialItem : pick;
  const drafts = useRef(new Map<string, Plan>());
  const edits = player
    ? sides.flatMap((s) =>
        loadoutSlots(player, s).flatMap((slot) => {
          const choice = equipped(draft.teams[s], slot);
          return choice.keep
            ? []
            : [{ side: s, slot, choice, exportable: owned(player, s, slot) }];
        }),
      )
    : [];
  // Quick links across both teams give way to the change list while editing.
  const available =
    player && (!edits.length || (!source && item.keep))
      ? sides.flatMap((s) =>
          ownedSlots(player, s).map((slot) => ({
            side: s,
            slot,
            worn: original(player, s, slot)!,
          })),
        )
      : [];
  const dirtyCount = edits.filter((edit) => edit.exportable).length;
  function switchSide(target: Side, slot?: number) {
    if (!player || (target === side && slot === undefined)) return;
    const menu = loadoutSlots(player, target);
    const next =
      slot ??
      (menu.includes(key) && owned(player, target, key)
        ? key
        : (firstOwned(player, target) ?? menu[0]));
    update({ side: target });
    select(next);
  }
  const activeJob = useRef<Channel<Progress> | null>(null);
  function track() {
    const job = new Channel<Progress>((event) => {
      if (activeJob.current === job) stage(event);
    });
    activeJob.current = job;
    return job;
  }
  const commitState = (next: Settings) => {
    currentSettings.current = next;
    replace(next);
  };
  const update = (patch: Partial<Settings>) =>
    commitState({ ...currentSettings.current, ...patch });
  const close = () => show(null);
  function fail(e: unknown) {
    setError(e instanceof Error ? e.message : String(e));
    show("error");
  }
  function change(p: Plan) {
    history.current = [draft, ...history.current.slice(0, 59)];
    update({ draft: p });
  }
  function undo() {
    const p = history.current.shift();
    if (p) {
      update({ draft: p });
      notify("已撤销上一步");
    }
  }
  function modify(x: Choice) {
    change(put(draft, side, x));
  }
  function result(x: Exported) {
    setExported(x);
    show("result");
  }
  const folder = (configs: boolean) =>
    invoke("open_folder", { configs }).catch(fail);
  const flushSettingsSave = useCallback((): Promise<void> => {
    const box = saveBox.current;
    window.clearTimeout(box.timer);
    box.timer = undefined;
    const snap = box.pending;
    box.pending = null;
    if (!snap || !native) return box.chain;
    const writeSeq = ++box.seq;
    if (mounted.current) setStatus("保存中…");
    // Serialize disk writes so an older snapshot can never land after a newer one.
    box.chain = box.chain.then(async () => {
      try {
        await invoke("save_settings", { state: snap });
        if (mounted.current && writeSeq === box.seq) setStatus("草稿已保存");
      } catch (e) {
        if (mounted.current && writeSeq === box.seq) {
          setStatus("保存失败");
          notify(
            "设置自动保存失败：" + (e instanceof Error ? e.message : String(e)),
          );
        }
      }
    });
    return box.chain;
  }, []);
  function choose(p: Player) {
    if (p.id !== player?.id) {
      if (player) drafts.current.set(player.id, draft);
      history.current = [];
      const nextSide = firstOwned(p, side) !== undefined ? side : other(side);
      select(firstOwned(p, nextSide) ?? loadoutSlots(p, nextSide)[0]);
      update({
        preferredPlayer: p.id,
        side: nextSide,
        draft: drafts.current.get(p.id) ?? applyWornSkins(p),
      });
    }
    close();
  }
  async function open(path: string | null = null, settings?: Settings) {
    if (pending.current) return;
    if (!native) {
      fail("请在 Tauri 客户端中导入本地文件。");
      return;
    }
    const current = currentSettings.current;
    if (
      !settings &&
      matchRef.current &&
      hasUnsavedDrafts(
        matchRef.current,
        current.preferredPlayer,
        current.draft,
        drafts.current,
      ) &&
      !window.confirm(
        "当前草稿与回放原装装备不同（包括其他玩家的草稿），导入新回放将覆盖这些草稿修改。\n\n确定放弃当前修改并继续导入吗？",
      )
    )
      return;
    const seq = ++openSeq.current;
    pending.current = true;
    void flushSettingsSave();
    if (path) stage({ label: "读取回放文件", progress: 0 });
    try {
      const data = await invoke<Match | null>("import_match", {
        path,
        initialDir: path ? null : readLastImportDir(),
        progress: track(),
      });
      if (seq !== openSeq.current || !data) return;
      const sourcePath = data.path ?? path;
      if (sourcePath) {
        writeLastImportDir(parentDirOf(sourcePath));
        writeRecentPaths(pushRecentPath(readRecentPaths(), sourcePath));
      }
      if (!data.info.players.length) throw Error("这份回放没有可选择的玩家。");
      drafts.current.clear();
      history.current = [];
      matchRef.current = data;
      setMatch(data);
      const preferred = settings ?? currentSettings.current;
      const p =
        data.info.players.find((p) => p.id === preferred.preferredPlayer) ??
        data.info.players[0];
      const nextSide =
        firstOwned(p, preferred.side) !== undefined
          ? preferred.side
          : other(preferred.side);
      select(firstOwned(p, nextSide) ?? loadoutSlots(p, nextSide)[0]);
      update({
        preferredPlayer: p.id,
        side: nextSide,
        draft: applyWornSkins(p),
      });
      show("players");
    } catch (e) {
      if (seq === openSeq.current) fail(e);
    } finally {
      if (seq === openSeq.current) {
        activeJob.current = null;
        pending.current = false;
        stage(null);
      }
    }
  }
  useEffect(() => {
    openRef.current = open;
  });
  async function render() {
    if (!match) return open();
    if (!player) {
      show("players");
      return;
    }
    if (pending.current) return;
    pending.current = true;
    stage({ label: "检查装备参数", progress: 0 });
    try {
      result(
        await invoke<Exported>("export_match", {
          key: match.info.key,
          player: player.id,
          plan: draft,
          progress: track(),
        }),
      );
    } catch (e) {
      fail(e);
    } finally {
      activeJob.current = null;
      pending.current = false;
      stage(null);
    }
  }
  useEffect(() => {
    if (!native) {
      setReady(true);
      setStatus("界面预览");
      if (
        import.meta.env.DEV &&
        new URLSearchParams(location.search).get("preview") === "editor"
      ) {
        const id = previewMatch.info.players[0].id;
        matchRef.current = previewMatch;
        setMatch(previewMatch);
        select(
          new URLSearchParams(location.search).get("side") === "3" ? 16 : 7,
        );
        const previewSide =
          new URLSearchParams(location.search).get("side") === "3"
            ? 3
            : undefined;
        commitState({
          ...currentSettings.current,
          preferredPlayer: id,
          draft: applyWornSkins(previewMatch.info.players[0]),
          ...(previewSide ? { side: previewSide } : {}),
        });
      }
      return;
    }
    const current = getCurrentWebviewWindow();
    const listeners = [
      current.onDragDropEvent(({ payload }) => {
        dragging(payload.type === "enter" || payload.type === "over");
        if (payload.type === "drop" && !pending.current) {
          if (document.querySelector("dialog[open]")) return;
          if (payload.paths.length === 1)
            void openRef.current(payload.paths[0]);
          else fail("请一次拖入一场回放。");
        }
      }),
    ];
    Promise.all(listeners).catch((e) =>
      notify("拖放初始化失败，可点击导入回放。" + String(e)),
    );
    invoke<Boot>("bootstrap")
      .then((x) => {
        setIcons(x.icons);
        const restored = restore(x.state);
        commitState(restored);
        setSafe(true);
        if (x.file) void openRef.current(x.file, restored);
      })
      .catch((e) => {
        setStatus("配置只读");
        fail(e);
      })
      .finally(() => setReady(true));
    return () => {
      for (const l of listeners) l.then((fn) => fn()).catch(() => {});
    };
  }, []);
  useEffect(() => {
    if (!ready || !safe || !native) return;
    const box = saveBox.current;
    box.pending = state;
    // Invalidate status updates from any write that is still in flight.
    box.seq += 1;
    window.clearTimeout(box.timer);
    box.timer = window.setTimeout(() => {
      void flushSettingsSave();
    }, 400);
  }, [ready, state, safe, flushSettingsSave]);
  useEffect(() => {
    mounted.current = true;
    return () => {
      mounted.current = false;
      openSeq.current += 1;
      void flushSettingsSave();
    };
  }, [flushSettingsSave]);
  useEffect(() => {
    document.documentElement.dataset.theme = theme;
    document.documentElement.style.colorScheme = theme;
    try {
      localStorage.setItem("yingcai-theme", theme);
    } catch {
      // 配置仍由后端保存；本地缓存只用于避免下次启动时主题闪烁。
    }
  }, [theme]);
  const keyHandler = useRef<(e: KeyboardEvent) => void>(() => {});
  useEffect(() => {
    keyHandler.current = (e: KeyboardEvent) => {
      if (
        !(e.ctrlKey || e.metaKey) ||
        document.querySelector("dialog[open]") ||
        pending.current
      )
        return;
      const key = e.key.toLowerCase();
      if (key === "s") {
        e.preventDefault();
        if (match) show("save");
      }
      if (key === "o") {
        e.preventDefault();
        void open();
      }
      if (
        key === "z" &&
        !e.shiftKey &&
        !e.altKey &&
        history.current.length > 0 &&
        !(e.target instanceof HTMLInputElement) &&
        !(e.target instanceof HTMLTextAreaElement) &&
        !(e.target instanceof HTMLSelectElement) &&
        !(e.target instanceof HTMLElement && e.target.isContentEditable)
      ) {
        e.preventDefault();
        undo();
      }
    };
  });
  useEffect(() => {
    const listener = (e: KeyboardEvent) => keyHandler.current(e);
    window.addEventListener("keydown", listener);
    return () => window.removeEventListener("keydown", listener);
  }, []);
  useEffect(() => {
    if (!notice) return;
    const t = setTimeout(() => notify(""), 2300);
    return () => clearTimeout(t);
  }, [notice]);
  if (!ready)
    return (
      <div
        className="loading"
        data-theme={theme}
        role="status"
        aria-live="polite"
      >
        <Logo size={42} />
        <div>
          <strong>CS2 Replay Studio</strong>
          <span>正在载入装备目录…</span>
        </div>
      </div>
    );
  return (
    <div className="workspace" data-theme={theme}>
      <header
        className="top"
        onMouseDown={(e) => {
          if (!native || e.button !== 0) return;
          const t = e.target as HTMLElement;
          if (t.closest("button, input, select, textarea, a")) return;
          void getCurrentWebviewWindow().startDragging();
        }}
        onDoubleClick={(e) => {
          if (!native) return;
          const t = e.target as HTMLElement;
          if (t.closest("button, input, select, textarea, a")) return;
          void getCurrentWebviewWindow().toggleMaximize();
        }}
      >
        {match && player ? (
          <button
            type="button"
            className="who"
            title={`切换玩家 · ${player.name} · ${match.file}`}
            aria-label={"选择玩家，当前为 " + player.name}
            onClick={() => show("players")}
          >
            <span className="avatar">
              {Array.from(player.name)[0]?.toUpperCase()}
            </span>
            <span className="identity">
              <strong>
                {player.name}
                <ChevronDown />
              </strong>
              <small>
                {match.info.map} · {match.file}
              </small>
            </span>
          </button>
        ) : (
          <div className="brand">
            <Logo /> CS2 Replay Studio
          </div>
        )}
        <div className="spacer" />
        {match && (
          <span
            className={"save-status" + (status === "保存失败" ? " danger" : "")}
            role="status"
          >
            {status}
          </span>
        )}
        {match && (
          <button
            type="button"
            className="icon"
            aria-label="撤销"
            title="撤销 · Ctrl + Z"
            disabled={!history.current.length}
            onClick={undo}
          >
            <Undo2 />
          </button>
        )}
        <button
          type="button"
          className="icon theme"
          aria-label={theme === "dark" ? "切换亮色" : "切换暗色"}
          title={theme === "dark" ? "切换亮色" : "切换暗色"}
          onClick={() => update({ theme: theme === "dark" ? "light" : "dark" })}
        >
          {theme === "dark" ? <Sun /> : <Moon />}
        </button>
        {match ? (
          <>
            <button
              type="button"
              className="btn"
              title="保存配置 · Ctrl + S"
              onClick={() => show("save")}
            >
              <Save />
              保存配置
            </button>
            <button
              type="button"
              className="btn primary"
              aria-label="导出 DEM"
              title={
                dirtyCount
                  ? "导出 " + dirtyCount + " 项装备修改"
                  : "请先修改本场持有的装备"
              }
              disabled={!!progress || !dirtyCount}
              onClick={() => render()}
            >
              <Download />
              导出 DEM{dirtyCount > 0 && <b>{dirtyCount}</b>}
            </button>
          </>
        ) : (
          <Updates />
        )}
        <WindowControls />
      </header>
      {match ? (
        <div className="panes">
          <nav className="rail" aria-label="快捷操作">
            <button
              className="rail-btn"
              title="导入回放 · Ctrl + O"
              aria-label="导入回放"
              onClick={() => open()}
            >
              <Folder />
            </button>
            <button
              className="rail-btn"
              title="选择玩家"
              aria-label="切换玩家"
              onClick={() => show("players")}
            >
              <UsersRound />
            </button>
            <button
              className="rail-btn"
              title="配置库"
              aria-label="打开配置库"
              onClick={() => show("library")}
            >
              <Layers />
            </button>
            <button
              className="rail-btn"
              title="打开回放目录"
              aria-label="打开回放目录"
              onClick={() => folder(false)}
            >
              <FolderOpen />
            </button>
            <span className="rail-space" />
            <Updates />
          </nav>
          <Sidebar
            key={scope}
            team={team}
            id={key}
            side={side}
            player={player}
            selectSide={switchSide}
            select={select}
          />
          <Gallery
            key={`gallery-${scope}-${item.id}`}
            item={item}
            update={modify}
            favorites={favorites}
            has={player ? owned(player, side, key) : undefined}
            source={source}
            noIcons={!icons}
            view={state.galleryView}
            changeView={(galleryView) => update({ galleryView })}
            star={(k) =>
              update({
                favorites: favorites.includes(k)
                  ? favorites.filter((x) => x !== k)
                  : [...favorites, k],
              })
            }
          />
          <div className="details">
            <Inspector
              noIcons={!icons}
              canCopy={
                !!player && loadoutSlots(player, other(side)).includes(key)
              }
              key={`inspector-${scope}-${item.id}`}
              item={item}
              team={team}
              side={side}
              update={modify}
              source={source}
              restore={() => modify(initialItem)}
              copy={() => {
                change(
                  put(draft, other(side), {
                    ...item,
                    keep: false,
                    stickers:
                      item.id >= 500
                        ? null
                        : (item.stickers ??
                          cleanWornStickers(source?.worn?.stickers ?? [])),
                  }),
                );
                notify("当前装备已复制到" + sideName(other(side)));
              }}
            />
            {available.length > 0 && (
              <section className="changes available">
                <h2>
                  <Layers />
                  本场可换肤 <span className="count">{available.length}</span>
                </h2>
                <div className="scroll">
                  {available.map(({ side: s, slot, worn }) => (
                    <button
                      key={s + "-" + slot}
                      onClick={() => switchSide(s, slot)}
                      aria-current={
                        s === side && slot === key ? "true" : undefined
                      }
                      title={"本场原装 · " + worn.name + " · " + worn.label}
                    >
                      <b className={"side-" + s}>{s === 2 ? "T" : "CT"}</b>
                      <strong>{worn.name}</strong>
                      <span>{worn.label}</span>
                    </button>
                  ))}
                </div>
              </section>
            )}
            {edits.length > 0 && (
              <section className="changes">
                <h2>
                  <ClipboardList />
                  修改清单 <span className="count">{edits.length}</span>
                </h2>
                <div className="scroll">
                  {edits.map(({ side: s, slot, choice, exportable }) => (
                    <button
                      key={s + "-" + slot}
                      onClick={() => switchSide(s, slot)}
                      title={
                        exportable ? "查看修改" : "本场未持有，仅保存到配置"
                      }
                    >
                      <b className={"side-" + s}>{s === 2 ? "T" : "CT"}</b>
                      <strong>{guns[choice.id].name}</strong>
                      <span>{skin(choice).cn}</span>
                      {!exportable && <small>仅配置</small>}
                    </button>
                  ))}
                </div>
              </section>
            )}
          </div>
        </div>
      ) : (
        <Welcome
          onOpen={() => open()}
          onOpenPath={(path) => void open(path)}
          onOpenLocalFolder={(configs) => void folder(configs)}
          onError={fail}
          onNotify={(msg) => notify(msg)}
        />
      )}
      {notice && (
        <div className="toast" role="status" aria-live="polite">
          <CheckCircle2 />
          {notice}
        </div>
      )}
      {drag && (
        <div className="drag" role="status" aria-live="polite">
          <FileUp />
          <span>松开以载入回放</span>
          <small>支持 .dem、.dem.bz2 和 .zip</small>
        </div>
      )}
      {progress && (
        <Modal title={progress.label} styleName="small">
          <div className="line">
            <progress
              aria-label={progress.label}
              max={100}
              value={Math.min(100, Math.max(0, progress.progress))}
            />
            <span className="progress-value">{progress.progress}%</span>
          </div>
        </Modal>
      )}
      {panel === "players" && match && (
        <Players
          match={match}
          selected={player}
          select={choose}
          close={close}
        />
      )}
      {panel === "library" && (
        <Library
          state={state}
          apply={(plan, label) => {
            change(plan);
            notify(label);
            close();
          }}
          close={close}
          remove={(name) =>
            update({ saved: state.saved.filter((x) => x.name !== name) })
          }
          result={(file) => result({ file })}
          folder={() => folder(true)}
        />
      )}
      {panel === "save" && (
        <SavePlan
          state={state}
          close={close}
          store={(name) => {
            if (!safe) {
              fail("当前配置库无法写入。可在配置库中单独导出 JSON。");
              return;
            }
            const current = currentSettings.current;
            const saved = [
              { plan: current.draft, name, updated: Date.now() },
              ...current.saved.filter((x) => x.name !== name),
            ];
            update({ saved });
            close();
            notify("已加入配置库 · " + name);
          }}
        />
      )}
      {panel === "result" && exported && (
        <Result
          result={exported}
          close={close}
          folder={() => folder(exported.count === undefined)}
        />
      )}
      {panel === "error" && (
        <Modal title="操作未完成" close={close}>
          <p className="line error" role="alert">
            <CircleAlert />
            {error}
          </p>
          <div className="actions">
            <button
              className="btn primary"
              autoFocus
              data-autofocus="true"
              onClick={close}
            >
              知道了
            </button>
          </div>
        </Modal>
      )}
    </div>
  );
}
createRoot(document.getElementById("root")!).render(<App />);
