export type PlatformKind = "perfect" | "5e" | "cs2";

export type DemoDirStatus = {
  path: string | null;
  exists: boolean;
  custom: boolean;
};

export type DemoFileEntry = {
  name: string;
  path: string;
  size: number;
  modifiedMs: number;
};

export const CUSTOM_DIRS_KEY = "cs2rs-demo-dirs";
export const RECENT_FILES_KEY = "cs2rs-recent-replays";
export const LAST_IMPORT_DIR_KEY = "cs2rs-last-import-dir";
export const MAX_RECENT_REPLAYS = 4;
const KINDS: readonly PlatformKind[] = ["perfect", "5e", "cs2"];

export function parseCustomDirs(
  raw: string | null,
): Partial<Record<PlatformKind, string>> {
  if (!raw) return {};
  try {
    const parsed: unknown = JSON.parse(raw);
    if (!parsed || typeof parsed !== "object" || Array.isArray(parsed))
      return {};
    const out: Partial<Record<PlatformKind, string>> = {};
    for (const kind of KINDS) {
      const value = (parsed as Record<string, unknown>)[kind];
      if (typeof value === "string" && value.trim()) out[kind] = value.trim();
    }
    return out;
  } catch {
    return {};
  }
}

export function parseRecentPaths(
  raw: string | null,
  max = MAX_RECENT_REPLAYS,
): string[] {
  if (!raw) return [];
  try {
    const parsed: unknown = JSON.parse(raw);
    if (!Array.isArray(parsed)) return [];
    const out: string[] = [];
    for (const item of parsed) {
      if (typeof item !== "string" || !item.trim()) continue;
      const clean = item.trim();
      if (out.some((p) => p.toLowerCase() === clean.toLowerCase())) continue;
      out.push(clean);
      if (out.length >= max) break;
    }
    return out;
  } catch {
    return [];
  }
}

export function pushRecentPath(
  list: string[],
  path: string,
  max = MAX_RECENT_REPLAYS,
): string[] {
  const clean = path.trim();
  if (!clean) return list.slice(0, max);
  return [
    clean,
    ...list.filter((p) => p.toLowerCase() !== clean.toLowerCase()),
  ].slice(0, max);
}

export function parentDirOf(filePath: string): string {
  const norm = filePath.trim().replace(/\//g, "\\").replace(/\\+$/, "");
  const idx = norm.lastIndexOf("\\");
  if (idx < 0) return "";
  const dir = norm.slice(0, idx);
  if (/^[a-zA-Z]:$/.test(dir)) return dir + "\\";
  return dir;
}

export function baseNameOf(filePath: string): string {
  const norm = filePath.trim().replace(/\//g, "\\").replace(/\\+$/, "");
  const idx = norm.lastIndexOf("\\");
  return idx >= 0 ? norm.slice(idx + 1) : norm;
}

export function formatDirLabel(path: string): string {
  const trimmed = path.trim().replace(/\//g, "\\").replace(/\\+$/, "");
  if (!trimmed) return "";
  if (trimmed.length <= 32) return trimmed;
  const unc = trimmed.startsWith("\\\\");
  const parts = trimmed.split(/\\+/).filter(Boolean);
  if (parts.length <= 2) return trimmed;
  const tail = parts.slice(-2).join("\\");
  if (unc) return `\\\\${parts[0]}\\…\\${tail}`;
  return `${parts[0]}\\…\\${tail}`;
}

export function formatFileSize(bytes: number): string {
  if (bytes < 1024 * 1024) return `${Math.max(1, Math.round(bytes / 1024))} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

export function formatRelativeTime(ms: number, now = Date.now()): string {
  const d = new Date(ms);
  const n = new Date(now);
  const sameDay =
    d.getFullYear() === n.getFullYear() &&
    d.getMonth() === n.getMonth() &&
    d.getDate() === n.getDate();
  const hh = String(d.getHours()).padStart(2, "0");
  const mm = String(d.getMinutes()).padStart(2, "0");
  if (sameDay) return `今天 ${hh}:${mm}`;
  const yesterday = new Date(n.getFullYear(), n.getMonth(), n.getDate() - 1);
  const isYesterday =
    d.getFullYear() === yesterday.getFullYear() &&
    d.getMonth() === yesterday.getMonth() &&
    d.getDate() === yesterday.getDate();
  if (isYesterday) return `昨天 ${hh}:${mm}`;
  return `${d.getMonth() + 1}月${d.getDate()}日`;
}

export function readCustomDirs(): Partial<Record<PlatformKind, string>> {
  try {
    return parseCustomDirs(localStorage.getItem(CUSTOM_DIRS_KEY));
  } catch {
    return {};
  }
}

export function writeCustomDirs(
  dirs: Partial<Record<PlatformKind, string>>,
): void {
  try {
    localStorage.setItem(CUSTOM_DIRS_KEY, JSON.stringify(dirs));
  } catch {
    // Ignore storage failures: custom folders still work for this session.
  }
}

export function readRecentPaths(): string[] {
  try {
    return parseRecentPaths(localStorage.getItem(RECENT_FILES_KEY));
  } catch {
    return [];
  }
}

export function writeRecentPaths(paths: string[]): void {
  try {
    localStorage.setItem(RECENT_FILES_KEY, JSON.stringify(paths));
  } catch {
    // Ignore storage failures.
  }
}

export function readLastImportDir(): string | null {
  try {
    const dir = localStorage.getItem(LAST_IMPORT_DIR_KEY)?.trim();
    return dir || null;
  } catch {
    return null;
  }
}

export function writeLastImportDir(dir: string): void {
  try {
    if (dir) localStorage.setItem(LAST_IMPORT_DIR_KEY, dir);
  } catch {
    // Ignore storage failures.
  }
}
