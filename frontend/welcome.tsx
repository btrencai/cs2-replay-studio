import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  Crosshair,
  FileSearch,
  FileText,
  FileUp,
  FolderCog,
  FolderOpen,
  FolderOutput,
  FolderSearch,
  RefreshCw,
  RotateCcw,
  ShieldCheck,
  Swords,
  Trophy,
  type LucideIcon,
} from "lucide-react";
import {
  baseNameOf,
  formatDirLabel,
  formatFileSize,
  formatRelativeTime,
  parentDirOf,
  readCustomDirs,
  readLastImportDir,
  readRecentPaths,
  writeCustomDirs,
  writeRecentPaths,
  type DemoDirStatus,
  type DemoFileEntry,
  type PlatformKind,
} from "./demoDirs";

const native = !!window.__TAURI_INTERNALS__;

type PlatformMeta = {
  kind: PlatformKind;
  title: string;
  shortTitle: string;
  tag: string;
  Icon: LucideIcon;
};

const PLATFORMS: PlatformMeta[] = [
  {
    kind: "perfect",
    title: "完美平台 Demo",
    shortTitle: "完美平台",
    tag: "Wmpvp",
    Icon: Trophy,
  },
  {
    kind: "5e",
    title: "5E 平台 Demo",
    shortTitle: "5E 平台",
    tag: "5EPlay",
    Icon: Swords,
  },
  {
    kind: "cs2",
    title: "CS2 官方回放",
    shortTitle: "CS2 官方",
    tag: "Steam 匹配",
    Icon: Crosshair,
  },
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
  const [activeTab, setActiveTab] = useState<PlatformKind>("perfect");
  const [customDirs, setCustomDirs] =
    useState<Partial<Record<PlatformKind, string>>>(readCustomDirs);
  const [statuses, setStatuses] = useState<
    Partial<Record<PlatformKind, DemoDirStatus>>
  >({});
  const [files, setFiles] = useState<
    Partial<Record<PlatformKind, DemoFileEntry[]>>
  >({});
  const [filesLoading, setFilesLoading] = useState(false);
  const [recentPaths, setRecentPaths] = useState<string[]>(readRecentPaths);
  const [busy, setBusy] = useState(false);
  const [refreshSeq, setRefreshSeq] = useState(0);

  const activeMeta =
    PLATFORMS.find((p) => p.kind === activeTab) ?? PLATFORMS[0];

  useEffect(() => {
    if (!native) {
      const samplePath =
        "C:\\Users\\you\\AppData\\Roaming\\Wmpvp\\demo\\9221933720619191948_0.zip";
      setStatuses({
        perfect: {
          path: "C:\\Users\\you\\AppData\\Roaming\\Wmpvp\\demo",
          exists: true,
          custom: false,
        },
        "5e": {
          path: "C:\\Users\\you\\AppData\\Roaming\\5E对战平台\\demo",
          exists: true,
          custom: false,
        },
        cs2: {
          path: "D:\\Steam\\steamapps\\common\\Counter-Strike Global Offensive\\game\\csgo\\replays",
          exists: true,
          custom: false,
        },
      });
      const now = Date.now();
      setFiles({
        perfect: [
          {
            name: "9221933720619191948_0.zip",
            path: samplePath,
            size: 19.4 * 1048576,
            modifiedMs: now - 42 * 60000,
          },
          {
            name: "9208913834384608937_0.zip",
            path: samplePath,
            size: 17.1 * 1048576,
            modifiedMs: now - 26 * 3600000,
          },
          {
            name: "9201144772635512001_0.zip",
            path: samplePath,
            size: 21.3 * 1048576,
            modifiedMs: now - 3 * 86400000,
          },
        ],
        "5e": [
          {
            name: "g5e_88210412_128.dem.bz2",
            path: "D:\\5EDemo\\g5e_88210412_128.dem.bz2",
            size: 52.8 * 1048576,
            modifiedMs: now - 5 * 3600000,
          },
        ],
        cs2: [
          {
            name: "match730_00325891_0123456789.dem",
            path: "D:\\Steam\\csgo\\replays\\match730.dem",
            size: 184.2 * 1048576,
            modifiedMs: now - 2 * 86400000,
          },
        ],
      });
      setRecentPaths([
        samplePath,
        "D:\\5EDemo\\g5e_88210412_128.dem.bz2",
        "D:\\Steam\\csgo\\replays\\match730_00325891_0123456789.dem",
      ]);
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

  useEffect(() => {
    if (!native) {
      setFilesLoading(false);
      return;
    }
    let cancelled = false;
    setFilesLoading(true);
    invoke<DemoFileEntry[]>("list_recent_demos", {
      kind: activeTab,
      customDir: customDirs[activeTab] ?? null,
      limit: 4,
    })
      .then((list) => {
        if (!cancelled) {
          setFiles((prev) => ({ ...prev, [activeTab]: list }));
          setFilesLoading(false);
        }
      })
      .catch(() => {
        if (!cancelled) {
          setFiles((prev) => ({ ...prev, [activeTab]: [] }));
          setFilesLoading(false);
        }
      });
    return () => {
      cancelled = true;
    };
  }, [activeTab, customDirs, refreshSeq]);

  useEffect(() => {
    if (!native) {
      return;
    }
    let cancelled = false;
    const paths = readRecentPaths();
    if (!paths.length) {
      return;
    }
    invoke<string[]>("existing_file_paths", { paths })
      .then((existing) => {
        if (cancelled) return;
        if (existing.length !== paths.length) writeRecentPaths(existing);
        setRecentPaths(existing);
      })
      .catch(() => {});
    return () => {
      cancelled = true;
    };
  }, []);

  function saveCustom(kind: PlatformKind, dir: string | null) {
    const next = { ...customDirs };
    if (dir) next[kind] = dir;
    else delete next[kind];
    setCustomDirs(next);
    writeCustomDirs(next);
  }

  async function choosePlatformDir(kind: PlatformKind, openAfter = false) {
    const initial =
      (statuses[kind]?.exists ? statuses[kind]?.path : null) ??
      readLastImportDir() ??
      customDirs[kind] ??
      null;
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
      const preferred =
        (statuses[kind]?.exists ? statuses[kind]?.path : null) ??
        readLastImportDir();
      const file = await invoke<string | null>("pick_demo_in_dir", {
        dir: preferred,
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

  function clearRecent() {
    writeRecentPaths([]);
    setRecentPaths([]);
    onNotify("已清除最近导入记录");
  }

  const activeStatus = statuses[activeTab];
  const activeFiles = files[activeTab];
  const activeCustom = !!customDirs[activeTab];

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
            <div className="platform-section-head">
              <h2>
                <FolderSearch />
                平台 Demo 目录
              </h2>
              <button
                type="button"
                className="platform-refresh"
                onClick={() => setRefreshSeq((n) => n + 1)}
                title="重新扫描该平台目录下的回放文件"
                aria-label="刷新平台目录回放列表"
              >
                <RefreshCw />
              </button>
            </div>
            <div
              className="platform-tabs"
              role="tablist"
              aria-label="平台 Demo 目录"
            >
              {PLATFORMS.map((p) => (
                <button
                  key={p.kind}
                  type="button"
                  role="tab"
                  aria-selected={activeTab === p.kind}
                  onClick={() => setActiveTab(p.kind)}
                >
                  {p.shortTitle}
                </button>
              ))}
            </div>
            <div className="platform-box">
              <div className="platform-box-head">
                <activeMeta.Icon className="platform-icon" />
                <strong>{activeMeta.title}</strong>
                {activeCustom ? (
                  <>
                    <em className="platform-tag">自定义</em>
                    <button
                      type="button"
                      className="platform-reset"
                      onClick={() => resetPlatform(activeTab)}
                      title="清除自定义目录，恢复自动检测"
                      aria-label={`恢复${activeMeta.title}自动检测目录`}
                    >
                      <RotateCcw />
                    </button>
                  </>
                ) : (
                  <small className="platform-tag-muted">{activeMeta.tag}</small>
                )}
              </div>
              <p
                className="platform-box-path"
                title={activeStatus?.path ?? undefined}
              >
                {!activeStatus
                  ? "正在检测目录…"
                  : activeStatus.exists && activeStatus.path
                    ? formatDirLabel(activeStatus.path)
                    : activeStatus.custom
                      ? "自定义目录不存在，请重新指定"
                      : "未找到默认目录，可点下方「指定目录」"}
              </p>
              <div className="platform-actions-row">
                <button
                  type="button"
                  className="platform-btn accent"
                  onClick={() => openPlatform(activeTab)}
                  disabled={busy}
                >
                  <FolderOpen />
                  打开目录
                </button>
                <button
                  type="button"
                  className="platform-btn"
                  onClick={() => pickFromPlatform(activeTab)}
                  disabled={busy}
                >
                  <FileSearch />
                  选回放
                </button>
                <button
                  type="button"
                  className="platform-btn"
                  onClick={() => editPlatform(activeTab)}
                  disabled={busy}
                >
                  <FolderCog />
                  指定目录
                </button>
              </div>
              {activeFiles?.length ? (
                <ul className="demo-file-list">
                  {activeFiles.map((f) => (
                    <li key={f.path}>
                      <button
                        type="button"
                        className="demo-file-row"
                        onClick={() => onOpenPath(f.path)}
                        disabled={busy}
                        title={`点击直接导入：${f.path}`}
                      >
                        <FileText />
                        <span className="demo-file-name">{f.name}</span>
                        <small className="demo-file-meta">
                          {formatRelativeTime(f.modifiedMs)} ·{" "}
                          {formatFileSize(f.size)}
                        </small>
                      </button>
                    </li>
                  ))}
                </ul>
              ) : (
                <p className="demo-file-empty">
                  {filesLoading && !activeFiles
                    ? "正在扫描目录中的回放…"
                    : activeStatus && !activeStatus.exists
                      ? "目录尚不存在，下载回放或指定目录后会在这里列出。"
                      : "该目录下暂无 .dem / .zip / .bz2 回放文件。"}
                </p>
              )}
            </div>
          </div>
        </div>
        {recentPaths.length > 0 && (
          <div className="welcome-recent">
            <div className="welcome-recent-head">
              <span className="recent-title">最近导入</span>
              <button
                type="button"
                className="recent-clear"
                onClick={clearRecent}
              >
                清除记录
              </button>
            </div>
            <div className="welcome-recent-grid">
              {recentPaths.map((p) => (
                <button
                  key={p}
                  type="button"
                  className="recent-item"
                  onClick={() => onOpenPath(p)}
                  title={p}
                >
                  <strong>{baseNameOf(p)}</strong>
                  <small>{formatDirLabel(parentDirOf(p))}</small>
                </button>
              ))}
            </div>
          </div>
        )}
        <p className="hint welcome-foot">
          <ShieldCheck />
          本地处理，导出到 replays 文件夹，原文件保持不变。
        </p>
      </section>
    </main>
  );
}
