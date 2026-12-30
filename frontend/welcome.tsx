import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  Crosshair,
  FileSearch,
  FileUp,
  FolderCog,
  FolderOutput,
  FolderSearch,
  RotateCcw,
  ShieldCheck,
  Swords,
  Trophy,
  type LucideIcon,
} from "lucide-react";
import {
  formatDirLabel,
  readCustomDirs,
  writeCustomDirs,
  type DemoDirStatus,
  type PlatformKind,
} from "./demoDirs";

const native = !!window.__TAURI_INTERNALS__;

type PlatformMeta = {
  kind: PlatformKind;
  title: string;
  tag: string;
  Icon: LucideIcon;
};

const PLATFORMS: PlatformMeta[] = [
  { kind: "perfect", title: "完美平台 Demo", tag: "Wmpvp", Icon: Trophy },
  { kind: "5e", title: "5E 平台 Demo", tag: "5EPlay", Icon: Swords },
  { kind: "cs2", title: "CS2 官方回放", tag: "Steam 匹配", Icon: Crosshair },
];

type Props = {
  onOpen: () => void;
  onOpenPath: (path: string) => void;
  onOpenLocalFolder: (configs: boolean) => void;
  onError: (e: unknown) => void;
  onNotify: (msg: string) => void;
};

export function Welcome({
  onOpen,
  onOpenPath,
  onOpenLocalFolder,
  onError,
  onNotify,
}: Props) {
  const [customDirs, setCustomDirs] =
    useState<Partial<Record<PlatformKind, string>>>(readCustomDirs);
  const [statuses, setStatuses] = useState<
    Partial<Record<PlatformKind, DemoDirStatus>>
  >({});
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    if (!native) {
      setStatuses({
        perfect: {
          path: "C:\\Users\\you\\AppData\\Roaming\\Wmpvp\\demo",
          exists: false,
          custom: false,
        },
        "5e": {
          path: "C:\\Users\\you\\AppData\\Roaming\\5E对战平台\\demo",
          exists: false,
          custom: false,
        },
        cs2: {
          path: "D:\\Steam\\steamapps\\common\\...\\csgo\\replays",
          exists: false,
          custom: false,
        },
      });
      return;
    }
    let cancelled = false;
    Promise.all(
      PLATFORMS.map(async (p) => {
        const status = await invoke<DemoDirStatus>("demo_dir_status", {
          kind: p.kind,
          customDir: customDirs[p.kind] ?? null,
        });
        return [p.kind, status] as const;
      }),
    )
      .then((entries) => {
        if (!cancelled) setStatuses(Object.fromEntries(entries));
      })
      .catch(() => {});
    return () => {
      cancelled = true;
    };
  }, [customDirs]);

  function saveCustom(kind: PlatformKind, dir: string | null) {
    const next = { ...customDirs };
    if (dir) next[kind] = dir;
    else delete next[kind];
    setCustomDirs(next);
    writeCustomDirs(next);
  }

  async function choosePlatformDir(kind: PlatformKind, openAfter = false) {
    const initial = statuses[kind]?.path ?? customDirs[kind] ?? null;
    const picked = await invoke<string | null>("pick_demo_dir", { initial });
    if (!picked) return;
    saveCustom(kind, picked);
    onNotify("已记住该平台 Demo 目录");
    if (openAfter) {
      await invoke("open_demo_dir", { kind, customDir: picked });
    }
  }

  async function run(action: () => Promise<void>) {
    if (busy) return;
    if (!native) {
      onNotify("请在 Tauri 客户端中使用本地文件夹功能。");
      return;
    }
    setBusy(true);
    try {
      await action();
    } catch (e) {
      onError(e);
    } finally {
      setBusy(false);
    }
  }

  function openPlatform(kind: PlatformKind) {
    void run(async () => {
      const opened = await invoke<boolean>("open_demo_dir", {
        kind,
        customDir: customDirs[kind] ?? null,
      });
      if (!opened) await choosePlatformDir(kind, true);
    });
  }

  function pickFromPlatform(kind: PlatformKind) {
    void run(async () => {
      const file = await invoke<string | null>("pick_demo_in_dir", {
        dir: statuses[kind]?.path ?? null,
      });
      if (file) onOpenPath(file);
    });
  }

  function editPlatform(kind: PlatformKind) {
    void run(() => choosePlatformDir(kind));
  }

  function resetPlatform(kind: PlatformKind) {
    saveCustom(kind, null);
    onNotify("已恢复自动检测该平台目录");
  }

  return (
    <main className="welcome">
      <section className="welcome-card">
        <div className="welcome-head">
          <h1>把理想装备，带进每一场 CS2 回放</h1>
          <p className="welcome-sub">支持本地文件与平台下载的 Demo 压缩包</p>
        </div>
        <div className="welcome-grid">
          <div className="welcome-primary">
            <button className="welcome-open" onClick={onOpen} disabled={busy}>
              <FileUp />
              <strong>选择文件或拖入回放</strong>
              <small>.dem　.dem.bz2　.zip</small>
              <kbd>Ctrl + O</kbd>
            </button>
            <div className="welcome-quick">
              <button
                type="button"
                onClick={() => onOpenLocalFolder(false)}
                title="打开导出的换肤回放所在目录"
              >
                <FolderOutput />
                导出目录
              </button>
              <button
                type="button"
                onClick={() => onOpenLocalFolder(true)}
                title="打开装备方案配置保存目录"
              >
                <FolderCog />
                配置目录
              </button>
            </div>
          </div>
          <div className="welcome-platforms">
            <h2>
              <FolderSearch />
              平台 Demo 目录
            </h2>
            <p className="platform-sub">
              点击名称打开文件夹，或直接进入目录挑选回放。
            </p>
            <ul className="platform-list">
              {PLATFORMS.map(({ kind, title, tag, Icon }) => {
                const st = statuses[kind];
                const isCustom = !!customDirs[kind];
                const missing = st ? !st.exists : false;
                return (
                  <li className="platform-item" key={kind}>
                    <button
                      type="button"
                      className="platform-main"
                      onClick={() => openPlatform(kind)}
                      disabled={busy}
                      title={
                        st?.path
                          ? `在资源管理器中打开：${st.path}`
                          : `打开${title}文件夹`
                      }
                    >
                      <Icon className="platform-icon" />
                      <span className="platform-text">
                        <span className="platform-title">
                          {title}
                          {isCustom ? (
                            <em className="platform-tag">自定义</em>
                          ) : (
                            <small>{tag}</small>
                          )}
                        </span>
                        <span
                          className={
                            "platform-path" + (missing ? " is-missing" : "")
                          }
                        >
                          {!st
                            ? "正在检测目录…"
                            : missing
                              ? isCustom
                                ? "目录不存在，点击重新指定"
                                : "未找到默认目录，点击指定"
                              : formatDirLabel(st.path ?? "")}
                        </span>
                      </span>
                    </button>
                    <div className="platform-actions">
                      <button
                        type="button"
                        onClick={() => pickFromPlatform(kind)}
                        disabled={busy}
                        aria-label={`从${title}目录选择回放导入`}
                        title="在此目录中选择回放直接导入"
                      >
                        <FileSearch />
                      </button>
                      <button
                        type="button"
                        onClick={() => editPlatform(kind)}
                        disabled={busy}
                        aria-label={`指定${title}文件夹位置`}
                        title="手动指定该平台的 Demo 文件夹"
                      >
                        <FolderCog />
                      </button>
                      {isCustom && (
                        <button
                          type="button"
                          onClick={() => resetPlatform(kind)}
                          aria-label={`恢复${title}自动检测目录`}
                          title="清除自定义目录，恢复自动检测"
                        >
                          <RotateCcw />
                        </button>
                      )}
                    </div>
                  </li>
                );
              })}
            </ul>
          </div>
        </div>
        <p className="hint welcome-foot">
          <ShieldCheck />
          本地处理，导出到 replays 文件夹，原文件保持不变。
        </p>
      </section>
    </main>
  );
}
