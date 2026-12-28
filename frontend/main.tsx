import { createRoot } from "react-dom/client";
import { useEffect, useRef, useState } from "react";
import { Button } from "@heroui/react/button";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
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
} from "lucide-react";
import {
  initial,
  restore,
  put,
  equipped,
  owned,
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
import { Welcome } from "./welcome";
import "./style.css";
import "./panels.css";
import "./clean.css";

type Boot = { state: unknown; file: string | null; icons: number };
type Progress = { label: string; progress: number };
type Panel = "players" | "save" | "library" | "result" | "error" | null;
const native = !!window.__TAURI_INTERNALS__;

function WindowControls() {
  return (
    <div className="win-controls">
      <button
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
        className="win-btn"
        aria-label="最大化"
        title="最大化"
        onClick={() => {
          if (native) void getCurrentWebviewWindow().toggleMaximize();
        }}
      >
        <Square />
      </button>
      <button
        className="win-btn win-close"
        aria-label="关闭"
        title="关闭"
        onClick={() => {
          if (native) void getCurrentWebviewWindow().close();
        }}
      >
        <X />
      </button>
    </div>
  );
}

function App() {
  const [state, replace] = useState<Settings>(initial);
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
  const team = draft.teams[side];
  const item = equipped(team, key);
  const player = match?.info.players.find(
    (p) => p.id === state.preferredPlayer,
  );
  const update = (patch: Partial<Settings>) =>
    replace((s) => ({ ...s, ...patch }));
  const close = () => show(null);
  function fail(e: unknown) {
    setError(String(e));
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
    update({ preferredPlayer: p.id });
    close();
  }
  async function open(path: string | null = null) {
    if (pending.current) return;
    if (!native) {
      fail("请在 Tauri 客户端中导入本地文件。");
      return;
    }
    pending.current = true;
    if (path) stage({ label: "读取回放文件", progress: 1 });
    try {
      const data = await invoke<Match | null>("import_match", { path });
      if (!data) return;
      setMatch(data);
      if (!data.info.players.length) throw Error("这份回放没有可选择的玩家。");
      replace((s) => {
        const p = data.info.players.find((p) => p.id === s.preferredPlayer);
        return { ...s, preferredPlayer: p?.id ?? data.info.players[0].id };
      });
      show("players");
    } catch (e) {
      fail(e);
    } finally {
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
    stage({ label: "检查装备参数", progress: 4 });
    try {
      result(
        await invoke<Exported>("export_match", {
          key: match.info.key,
          player: player.id,
          plan: draft,
        }),
      );
    } catch (e) {
      fail(e);
    } finally {
      pending.current = false;
      stage(null);
    }
  }
  useEffect(() => {
    if (!native) {
      setReady(true);
      setStatus("界面预览");
      return;
    }
    const current = getCurrentWebviewWindow();
    const listeners = [
      listen<Progress>("stage", (e) => stage(e.payload)),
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
        replace(restore(x.state));
        setSafe(true);
        if (x.file) open(x.file);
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
    function keydown(e: KeyboardEvent) {
      if (
        !e.ctrlKey ||
        document.querySelector("dialog[open]") ||
        pending.current
      )
        return;
      if (e.key.toLowerCase() === "s") {
        e.preventDefault();
        show("save");
      }
      if (e.key.toLowerCase() === "o") {
        e.preventDefault();
        open();
      }
      if (
        e.key.toLowerCase() === "z" &&
        !(e.target instanceof HTMLInputElement)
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
  if (!ready) return <div className="loading">正在载入装备目录…</div>;
  return (
    <div className="workspace" data-theme={theme}>
      <header
        className="top"
        data-tauri-drag-region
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
        <div className="brand" data-tauri-drag-region>
          <Logo size={30} />
          映彩
          <span className="brand-sub">CS2 回放换肤</span>
        </div>
        {match && (
          <>
            <span className="divider" />
            <Button className="btn" onPress={() => open()}>
              <Folder />
              导入回放
            </Button>
            <Button
              className="btn who"
              onPress={() => (match ? show("players") : open())}
            >
              <UserRound />
              <span>{player?.name || "选择玩家"}</span>
              <ChevronDown />
            </Button>
            <span className="map" title={match.file}>
              {match.info.map}
            </span>
          </>
        )}
        <div className="spacer" />
        <Button
          className="icon theme"
          aria-label={theme === "dark" ? "切换亮色" : "切换暗色"}
          onPress={() => update({ theme: theme === "dark" ? "light" : "dark" })}
        >
          {theme === "dark" ? <Sun /> : <Moon />}
        </Button>
        {match && (
          <>
            <span className="divider theme-end" />
            <Button className="btn" onPress={() => show("library")}>
              <Layers />
              配置库
              <ChevronDown />
            </Button>
            <Button className="btn" onPress={() => show("save")}>
              <Save />
              保存配置
            </Button>
            <Button className="btn primary" onPress={() => render()}>
              <Download />
              导出 DEM
            </Button>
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
          {history.current.length > 0 && (
            <button
              className="rail-btn"
              title="撤销 (Ctrl + Z)"
              aria-label="撤销"
              onClick={undo}
            >
              <Undo2 />
            </button>
          )}
          <button
            className="rail-btn"
            title={theme === "dark" ? "切换亮色" : "切换暗色"}
            aria-label="切换主题"
            onClick={() => update({ theme: theme === "dark" ? "light" : "dark" })}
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
          team={team}
          id={key}
          side={side}
          player={player}
          selectSide={(side) => update({ side })}
          select={select}
        />
        <Gallery
          key={item.id}
          item={item}
          update={modify}
          favorites={favorites}
          has={player ? owned(player, side, key) : undefined}
          star={(k) =>
            update({
              favorites: favorites.includes(k)
                ? favorites.filter((x) => x !== k)
                : [...favorites, k],
            })
          }
        />
        <Inspector
          key={item.id + "-" + side}
          item={item}
          team={team}
          side={side}
          update={modify}
          copy={() => {
            change(put(draft, other(side), item));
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
          仅修改自有装备 · 跳过捡枪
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
        {history.current.length > 0 && (
          <button title="撤销 · Ctrl + Z" onClick={undo}>
            <Undo2 />
            撤销
          </button>
        )}
        <button
          className="output"
          title="打开回放目录"
          onClick={() => folder(false)}
        >
          <FolderOpen />
          回放目录
        </button>
        <span className="subtle" role="status">
          {status}
        </span>
      </footer>
      {notice && <div className="toast">{notice}</div>}
      {drag && (
        <div className="drag">
          <FileUp />
          松开以载入回放
        </div>
      )}
      {progress && (
        <Modal title={progress.label} styleName="small">
          <div className="line">
            <progress max={100} value={progress.progress} />
            {progress.progress}%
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
          folder={() => folder(!exported.count)}
        />
      )}
      {panel === "error" && (
        <Modal title="操作未完成" close={close}>
          <p className="line error">
            <CircleAlert />
            {error}
          </p>
          <div className="actions">
            <button className="btn primary" onClick={close}>
              知道了
            </button>
          </div>
        </Modal>
      )}
    </div>
  );
}
createRoot(document.getElementById("root")!).render(<App />);
