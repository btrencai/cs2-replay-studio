import { FileUp, FolderOpen, ShieldCheck } from "lucide-react";

export function Welcome({ onOpen }: { onOpen: () => void }) {
  return (
    <main className="welcome">
      <section className="welcome-card">
        <h1>
          <FileUp />
          导入回放
        </h1>
        <button className="welcome-open" onClick={onOpen}>
          <FolderOpen />
          <strong>选择文件或拖入回放</strong>
          <small>.dem　.dem.bz2　.zip</small>
          <kbd>Ctrl + O</kbd>
        </button>
        <p className="hint">
          <ShieldCheck />
          本地处理，导出到 replays 文件夹，原文件保持不变。
        </p>
      </section>
    </main>
  );
}
