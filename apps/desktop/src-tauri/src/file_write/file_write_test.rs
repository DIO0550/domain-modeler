use std::fs;

use super::{write_utf8_file, FileWriteResult};
use crate::temp_workspace::TempWorkspace;

#[cfg(unix)]
use crate::temp_workspace::RestoredPermissions;

#[test]
fn 両文書を排他的に作成し競合先の内容を維持する() {
    for name in ["note.dmodel", "board.dcanvas"] {
        let workspace = TempWorkspace::create();
        let path = workspace.path(name);
        let path_str = path.to_str().unwrap();

        assert_eq!(
            super::create_utf8_file(path_str, "first"),
            FileWriteResult::Ok
        );
        assert!(matches!(
            super::create_utf8_file(path_str, "second"),
            FileWriteResult::Err { .. }
        ));
        assert_eq!(fs::read_to_string(&path).unwrap(), "first");
        assert_eq!(workspace.entry_names(), [name]);
    }
}

#[cfg(unix)]
#[test]
fn 長い有効なファイル名でも新規作成できる() {
    let workspace = TempWorkspace::create();
    let path = workspace.path(&format!("{}.dcanvas", "a".repeat(220)));
    let path_str = path.to_str().unwrap();

    assert_eq!(
        super::create_utf8_file(path_str, "canvas"),
        FileWriteResult::Ok
    );
    assert_eq!(fs::read_to_string(path).unwrap(), "canvas");
}

#[test]
fn 排他的作成は既存ファイルを上書きしない() {
    let workspace = TempWorkspace::create();
    let target = workspace.path("draft.dmodel");

    fs::write(&target, "existing").unwrap();

    assert!(matches!(
        super::create_utf8_file(target.to_str().unwrap(), "replacement"),
        FileWriteResult::Err { .. }
    ));
    assert_eq!(fs::read_to_string(target).unwrap(), "existing");
}

#[test]
fn 完成した一時ファイルだけを新規パスへ公開する() {
    use std::io::Write;

    let workspace = TempWorkspace::create();
    let target = workspace.path("draft.dmodel");
    let (temp_path, mut temp_file) = super::create_temp_file(&target).unwrap();

    temp_file.write_all(b"complete").unwrap();
    temp_file.sync_all().unwrap();

    assert!(!target.exists());

    super::publish_new_file(&temp_file, &temp_path, &target).unwrap();
    drop(temp_file);

    assert_eq!(fs::read_to_string(target).unwrap(), "complete");
}

#[test]
fn hard_link非対応時も上書きなしrenameで完成済みファイルを公開する() {
    use std::io::Write;

    let workspace = TempWorkspace::create();
    let target = workspace.path("設計 図.dcanvas");
    let (temp_path, mut temp_file) = super::create_temp_file(&target).unwrap();

    temp_file.write_all(b"complete").unwrap();
    temp_file.sync_all().unwrap();

    let unsupported = std::io::Error::new(std::io::ErrorKind::Unsupported, "no links");

    super::publish_open_file(&temp_file, Err(unsupported), &temp_path, &target).unwrap();
    drop(temp_file);

    assert_eq!(fs::read_to_string(target).unwrap(), "complete");
    assert!(!temp_path.exists());
}

#[test]
fn renameへのフォールバックでも既存ファイルは上書きしない() {
    use std::io::Write;

    let workspace = TempWorkspace::create();
    let target = workspace.path("existing.dcanvas");

    fs::write(&target, "original").unwrap();

    let (temp_path, mut temp_file) = super::create_temp_file(&target).unwrap();

    temp_file.write_all(b"replacement").unwrap();
    temp_file.sync_all().unwrap();

    let unsupported = std::io::Error::new(std::io::ErrorKind::Unsupported, "no links");

    assert!(super::publish_open_file(&temp_file, Err(unsupported), &temp_path, &target).is_err());
    assert_eq!(fs::read_to_string(target).unwrap(), "original");
    assert_eq!(fs::read_to_string(temp_path).unwrap(), "replacement");
}

