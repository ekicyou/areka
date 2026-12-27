//! シェルのフォルダの alias.txt を読み、記録し、シェルの別名の先頭へ混ぜる。

use std::path::Path;

use areka_parsers::charset::{DefaultEncoding, decode};
use areka_parsers::shell::{AliasFile, Shell, parse_alias_file};

use crate::load_records::LoadRecords;

pub(crate) const ALIAS_TXT: &str = "alias.txt";

/// シェルのフォルダの alias.txt の別名を shell の先頭へ混ぜて返す。無い・開けないときは shell のまま。
pub(super) fn merge_shell_alias_file(
    shell_dir: &Path,
    mut shell: Shell,
    records: LoadRecords,
) -> Shell {
    let path = shell_dir.join(ALIAS_TXT);
    let bytes = match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return shell,
        Err(error) => {
            if records.emits() {
                tracing::warn!(
                    target: "areka_emo_present::shell_target",
                    path = %path.display(),
                    error = %error,
                    "shell: alias.txt が読めないので surfaces.txt の別名だけで続ける"
                );
            }
            return shell;
        }
    };
    let AliasFile { aliases, issues } = parse_alias_file(&decode(&bytes, DefaultEncoding::Ansi));
    if records.emits() {
        for issue in &issues {
            let message = issue.message_in(ALIAS_TXT);
            if issue.severity() == tracing::Level::ERROR {
                tracing::error!(target: "areka_emo_present::shell_target", path = %path.display(), "{message}");
            } else {
                tracing::warn!(target: "areka_emo_present::shell_target", path = %path.display(), "{message}");
            }
        }
    }
    shell.prepend_aliases(aliases);
    shell
}

#[cfg(test)]
#[path = "shell_target_alias_file_tests.rs"]
mod tests;
