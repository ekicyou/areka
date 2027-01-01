//! 片側（ゴースト側かシェル側）の `descript.txt` から MAKOTO の宣言を読む。

use std::io::ErrorKind;
use std::path::Path;

use crate::charset::{DefaultEncoding, decode};
use crate::kv::parse_kv_lowercased;

use super::resolve_shell::points_outside;

/// 片側（ghost/master か シェルのフォルダ）の descript.txt の宣言。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MakotoDecl {
    /// 書かれた順の DLL の名前。空は「書かれていない」。
    pub files: Vec<String>,
    /// `charset` の生の値。
    pub charset: Option<String>,
}

/// `side_dir/descript.txt` の `makoto` と `charset` を読む。失敗しない。
pub fn read_makoto_decl(side_dir: &Path, default_encoding: DefaultEncoding) -> MakotoDecl {
    let bytes = match std::fs::read(side_dir.join("descript.txt")) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == ErrorKind::NotFound => return MakotoDecl::default(),
        Err(e) => {
            tracing::warn!(
                event = "makoto_descript_unreadable",
                dir = %side_dir.display(),
                error = %e,
                "descript.txt を読めない: MAKOTO の宣言は無いものとする"
            );
            return MakotoDecl::default();
        }
    };
    let mut map = parse_kv_lowercased(&decode(&bytes, default_encoding));
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_ghost.html#makoto_2c_30d5_30a1_30a4_30eb_540d:1
    let files = map.get("makoto").map_or_else(Vec::new, |v| split_names(v));
    for dll in files.iter().filter(|dll| points_outside(dll)) {
        tracing::warn!(
            event = "makoto_path_outside",
            dir = %side_dir.display(),
            dll = %dll,
            "makoto の値がフォルダの外を指す: そのまま使う"
        );
    }
    MakotoDecl {
        files,
        charset: map.remove("charset"),
    }
}

/// `[a,b]` の形だけを分ける。それ以外は全体が 1 つの名前。
fn split_names(value: &str) -> Vec<String> {
    match value.strip_prefix('[').and_then(|v| v.strip_suffix(']')) {
        Some(inner) => inner
            .split(',')
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .map(str::to_owned)
            .collect(),
        None => vec![value.to_owned()],
    }
}
