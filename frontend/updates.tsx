import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { ArrowUpRight, RefreshCw } from "lucide-react";
import { Modal } from "./common";
import { checkUpdate, currentVersion } from "./version";

export function Updates() {
  const [open, show] = useState(false);
  const [busy, wait] = useState(false);
  const [status, setStatus] = useState("");
  const [available, setAvailable] = useState("");
  async function check() {
    if (busy) return;
    wait(true);
    setStatus("正在查询 GitHub 正式版…");
    try {
      const version = await checkUpdate();
      setAvailable(version ?? "");
      setStatus(version ? "发现新版本 v" + version : "当前已是最新版本。");
    } catch (error) {
      setStatus(
        error instanceof Error ? error.message : "检查失败，请稍后重试。",
      );
    } finally {
      wait(false);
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
        <span>{available ? "有新版" : "版本号"}</span>v{currentVersion}
      </button>
      {open && (
        <Modal title="版本与更新" close={() => show(false)} styleName="small">
          <div className="version-info">
            <strong>CS2 Replay Studio　v{currentVersion}</strong>
            <p className="hint">
              手动检查时会访问 GitHub。回放、玩家信息和配置均留在本机。
            </p>
            <p role="status">{status}</p>
          </div>
          <div className="actions">
            <button
              className="btn"
              onClick={() =>
                invoke("open_releases").catch(() =>
                  setStatus("无法打开浏览器，请前往 GitHub 查看发布页。"),
                )
              }
            >
              <ArrowUpRight />
              {available ? "下载新版" : "发布页"}
            </button>
            <button className="btn primary" disabled={busy} onClick={check}>
              <RefreshCw />
              {busy ? "检查中…" : "检查更新"}
            </button>
          </div>
        </Modal>
      )}
    </>
  );
}