#[cfg(unix)]
#[test]
fn 新規作成は壊れたシンボリックリンクも置換しない() {
    let workspace = TempWorkspace::create();
    let missing = workspace.path("missing.dcanvas");
    let link = workspace.path("link.dcanvas");

    std::os::unix::fs::symlink(&missing, &link).unwrap();

    assert!(matches!(
        super::create_utf8_file(link.to_str().unwrap(), "new"),
        FileWriteResult::Err { .. }
    ));
    assert!(link.is_symlink());
    assert!(!missing.exists());
    assert_eq!(workspace.entry_names(), ["link.dcanvas"]);
}

#[test]
fn 新規ファイルへ書くと内容が残る() {
    let workspace = TempWorkspace::create();
    let path = workspace.path("note.dmodel");
    let path_str = path.to_str().expect("path is utf-8");

    let result = write_utf8_file(path_str, "data 注文 = string\n", None);

    assert_eq!(result, FileWriteResult::Ok);
    assert_eq!(
        fs::read_to_string(&path).expect("written file should be readable"),
        "data 注文 = string\n"
    );
}

#[test]
fn 正常に書き込むと一時ファイルを残さない() {
    let workspace = TempWorkspace::create();
    let path = workspace.path("note.dmodel");
    let path_str = path.to_str().expect("path is utf-8");

    write_utf8_file(path_str, "data 注文 = string\n", None);

    assert_eq!(workspace.entry_names(), ["note.dmodel"]);
}

#[test]
fn 同じ対象の一時ファイルを連続確保しても別の排他的な名前になる() {
    let workspace = TempWorkspace::create();
    let target = workspace.path("note.dmodel");
    let (first_path, first_file) = super::create_temp_file(&target).unwrap();
    let (second_path, second_file) = super::create_temp_file(&target).unwrap();

    assert_ne!(first_path, second_path);

    drop((first_file, second_file));
    fs::remove_file(first_path).unwrap();
    fs::remove_file(second_path).unwrap();
}

#[test]
fn 既存ファイルを上書きすると新しい内容になる() {
    let workspace = TempWorkspace::create();
    let path = workspace.path("board.dcanvas");

    fs::write(&path, "old contents\n").expect("fixture should be written");

    let path_str = path.to_str().expect("path is utf-8");

    let result = write_utf8_file(path_str, "new contents\n", None);

    assert_eq!(result, FileWriteResult::Ok);
    assert_eq!(
        fs::read_to_string(&path).expect("written file should be readable"),
        "new contents\n"
    );
}

#[test]
fn 空文字を書くと空ファイルになる() {
    let workspace = TempWorkspace::create();
    let path = workspace.path("empty.dmodel");

    fs::write(&path, "not empty").expect("fixture should be written");

    let path_str = path.to_str().expect("path is utf-8");

    let result = write_utf8_file(path_str, "", None);

    assert_eq!(result, FileWriteResult::Ok);
    assert_eq!(
        fs::read_to_string(&path).expect("written file should be readable"),
        ""
    );
}

#[test]
fn 親ディレクトリが無いと書き込み失敗が値として返る() {
    let workspace = TempWorkspace::create();
    let path = workspace.path("missing-dir").join("note.dmodel");
    let path_str = path.to_str().expect("path is utf-8");

    let json = serde_json::to_value(write_utf8_file(path_str, "data 注文 = string\n", None))
        .expect("result should serialize");

    assert_eq!(json["type"], "err");
    assert_eq!(json["error"]["kind"], "writeFailed");
    assert_eq!(json["error"]["path"], path_str);
    assert_ne!(json["error"]["message"], "");
    assert!(!path.exists());
}

#[test]
fn ディレクトリへ書くと書き込み失敗が値として返る() {
    let workspace = TempWorkspace::create();
    let path = workspace.path("note.dmodel");

    fs::create_dir(&path).expect("target directory should be created");

    let path_str = path.to_str().expect("path is utf-8");

    let json = serde_json::to_value(write_utf8_file(path_str, "nope\n", None))
        .expect("result should serialize");

    assert_eq!(json["type"], "err");
    assert_eq!(json["error"]["kind"], "writeFailed");
    assert_eq!(json["error"]["path"], path_str);
    assert_ne!(json["error"]["message"], "");
    assert!(path.is_dir());
}

