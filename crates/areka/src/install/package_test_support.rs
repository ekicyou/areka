//! パッケージの書庫を組むテストの道具。

use sample_ghost_kit::{NarBuilder, install_txt};

/// 組むパッケージの `name`。
pub(in crate::install) const PACKAGE_NAME: &str = "つめあわせ";

/// 最上位の `install.txt` だけのパッケージ（`extra` で行を足す）。
pub(in crate::install) fn package_nar(extra: &[&str]) -> NarBuilder {
    let name = format!("name,{PACKAGE_NAME}");
    let mut lines = vec!["charset,UTF-8", "type,package", name.as_str()];
    lines.extend_from_slice(extra);
    NarBuilder::new()
        .file("install.txt", &install_txt(&lines))
        .done()
}

/// `folder` の下に、`install.txt` の行が `lines` の中身を足す。
pub(in crate::install) fn with_content(
    nar: NarBuilder,
    folder: &str,
    lines: &[&str],
) -> NarBuilder {
    let mut all = vec!["charset,UTF-8"];
    all.extend_from_slice(lines);
    nar.file(format!("{folder}/install.txt"), &install_txt(&all))
        .done()
}

/// `directory` へ入るゴーストの中身を足す（`name` も `directory`）。
pub(in crate::install) fn with_ghost(nar: NarBuilder, folder: &str, directory: &str) -> NarBuilder {
    with_content(
        nar,
        folder,
        &[
            "type,ghost",
            &format!("name,{directory}"),
            &format!("directory,{directory}"),
        ],
    )
    .file(
        format!("{folder}/ghost/master/descript.txt"),
        format!("charset,UTF-8\r\nname,{directory}\r\n").as_bytes(),
    )
    .done()
}

/// `directory` へ入るバルーンの中身を足す（`name` も `directory`）。
pub(in crate::install) fn with_balloon(
    nar: NarBuilder,
    folder: &str,
    directory: &str,
) -> NarBuilder {
    with_content(
        nar,
        folder,
        &[
            "type,balloon",
            &format!("name,{directory}"),
            &format!("directory,{directory}"),
        ],
    )
    .file(
        format!("{folder}/descript.txt"),
        format!("charset,UTF-8\r\nname,{directory}\r\n").as_bytes(),
    )
    .done()
}

/// `accept` 付きのシェルの中身を足す（`name` は `きがえ`）。
pub(in crate::install) fn with_shell(nar: NarBuilder, folder: &str, accept: &str) -> NarBuilder {
    with_content(
        nar,
        folder,
        &[
            "type,shell",
            "name,きがえ",
            "directory,dress",
            &format!("accept,{accept}"),
        ],
    )
    .file(
        format!("{folder}/descript.txt"),
        b"charset,UTF-8\r\nname,Dress\r\n",
    )
    .done()
}
