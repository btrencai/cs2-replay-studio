import { version } from "../package.json";

export const currentVersion = version;
const latest =
  "https://api.github.com/repos/btrencai/cs2-replay-studio/releases/latest";

function parts(tag: string) {
  const match = /^v?(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/.exec(tag);
  const digits = match?.slice(1).map(Number);
  if (!digits?.every(Number.isSafeInteger))
    throw Error("无法识别正式版版本号。");
  return digits;
}

export function newer(tag: string, local = currentVersion) {
  const remote = parts(tag);
  const installed = parts(local);
  for (let i = 0; i < 3; i++) {
    if (remote[i] !== installed[i]) return remote[i] > installed[i];
  }
  return false;
}

export async function checkUpdate() {
  const controller = new AbortController();
  const timeout = setTimeout(() => controller.abort(), 10000);
  try {
    const response = await fetch(latest, {
      signal: controller.signal,
      credentials: "omit",
      referrerPolicy: "no-referrer",
      cache: "no-store",
    });
    if (response.status === 404) throw Error("暂未找到正式版。");
    if (response.status === 403 || response.status === 429)
      throw Error("GitHub 暂时限制了请求，请稍后重试。");
    if (!response.ok) throw Error("GitHub 暂不可用，请稍后重试。");
    const release = await response.json();
    if (
      release.draft ||
      release.prerelease ||
      typeof release.tag_name !== "string"
    )
      throw Error("无法识别正式版信息。");
    return newer(release.tag_name) ? release.tag_name.replace(/^v/, "") : null;
  } catch (error) {
    if (controller.signal.aborted) throw Error("检查超时，请稍后重试。");
    if (error instanceof TypeError || error instanceof SyntaxError)
      throw Error("无法获取版本信息，请检查网络后重试。");
    throw error;
  } finally {
    clearTimeout(timeout);
  }
}
