import { useState } from "react";
import { Channel, invoke } from "@tauri-apps/api/core";
import { ArrowUpRight, Download, RefreshCw } from "lucide-react";
import { Modal } from "./common";
import { currentVersion, type UpdateCandidate } from "./version";

function mb(bytes: number) {
  return (bytes / (1024 * 1024)).toFixed(1);
}

export function Updates() {
  const [open, show] = useState(false);
  const [busy, setBusy] = useState(false);
  const [installing, setInstalling] = useState(false);
  const [status, setStatus] = useState("");
  const [candidate, setCandidate] = useState<UpdateCandidate | null>(null);

  async function check() {
    if (busy || installing) return;
    setBusy(true);
    setCandidate(null);
    setStatus("正在查询 GitHub 正式版…");
    try {
      const found = await invoke<UpdateCandidate | null>("check_app_update");
      setCandidate(found);
      setStatus(
        found
          ? `发现新版本 v${found.version}（安装包 ${mb(found.size)} MB），下载完成后将自动校验 SHA-256。`
          : "当前已是最新版本（或发布页尚未更新安装包信息）。",
      );
    } catch (error) {
      setStatus(error instanceof Error ? error.message : String(error));
    } finally {
      setBusy(false);
    }
  }

  async function install() {
    const target = candidate;
    if (!target || installing || busy) return;
    setInstalling(true);
    setStatus("准备下载安装包…");
    const progress = new Channel<number>();
    let last = 0;
    progress.onmessage = (pct) => {
      if (pct < last) return;
      last = pct;
      setStatus(
        pct < 100
          ? `正在下载安装包… ${pct}%`
          : "SHA-256 校验通过，正在启动安装程序…",
      );
    };
    try {
      await invoke<string>("install_app_update", {
        tag: target.tag,
        progress,
      });
      setStatus("安装程序已启动，本程序将退出并进入覆盖安装，配置会自动保留。");
    } catch (error) {
      setStatus(error instanceof Error ? error.message : String(error));
      setInstalling(false);
    }
  }

  return (
    <>
      <button
        className="version"
        aria-label={"版本 v" + currentVersion + "，检查更新"}
        title="版本信息与更新"
        onClick={() => show(true)}
      >
        <span>{candidate ? "有新版" : "版本号"}</span>v{currentVersion}
      </button>
      {open && (
        <Modal
          title="版本与更新"
          close={() => {
            if (!installing) show(false);
          }}
          styleName="small"
        >
          <div className="version-info">
            <strong>CS2 Replay Studio　v{currentVersion}</strong>
            <p className="hint">
              手动检查时会访问 GitHub。更新时会在应用内下载安装包并校验官方
              SHA-256，随后启动安装程序覆盖升级；回放、玩家信息和配置均留在本机。
            </p>
            <p role="status">{status}</p>
          </div>
          <div className="actions">
            <button
              className="btn"
              disabled={installing}
              onClick={() =>
                invoke("open_releases").catch(() =>
                  setStatus("无法打开浏览器，请前往 GitHub 查看发布页。"),
                )
              }
            >
              <ArrowUpRight />
              发布页
            </button>
            {candidate ? (
              <button
                className="btn primary"
                disabled={installing}
                onClick={install}
              >
                <Download />
                {installing
                  ? "下载安装中…"
                  : `下载并安装 v${candidate.version}`}
              </button>
            ) : (
              <button
                className="btn primary"
                disabled={busy || installing}
                onClick={check}
              >
                <RefreshCw />
                {busy ? "检查中…" : "检查更新"}
              </button>
            )}
          </div>
        </Modal>
      )}
    </>
  );
}
