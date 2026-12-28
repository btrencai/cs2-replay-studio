import { FolderOpen } from "lucide-react";
import { Logo } from "./Logo";

export function Welcome({ onOpen }: { onOpen: () => void }) {
  return (
    <main className="welcome">
      <div className="welcome-card">
        <Logo size={56} />
        <h1>映彩</h1>
        <p className="welcome-sub">CS2 回放换肤</p>
        <p className="welcome-lead">
          选择一份 CS2 回放，按玩家挑选武器、刀、手套与印花，再导出一份新的 DEM。
        </p>
        <button className="welcome-open" onClick={onOpen}>
          <FolderOpen />
          选择回放文件
        </button>
        <p className="welcome-hint">
          或将 .dem / .dem.bz2 / .zip 拖到窗口任意位置 · <kbd>Ctrl</kbd> +{" "}
          <kbd>O</kbd>
        </p>
        <ul className="welcome-notes">
          <li>只读原文件，导出新的 DEM 与同名 JSON，不覆盖输入</li>
          <li>只修改自己的装备，捡来的武器保持原样</li>
          <li>全程本地处理，无需联网</li>
        </ul>
      </div>
    </main>
  );
}
