import { createRoot } from "react-dom/client";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { Channel, invoke } from "@tauri-apps/api/core";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import {
  ChevronDown,
  Download,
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
  draftForOpen,
} from "./model";
import { Inspector, Sidebar } from "./editor";
import { Gallery } from "./gallery";
import { clearFailedPictureCache, Modal } from "./common";
import { SavePlan, Players, Library, Result, type Exported } from "./dialogs";
import { Logo } from "./Logo";
import { Updates } from "./updates";
import { Welcome } from "./welcome";
import { previewMatch } from "./preview";
import { createCloseGuard } from "./closeGuard";
import { createSaveQueue } from "./saveQueue";
// CSS 层级：基础骨架 style.css → 组件结构 panels.css → 最终视觉与响应式 clean.css
import "./style.css";
import "./panels.css";
import "./clean.css";

type Boot = { state: unknown; file: string | null; icons: number };
type Progress = { label: string; progress: number };
type Panel = "players" | "save" | "library" | "result" | "error" | null;
type ErrorSource = "import" | "export" | "config" | "other";
function errorSummary(source: ErrorSource) {
  if (source === "import")
    return "回放导入未完成：可能是文件损坏、压缩格式不受支持或文件已被移动。当前草稿与已载入回放未被覆盖。";
  if (source === "export")
    return "DEM 导出未完成：原回放未被修改，请检查目标目录写入权限、磁盘空间或装备参数后重试。";
  if (source === "config")
    return "配置读写未完成：尚未写入的修改仍保留在当前会话中，可先导出配置备份或稍后重试。";
  return "操作未完成：你可以查看技术细节后重试，或关闭此提示。";
}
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
          // close() emits closeRequested; onCloseRequested is the single
          // interception point that waits for the pending save and prevents
          // the close when it fails or the user cancels.
          void getCurrentWebviewWindow()
            .close()
            .catch(() => {});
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
  const safeRef = useRef(false);
  const [status, setStatus] = useState("读取配置中…");
  const [icons, setIcons] = useState(0);
  const [key, select] = useState(7);
  const [panel, show] = useState<Panel>(null);
  const [match, setMatch] = useState<Match>();
  const [progress, stage] = useState<Progress | null>(null);
  const [exported, setExported] = useState<Exported>();
  const [drag, dragging] = useState(false);
  const [notice, setNotice] = useState<{
    kind: "success" | "error";
    text: string;
  } | null>(null);
  const notify = useCallback(
    (text: string, kind: "success" | "error" = "success") =>
      setNotice({ kind, text }),
    [],
  );
  const [inspectorOpen, setInspectorOpen] = useState(false);
  const [iconRetry, setIconRetry] = useState(0);
  const retryIcons = useCallback(async () => {
    clearFailedPictureCache();
    setIconRetry((n) => n + 1);
    if (!native) {
      notify("已重试图片加载；界面预览无本地游戏目录，保持文字预览");
      return;
    }
    try {
      // Only refresh the icon count here: bootstrap's settings payload must not
      // overwrite the in-memory draft.
      const x = await invoke<Boot>("bootstrap");
      setIcons(x.icons);
      if (x.icons) notify("已找到本地库存图片，可切换图片模式");
      else notify("仍未找到本地库存图片，已继续使用列表模式");
    } catch (e) {
      notify("检查本地图片失败：" + String(e), "error");
    }
  }, [notify]);
  const handleRetryIcons = useCallback(() => {
    void retryIcons();
  }, [retryIcons]);
  const [errorInfo, setErrorInfo] = useState<{
    source: ErrorSource;
    detail: string;
  } | null>(null);
  const lastImportPath = useRef<string | null>(null);
  const confirmResolve = useRef<((ok: boolean) => void) | null>(null);
  const [confirmReq, setConfirmReq] = useState<{
    kind: "import" | "close";
    message: string;
  } | null>(null);
  const askConfirm = useCallback(
    (message: string, kind: "import" | "close"): Promise<boolean> => {
      confirmResolve.current?.(false);
      return new Promise<boolean>((resolve) => {
        confirmResolve.current = resolve;
        setConfirmReq({ kind, message });
      });
    },
    [],
  );
  const settleConfirm = useCallback((ok: boolean) => {
    const resolve = confirmResolve.current;
    confirmResolve.current = null;
    setConfirmReq(null);
    resolve?.(ok);
  }, []);
  const history = useRef<Plan[]>([]);
  const pending = useRef(false);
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
  const queue = useRef<ReturnType<typeof createSaveQueue> | null>(null);
  if (!queue.current) {
    queue.current = createSaveQueue({
      write: async (snapshot) => {
        await invoke("save_settings", { state: snapshot });
      },
      onSaving: () => {
        if (mounted.current) setStatus("保存中…");
      },
      onSaved: () => {
        if (mounted.current) setStatus("草稿已保存");
      },
      onFailed: (error) => {
        if (mounted.current) {
          setStatus("保存失败");
          notify("设置自动保存失败：" + error, "error");
        }
      },
    });
  }
  useEffect(() => {
    safeRef.current = safe;
  }, [safe]);
  const team = draft.teams[side];
  const pick = equipped(team, key);
  const player = match?.info.players.find(
    (p) => p.id === state.preferredPlayer,
  );
  const scope = [match?.info.key, player?.id, side].join("-");
  const source = useMemo(
    () => original(player, side, key),
    [player, side, key],
  );
  const baseline = useMemo(() => player && applyWornSkins(player), [player]);
  const initialItem = baseline ? equipped(baseline.teams[side], key) : pick;
  const item = pick.keep ? initialItem : pick;
  const drafts = useRef(new Map<string, Plan>());
  const edits = useMemo(
    () =>
      player
        ? sides.flatMap((s) =>
            loadoutSlots(player, s).flatMap((slot) => {
              const choice = equipped(draft.teams[s], slot);
              return choice.keep
                ? []
                : [
                    {
                      side: s,
                      slot,
                      choice,
                      exportable: owned(player, s, slot),
                    },
                  ];
            }),
          )
        : [],
    [player, draft],
  );
  // Quick links across both teams give way to the change list while editing.
  const available = useMemo(
    () =>
      player && (!edits.length || (!source && item.keep))
        ? sides.flatMap((s) =>
            ownedSlots(player, s).map((slot) => ({
              side: s,
              slot,
              worn: original(player, s, slot)!,
            })),
          )
        : [],
    [player, edits, source, item.keep],
  );
  const dirtyCount = edits.filter((edit) => edit.exportable).length;
  const commitState = useCallback((next: Settings) => {
    currentSettings.current = next;
    replace(next);
  }, []);
  const update = useCallback(
    (patch: Partial<Settings>) => {
      const cur = currentSettings.current;
      commitState(
        matchRef.current
          ? { ...cur, ...patch, draftKey: matchRef.current.info.key }
          : { ...cur, ...patch },
      );
    },
    [commitState],
  );
  const change = useCallback(
    (p: Plan) => {
      setNotice((prev) => (prev?.kind === "error" ? null : prev));
      history.current = [
        currentSettings.current.draft,
        ...history.current.slice(0, 59),
      ];
      update({ draft: p });
    },
    [update],
  );
  const modify = useCallback(
    (x: Choice) => {
      const cur = currentSettings.current;
      change(put(cur.draft, cur.side, x));
    },
    [change],
  );
  const switchSide = useCallback(
    (target: Side, slot?: number) => {
      if (!player || (target === side && slot === undefined)) return;
      const menu = loadoutSlots(player, target);
      const next =
        slot ??
        (menu.includes(key) && owned(player, target, key)
          ? key
          : (firstOwned(player, target) ?? menu[0]));
      update({ side: target });
      select(next);
    },
    [player, side, key, update],
  );
  const toggleInspector = useCallback(
    () => setInspectorOpen((open) => !open),
    [],
  );
  const changeView = useCallback(
    (galleryView: Settings["galleryView"]) => update({ galleryView }),
    [update],
  );
  const star = useCallback(
    (k: string) => {
      const favorites = currentSettings.current.favorites;
      update({
        favorites: favorites.includes(k)
          ? favorites.filter((x) => x !== k)
          : [...favorites, k],
      });
    },
    [update],
  );
  const activeJob = useRef<Channel<Progress> | null>(null);
  function track() {
    const job = new Channel<Progress>((event) => {
      if (activeJob.current === job) stage(event);
    });
    activeJob.current = job;
    return job;
  }
  const close = useCallback(() => show(null), []);
  const fail = useCallback((e: unknown, source: ErrorSource = "other") => {
    setErrorInfo({
      source,
      detail: e instanceof Error ? e.message : String(e),
    });
    show("error");
  }, []);
  const undo = useCallback(() => {
    const p = history.current.shift();
    if (p) {
      update({ draft: p });
      notify("已撤销上一步");
    }
  }, [update, notify]);
  function result(x: Exported) {
    setExported(x);
    show("result");
  }
  const folder = (configs: boolean) =>
    invoke("open_folder", { configs }).catch((e) => fail(e, "other"));
  const closeGuard = useRef<ReturnType<typeof createCloseGuard> | null>(null);
  // Resolves true when the window may actually close. Shared by the in-app
  // close button and the native onCloseRequested handler below.
  const confirmClose = async () => {
    const decision = await closeGuard.current!.request();
    if (decision.action === "wait") {
      setStatus("正在保存…");
      notify("正在保存最新草稿，请稍候…");
      return false;
    }
    if (decision.action === "stay") {
      setStatus("保存失败");
      notify("配置尚未保存，窗口保持打开。", "error");
      return false;
    }
    return true;
  };
  const closeRef = useRef(confirmClose);
  closeRef.current = confirmClose;
  if (!closeGuard.current) {
    closeGuard.current = createCloseGuard({
      // A read-only profile (`safe === false`) is never written to. Settling
      // the real queue is what makes failure/retry honest instead of trusting
      // a cached boolean.
      flush: async () =>
        safeRef.current && native
          ? queue.current!.settle()
          : { ok: true, error: "" },
      failedMessage: (error) =>
        "配置保存失败：" +
        error +
        "\n\n放弃保存并退出会丢失尚未写入的草稿修改。确定要放弃保存并退出吗？",
      confirmDiscard: (message) => askConfirm(message, "close"),
    });
  }
  useEffect(() => {
    // `mounted.current` only gates status updates; the close path no longer
    // depends on React unmounting because destroying the window cancels async
    // work. The close guard flushes and waits before destroy is allowed.
    mounted.current = true;
    return () => {
      mounted.current = false;
      openSeq.current += 1;
      if (safeRef.current && native) void queue.current!.flush();
    };
  }, []);
  function choose(p: Player) {
    if (p.id !== player?.id) {
      if (player) {
        drafts.current.set(player.id, draft);
      }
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
    setNotice((prev) => (prev?.kind === "error" ? null : prev));
    lastImportPath.current = path;
    if (!native) {
      fail("请在 Tauri 客户端中导入本地文件。", "import");
      return;
    }
    const current = currentSettings.current;
    // A replay is only "first opened" while no match is loaded yet. Pick the
    // flag before the import replaces matchRef so bootstrap, manual import,
    // drag-and-drop, a cancelled import and a retry all share the same rule.
    const firstOpen = !matchRef.current;
    if (
      !settings &&
      matchRef.current &&
      hasUnsavedDrafts(
        matchRef.current,
        current.preferredPlayer,
        current.draft,
        drafts.current,
      ) &&
      !(await askConfirm(
        "当前草稿与回放原装装备不同（包括其他玩家的草稿），导入新回放将覆盖这些草稿修改。\n\n确定放弃当前修改并继续导入吗？",
        "import",
      ))
    )
      return;
    const seq = ++openSeq.current;
    pending.current = true;
    if (safeRef.current) void queue.current!.flush();
    if (path) stage({ label: "读取回放文件", progress: 0 });
    try {
      const data = await invoke<Match | null>("import_match", {
        path,
        progress: track(),
      });
      if (seq !== openSeq.current || !data) return;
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
      // Restore only on the first successful import. Reopening after a
      // confirmed discard starts from the replay-worn loadout.
      commitState({
        ...preferred,
        preferredPlayer: p.id,
        side: nextSide,
        draftKey: data.info.key,
        draft: draftForOpen(
          preferred,
          data.info.key,
          p,
          firstOpen,
          applyWornSkins(p),
        ),
      });
      show("players");
    } catch (e) {
      if (seq === openSeq.current) fail(e, "import");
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
    setNotice((prev) => (prev?.kind === "error" ? null : prev));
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
      fail(e, "export");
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
    const dragListener = current.onDragDropEvent(({ payload }) => {
      dragging(payload.type === "enter" || payload.type === "over");
      if (payload.type === "drop" && !pending.current) {
        if (document.querySelector("dialog[open]")) return;
        if (payload.paths.length === 1) void openRef.current(payload.paths[0]);
        else fail("请一次拖入一场回放。", "import");
      }
    });
    // Native close button, Alt+F4 and the in-app close button all arrive
    // here; onCloseRequested destroys the window only after the handler
    // returns without preventDefault. Awaiting the flush keeps the window
    // alive while the latest snapshot is still being written.
    const closeListener = current.onCloseRequested(async (event) => {
      if (!(await closeRef.current())) event.preventDefault();
    });
    dragListener.catch((e) =>
      notify("拖放初始化失败，可点击导入回放。" + String(e), "error"),
    );
    // A failure to hook close protection is reported as such (a save might be
    // dropped on exit); it must not be worded as a drag-and-drop problem.
    closeListener.catch((e) =>
      notify(
        "关闭前保存保护初始化失败，退出时可能不会等待保存。" + String(e),
        "error",
      ),
    );
    invoke<Boot>("bootstrap")
      .then((x) => {
        setIcons(x.icons);
        const restored = restore(x.state);
        commitState(restored);
        setSafe(true);
        safeRef.current = true;
        if (x.file) void openRef.current(x.file, restored);
      })
      .catch((e) => {
        setStatus("配置只读");
        fail(e, "config");
      })
      .finally(() => setReady(true));
    return () => {
      closeGuard.current?.reset();
      for (const l of [dragListener, closeListener])
        l.then((fn) => fn()).catch(() => {});
    };
  }, []);
  useEffect(() => {
    if (!ready || !safe || !native) return;
    queue.current!.enqueue(state);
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
    if (!notice || notice.kind !== "success") return;
    const t = setTimeout(() => setNotice(null), 2300);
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
        {match && (
          <div className="top-quick" role="group" aria-label="快捷操作">
            <button
              type="button"
              className="icon"
              title="导入回放 · Ctrl + O"
              aria-label="导入回放"
              onClick={() => void open()}
            >
              <FileUp />
            </button>
            <button
              type="button"
              className="icon"
              title="选择玩家"
              aria-label="切换玩家"
              onClick={() => show("players")}
            >
              <UsersRound />
            </button>
            <button
              type="button"
              className="icon"
              title="配置库"
              aria-label="打开配置库"
              onClick={() => show("library")}
            >
              <Layers />
            </button>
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
              aria-label="保存配置"
              title="保存配置 · Ctrl + S"
              onClick={() => show("save")}
            >
              <Save />
              <span className="btn-label">保存配置</span>
            </button>
            <div className="export-wrap">
              <span id="export-hint" className="export-hint">
                可导出修改 {dirtyCount} 项
                {!dirtyCount && (
                  <small>请先修改本场持有的装备，仅配置修改不计入</small>
                )}
              </span>
              <button
                type="button"
                className="btn primary"
                aria-label="导出 DEM"
                aria-describedby="export-hint"
                aria-disabled={!!progress || !dirtyCount}
                data-disabled={!!progress || !dirtyCount ? "true" : undefined}
                title={
                  dirtyCount
                    ? "导出 " + dirtyCount + " 项装备修改"
                    : "可导出修改 0 项：请先修改本场持有的装备；仅保存到配置的修改不计入导出"
                }
                onClick={() => {
                  if (progress || !dirtyCount) return;
                  void render();
                }}
              >
                <Download />
                <span className="btn-label">导出 DEM</span>
                {dirtyCount > 0 && <b>{dirtyCount}</b>}
              </button>
            </div>
          </>
        ) : (
          <Updates />
        )}
        <WindowControls />
      </header>
      {match ? (
        <div className={"panes" + (inspectorOpen ? " inspector-open" : "")}>
          <nav className="rail" aria-label="快捷操作">
            <button
              className="rail-btn"
              aria-label="导入回放"
              data-tip="导入回放 · Ctrl + O"
              onClick={() => open()}
            >
              <FileUp />
            </button>
            <button
              className="rail-btn"
              aria-label="切换玩家"
              data-tip="切换玩家"
              onClick={() => show("players")}
            >
              <UsersRound />
            </button>
            <button
              className="rail-btn"
              aria-label="打开配置库"
              data-tip="配置库"
              onClick={() => show("library")}
            >
              <Layers />
            </button>
            <span className="rail-divider" aria-hidden="true" />
            <button
              className="rail-btn"
              aria-label="打开回放目录"
              data-tip="打开回放目录"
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
            changeView={changeView}
            star={star}
            inspectorOpen={inspectorOpen}
            toggleInspector={toggleInspector}
            iconRetry={iconRetry}
            retryIcons={handleRetryIcons}
          />
          <div className="details" id="details-pane">
            <div className="drawer-bar">
              <strong>外观设置与清单</strong>
              <button
                type="button"
                className="icon"
                aria-label="收起外观设置"
                title="收起外观设置"
                onClick={() => setInspectorOpen(false)}
              >
                <X />
              </button>
            </div>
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
              <section
                className="changes available"
                aria-labelledby="available-changes-heading"
              >
                <h2 id="available-changes-heading">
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
              <section
                className="changes"
                aria-labelledby="edits-changes-heading"
              >
                <h2 id="edits-changes-heading">
                  <ClipboardList />
                  修改 {edits.length} 项 · 可导出 {dirtyCount} 项
                </h2>
                <div className="scroll">
                  {edits.map(({ side: s, slot, choice, exportable }) => (
                    <button
                      key={s + "-" + slot}
                      onClick={() => switchSide(s, slot)}
                      aria-current={
                        s === side && slot === key ? "true" : undefined
                      }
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
        <Welcome onOpen={() => void open()} canImport={native} />
      )}
      {notice && (
        <div
          className={"toast" + (notice.kind === "error" ? " error" : "")}
          role={notice.kind === "error" ? "alert" : "status"}
          aria-live={notice.kind === "error" ? "assertive" : "polite"}
        >
          {notice.kind === "error" ? <CircleAlert /> : <CheckCircle2 />}
          <span>{notice.text}</span>
          {notice.kind === "error" && (
            <button
              type="button"
              className="toast-close"
              aria-label="关闭错误提示"
              title="关闭提示"
              onClick={() => setNotice(null)}
            >
              <X />
            </button>
          )}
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
              fail("当前配置库无法写入。可在配置库中单独导出 JSON。", "config");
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
      {panel === "error" && errorInfo && (
        <Modal
          title={
            errorInfo.source === "import"
              ? "导入未完成"
              : errorInfo.source === "export"
                ? "导出未完成"
                : "操作未完成"
          }
          close={close}
          styleName="small"
        >
          <p className="error-summary" role="alert">
            <CircleAlert />
            <span>{errorSummary(errorInfo.source)}</span>
          </p>
          <details className="error-details">
            <summary>技术细节</summary>
            <p>{errorInfo.detail}</p>
          </details>
          <div className="actions error-actions">
            <button type="button" className="btn" onClick={close}>
              关闭
            </button>
            {errorInfo.source === "import" && (
              <>
                {lastImportPath.current && (
                  <button
                    type="button"
                    className="btn primary"
                    autoFocus
                    data-autofocus="true"
                    onClick={() => {
                      const p = lastImportPath.current;
                      close();
                      void open(p);
                    }}
                  >
                    重试导入
                  </button>
                )}
                <button
                  type="button"
                  className={
                    "btn" + (!lastImportPath.current ? " primary" : "")
                  }
                  autoFocus={!lastImportPath.current}
                  data-autofocus={!lastImportPath.current ? "true" : undefined}
                  onClick={() => {
                    close();
                    void open(null);
                  }}
                >
                  重新选择文件
                </button>
              </>
            )}
            {errorInfo.source === "export" && (
              <button
                type="button"
                className="btn primary"
                autoFocus
                data-autofocus="true"
                onClick={() => {
                  close();
                  void render();
                }}
              >
                重试导出
              </button>
            )}
          </div>
        </Modal>
      )}
      {confirmReq && (
        <Modal
          title={
            confirmReq.kind === "import"
              ? "覆盖当前草稿确认"
              : "配置保存失败确认"
          }
          close={() => settleConfirm(false)}
          styleName="small"
        >
          <p className="confirm-message">{confirmReq.message}</p>
          <div className="actions">
            <button
              type="button"
              className="btn"
              autoFocus
              data-autofocus="true"
              onClick={() => settleConfirm(false)}
            >
              继续编辑
            </button>
            <button
              type="button"
              className="btn primary"
              onClick={() => settleConfirm(true)}
            >
              {confirmReq.kind === "import" ? "放弃并导入" : "放弃保存并退出"}
            </button>
          </div>
        </Modal>
      )}
    </div>
  );
}
createRoot(document.getElementById("root")!).render(<App />);
