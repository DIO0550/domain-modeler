import { afterEach, expect, test, vi } from "vitest";
import {
  AUTO_SAVE_DEBOUNCE_MS,
  AUTO_SAVE_RETRY_MS,
  AutoSave,
  type AutoSaveOperations,
} from "../index";

type WriteCall = Readonly<{
  path: string;
  contents: string;
  expectedContents: string | undefined;
}>;

afterEach(() => {
  vi.useRealTimers();
});

test("自動保存は最後に確認したディスク版を expectedContents として渡す", async () => {
  vi.useFakeTimers();

  const writes: WriteCall[] = [];
  const operations: AutoSaveOperations = {
    writeFile: async (request) => {
      writes.push(request);

      return { type: "ok" };
    },

    now: () => Date.now(),
  };
  let autoSave = AutoSave.create("/documents/order.dmodel", "baseline");

  autoSave = AutoSave.notifyContentsChanged(autoSave, "local", Date.now());
  await vi.advanceTimersByTimeAsync(AUTO_SAVE_DEBOUNCE_MS);
  autoSave = await AutoSave.saveIfDue(autoSave, operations);

  expect(writes).toEqual([
    {
      path: "/documents/order.dmodel",
      contents: "local",
      expectedContents: "baseline",
    },
  ]);
  expect(autoSave.status).toBe("idle");
});

test("ディスク版が変わっていたら conflict になり再試行しない", async () => {
  vi.useFakeTimers();

  const writes: WriteCall[] = [];
  const operations: AutoSaveOperations = {
    writeFile: async (request) => {
      writes.push(request);

      return {
        type: "err",
        error: {
          kind: "conflict",
          path: request.path,
          diskContents: "external",
        },
      };
    },

    now: () => Date.now(),
  };
  let autoSave = AutoSave.create("/documents/order.dmodel", "baseline");

  autoSave = AutoSave.notifyContentsChanged(autoSave, "local", Date.now());
  await vi.advanceTimersByTimeAsync(AUTO_SAVE_DEBOUNCE_MS);
  autoSave = await AutoSave.saveIfDue(autoSave, operations);

  expect(autoSave).toMatchObject({
    status: "conflict",
    lastSavedContents: "baseline",
    pendingContents: "local",
    diskContents: "external",
  });

  await vi.advanceTimersByTimeAsync(AUTO_SAVE_RETRY_MS);
  autoSave = await AutoSave.saveIfDue(autoSave, operations);

  expect(writes).toHaveLength(1);
  expect(autoSave.status).toBe("conflict");
});

test("conflict 中の編集は pendingContents を更新し保存期限は立てない", async () => {
  vi.useFakeTimers();

  const operations: AutoSaveOperations = {
    writeFile: async (request) => ({
      type: "err",
      error: {
        kind: "conflict",
        path: request.path,
        diskContents: "external",
      },
    }),

    now: () => Date.now(),
  };
  let autoSave = AutoSave.create("/documents/order.dmodel", "baseline");

  autoSave = AutoSave.notifyContentsChanged(autoSave, "local", Date.now());
  await vi.advanceTimersByTimeAsync(AUTO_SAVE_DEBOUNCE_MS);
  autoSave = await AutoSave.saveIfDue(autoSave, operations);
  autoSave = AutoSave.notifyContentsChanged(autoSave, "local-2", Date.now());

  expect(autoSave).toMatchObject({
    status: "conflict",
    pendingContents: "local-2",
    diskContents: "external",
  });
  expect(AutoSave.due(autoSave, Date.now())).toEqual({
    status: "notScheduled",
  });
});

test("conflict 中に最後確認版へ戻しても競合状態を維持する", async () => {
  vi.useFakeTimers();

  const operations: AutoSaveOperations = {
    writeFile: async (request) => ({
      type: "err",
      error: {
        kind: "conflict",
        path: request.path,
        diskContents: "external",
      },
    }),

    now: () => Date.now(),
  };
  let autoSave = AutoSave.create("/documents/order.dmodel", "baseline");

  autoSave = AutoSave.notifyContentsChanged(autoSave, "local", Date.now());
  await vi.advanceTimersByTimeAsync(AUTO_SAVE_DEBOUNCE_MS);
  autoSave = await AutoSave.saveIfDue(autoSave, operations);
  autoSave = AutoSave.notifyContentsChanged(autoSave, "baseline", Date.now());

  expect(autoSave).toMatchObject({
    status: "conflict",
    pendingContents: "baseline",
    diskContents: "external",
  });
});