#[test]
fn ディレクトリへの書き込み失敗後に一時ファイルを残さない() {
    let workspace = TempWorkspace::create();
    let path = workspace.path("note.dmodel");

    fs::create_dir(&path).expect("target directory should be created");

    let path_str = path.to_str().expect("path is utf-8");

    let result = write_utf8_file(path_str, "nope\n", None);

    assert!(matches!(result, FileWriteResult::Err { .. }));
    assert!(path.is_dir());
    assert_eq!(workspace.entry_names(), ["note.dmodel"]);
}

#[test]
fn 書き込み失敗はjsonの値としてシリアライズされる() {
    let result = write_utf8_file("/no/such/domain-modeler-dir/note.dmodel", "x", None);

    let json = serde_json::to_value(&result).expect("result should serialize");

    assert_eq!(json["type"], "err");
    assert_eq!(json["error"]["kind"], "writeFailed");
    assert_eq!(
        json["error"]["path"],
        "/no/such/domain-modeler-dir/note.dmodel"
    );
    assert_ne!(json["error"]["message"], "");
}

#[cfg(unix)]
#[test]
fn 書き込みに失敗しても既存ファイルの内容は残る() {
    let workspace = TempWorkspace::create();
    let path = workspace.path("note.dmodel");

    fs::write(&path, "original\n").expect("fixture should be written");

    let path_str = path.to_str().expect("path is utf-8");

    let _restore = RestoredPermissions::make_dir_readonly(workspace.dir());

    let result = write_utf8_file(path_str, "new content\n", None);

    assert!(matches!(result, FileWriteResult::Err { .. }));
    assert_eq!(
        fs::read_to_string(&path).expect("existing file should remain readable"),
        "original\n"
    );
}

#[test]
fn 生成モデルは新規作成され既存ファイルには追記も上書きもしない() {
    let workspace = TempWorkspace::create();
    let path = workspace.path("generated.dmodel");
    let path_str = path.to_str().unwrap();

    assert_eq!(
        super::create_dmodel_file(path_str, "first"),
        FileWriteResult::Ok
    );
    assert!(matches!(
        super::create_dmodel_file(path_str, "second"),
        FileWriteResult::Err { .. }
    ));
    assert_eq!(fs::read_to_string(&path).unwrap(), "first");
    assert_eq!(workspace.entry_names(), ["generated.dmodel"]);
}

#[test]
fn 生成モデルはキャンバス拡張子に保存できない() {
    let workspace = TempWorkspace::create();
    let path = workspace.path("source.dcanvas");

    assert!(matches!(
        super::create_dmodel_file(path.to_str().unwrap(), "model"),
        FileWriteResult::Err { .. }
    ));
    assert!(!path.exists());
}

#[cfg(unix)]
#[test]
fn 生成モデルはシンボリックリンク先も変更しない() {
    let workspace = TempWorkspace::create();
    let original = workspace.path("original.dmodel");
    let link = workspace.path("link.dmodel");

    fs::write(&original, "original").unwrap();
    std::os::unix::fs::symlink(&original, &link).unwrap();

    assert!(matches!(
        super::create_dmodel_file(link.to_str().unwrap(), "new"),
        FileWriteResult::Err { .. }
    ));
    assert_eq!(fs::read_to_string(original).unwrap(), "original");
    assert!(link.is_symlink());
}

#[test]
fn 文書書き込みと新規作成はdcanvasとdmodel以外の拡張子を拒否する() {
    let workspace = TempWorkspace::create();
    let target = workspace.path("script.sh");
    let target_str = target.to_str().unwrap();

    assert!(matches!(
        super::create_document_file(target_str, "echo pwned"),
        FileWriteResult::Err { .. }
    ));
    assert!(!target.exists());

    fs::write(&target, "keep").unwrap();

    assert!(matches!(
        super::write_document_file(target_str, "overwrite", None),
        FileWriteResult::Err { .. }
    ));
    assert_eq!(fs::read_to_string(&target).unwrap(), "keep");
}

#[test]
fn 期待するディスク版と一致すれば上書きできる() {
    let workspace = TempWorkspace::create();
    let path = workspace.path("order.dmodel");
    let path_str = path.to_str().expect("path is utf-8");

    fs::write(&path, "baseline").expect("fixture should be written");

    let result = write_utf8_file(path_str, "local", Some("baseline"));

    assert_eq!(result, FileWriteResult::Ok);
    assert_eq!(fs::read_to_string(&path).expect("readable"), "local");
}

