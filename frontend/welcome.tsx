import { FileUp, FolderOpen, Info, ShieldCheck } from "lucide-react";

export function Welcome({
  onOpen,
  canImport = true,
}: {
  onOpen: () => void;
  canImport?: boolean;
}) {
  return (
    <main className="welcome">
      <section className="welcome-card">
        <div className="welcome-head">
          <h1>
            <FileUp />
            导入回放
          </h1>
          {!canImport && (
            <span className="preview-badge" role="status">
              界面预览
            </span>
          )}
        </div>
        <button
          className="welcome-open"
          onClick={onOpen}
          disabled={!canImport}
          aria-describedby={!canImport ? "welcome-preview-note" : undefined}
        >
          <FolderOpen />
          <strong>
            {canImport ? "选择文件或拖入回放" : "本地导入仅在桌面客户端可用"}
          </strong>
          <small>.dem　.dem.bz2　.zip</small>
          {canImport && <kbd>Ctrl + O</kbd>}
        </button>
        {!canImport && (
          <p id="welcome-preview-note" className="welcome-preview-note">
            <Info aria-hidden="true" />
            <span>
              当前是浏览器界面预览，不会读取本地回放。开发环境可访问
              <code>?preview=editor</code>{" "}
              预览编辑器，正式导入请使用桌面客户端。
            </span>
          </p>
        )}
        <ol className="welcome-steps">
          <li>
            <strong>选择玩家与装备</strong>
            <span>导入后挑选本场玩家、阵营和要调整的装备槽。</span>
          </li>
          <li>
            <strong>换涂装、调磨损与印花</strong>
            <span>只改自有装备可导出到回放，未持有的仅保存到配置。</span>
          </li>
          <li>
            <strong>导出新 DEM</strong>
            <span>生成新的回放文件，在 CS2 控制台用 playdemo 播放。</span>
          </li>
        </ol>
        <p className="hint welcome-safe">
          <ShieldCheck />
          本地处理，只导出本场自有装备修改；原回放与游戏目录保持不变。
        </p>
      </section>
    </main>
  );
}
