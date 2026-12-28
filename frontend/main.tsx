import { createRoot } from "react-dom/client";
import { useEffect, useMemo, useRef, useState } from "react";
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
  ShieldCheck,
  UserRound,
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
} from "./model";
import { Gallery, Inspector, Sidebar } from "./editor";
import { Modal } from "./common";
import { SavePlan, Players, Library, Result, type Exported } from "./dialogs";
import { Logo } from "./Logo";
import { Updates } from "./updates";
import { Welcome } from "./welcome";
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
  const saveTask = useRef(Promise.resolve());
  const lastSave = useRef(0);
  const { draft, side, favorites, theme } = state;
  // Native drop listeners are registered once, but preferences can change between imports.
  const currentSettings = useRef(state);
  useEffect(() => {
    currentSettings.current = state;
  }, [state]);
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
  const dirtyCount = player
    ? sides.reduce(
        (total, s) =>
          total +
          ownedSlots(player, s).filter(
            (id) => !equipped(draft.teams[s], id).keep,
          ).length,
        0,
      )
    : 0;
  const activeJob = useRef<Channel<Progress> | null>(null);
  function track() {
    const job = new Channel<Progress>((event) => {
      if (activeJob.current === job) stage(event);
    });
    activeJob.current = job;
    return job;
  }
  const update = (patch: Partial<Settings>) =>
    replace((s) => ({ ...s, ...patch }));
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
  function choose(p: Player) {
    if (p.id !== player?.id) {
      if (player) drafts.current.set(player.id, draft);
      history.current = [];
      const nextSide = firstOwned(p, side) !== undefined ? side : other(side);
      select(firstOwned(p, nextSide) ?? 7);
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
    pending.current = true;
    if (path) stage({ label: "读取回放文件", progress: 0 });
    try {
      const data = await invoke<Match | null>("import_match", {
        path,
        progress: track(),
      });
      if (!data) return;
      if (!data.info.players.length) throw Error("这份回放没有可选择的玩家。");
      drafts.current.clear();
      history.current = [];
      setMatch(data);
      const preferred = settings ?? currentSettings.current;
      const p =
        data.info.players.find((p) => p.id === preferred.preferredPlayer) ??
        data.info.players[0];
      const nextSide =
        firstOwned(p, preferred.side) !== undefined
          ? preferred.side
          : other(preferred.side);
      select(firstOwned(p, nextSide) ?? 7);
      update({
        preferredPlayer: p.id,
        side: nextSide,
        draft: applyWornSkins(p),
      });
      show("players");
    } catch (e) {
      fail(e);
    } finally {
      activeJob.current = null;
      pending.current = false;
      stage(null);
    }
  }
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
        const id = "preview-player";
        const previewMatch: Match = {
          file: "C:\\CS2\\replays\\mirage-preview.dem",
          info: {
            map: "de_mirage",
            patch: 0,
            key: "editor-preview",
            players: [
              {
                id,
                name: "renca1",
                own: {
                  2: [4, 7, 515, 5030],
                  3: [16, 61, 515, 5030],
                },
                skins: {
                  2: {
                    4: {
                      kit: 3,
                      seed: 442.3866,
                      wear: 0.035745036,
                      stickers: [],
                    },
                    7: {
                      kit: 639,
                      seed: 345,
                      wear: 0.09489458,
                      stickers: [
                        { slot: 0, id: 5473, wear: 0, rotation: 0 },
                        { slot: 1, id: 5472, wear: 0, rotation: 0 },
                        { slot: 2, id: 5464, wear: 0, rotation: 0 },
                        { slot: 3, id: 5283, wear: 0.8851126, rotation: 0 },
                      ],
                    },
                    515: {
                      kit: 1110,
                      seed: 45,
                      wear: 0.118632555,
                      stickers: [],
                    },
                  },
                  3: {
                    16: {
                      kit: 1266,
                      seed: 272.5517,
                      wear: 0.12918788,
                      stickers: [],
                    },
                    61: {
                      kit: 1431,
                      seed: 991.7432,
                      wear: 0.12735364,
                      stickers: [],
                    },
                    515: {
                      kit: 1110,
                      seed: 45,
                      wear: 0.118632555,
                      stickers: [],
                    },
                  },
                },
              },
            ],
          },
        };
        setMatch(previewMatch);
        select(
          new URLSearchParams(location.search).get("side") === "3" ? 16 : 7,
        );
        const previewSide =
          new URLSearchParams(location.search).get("side") === "3"
            ? 3
            : undefined;
        replace((s) => ({
          ...s,
          preferredPlayer: id,
          draft: applyWornSkins(previewMatch.info.players[0]),
          ...(previewSide ? { side: previewSide } : {}),
        }));
      }
      return;
    }
    const current = getCurrentWebviewWindow();
    const listeners = [
      current.onDragDropEvent(({ payload }) => {
        dragging(payload.type === "enter" || payload.type === "over");
        if (payload.type === "drop" && !pending.current) {
          if (document.querySelector("dialog[open]")) return;
          if (payload.paths.length === 1) open(payload.paths[0]);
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
        replace(restored);
        setSafe(true);
        if (x.file) open(x.file, restored);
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
    if (!ready || !safe) return;
    const seq = ++lastSave.current;
    setStatus("保存中…");
    saveTask.current = saveTask.current
      .then(async () => {
        if (seq !== lastSave.current) return;
        await invoke("save_settings", { state });
        if (seq === lastSave.current) setStatus("草稿已保存");
      })
      .catch((e) => {
        setStatus("保存失败");
        fail(e);
      });
  }, [ready, state, safe]);
  useEffect(() => {
    document.documentElement.dataset.theme = theme;
    document.documentElement.style.colorScheme = theme;
    try {
      localStorage.setItem("yingcai-theme", theme);
    } catch {
      // 配置仍由后端保存；本地缓存只用于避免下次启动时主题闪烁。
    }
  }, [theme]);
  useEffect(() => {
    function keydown(e: KeyboardEvent) {
      if (
        !e.ctrlKey ||
        document.querySelector("dialog[open]") ||
        pending.current
      )
        return;
      if (e.key.toLowerCase() === "s") {
        e.preventDefault();
        if (match) show("save");
      }
      if (e.key.toLowerCase() === "o") {
        e.preventDefault();
        open();
      }
      if (
        e.key.toLowerCase() === "z" &&
        history.current.length > 0 &&
        !(e.target instanceof HTMLInputElement) &&
        !(e.target instanceof HTMLTextAreaElement) &&
        !(e.target instanceof HTMLSelectElement) &&
        !(e.target instanceof HTMLElement && e.target.isContentEditable)
      ) {
        e.preventDefault();
        undo();
      }
    }
    window.addEventListener("keydown", keydown);
    return () => window.removeEventListener("keydown", keydown);
  });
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
        <div className="brand">
          <Logo size={30} />
          CS2 Replay Studio
          <span className="brand-sub">CS2 回放换肤</span>
        </div>
        {match && (
          <>
            <span className="divider" />
            <button
              type="button"
              className="btn"
              aria-label="导入回放"
              title="导入回放 · Ctrl + O"
              disabled={!!progress}
              onClick={() => open()}
            >
              <Folder />
              <span className="btn-label">导入回放</span>
            </button>
            <button
              type="button"
              className="btn who"
              title="选择玩家"
              aria-label={
                "选择玩家" + (player ? "，当前为 " + player.name : "")
              }
              onClick={() => (match ? show("players") : open())}
            >
              <UserRound />
              <span>{player?.name || "选择玩家"}</span>
              <ChevronDown />
            </button>
            <span className="map" title={match.file}>
              {match.info.map}
            </span>
          </>
        )}
        <div className="spacer" />
        <button
          type="button"
          className="icon theme"
          aria-label={theme === "dark" ? "切换亮色" : "切换暗色"}
          title={theme === "dark" ? "切换亮色" : "切换暗色"}
          onClick={() => update({ theme: theme === "dark" ? "light" : "dark" })}
        >
          {theme === "dark" ? <Sun /> : <Moon />}
        </button>
        {match && (
          <>
            <span className="divider theme-end" />
            <button
              type="button"
              className="btn"
              aria-label="打开配置库"
              title="配置库"
              onClick={() => show("library")}
            >
              <Layers />
              <span className="btn-label">配置库</span>
              <ChevronDown />
            </button>
            <button
              type="button"
              className="btn"
              aria-label="保存配置"
              title="保存配置 · Ctrl + S"
              onClick={() => show("save")}
            >
              <Save />
              <span className="btn-label">保存配置</span>
            </button>
            <button
              type="button"
              className="btn primary"
              aria-label="导出 DEM"
              title={
                dirtyCount
                  ? "导出 " + dirtyCount + " 项装备修改"
                  : "请先选择本场装备并修改外观"
              }
              disabled={!!progress || !dirtyCount}
              onClick={() => render()}
            >
              <Download />
              <span className="btn-label">导出 DEM</span>
            </button>
          </>
        )}
        <WindowControls />
      </header>
      {match ? (
        <div className="panes">
          <nav className="rail" aria-label="快捷操作">
            <button
              className="rail-btn"
              title="导入回放 (Ctrl + O)"
              aria-label="导入回放"
              onClick={() => open()}
            >
              <Folder />
            </button>
            <button
              className="rail-btn"
              title="配置库"
              aria-label="配置库"
              onClick={() => show("library")}
            >
              <Layers />
            </button>
            <button
              className="rail-btn"
              title="保存配置 (Ctrl + S)"
              aria-label="保存配置"
              onClick={() => show("save")}
            >
              <Save />
            </button>
            <span className="rail-space" />
            <button
              className="rail-btn"
              title="撤销 (Ctrl + Z)"
              aria-label="撤销"
              disabled={!history.current.length}
              onClick={undo}
            >
              <Undo2 />
            </button>
            <button
              className="rail-btn"
              title={theme === "dark" ? "切换亮色" : "切换暗色"}
              aria-label="切换主题"
              onClick={() =>
                update({ theme: theme === "dark" ? "light" : "dark" })
              }
            >
              {theme === "dark" ? <Sun /> : <Moon />}
            </button>
            <button
              className="rail-btn"
              title="打开回放目录"
              aria-label="打开回放目录"
              onClick={() => folder(false)}
            >
              <FolderOpen />
            </button>
          </nav>
          <Sidebar
            key={scope}
            team={team}
            id={key}
            side={side}
            player={player}
            selectSide={(s) => {
              if (s === side) return;
              update({ side: s });
              if (player && !owned(player, s, key)) {
                const next = firstOwned(player, s);
                if (next !== undefined) select(next);
              }
            }}
            select={select}
          />
          <Gallery
            key={`gallery-${scope}-${item.id}`}
            item={item}
            update={modify}
            favorites={favorites}
            has={player ? owned(player, side, key) : undefined}
            source={source}
            noIcons={native && !icons}
            star={(k) =>
              update({
                favorites: favorites.includes(k)
                  ? favorites.filter((x) => x !== k)
                  : [...favorites, k],
              })
            }
          />
          <Inspector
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
        </div>
      ) : (
        <Welcome onOpen={() => open()} />
      )}
      <footer>
        <button
          title={match?.file ?? "导入 .dem、.zip 或 .bz2"}
          onClick={() => open()}
        >
          <i className={"dot " + (match ? "ok" : "")} />
          {match ? "已载入回放" : "拖入回放或点击导入"}
        </button>
        <span className="divider" />
        <span>
          <ShieldCheck />
          {match
            ? `已修改 ${dirtyCount} 件 · 跳过捡枪`
            : "仅修改自有装备 · 跳过捡枪"}
        </span>
        {match && !icons && native && (
          <span
            className="no-icons"
            title="可通过 CS2_GAME_DIR 指定 game/csgo 文件夹"
          >
            未找到 CS2 预览图
          </span>
        )}
        <div className="spacer" />
        <Updates />
        <button
          className="output"
          title="打开回放目录"
          onClick={() => folder(false)}
        >
          <FolderOpen />
          回放目录
        </button>
        <span
          className={
            "subtle save-status" + (status === "保存失败" ? " danger" : "")
          }
          role="status"
          aria-live="polite"
          title={status}
        >
          {status}
        </span>
      </footer>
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
            const saved = [
              { plan: draft, name, updated: Date.now() },
              ...state.saved.filter((x) => x.name !== name),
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
