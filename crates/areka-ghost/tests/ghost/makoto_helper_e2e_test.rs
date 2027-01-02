//! 本物の 32 ビットの補助のプロセスと試験用の MAKOTO の DLL で、読み込みから変換、終了までを通す e2e。

use std::sync::Arc;
use std::time::{Duration, Instant};

use areka_ghost::{MakotoHost, MakotoLimits, MakotoSide};
use areka_kanade::{CloseReason, WaitBudget};
use areka_parsers::charset::{DefaultEncoding, decode};
use log_capture_kit::{CapturedEvent, capture, events_named, level_count};
use tracing::Level;

use crate::common::{run_bounded, run_bounded_shutdown};
use crate::makoto_fixture::{AMPLE, BootedGhost, MakotoGhost, i686_makoto_dll};
use crate::shiori4_fixture::{host_v4_dll, i686_v4_dll};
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

/// DLL を外した記録がちょうど 1 件の `error` で、終わらせる手も働いたことを確かめ、`reason` を返す。
fn only_error_reason(events: &[CapturedEvent]) -> Option<&str> {
    assert_eq!(level_count(events, Level::ERROR), 1, "{events:?}");
    assert!(events_named(events, "makoto_kill_failed").is_empty());
    let disabled = events_named(events, "makoto_dll_disabled");
    assert_eq!(disabled.len(), 1, "{events:?}");
    disabled[0].field_str("reason")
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

#[test]
fn makoto_dll_that_never_replies_is_given_up_at_the_limit_and_not_called_again() {
    let request_timeout = Duration::from_millis(500);
    let ghost = MakotoGhost::new("makoto-e2e-hang", "");
    ghost.place(
        MakotoSide::Ghost,
        &i686_makoto_dll(),
        "makoto.dll",
        "hang=request\n",
    );

    let (_chain, events) = capture(|| {
        let started = Instant::now();
        let booted = ghost.boot(
            r"\0hello\e",
            MakotoLimits {
                request_timeout,
                ..AMPLE
            },
        );
        assert_eq!(booted.next_script(), r"\0hello\e");
        let waited = started.elapsed();
        // 上の端は、既定の 60 秒と見分けるためだけに置く。
        assert!(
            (request_timeout..Duration::from_secs(30)).contains(&waited),
            "{waited:?}"
        );

        wait_for_no_helper(&ghost);
        assert_eq!(booted.runtime.makoto().translate("次", "OnTest"), "次");
        shut_down(booted)
    });

    assert_eq!(only_error_reason(&events), Some("timeout"));
}

#[test]
fn makoto_reply_is_used_when_the_reply_wait_has_no_limit() {
    let ghost = MakotoGhost::new("makoto-e2e-no-limit", "");
    ghost.place(
        MakotoSide::Ghost,
        &i686_makoto_dll(),
        "makoto.dll",
        "append=G\n",
    );

    let booted = ghost.boot(
        r"\0hello\e",
        MakotoLimits {
            request_timeout: Duration::MAX,
            ..AMPLE
        },
    );
    assert_eq!(booted.next_script(), r"\0hello\eG");
    shut_down(booted);
    wait_for_no_helper(&ghost);
}

#[test]
fn makoto_reply_wait_is_cut_by_a_bounded_shutdown_and_leaves_no_helper() {
    const REQUEST_MARK: &str = "asked.txt";
    let ghost = MakotoGhost::new("makoto-e2e-cut", "");
    ghost.place(
        MakotoSide::Ghost,
        &i686_makoto_dll(),
        "makoto.dll",
        &format!("hang=request\nrequest_mark={REQUEST_MARK}\n"),
    );

    let (_, events) = capture(|| {
        let booted = ghost.boot(
            r"\0hello\e",
            MakotoLimits {
                // 往復が上限で終わると、補助のプロセスを終わらせ損ねても残らない。
                request_timeout: Duration::from_secs(3600),
                teardown_grace: Duration::from_millis(200),
                ..AMPLE
            },
        );
        let mark = ghost.dir(MakotoSide::Ghost).join(REQUEST_MARK);
        wait_until("DLL が要求を受けて止まる", || mark.exists());

        let chain = Arc::clone(booted.runtime.makoto());
        let (result, shiori_cut) = run_bounded("makoto bounded shutdown", BOUND, move || {
            booted.runtime.shutdown_within(
                CloseReason::System,
                WaitBudget {
                    started: Instant::now(),
                    limit: BOUND,
                },
            )
        });
        assert!(result.is_ok(), "{result:?}");
        assert_eq!(shiori_cut, None);
        chain.wait_unloaded(Instant::now() + Duration::from_secs(10));
    });

    let cuts = events_named(&events, "makoto_wait_cut");
    assert_eq!(cuts.len(), 1, "{events:?}");
    assert_eq!(cuts[0].field_str("stage"), Some("request"));
    for unexpected in ["makoto_unload_cut", "makoto_kill_failed"] {
        assert!(events_named(&events, unexpected).is_empty(), "{unexpected}");
    }
    assert_eq!(level_count(&events, Level::ERROR), 0, "{events:?}");
    wait_for_no_helper(&ghost);
}

#[test]
fn makoto_helper_that_ends_during_a_request_is_dropped_with_one_error() {
    let ghost = MakotoGhost::new("makoto-e2e-exit", "");
    ghost.place(
        MakotoSide::Ghost,
        &i686_makoto_dll(),
        "makoto.dll",
        "exit=request\n",
    );

    let (_chain, events) = capture(|| {
        let booted = ghost.boot(r"\0hello\e", AMPLE);
        assert_eq!(booted.next_script(), r"\0hello\e");
        wait_for_no_helper(&ghost);
        assert_eq!(booted.runtime.makoto().translate("次", "OnTest"), "次");
        shut_down(booted)
    });

    assert_eq!(only_error_reason(&events), Some("exited"));
}

/// 先の DLL は、自分の居るプロセスを終わらせる。後の DLL もこのテストも動き続ければ、どれも別のプロセスに居る。
#[test]
fn makoto_dlls_of_one_ghost_live_in_separate_helper_processes() {
    let ghost = MakotoGhost::new("makoto-e2e-apart", "makoto,[ends.dll,stays.dll]\n");
    for (name, settings) in [("ends.dll", "exit=request\n"), ("stays.dll", "append=S\n")] {
        ghost.place(MakotoSide::Ghost, &i686_makoto_dll(), name, settings);
    }

    let (_chain, events) = capture(|| {
        let booted = ghost.boot(r"\0hello\e", AMPLE);
        assert_eq!(booted.next_script(), r"\0hello\eS");
        assert!(ghost.helper_is_running(), "stays.dll is in a helper");
        shut_down(booted)
    });

    assert_eq!(only_error_reason(&events), Some("exited"));
    wait_for_no_helper(&ghost);
}

#[test]
fn makoto_dlls_that_cannot_load_are_skipped_and_the_rest_of_the_chain_translates() {
    let ghost = MakotoGhost::new(
        "makoto-e2e-load",
        "makoto,[refused.dll,shiori_v4.dll,good.dll,64bit.dll,missing.dll]\n",
    );
    for (built, name, settings) in [
        (i686_makoto_dll(), "refused.dll", "load=fail\n"),
        (i686_v4_dll(), "shiori_v4.dll", ""),
        (host_v4_dll(), "64bit.dll", ""),
        (i686_makoto_dll(), "good.dll", "append=G\n"),
    ] {
        ghost.place(MakotoSide::Ghost, &built, name, settings);
    }

    let (_chain, events) = capture(|| {
        let booted = ghost.boot(r"\0hello\e", AMPLE);
        assert_eq!(booted.next_script(), r"\0hello\eG");
        shut_down(booted)
    });

    let mut failed: Vec<_> = events_named(&events, "makoto_load_failed")
        .iter()
        .map(|e| (e.field_str("dll").unwrap(), e.field_str("stage").unwrap()))
        .collect();
    failed.sort_unstable();
    assert_eq!(
        failed,
        [
            ("64bit.dll", "not_32bit"),
            ("missing.dll", "file_missing"),
            ("refused.dll", "load_refused"),
            ("shiori_v4.dll", "not_legacy_entry"),
        ]
    );
    assert_eq!(level_count(&events, Level::ERROR), 4, "{events:?}");
    wait_for_no_helper(&ghost);
}
