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
} from "./model";
import { Inspector, Sidebar } from "./editor";
import { Gallery } from "./gallery";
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
      select(firstOwned(p, nextSide) ?? loadoutSlots(p, nextSide)[0]);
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
                slots: {
                  2: { 8: 33, 9: 19, 10: 25, 11: 26 },
                  3: {
                    2: 61,
                    3: 3,
                    4: 2,
                    5: 36,
                    8: 33,
                    9: 27,
                    10: 25,
                    11: 26,
                    15: 40,
                    16: 16,
                    17: 60,
                  },
                },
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
        <Welcome onOpen={() => open()} />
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
