//! シェルのフォルダの alias.txt を読み、記録し、シェルの別名の先頭へ混ぜる。

use std::path::Path;

use areka_parsers::charset::{DefaultEncoding, decode};
use areka_parsers::shell::{AliasFile, LentText, Shell, SurfaceAlias, parse_alias_file};

use crate::load_records::LoadRecords;

pub(crate) const ALIAS_TXT: &str = "alias.txt";

/// シェルのフォルダの alias.txt の別名を shell の先頭へ混ぜて返し、`lent` の添字を合わせる。
/// 無い・開けないときは shell のまま。
pub(crate) fn merge_shell_alias_file(
    shell_dir: &Path,
    mut shell: Shell,
    lent: &mut LentText,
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
                    "shell: alias.txt が読めないので surfaces のファイルの別名だけで続ける"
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
    prepend_aliases(&mut shell, lent, aliases);
    shell
}

/// `aliases` を `shell` の別名の先頭へ差し込み、`lent` の別名の添字を足した数だけ進める。
pub(crate) fn prepend_aliases(shell: &mut Shell, lent: &mut LentText, aliases: Vec<SurfaceAlias>) {
    let added = aliases.len();
    shell.prepend_aliases(aliases);
    lent.aliases.iter_mut().for_each(|row| row.alias += added);
    lent.bulks.iter_mut().for_each(|row| row.alias += added);
}

#[cfg(test)]
#[path = "shell_target_alias_file_tests.rs"]
mod tests;
