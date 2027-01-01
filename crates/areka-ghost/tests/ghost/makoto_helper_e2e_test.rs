//! 本物の 32 ビットの補助のプロセスと試験用の MAKOTO の DLL で、読み込みから変換、終了までを通す e2e。

use std::sync::Arc;

use areka_ghost::{MakotoHost, MakotoSide};
use areka_parsers::charset::{DefaultEncoding, decode};
use log_capture_kit::{capture, events_named};

use crate::common::run_bounded_shutdown;
use crate::makoto_fixture::{AMPLE, BootedGhost, MakotoGhost, i686_makoto_dll};
use crate::spine_e2e_test::{BOUND, wait_until};

const UNLOAD_MARK: &str = "unloaded.txt";

/// ふつうに終わらせ、鎖の写しを返す。
///
/// 鎖は落とすだけでも降りる。写しを持ち続ければ、終了の手順が降ろしたことだけを見られる。
fn shut_down(booted: BootedGhost) -> Arc<MakotoHost> {
    let chain = Arc::clone(booted.runtime.makoto());
    run_bounded_shutdown("makoto shutdown", BOUND, booted.runtime);
    chain
}

fn wait_for_no_helper(ghost: &MakotoGhost) {
    wait_until("補助のプロセスが残らない", || {
        !ghost.helper_is_running()
    });
}

#[test]
fn makoto_dlls_of_both_sides_translate_the_greeting_in_order_and_unload_at_shutdown() {
    let sides = [(MakotoSide::Ghost, "G"), (MakotoSide::Shell, "S")];
    let ghost = MakotoGhost::new("makoto-e2e-both", "");
    for (side, word) in sides {
        let settings = format!("append={word}\nunload_mark={UNLOAD_MARK}\n");
        ghost.place(side, &i686_makoto_dll(), "makoto.dll", &settings);
    }

    let (_chain, events) = capture(|| {
        let booted = ghost.boot(r"\0hello\e", AMPLE);
        assert_eq!(booted.next_script(), r"\0hello\eGS");
        assert!(ghost.helper_is_running());
        for (side, _) in sides {
            assert!(!ghost.dir(side).join(UNLOAD_MARK).exists(), "{side:?}");
        }

        shut_down(booted)
    });

    for (side, _) in sides {
        let dir = ghost.dir(side);
        let received = std::fs::read(dir.join(UNLOAD_MARK)).expect("the DLL was unloaded");
        assert_eq!(
            decode(&received, DefaultEncoding::Ansi),
            format!("{}\\", dir.display())
        );
    }
    // 補助のプロセスが終了コード 0 で終わったときだけ書かれる。
    assert_eq!(events_named(&events, "makoto_unloaded").len(), 2);
    wait_for_no_helper(&ghost);
}

#[test]
fn makoto_shift_jis_reply_is_read_unspoiled_and_sets_the_charset_of_the_next_request() {
    let ghost = MakotoGhost::new("makoto-e2e-sjis", "");
    ghost.place(
        MakotoSide::Ghost,
        &i686_makoto_dll(),
        "makoto.dll",
        "append=だソ\nreply_charset=Shift_JIS\n",
    );

    let (_chain, events) = capture(|| {
        // 「表」「能」「ソ」は、Shift_JIS の 2 バイト目が `\` と同じ値になる。
        let booted = ghost.boot(r"\0性能の表\e", AMPLE);
        assert_eq!(booted.next_script(), r"\0性能の表\eだソ");

        let chain = booted.runtime.makoto();
        assert_eq!(chain.translate("次の表", "OnTest"), "次の表だソ");
        let unmappable = "Shift_JIS に無い\u{2665}";
        assert_eq!(chain.translate(unmappable, "OnTest"), unmappable);

        shut_down(booted)
    });

    let refused = events_named(&events, "makoto_unencodable");
    assert_eq!(refused.len(), 1, "{events:?}");
    assert_eq!(refused[0].field_str("charset"), Some("Shift_JIS"));
    wait_for_no_helper(&ghost);
}
