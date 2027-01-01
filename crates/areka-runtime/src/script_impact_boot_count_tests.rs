//! 台本が、記憶に書く起動回数の運び名を名乗っても、起動回数を書き換えられないことの檻。

use std::path::PathBuf;
use std::sync::Arc;

use areka_ghost::prop_sink::{PROP_SET_CUE_NAME, PropSetCueSink};
use areka_sylphya::store::{MemBackend, StoreBackend};
use areka_sylphya::{PersistKey, PersistScope, ScopeRoots, SylphyaInit, load_scope, spawn_sylphya};
use dola::cue::CueSink;
use log_capture_kit::{CapturedEvent, assert_ignored_warning, capture, warn_or_worse};

use super::test_support::replay;
use crate::consumer_ledger::test_support::carrier_cue;

/// 台本を呼んだスレッドの上で最後まで再生し、残った警告と誤りの記録を順に返す。
fn play(script: &str, strict: bool, sinks: Vec<Box<dyn CueSink + Send>>) -> Vec<CapturedEvent> {
    let ((), events) = capture(|| replay(script, strict, sinks));
    warn_or_worse(&events).into_iter().cloned().collect()
}

#[test]
fn a_script_cannot_rewrite_the_boot_count() {
    let store: Arc<dyn StoreBackend> = MemBackend::new();
    let roots = ScopeRoots {
        ghost: Some(PathBuf::from("/g")),
        ..ScopeRoots::default()
    };
    let parts = spawn_sylphya(SylphyaInit::new(roots.clone(), store.clone()));
    let mut sink = PropSetCueSink::new(parts.publisher.clone());
    let key = PersistKey::BootCount.to_canonical_key();
    sink.emit(carrier_cue(PROP_SET_CUE_NAME, &[&key, "5"]));

    let script = r"\![areka.prop.set,areka.boot.count,0]\e";
    let events = play(script, false, vec![Box::new(sink)]);
    parts.publisher.barrier().expect("書き手は生きている");

    let count: Vec<_> = load_scope(PersistScope::Ghost, &roots, &store)
        .into_iter()
        .filter(|(key, _)| *key == PersistKey::BootCount)
        .collect();
    assert_eq!(count, [(PersistKey::BootCount, "5".to_owned())]);
    assert_eq!(events.len(), 1, "{events:?}");
    assert_ignored_warning(&events[0], r"\![areka.prop.set,areka.boot.count,0]");

    parts.publisher.close();
    parts.handle.join().expect("書き手は閉じる");
}
