export type PlatformKind = "perfect" | "5e" | "cs2";

export type DemoDirStatus = {
  path: string | null;
  exists: boolean;
  custom: boolean;
};

export const CUSTOM_DIRS_KEY = "cs2rs-demo-dirs";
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

export function formatDirLabel(path: string): string {
  const trimmed = path.trim().replace(/\//g, "\\").replace(/\\+$/, "");
  if (!trimmed) return "";
  if (trimmed.length <= 32) return trimmed;
  const unc = trimmed.startsWith("\\\\") || trimmed.startsWith("//");
  const parts = trimmed.split(/[\\/]+/).filter(Boolean);
  if (parts.length <= 2) return trimmed;
  const tail = parts.slice(-2).join("\\");
  if (unc) return `\\\\${parts[0]}\\…\\${tail}`;
  return `${parts[0]}\\…\\${tail}`;
}