#[test]
fn 期待するディスク版と異なれば競合を返し内容を維持する() {
    let workspace = TempWorkspace::create();
    let path = workspace.path("order.dmodel");
    let path_str = path.to_str().expect("path is utf-8");

    fs::write(&path, "external").expect("fixture should be written");

    let json = serde_json::to_value(write_utf8_file(path_str, "local", Some("baseline")))
        .expect("result should serialize");

    assert_eq!(json["type"], "err");
    assert_eq!(json["error"]["kind"], "conflict");
    assert_eq!(json["error"]["path"], path_str);
    assert_eq!(json["error"]["diskContents"], "external");
    assert_eq!(fs::read_to_string(&path).expect("readable"), "external");
}

#[test]
fn 期待版なしの書き込みはディスク版を比較せず上書きする() {
    let workspace = TempWorkspace::create();
    let path = workspace.path("order.dmodel");
    let path_str = path.to_str().expect("path is utf-8");

    fs::write(&path, "external").expect("fixture should be written");

    let result = write_utf8_file(path_str, "local", None);

    assert_eq!(result, FileWriteResult::Ok);
    assert_eq!(fs::read_to_string(&path).expect("readable"), "local");
}

#[cfg(unix)]
#[test]
fn 上書き用の一時ファイルは所有者以外から読めない() {
    use std::os::unix::fs::PermissionsExt;

    let workspace = TempWorkspace::create();
    let target = workspace.path("shared.dmodel");

    fs::write(&target, "shared\n").expect("fixture should be written");
    set_unix_mode(&target, 0o644);

    let (temp_path, temp_file) = super::create_overwrite_temp_file(&target).unwrap();
    let mode = temp_file
        .metadata()
        .expect("temp metadata")
        .permissions()
        .mode()
        & 0o777;

    drop(temp_file);
    fs::remove_file(temp_path).unwrap();

    assert_eq!(mode, 0o600);
}

#[cfg(unix)]
#[test]
fn 所有者専用の文書を複数回上書きしても内容とモードを維持する() {
    let workspace = TempWorkspace::create();
    let path = workspace.path("secret.dmodel");
    let path_str = path.to_str().expect("path is utf-8");

    fs::write(&path, "first\n").expect("fixture should be written");
    set_unix_mode(&path, 0o600);

    let first = write_utf8_file(path_str, "second\n", None);

    assert_eq!(first, FileWriteResult::Ok);
    assert_eq!(fs::read_to_string(&path).expect("readable"), "second\n");
    assert_eq!(unix_mode(&path), 0o600);

    let second = write_utf8_file(path_str, "third\n", None);

    assert_eq!(second, FileWriteResult::Ok);
    assert_eq!(fs::read_to_string(&path).expect("readable"), "third\n");
    assert_eq!(unix_mode(&path), 0o600);
}

#[cfg(unix)]
#[test]
fn グループ読み取り可能な文書を上書きしても元のモードを維持する() {
    let workspace = TempWorkspace::create();
    let path = workspace.path("group.dmodel");
    let path_str = path.to_str().expect("path is utf-8");

    fs::write(&path, "old\n").expect("fixture should be written");
    set_unix_mode(&path, 0o640);

    let result = write_utf8_file(path_str, "new\n", None);

    assert_eq!(result, FileWriteResult::Ok);
    assert_eq!(fs::read_to_string(&path).expect("readable"), "new\n");
    assert_eq!(unix_mode(&path), 0o640);
}

#[cfg(unix)]
fn set_unix_mode(path: &std::path::Path, mode: u32) {
    use std::os::unix::fs::PermissionsExt;

    let mut permissions = fs::symlink_metadata(path)
        .expect("metadata should be readable")
        .permissions();

    permissions.set_mode(mode);
    fs::set_permissions(path, permissions).expect("mode should be set");
}

#[cfg(unix)]
fn unix_mode(path: &std::path::Path) -> u32 {
    use std::os::unix::fs::PermissionsExt;

    fs::symlink_metadata(path)
        .expect("metadata should be readable")
        .permissions()
        .mode()
        & 0o777
}
