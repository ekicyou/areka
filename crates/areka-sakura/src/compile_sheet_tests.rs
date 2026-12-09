use super::test_support::{assert_clear_all_prefix_and_rest, command_of, compile};
use super::*;
use crate::duration::text_playback_duration;
use areka_parsers::sakura::SurfaceArg;
use dola::time::testing::ms;
use std::time::Duration;

/// 先頭に待ち命令がある場合でもその待ち時間が 0 へ潰れず保存される。
/// min 正規化（先頭待ちを 0 へ食う旧実装）を使っていないことの固定。第一級化後は、先頭待ちが
/// `duration` 付き Wait cue（`start_time=0`）として台本に残り、後続 Text はその分だけ遅れる。
#[test]
fn leading_wait_is_preserved_not_collapsed() {
    let compiled = compile(&[
        Instruction::Wait(Duration::from_millis(450)),
        Instruction::Text("hi".into()),
    ]);
    let cues = assert_clear_all_prefix_and_rest(compiled.sheet.cues());
    assert_eq!(cues.len(), 2, "内容は先頭 Wait と Text の 2 件");
    let w = ms(450);
    // 先頭 Wait cue は 0 で保存され（潰れず）、待ち時間を duration に持つ。
    assert_eq!(
        command_of(&cues[0]),
        &CueCommand::Wait,
        "先頭内容は Wait cue"
    );
    assert_eq!(cues[0].start_time, TimeSpan::ZERO);
    assert_eq!(cues[0].duration, w);
    // 後続 Text は先頭待ちが潰れず 450ms 後に発火する（0 へ正規化されない）。
    match command_of(&cues[1]) {
        CueCommand::Text(s) => assert_eq!(s, "hi"),
        other => panic!("expected Text, got {other:?}"),
    }
    assert_eq!(cues[1].start_time, w);
    assert_ne!(cues[1].start_time, TimeSpan::ZERO);
}

/// 暗黙 per-char D と明示ウェイトの累積で発火時刻が単調に進む。
/// テキスト D 焼き込み・Wait 第一級化の後も、明示ウェイト累積が退行しない。
/// duration の期待値は SAME `text_playback_duration`/`ms`、開始時刻は ms の格子で計算する。
#[test]
fn wait_accumulation_is_monotonic() {
    let compiled = compile(&[
        Instruction::Text("a".into()),
        Instruction::Wait(Duration::from_millis(50)),
        Instruction::Text("b".into()),
        Instruction::Wait(Duration::from_millis(100)),
        Instruction::Surface(SurfaceArg::new("1".into())),
    ]);
    let cues = assert_clear_all_prefix_and_rest(compiled.sheet.cues());
    // 内容: Text("a") / Wait / Text("b") / Wait / Emote の 5 件。
    assert_eq!(cues.len(), 5);

    let d_a = text_playback_duration("a");
    let w50 = ms(50);
    let d_b = text_playback_duration("b");
    let w100 = ms(100);

    let t_text_a = TimeSpan::ZERO;
    let t_wait1 = ms(50); // Text("a") の再生完了後
    let t_text_b = ms(100); // 明示 \_w[50] の累積
    let t_wait2 = ms(150); // Text("b") の再生完了後
    let t_emote = ms(250); // 明示 \_w[100] の累積

    // Text("a")
    assert_eq!(command_of(&cues[0]), &CueCommand::Text("a".into()));
    assert_eq!(cues[0].start_time, t_text_a);
    assert_eq!(cues[0].duration, d_a);
    // Wait（\_w[50]）— 第一級・duration に待ち時間
    assert_eq!(command_of(&cues[1]), &CueCommand::Wait);
    assert_eq!(cues[1].start_time, t_wait1);
    assert_eq!(cues[1].duration, w50);
    // Text("b")
    assert_eq!(command_of(&cues[2]), &CueCommand::Text("b".into()));
    assert_eq!(cues[2].start_time, t_text_b);
    assert_eq!(cues[2].duration, d_b);
    // Wait（\_w[100]）
    assert_eq!(command_of(&cues[3]), &CueCommand::Wait);
    assert_eq!(cues[3].start_time, t_wait2);
    assert_eq!(cues[3].duration, w100);
    // Emote（瞬時・テキスト D と待ちの累積後に発火）
    assert_eq!(command_of(&cues[4]), &CueCommand::Emote { key: "1".into() });
    assert_eq!(cues[4].start_time, t_emote);
    assert_eq!(cues[4].duration, TimeSpan::ZERO);

    // 非減少（構成的保証の固定）。
    for pair in cues.windows(2) {
        assert!(pair[0].start_time <= pair[1].start_time);
    }
}

