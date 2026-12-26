//! `areka.prop.set`（汎用プロパティ SET キュー）の受け口。
//!
//! broadcast された全 cue のうち [`PROP_SET_CUE_NAME`] のキャリアだけを選び、カウンタ key 族に
//! 限った書込 key 統制を通して `SylphyaPublisher::persist_put`（待たない）へ落とす。
//! `areka-runtime` の `MoveCueSink`（名前で自分の分を選ぶ）と `sylphya_wiring.rs` の
//! `make_username_resource_sink`（publisher を捕まえる sink）を合わせた形。

use areka_sakura::contract::{CueCommand, CueSink, TalkCue};
use areka_sylphya::{PersistKey, PersistScope, SylphyaPublisher};
use tracing::{debug, info, warn};

/// 汎用プロパティ SET キューのコマンド名（`areka.` 接頭辞で ukadoc 正典のコマンド名と衝突しない）。
///
/// 代入だけで、増分の `areka.prop.inc` は名前だけ予約して未実装。
/// 台本の `\![areka.prop.set,…]` は読む段が落とすので、台本からは届かない。
pub const PROP_SET_CUE_NAME: &str = "areka.prop.set";

/// `areka.prop.set` キューの再生側の受け口。
///
/// [`PROP_SET_CUE_NAME`] のキャリアだけを選び、書込 key 統制（[`PersistKey::BootCount`]／
/// [`PersistKey::VanishCount`] のみ受理）を通して `SylphyaPublisher::persist_put` へ落とす。
/// 非キャリア・担当外のコマンド名・key 統制外・引数不足は、記録を残して読み飛ばす。
/// キャリアを積むのは areka の中の呼び手だけで、台本の `\![…]` からは届かない。
///
/// # 書込 key 統制
///
/// 位置 key（`WindowPos`／`BalloonOffset`）は cue 側から書けない。位置を永続へ書くのは
/// ユーザーのドラッグ 2 点だけに限る。
///
/// # Clone + Send
///
/// dispatcher が talk ごとに clone する（[`crate::sink::BootCueSink`]）。全 clone は同じ
/// アクター送信端を指す。
#[derive(Clone)]
pub struct PropSetCueSink {
    publisher: SylphyaPublisher,
}

impl PropSetCueSink {
    /// sylphya publisher（`boot` が保持する送信端）から sink を構築する。
    pub fn new(publisher: SylphyaPublisher) -> Self {
        Self { publisher }
    }
}

