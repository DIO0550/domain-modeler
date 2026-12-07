import { expect, test } from "vitest";
import { writeFileRequestAsResult } from "../index";

test("比較付き書き込みの成功結果をそのまま返す", async () => {
  const result = await writeFileRequestAsResult(
    async () => ({ type: "ok" }),
    {
      path: "/documents/order.dmodel",
      contents: "local",
      expectedContents: "baseline",
    },
  );

  expect(result).toEqual({ type: "ok" });
});

test("比較付き書き込みの競合結果をそのまま返す", async () => {
  const error = {
    kind: "conflict",
    path: "/documents/order.dmodel",
    diskContents: "external",
  } as const;

  const result = await writeFileRequestAsResult(
    async () => ({ type: "err", error }),
    {
      path: "/documents/order.dmodel",
      contents: "local",
      expectedContents: "baseline",
    },
  );

  expect(result).toEqual({ type: "err", error });
});

test("比較付き書き込みの例外は writeFailed へ変換する", async () => {
  const result = await writeFileRequestAsResult(
    async () => {
      throw new Error("disk full");
    },
    {
      path: "/documents/order.dmodel",
      contents: "local",
      expectedContents: "baseline",
    },
  );

  expect(result).toEqual({
    type: "err",
    error: {
      kind: "writeFailed",
      path: "/documents/order.dmodel",
      message: "disk full",
    },
  });
});