/// 開始時刻は 100ns の格子の上で足し算がちょうど合う。`a\s[0]b\s[0]c\s[1]` の
/// 面の合図は 50・100・150 ms ちょうどに乗る。
#[test]
fn start_times_accumulate_exactly() {
    let compiled = compile(&[
        Instruction::Text("a".into()),
        Instruction::Surface(SurfaceArg::new("0".into())),
        Instruction::Text("b".into()),
        Instruction::Surface(SurfaceArg::new("0".into())),
        Instruction::Text("c".into()),
        Instruction::Surface(SurfaceArg::new("1".into())),
    ]);
    let cues = assert_clear_all_prefix_and_rest(compiled.sheet.cues());
    let emote_starts: Vec<TimeSpan> = cues
        .iter()
        .filter(|cue| matches!(command_of(cue), CueCommand::Emote { .. }))
        .map(|cue| cue.start_time)
        .collect();
    assert_eq!(
        emote_starts,
        [ms(50), ms(100), ms(150)],
        "面の合図の開始時刻が 50 ms の整数倍から外れている"
    );
    assert_eq!(cues[5].start_time, ms(150));
}

/// `End` 検出で終端理由 `Ended` を確定し、以降の命令を発火列へ含めず破棄する
/// （終端切詰め）。ukadoc `\e` = この後のスクリプトは実行・表示されない。
#[test]
fn end_truncates_following_instructions() {
    let compiled = compile(&[
        Instruction::Text("a".into()),
        Instruction::End,
        Instruction::Text("b".into()),
    ]);
    let cues = assert_clear_all_prefix_and_rest(compiled.sheet.cues());
    // 内容は "a" のみ（"b" は切り詰められる）。冒頭に ClearAll が前置される。
    assert_eq!(cues.len(), 1);
    match command_of(&cues[0]) {
        CueCommand::Text(s) => assert_eq!(s, "a"),
        other => panic!("expected Text(\"a\"), got {other:?}"),
    }
    assert_eq!(compiled.end, TalkEndReason::Ended);
}

/// `Quit` 検出で終端理由 `Quit` を確定し、以降の命令を破棄する（終端切詰め）。
#[test]
fn quit_truncates_following_instructions_and_sets_quit() {
    let compiled = compile(&[
        Instruction::Text("a".into()),
        Instruction::Quit,
        Instruction::Text("b".into()),
    ]);
    let cues = assert_clear_all_prefix_and_rest(compiled.sheet.cues());
    assert_eq!(cues.len(), 1);
    match command_of(&cues[0]) {
        CueCommand::Text(s) => assert_eq!(s, "a"),
        other => panic!("expected Text(\"a\"), got {other:?}"),
    }
    assert_eq!(compiled.end, TalkEndReason::Quit);
}

/// 終端命令なしで末尾まで到達した列は全命令が発火し end=Ended（末尾に到達）。
#[test]
fn no_terminal_keeps_all_instructions_and_ends() {
    let compiled = compile(&[Instruction::Text("a".into()), Instruction::Text("b".into())]);
    // 全命令が cue になる（"a"/"b" の 2 件）。冒頭に ClearAll が前置される。
    let cues = assert_clear_all_prefix_and_rest(compiled.sheet.cues());
    assert_eq!(cues.len(), 2);
    assert_eq!(compiled.end, TalkEndReason::Ended);
    assert_ne!(compiled.end, TalkEndReason::Quit);
}

