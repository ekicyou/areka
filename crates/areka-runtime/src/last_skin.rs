//! 差し替えたシェル・バルーンを、最後に使った物の記憶へ投函する。

use areka_sylphya::{PersistKey, PersistScope, SylphyaPublisher};

/// 記録の出所（`get_log` の種別がこの名前で決まる）。
const LOG_TARGET: &str = "areka_session::boot_resolve";

/// シェルの差し替えの完了: Ghost スコープへ `LastShell` だけを投函する。
/// `LastBalloon`・App スコープには触れない。投函だけで待たない。
pub fn record_last_shell(publisher: &SylphyaPublisher, folder: &str) {
    publisher.persist_put(
        PersistScope::Ghost,
        vec![(PersistKey::LastShell, folder.to_owned())],
    );
    tracing::info!(
        target: LOG_TARGET,
        event = "last_shell_recorded",
        shell = folder,
        "[boot_resolve] 最後のシェルだけを記憶へ書くように頼みました"
    );
}

/// バルーンの差し替えの完了: Ghost スコープへ `LastBalloon` だけを投函する。
/// 3 つを書く `LastUsed::record` を通さないのは、入れた直後の `remember_balloon` の記憶を
/// 上書きしないため。`LastShell`・App スコープには触れない。
pub fn record_last_balloon(publisher: &SylphyaPublisher, folder: &str) {
    publisher.persist_put(
        PersistScope::Ghost,
        vec![(PersistKey::LastBalloon, folder.to_owned())],
    );
    tracing::info!(
        target: LOG_TARGET,
        event = "last_balloon_recorded",
        balloon = folder,
        "[boot_resolve] 最後のバルーンだけを記憶へ書くように頼みました"
    );
}