/// broadcast では担当外の cue（`Text`／`Emote`／他のコマンド名のキャリア）も届くので、
/// 名前で選び、[`PROP_SET_CUE_NAME`] 以外は記録を残して読み飛ばす。
impl CueSink for PropSetCueSink {
    fn emit(&mut self, cue: TalkCue) {
        // `Custom` で params が非正準のときは宛名で重さを分ける。自分宛の壊れ物は warn、
        // 他人宛・未知名は担当外なので debug。
        let Some((name, tokens)) = cue.command.as_command_carrier() else {
            match &cue.command {
                CueCommand::Custom { command, .. } if command == PROP_SET_CUE_NAME => warn!(
                    command = ?cue.command,
                    "PropSetCueSink: 自分宛（{PROP_SET_CUE_NAME}）の非正準 Custom params を良性スキップ"
                ),
                CueCommand::Custom { .. } => debug!(
                    command = ?cue.command,
                    "PropSetCueSink: 他人宛/未知名の非正準 Custom params を良性スキップ（担当外）"
                ),
                _ => debug!(
                    command = ?cue.command,
                    "PropSetCueSink: 非キャリア cue を良性スキップ（担当外・R6.2）"
                ),
            }
            return;
        };

        if name != PROP_SET_CUE_NAME {
            debug!(
                name,
                "PropSetCueSink: 担当外コマンド名を良性スキップ（名前自己選別）"
            );
            return;
        }

        if tokens.len() < 2 {
            warn!(
                token_count = tokens.len(),
                "PropSetCueSink: 引数不足（[key, 値] を要する）のため {PROP_SET_CUE_NAME} をスキップ"
            );
            return;
        }
        let key_token = tokens[0];
        let value = tokens[1];

        // カウンタ key 族だけ受理する。位置 key・未知 key は書かせない。
        let key = if key_token == PersistKey::BootCount.to_canonical_key() {
            PersistKey::BootCount
        } else if key_token == PersistKey::VanishCount.to_canonical_key() {
            PersistKey::VanishCount
        } else {
            warn!(
                key = key_token,
                "PropSetCueSink: カウンタ key 族外（位置 key／未知 key）は cue 側から書けない——warn スキップ（1.9 単一ライター規律）"
            );
            return;
        };

        // 再生を止めないよう、Ghost スコープへ待たずに書く。
        self.publisher
            .persist_put(PersistScope::Ghost, vec![(key, value.to_string())]);
        info!(key = key_token, value, "prop_set_cue applied");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use areka_sakura::contract::{ActorKey, CueCommand, CueSink, TalkCue};
    use areka_sylphya::store::{MemBackend, StoreBackend};
    use areka_sylphya::{
        PersistKey, PersistScope, ScopeRoots, SylphyaInit, load_scope, spawn_sylphya,
    };
    use dola::{TimePoint, TimeSpan};
    use std::path::PathBuf;
    use std::sync::Arc;

    use dola::cue::test_support::carrier_cue;

    /// ghost root 付きの共有の偽の置き場の sylphya（書込を同じ置き場の口で観測する）。
    fn spawn_with_shared_io() -> (
        areka_sylphya::SylphyaParts,
        ScopeRoots,
        Arc<dyn StoreBackend>,
    ) {
        let shared: Arc<dyn StoreBackend> = MemBackend::new();
        let roots = ScopeRoots {
            ghost: Some(PathBuf::from("/g")),
            ..ScopeRoots::default()
        };
        let parts = spawn_sylphya(SylphyaInit::new(roots.clone(), shared.clone()));
        (parts, roots, shared)
    }

    /// カウンタ key（`areka.boot.count`,"1"）は Ghost スコープへ書かれ、`load_scope` が `BootCount="1"` を観測する。
    #[test]
    fn boot_count_carrier_is_persisted() {
        let (parts, roots, shared) = spawn_with_shared_io();
        let mut sink = PropSetCueSink::new(parts.publisher.clone());

        sink.emit(carrier_cue(
            "0",
            PROP_SET_CUE_NAME,
            &["areka.boot.count", "1"],
        ));
        parts
            .publisher
            .barrier()
            .expect("barrier while actor alive");

        let loaded = load_scope(PersistScope::Ghost, &roots, &shared);
        assert!(
            loaded.contains(&(PersistKey::BootCount, "1".into())),
            "areka.prop.set + areka.boot.count は BootCount=\"1\" として永続される: {loaded:?}"
        );

        parts.publisher.close();
        parts.handle.join().expect("clean close joins");
    }

    /// `areka.vanish.count` もカウンタ key 族として受理される。
    #[test]
    fn vanish_count_carrier_is_persisted() {
        let (parts, roots, shared) = spawn_with_shared_io();
        let mut sink = PropSetCueSink::new(parts.publisher.clone());

        sink.emit(carrier_cue(
            "0",
            PROP_SET_CUE_NAME,
            &["areka.vanish.count", "7"],
        ));
        parts.publisher.barrier().expect("barrier");

        let loaded = load_scope(PersistScope::Ghost, &roots, &shared);
        assert!(
            loaded.contains(&(PersistKey::VanishCount, "7".into())),
            "areka.vanish.count はカウンタ key 族ゆえ受理される: {loaded:?}"
        );

        parts.publisher.close();
        parts.handle.join().expect("clean close joins");
    }

    /// 位置 key（`areka.window.scope.x`）は拒否し、何も書かない。
    #[test]
    fn window_pos_key_is_rejected_no_write() {
        let (parts, roots, shared) = spawn_with_shared_io();
        let mut sink = PropSetCueSink::new(parts.publisher.clone());

        // 2 トークンなので引数不足は通り、key 統制で弾かれる。
        let pos_key = PersistKey::WindowPos {
            scope: 0,
            axis: areka_sylphya::Axis::X,
        }
        .to_canonical_key();
        sink.emit(carrier_cue("0", PROP_SET_CUE_NAME, &[&pos_key, "123"]));
        parts.publisher.barrier().expect("barrier");

        let loaded = load_scope(PersistScope::Ghost, &roots, &shared);
        assert!(
            loaded.is_empty(),
            "位置 key は cue 側から書けない（何も永続されない）: {loaded:?}"
        );

        parts.publisher.close();
        parts.handle.join().expect("clean close joins");
    }

    /// 担当外のコマンド名（`move`/`bind`/未知名）は何も書かない。
    #[test]
    fn foreign_command_name_is_skipped_no_write() {
        for name in ["move", "bind", "unknownfoo"] {
            let (parts, roots, shared) = spawn_with_shared_io();
            let mut sink = PropSetCueSink::new(parts.publisher.clone());

            sink.emit(carrier_cue("0", name, &["areka.boot.count", "1"]));
            parts.publisher.barrier().expect("barrier");

            let loaded = load_scope(PersistScope::Ghost, &roots, &shared);
            assert!(
                loaded.is_empty(),
                "担当外名 {name} は良性スキップ（何も書かない）: {loaded:?}"
            );

            parts.publisher.close();
            parts.handle.join().expect("clean close joins");
        }
    }

    /// 引数不足（tokens < 2）は何も書かない。
    #[test]
    fn insufficient_args_is_skipped_no_write() {
        let (parts, roots, shared) = spawn_with_shared_io();
        let mut sink = PropSetCueSink::new(parts.publisher.clone());

        sink.emit(carrier_cue("0", PROP_SET_CUE_NAME, &["areka.boot.count"]));
        parts.publisher.barrier().expect("barrier");

        let loaded = load_scope(PersistScope::Ghost, &roots, &shared);
        assert!(
            loaded.is_empty(),
            "引数不足（<2 トークン）は何も書かない: {loaded:?}"
        );

        parts.publisher.close();
        parts.handle.join().expect("clean close joins");
    }

    /// 非キャリア cue（`Text` 等）も何も書かない。
    #[test]
    fn non_carrier_cue_is_skipped_no_write() {
        let (parts, roots, shared) = spawn_with_shared_io();
        let mut sink = PropSetCueSink::new(parts.publisher.clone());

        sink.emit(TalkCue::scheduled(
            TimePoint::ZERO,
            TimeSpan::ZERO,
            ActorKey::from("0"),
            CueCommand::Text("こんにちは".into()),
            TimeSpan::ZERO,
        ));
        parts.publisher.barrier().expect("barrier");

        let loaded = load_scope(PersistScope::Ghost, &roots, &shared);
        assert!(loaded.is_empty(), "非キャリアは何も書かない: {loaded:?}");

        parts.publisher.close();
        parts.handle.join().expect("clean close joins");
    }

    /// `PropSetCueSink` が `BootCueSink` の境界を満たす（`Vec<Box<dyn BootCueSink>>` へ登録できる）。
    #[test]
    fn satisfies_boot_sink_bounds() {
        fn require_boot_sink<T: crate::sink::BootCueSink>() {}
        require_boot_sink::<PropSetCueSink>();
    }
}