/// 不変条件: 生成される全 `start_time` は `sheet.cues()` 順に非減少。
/// 待ちの無い連続 cue は同一時刻を共有し（非減少・非狭義増加）、
/// 待ちを挟む cue で時刻が増加することで `<=` の固定が意味を持つ。
#[test]
fn compiled_start_times_are_non_decreasing() {
    // 冒頭 ClearAll と先頭 Text は待ち無し＝同一時刻 0 を共有（非減少）、以降は
    // テキスト D と待ちで増加する。
    let compiled = compile(&[
        Instruction::Text("a".into()),
        Instruction::Surface(SurfaceArg::new("1".into())),
        Instruction::Wait(Duration::from_millis(50)),
        Instruction::Text("b".into()),
        Instruction::Wait(Duration::from_millis(100)),
        Instruction::Text("c".into()),
    ]);
    // 全 sheet（冒頭 ClearAll 含む）: ClearAll / Text("a") / Emote / Wait / Text("b") / Wait / Text("c")。
    let cues = compiled.sheet.cues();
    assert_eq!(cues.len(), 7);

    // 非減少（構成的保証の固定）。
    for pair in cues.windows(2) {
        assert!(
            pair[0].start_time <= pair[1].start_time,
            "start_time が減少した: {:?} > {:?}",
            pair[0].start_time,
            pair[1].start_time
        );
    }

    // 待ち無しの冒頭 2 cue（ClearAll と Text("a") はどちらも起点）は同一時刻
    // （非狭義増加＝非減少の `<=` が真に効くことの固定）。
    assert_eq!(cues[0].start_time, cues[1].start_time);
    assert_eq!(cues[0].start_time, TimeSpan::ZERO);
    // テキスト D を挟んだ cue は狭義増加（Text("a") の起点 < Emote の D_a）。
    assert!(cues[1].start_time < cues[2].start_time);
    // 同一時刻に並ぶ Emote と Wait（ともに D_a）は非狭義増加（`<=` の固定・FIFO で Emote が先）。
    assert_eq!(cues[2].start_time, cues[3].start_time);
}

// ── D 焼き込み・Wait 第一級化・ClearAll 前置の檻 ──

/// テキスト cue は算出した再生時間 D を envelope duration として保持する（N>0 で D>0）。
/// 期待値は同一の `text_playback_duration` で導出（10 進直書きの表現誤差を排除）。
#[test]
fn text_cue_carries_playback_duration() {
    let compiled = compile(&[Instruction::Text("こんにちは".into())]);
    let cues = assert_clear_all_prefix_and_rest(compiled.sheet.cues());
    assert_eq!(cues.len(), 1, "内容は Text cue 1 件のみ");
    let expected = text_playback_duration("こんにちは"); // 5 char × 50ms = 250ms
    assert!(expected > TimeSpan::ZERO, "N>0 の再生時間は正");
    match command_of(&cues[0]) {
        CueCommand::Text(s) => assert_eq!(s, "こんにちは"),
        other => panic!("expected Text, got {other:?}"),
    }
    assert_eq!(cues[0].start_time, TimeSpan::ZERO);
    assert_eq!(
        cues[0].duration, expected,
        "テキスト cue の duration は text_playback_duration の値（R4.1）"
    );
}

/// テキスト cue の直後に別の cue が続くと、後続 cue はテキスト再生完了後（`text_start + D`）へ
/// 焼き込まれる。`Text("ab") Surface("7")` → Emote は 2×50ms 後に発火する。
#[test]
fn cue_after_text_fires_after_text_playback_completes() {
    let compiled = compile(&[
        Instruction::Text("ab".into()),
        Instruction::Surface(SurfaceArg::new("7".into())),
    ]);
    let cues = assert_clear_all_prefix_and_rest(compiled.sheet.cues());
    assert_eq!(cues.len(), 2, "内容は Text と Emote の 2 件");
    let d = text_playback_duration("ab"); // 2 char × 50ms
    // [0] Text("ab") は起点・長さ D。
    match command_of(&cues[0]) {
        CueCommand::Text(s) => assert_eq!(s, "ab"),
        other => panic!("expected Text, got {other:?}"),
    }
    assert_eq!(cues[0].start_time, TimeSpan::ZERO);
    assert_eq!(cues[0].duration, d);
    // [1] Emote@D（テキスト再生完了後に発火）。
    match command_of(&cues[1]) {
        CueCommand::Emote { key } => assert_eq!(key, "7"),
        other => panic!("expected Emote, got {other:?}"),
    }
    assert_eq!(
        cues[1].start_time, d,
        "後続 cue はテキスト再生完了後（text_start + D）へ焼き込まれる（R4.2）"
    );
    assert_eq!(
        cues[1].duration,
        TimeSpan::ZERO,
        "Emote は瞬時（duration=0）"
    );
}

