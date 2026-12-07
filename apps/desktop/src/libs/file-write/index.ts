import { invoke } from "@tauri-apps/api/core";

import type { FileWriteError, FileWriteResult } from "@/types/file-write";

export type { FileWriteError, FileWriteResult };

/** 既存文書への書き込み要求。 */
export type FileWriteRequest = Readonly<{
  path: string;
  contents: string;
  expectedContents?: string;
}>;

/**
 * ファイル書き込みの例外を失敗結果へ変換する。
 *
 * @param writeFile 対象パスへ内容を書く操作。
 * @param target 書き込み先パスと内容。
 * @returns 成功または書き込み失敗。
 */
export const writeFileAsResult = async (
  writeFile: (path: string, contents: string) => Promise<FileWriteResult>,
  target: Readonly<{ path: string; contents: string }>,
): Promise<FileWriteResult> => {
  try {
    return await writeFile(target.path, target.contents);
  } catch (caught) {
    return {
      type: "err",
      error: {
        kind: "writeFailed",
        path: target.path,
        message: writeFailureMessage(caught),
      },
    };
  }
};

/**
 * 比較付き書き込みの例外を失敗結果へ変換する。
 *
 * @param writeFile 期待するディスク版つきで対象パスへ書く操作。
 * @param target 書き込み先パス・内容・期待するディスク版。
 * @returns 成功、競合、または書き込み失敗。
 */
export const writeFileRequestAsResult = async (
  writeFile: (
    path: string,
    contents: string,
    expectedContents: string | undefined,
  ) => Promise<FileWriteResult>,
  target: Readonly<{
    path: string;
    contents: string;
    expectedContents: string | undefined;
  }>,
): Promise<FileWriteResult> => {
  try {
    return await writeFile(
      target.path,
      target.contents,
      target.expectedContents,
    );
  } catch (caught) {
    return {
      type: "err",
      error: {
        kind: "writeFailed",
        path: target.path,
        message: writeFailureMessage(caught),
      },
    };
  }
};

/**
 * 新規 .dmodel 作成専用の IPC。既存パスの置換はバックエンドで拒否する。
 * @param target 保存先と確認済みの生成全文。
 * @returns 作成成功または例外を含む書き込み失敗。
 */
export const createDmodelFile = (
  target: Readonly<{ path: string; contents: string }>,
): Promise<FileWriteResult> =>
  writeFileAsResult(
    (path, contents) =>
      invoke<FileWriteResult>("create_dmodel_file", { path, contents }),
    target,
  );

/**
 * 書き込み例外から失敗メッセージを取り出す。
 *
 * @param caught 捕捉した例外。
 * @returns 表示用の失敗メッセージ。
 */
const writeFailureMessage = (caught: unknown): string => {
  if (caught instanceof Error) {
    return caught.message;
  }

  return String(caught);
};

/**
 * 文書を排他的に新規作成する。既存パスは上書きしない。
 * @param path 新規保存先。
 * @param contents 作成する文書の全文。
 * @returns 作成成功または書き込み失敗。
 */
export const createFile = (
  path: string,
  contents: string,
): Promise<FileWriteResult> =>
  writeFileAsResult(
    (targetPath, text) =>
      invoke<FileWriteResult>("create_file", {
        path: targetPath,
        contents: text,
      }),
    { path, contents },
  );

/**
 * 既存文書へ内容をアトミックに書き込む。
 * `expectedContents` があるときはディスク版が一致する場合だけ書き、異なれば競合を返す。
 * 省略時は利用者の明示的な上書きとして比較せずに書く。
 *
 * @param request 保存先・内容・任意の期待ディスク版。
 * @returns 書き込み成功、競合、または失敗。
 */
export const writeFile = (
  request: FileWriteRequest,
): Promise<FileWriteResult> =>
  writeFileRequestAsResult(
    (targetPath, text, expectedContents) =>
      invoke<FileWriteResult>("write_file", {
        path: targetPath,
        contents: text,
        expectedContents: expectedContents ?? null,
      }),
    {
      path: request.path,
      contents: request.contents,
      expectedContents: request.expectedContents,
    },
  );
