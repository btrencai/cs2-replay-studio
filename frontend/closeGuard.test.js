import { expect, test } from "bun:test";
import { createCloseGuard } from "./closeGuard";

const deferred = () => {
  let resolve;
  const promise = new Promise((r) => {
    resolve = r;
  });
  return { promise, resolve };
};

test("a close request waits for the newest queued write before proceeding", async () => {
  const writes = [];
  const gate = deferred();
  const guard = createCloseGuard({
    flush: async () => {
      writes.push(1);
      // The debounced snapshot and an in-flight write are both flushed here.
      await gate.promise;
      writes.push(2);
      return { ok: true, error: "" };
    },
    confirmDiscard: () => {
      throw new Error("must not ask to discard a successful save");
    },
    failedMessage: () => "failed",
  });
  const pending = guard.request();
  expect(writes).toEqual([1]);
  expect(guard.busy()).toBe(true);
  gate.resolve({ ok: true, error: "" });
  expect(await pending).toEqual({ action: "proceed" });
  expect(writes).toEqual([1, 2]);
  expect(guard.busy()).toBe(false);
});

test("repeated close requests while flushing are ignored and do not double-flush", async () => {
  let calls = 0;
  const gate = deferred();
  const guard = createCloseGuard({
    flush: async () => {
      calls += 1;
      await gate.promise;
      return { ok: true, error: "" };
    },
    confirmDiscard: () => false,
    failedMessage: () => "failed",
  });
  const first = guard.request();
  const second = await guard.request();
  const third = await guard.request();
  expect(second).toEqual({ action: "wait" });
  expect(third).toEqual({ action: "wait" });
  expect(calls).toBe(1);
  gate.resolve({ ok: true, error: "" });
  expect(await first).toEqual({ action: "proceed" });
  // After settling, a fresh close request runs again.
  const again = guard.request();
  gate.resolve({ ok: true, error: "" });
  expect(await again).toEqual({ action: "proceed" });
  expect(calls).toBe(2);
});

test("a failed write keeps the window open, reports the error and can be retried", async () => {
  let ok = false;
  let confirms = 0;
  const guard = createCloseGuard({
    flush: async () => ({ ok, error: ok ? "" : "磁盘已满" }),
    confirmDiscard: () => {
      confirms += 1;
      return false;
    },
    failedMessage: (error) => `保存失败：${error}。是否仍要退出？`,
  });
  const failed = await guard.request();
  expect(failed).toEqual({
    action: "stay",
    message: "保存失败：磁盘已满。是否仍要退出？",
  });
  expect(confirms).toBe(1);
  // Not exiting: the user stays and retries; nothing was discarded yet.
  ok = true;
  expect(await guard.request()).toEqual({ action: "proceed" });
  expect(confirms).toBe(1);
});

test("a failed write lets the user explicitly give up and exit", async () => {
  const prompts = [];
  const guard = createCloseGuard({
    flush: async () => ({ ok: false, error: "只读目录" }),
    confirmDiscard: (message) => {
      prompts.push(message);
      return true;
    },
    failedMessage: (error) => `无法保存配置：${error}。放弃保存并退出吗？`,
  });
  expect(await guard.request()).toEqual({ action: "proceed" });
  expect(prompts).toEqual(["无法保存配置：只读目录。放弃保存并退出吗？"]);
});

test("reset lets a new close attempt start after an abandoned in-flight request", async () => {
  let calls = 0;
  const gate = deferred();
  const guard = createCloseGuard({
    flush: async () => {
      calls += 1;
      if (calls === 1) return await gate.promise;
      return { ok: true, error: "" };
    },
    confirmDiscard: () => false,
    failedMessage: () => "failed",
  });
  const stale = guard.request();
  guard.reset();
  expect(await guard.request()).toEqual({ action: "proceed" });
  expect(calls).toBe(2);
  gate.resolve({ ok: true, error: "" });
  expect(await stale).toEqual({ action: "wait" });
});

test("a stuck save never hangs the close request: the timer answers wait", async () => {
  const guard = createCloseGuard({
    flush: () => new Promise(() => {}),
    confirmDiscard: () => false,
    failedMessage: () => "failed",
    delay: 5,
    setTimer: (run) => setTimeout(run, 5),
    clearTimer: (h) => clearTimeout(h),
  });
  const outcome = await guard.request();
  expect(outcome).toEqual({ action: "wait" });
  expect(guard.busy()).toBe(false);
  // A later close request tries again instead of being stuck forever.
  expect(await guard.request()).toEqual({ action: "wait" });
});