/// 明示ウェイトは offset へ吸収して消すのでなく、action を持たず duration のみを持つ第一級
/// `CueCommand::Wait` cue として台本に残る。かつ後続 Text はその待ち時間分だけ遅れる
/// （`D_text1 + wait`）。
#[test]
fn explicit_wait_between_texts_is_first_class_and_delays_following_text() {
    let compiled = compile(&[
        Instruction::Text("aa".into()),
        Instruction::Wait(Duration::from_millis(500)),
        Instruction::Text("bb".into()),
    ]);
    let cues = assert_clear_all_prefix_and_rest(compiled.sheet.cues());
    assert_eq!(cues.len(), 3, "内容は Text / Wait / Text の 3 件");
    let d1 = text_playback_duration("aa");
    let w = ms(500);
    // [1] 中間に第一級 Wait cue（吸収されず台本に残る）。
    assert_eq!(
        command_of(&cues[1]),
        &CueCommand::Wait,
        "明示ウェイトは第一級 Wait cue として残る（吸収しない・R5.1）"
    );
    assert_eq!(
        cues[1].start_time, d1,
        "Wait cue はテキスト再生完了後に置かれる"
    );
    assert_eq!(
        cues[1].duration, w,
        "待ち時間は envelope duration が担う（action なし）"
    );
    // [2] 2 つ目 Text は D_text1 + wait 分だけ遅れる。
    match command_of(&cues[2]) {
        CueCommand::Text(s) => assert_eq!(s, "bb"),
        other => panic!("expected Text, got {other:?}"),
    }
    let t_b = d1 + w;
    assert_eq!(
        cues[2].start_time, t_b,
        "後続 Text は暗黙 D と明示待ちの累積分だけ遅れる（R4.4）"
    );
}

/// 末尾（単独）の明示ウェイトも offset へ吸収されず Wait cue として台本に残り、台本のみから
/// talk の全時間範囲（`max(start_time + duration)`）が復元可能である（自己完結した楽譜）。
#[test]
fn trailing_explicit_wait_remains_in_sheet_and_extends_extent() {
    let compiled = compile(&[
        Instruction::Text("abc".into()),
        Instruction::Wait(Duration::from_millis(800)),
    ]);
    let cues = assert_clear_all_prefix_and_rest(compiled.sheet.cues());
    assert_eq!(cues.len(), 2, "内容は Text と末尾 Wait の 2 件");
    let d = text_playback_duration("abc");
    let w = ms(800);
    // 末尾 Wait cue が吸収されず台本に残る。
    assert_eq!(
        command_of(&cues[1]),
        &CueCommand::Wait,
        "末尾の明示ウェイトも第一級 Wait cue として台本に残る（R5.3）"
    );
    assert_eq!(cues[1].start_time, d);
    assert_eq!(cues[1].duration, w);
    // 台本のみから talk 全時間範囲が復元可能（起点未刻印は `relative_end`）。
    assert_eq!(
        compiled.sheet.relative_end(),
        ms(950),
        "末尾待ちを含めた全時間範囲が台本のみから復元可能（R5.3）"
    );
}

/// 内容 cue を生成しない台本（リテラル空・裸の終端・無視タグのみ）は空 sheet のままで
/// ClearAll を前置しない——drive の `is_empty()` 即時 TalkDone 契約を保つ
/// （消すべき前 talk のテキストも存在しない）。
#[test]
fn empty_content_talk_gets_no_clear_all_prepended() {
    let empty = compile(&[]);
    assert!(
        empty.sheet.is_empty(),
        "リテラル空 script は空 sheet（ClearAll 前置なし）"
    );
    assert_eq!(empty.end, TalkEndReason::Ended, "末尾到達は Ended（R6.3）");
    // 空 sheet でも Quit は Ended と判別できる。
    let bare_quit = compile(&[Instruction::Quit]);
    assert!(
        bare_quit.sheet.is_empty(),
        "先行 cue のない裸 Quit は空 sheet（ClearAll 前置なし）"
    );
    assert_eq!(
        bare_quit.end,
        TalkEndReason::Quit,
        "裸の Quit は Quit（R6.2）"
    );
    assert!(
        compile(&[
            Instruction::Raw("\\0".into()),
            Instruction::Raw("\\1".into()),
        ])
        .sheet
        .is_empty(),
        "破棄される Raw のみの script は空 sheet（ClearAll 前置なし）"
    );
}

/// 待ちの cue の長さはちょうどその長さ（1128 ms）で持つ。
#[test]
fn wait_duration_is_exact() {
    let compiled = compile(&[Instruction::Wait(Duration::from_millis(1128))]);
    let cues = assert_clear_all_prefix_and_rest(compiled.sheet.cues());
    assert_eq!(cues[0].duration, ms(1128));
}
