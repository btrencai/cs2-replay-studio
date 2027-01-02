import { expect, test } from "bun:test";
import { createSaveQueue } from "./saveQueue";
import { createCloseGuard } from "./closeGuard";

const deferred = () => {
  let resolve;
  let reject;
  const promise = new Promise((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return { promise, resolve, reject };
};

test("settle fires the debounce, waits for every queued write and reports the last outcome", async () => {
  const written = [];
  const gate = deferred();
  const queue = createSaveQueue({
    write: async (snapshot) => {
      written.push(snapshot);
      await gate.promise;
    },
  });
  queue.enqueue("a");
  queue.enqueue("b");
  const settled = queue.settle();
  expect(queue.hasPending()).toBe(false);
  // The debounce was cancelled: only the latest snapshot goes to disk.
  expect(written).toEqual([]);
  gate.resolve();
  expect(await settled).toEqual({ ok: true, error: "" });
  expect(written).toEqual(["b"]);
});

test("settle waits for a write queued while an earlier write was still running", async () => {
  const written = [];
  const gates = new Map([
    ["first", deferred()],
    ["second", deferred()],
  ]);
  let settled = null;
  const queue = createSaveQueue({
    write: async (snapshot) => {
      written.push(snapshot);
      await gates.get(snapshot).promise;
    },
  });
  queue.enqueue("first");
  const firstFlush = queue.flush();
  // New edit lands while the first write is in flight.
  queue.enqueue("second");
  const pending = queue.settle().then((outcome) => {
    settled = outcome;
  });
  gates.get("first").resolve();
  await firstFlush;
  // The chain identity changed; settle must not have returned yet and must
  // not claim success while the newest snapshot is still pending.
  expect(settled).toBeNull();
  expect(written).toEqual(["first", "second"]);
  gates.get("second").resolve();
  await pending;
  expect(settled).toEqual({ ok: true, error: "" });
  expect(written).toEqual(["first", "second"]);
});

test("a failing last write keeps the window open and a retry that actually succeeds may close", async () => {
  let fail = true;
  const attempts = [];
  const queue = createSaveQueue({
    write: async (snapshot) => {
      attempts.push(snapshot);
      if (fail) throw new Error("磁盘已满");
    },
  });
  const guard = createCloseGuard({
    flush: () => queue.settle(),
    confirmDiscard: () => false,
    failedMessage: (error) => `保存失败：${error}`,
  });
  queue.enqueue("latest");
  expect(await guard.request()).toEqual({
    action: "stay",
    message: "保存失败：磁盘已满",
  });
  expect(attempts).toEqual(["latest"]);
  // Cancel exit, then close again without editing: the same latest snapshot
  // is retried against the real write, not simulated.
  fail = false;
  expect(await guard.request()).toEqual({ action: "proceed" });
  expect(attempts).toEqual(["latest", "latest"]);
});

test("a repeated failure on retry still keeps the window open until the user discards", async () => {
  let fail = true;
  let confirms = 0;
  const queue = createSaveQueue({
    write: async () => {
      if (fail) throw new Error("磁盘只读");
    },
  });
  const guard = createCloseGuard({
    flush: () => queue.settle(),
    confirmDiscard: () => {
      confirms += 1;
      return false;
    },
    failedMessage: (error) => `保存失败：${error}`,
  });
  queue.enqueue("draft");
  expect(await guard.request()).toEqual({
    action: "stay",
    message: "保存失败：磁盘只读",
  });
  // A second close without an edit retries the failed snapshot again.
  expect(await guard.request()).toEqual({
    action: "stay",
    message: "保存失败：磁盘只读",
  });
  expect(confirms).toBe(2);
  fail = false;
  expect(await guard.request()).toEqual({ action: "proceed" });
});

test("discarding exit is only allowed after an explicit confirmation", async () => {
  let fail = true;
  const queue = createSaveQueue({
    write: async () => {
      if (fail) throw new Error("不可写");
    },
  });
  const guard = createCloseGuard({
    flush: () => queue.settle(),
    confirmDiscard: () => true,
    failedMessage: (error) => `保存失败：${error}`,
  });
  queue.enqueue("draft");
  expect(await guard.request()).toEqual({ action: "proceed" });
  fail = false;
});

test("a constantly busy queue is reported as not saved instead of a false success", async () => {
  // Every write resolves immediately, but a producer keeps enqueueing a new
  // snapshot right after each write, so the queue is never quiescent while
  // settle keeps looping. This must end in an explicit failure, never a false
  // success.
  let writes = 0;
  const queue = createSaveQueue({
    write: async () => {
      writes += 1;
      queue.enqueue(`draft-${writes}`);
    },
  });
  queue.enqueue("start");
  const result = await queue.settle();
  expect(result.ok).toBe(false);
  expect(writes).toBeGreaterThan(0);
  expect(result.error.length).toBeGreaterThan(0);
});

test("settle with a read-only profile and no queue returns the previous outcome without writing", async () => {
  let writes = 0;
  const queue = createSaveQueue({
    write: async () => {
      writes += 1;
    },
  });
  expect(await queue.settle()).toEqual({ ok: true, error: "" });
  expect(writes).toBe(0);
  // An unflushed snapshot is still pending until settle flushes it.
  queue.enqueue("x");
  expect(queue.hasPending()).toBe(true);
  await queue.settle();
  expect(writes).toBe(1);
});

test("a failed old snapshot never overwrites a newer save while settle waits", async () => {
  // A fails; B is enqueued and flushed; settle is called while B is still
  // running. The old failed A must not be replayed over B.
  const order = [];
  const bGate = deferred();
  const queue = createSaveQueue({
    write: async (snapshot) => {
      order.push(snapshot);
      if (snapshot === "B") await bGate.promise;
      if (snapshot === "A") throw new Error("写入失败");
    },
  });
  queue.enqueue("A");
  await queue.flush(); // A fails, remembered as failed snapshot
  expect(order).toEqual(["A"]);
  queue.enqueue("B");
  const flushing = queue.flush(); // B starts, still in flight
  const settledPromise = queue.settle();
  bGate.resolve();
  await flushing;
  const settled = await settledPromise;
  expect(order).toEqual(["A", "B"]);
  expect(settled).toEqual({ ok: true, error: "" });
});

test("a failed snapshot is re-attempted only when it is still the newest", async () => {
  const order = [];
  let fail = true;
  const queue = createSaveQueue({
    write: async (snapshot) => {
      order.push(snapshot);
      if (fail) throw new Error("写入失败");
    },
  });
  queue.enqueue("A");
  await queue.flush();
  expect(order).toEqual(["A"]);
  // Nothing else was enqueued: settle retries the latest failed snapshot.
  fail = false;
  expect(await queue.settle()).toEqual({ ok: true, error: "" });
  expect(order).toEqual(["A", "A"]);
  // Now the newest snapshot fails, a newer one is enqueued: no old replay.
  fail = true;
  queue.enqueue("B");
  await queue.flush();
  queue.enqueue("C");
  fail = false;
  expect(await queue.settle()).toEqual({ ok: true, error: "" });
  expect(order).toEqual(["A", "A", "B", "C"]);
});
