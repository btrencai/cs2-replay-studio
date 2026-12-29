import { version } from "../package.json";

export const currentVersion = version;
export type UpdateCandidate = {
  version: string;
  tag: string;
  asset_name: string;
  size: number;
};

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
