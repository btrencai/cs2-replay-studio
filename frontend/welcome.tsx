import {
  Download,
  FileUp,
  FolderOpen,
  ShieldCheck,
  UserRound,
} from "lucide-react";
import { Logo } from "./Logo";

export function Welcome({ onOpen }: { onOpen: () => void }) {
  return (
    <main className="welcome">
      <section className="welcome-card" aria-labelledby="welcome-title">
        <Logo size={56} />
        <p className="welcome-kicker">PLAY. REWEAR. REPLAY.</p>
        <h1 id="welcome-title">CS2 Replay Studio</h1>
        <p className="welcome-sub">把理想装备，带进每一场回放。</p>
        <p className="welcome-lead">
          导入 CS2 回放，按玩家自由搭配武器、刀具、手套与印花，
          再导出一份属于你的新 DEM。
        </p>
        <button className="welcome-open" onClick={onOpen}>
          <FolderOpen />
          <span>选择回放文件</span>
          <kbd>Ctrl O</kbd>
        </button>
        <p className="welcome-hint">
          <FileUp />
          支持拖入 .dem、.dem.bz2 或 .zip
        </p>
        <ol className="welcome-steps">
          <li>
            <span className="welcome-step-icon">
              <FolderOpen />
            </span>
            <span>
              <strong>导入回放</strong>
              <small>本地读取，原文件不变</small>
            </span>
          </li>
          <li>
            <span className="welcome-step-icon">
              <UserRound />
            </span>
            <span>
              <strong>选择玩家</strong>
              <small>按阵营搭配全部装备</small>
            </span>
          </li>
          <li>
            <span className="welcome-step-icon">
              <Download />
            </span>
            <span>
              <strong>导出新 DEM</strong>
              <small>生成回放与配套 JSON</small>
            </span>
          </li>
        </ol>
        <p className="welcome-privacy">
          <ShieldCheck />
          仅修改自有装备 · 跳过捡枪 · 全程无需联网
        </p>
      </section>
    </main>
  );
}
