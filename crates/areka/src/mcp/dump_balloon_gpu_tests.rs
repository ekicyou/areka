//! `dump_balloon` の実際の描画を通るテスト（x64 だけ接続）。土台は `dump_surface` の側の
//! [`crate::mcp::dump_surface::gpu_test_support`]。
//!
//! 台本の待ち（`\_w`）と指令は注入する Tick の時刻で届き、字は「指令の発火時刻＋塊の頭からの隔たり」の
//! 時刻に、フレームの時刻がそこへ届いたフレームで現れる。台詞の字が現れ切ったかは、スコープ 0 の現れる
//! 時刻の列が台詞の字数だけ揃い（字は届いた分しか列に載らない）、フレームの時刻が列の末尾に届いたことで知る。

use areka_placement::seat::GhostSeatId;
use areka_placement::seat::SeatMapForTest as _;
use std::time::Duration;

use std::sync::Arc;

use areka_emo_present::balloon_marker::{MarkerImage, MarkerPair};
use areka_emo_text::actor::Margin;
use areka_kanade::RaiseOutcome;
use areka_mcp::tools::dump_balloon::{Args, HideItem};
use areka_mcp::tools::outcome;
use areka_mcp::{ToolContent, ToolOutcome};
use areka_sakura::ActorKey;
use bevy_ecs::world::World;
use log_capture_kit::count_levels;
use wintf::ecs::FrameTime;

use crate::mcp::dump_surface::dump_surface_tests::is_picture;
use crate::mcp::dump_surface::gpu_test_support::{
    FLUSH_EVENT, GpuRig, differing, read_picture, unpremultiply,
};
use crate::mcp::dump_surface::{Job, Step};
use areka_runtime::frame::RuntimeWiring;
use areka_runtime::spine::RecordedCall;
use areka_runtime::target_map::balloon_target;

/// スコープ 0 が話す字（[`LINE`]・[`LINE_THEN_HIDE`] の本文・[`LINE_THEN_ANOTHER`] の最初の本文）。
const WORDS: &str = "表示の確かめ";
/// スコープ 0 だけが話す台詞（surface は検体の `element0` 1 枚の 1101・`dump_surface` の側と同じ）。
const LINE: &str = r"\0\s[1101]表示の確かめ\e";
/// [`LINE`] の字に 1 ms で終わる動きを付けた台詞（文字の面が余白つきになる）。
const MOVING_LINE: &str = r"\0\s[1101]\![text,reveal,hop,1]表示の確かめ\e";
/// [`LINE`] の後、Tick の時刻で 1.5 秒待ってバルーンを隠す台詞（Tick を実時間ほどで刻めば、
/// 字が実時間で現れ切った後に隠れる。先に隠すと、後から現れた字で表示が戻る）。
const LINE_THEN_HIDE: &str = r"\0\s[1101]表示の確かめ\_w[1500]\b[-1]\e";
/// [`LINE`] の後、Tick の時刻で 1.5 秒待って文字を消し、別の字を話す台詞（呼び出しの後に台詞を
/// 進めて文字の面を変えるため。待ちの理由は [`LINE_THEN_HIDE`] と同じ）。
const LINE_THEN_ANOTHER: &str = r"\0\s[1101]表示の確かめ\_w[1500]\c書き替えた\e";

/// 成功の本文。
fn ok_text(scope: u32) -> String {
    format!(
        "OK:balloon of scope {scope} as last drawn (before scaling and transparency; kept even if \
         the balloon is hidden now)"
    )
}

/// `scope` の普通のバルーンの文字の面の（大きさ, 読み戻した乗算済み BGRA）。面が無ければ `None`。
fn text_surface(world: &World, scope: u32) -> Option<((u32, u32), Vec<u8>)> {
    let runtime = world.first_seat_map::<RuntimeWiring>()?.runtime().borrow();
    let surface = runtime.surface(&ActorKey::from(scope.to_string()))?;
    Some((surface.size(), surface.read_back(world).ok()?))
}

/// 透明でない画素を持つ。
fn has_ink(bytes: &[u8]) -> bool {
    bytes.as_chunks::<4>().0.iter().any(|p| p[3] != 0)
}

/// スコープ 0 の、届いた字の数と最後の字が現れる時刻。字が 1 つも無ければ `None`。
fn reveals(world: &World) -> Option<(usize, dola::TimePoint)> {
    let runtime = world.first_seat_map::<RuntimeWiring>()?.runtime().borrow();
    let times = runtime
        .state()
        .actor_state(&ActorKey::from("0".to_owned()))?
        .reveal()
        .times();
    Some((times.len(), *times.last()?))
}

/// スコープ 0 の台詞の字が現れ切るまで、[`GpuRig::frames_until`] で Tick の時刻を `step_ms` ずつ進めて回す
/// （期限切れは `false`・判定はファイルの頭の説明のとおり）。
fn speak(gpu: &mut GpuRig, step_ms: u64) -> bool {
    speak_words(gpu, step_ms, WORDS.chars().count())
}

/// [`speak`] の字の数を `words` にしたもの（[`WORDS`] でない台詞の待ち）。
fn speak_words(gpu: &mut GpuRig, step_ms: u64, words: usize) -> bool {
    gpu.frames_until(step_ms, |world| {
        reveals(world)
            .filter(|&(n, _)| n == words)
            .is_some_and(|(_, last)| world.resource::<FrameTime>().0 >= last)
    })
}

/// スコープ 0 のバルーンの可視。
fn balloon_visible(world: &World) -> Option<bool> {
    world
        .first_seat_map::<RuntimeWiring>()
        .expect("最初の席の結線")
        .presenter()
        .target_visible(balloon_target(0))
}

/// 背景（乗算済み BGRA）の上へ、文字の面（乗算済み BGRA）を `origin` へそのまま重ねる
/// （縮めない・乗算済みの「上に重ねる」・画素ごとに整数で丸める）。検査の側で別に組む期待の絵。
fn place_text(
    background: &(u32, u32, Vec<u8>),
    text: &((u32, u32), Vec<u8>),
    origin: (u32, u32),
) -> Vec<u8> {
    let (w, h, bg) = background;
    let ((tw, th), ink) = text;
    let mut out = bg.clone();
    for ty in 0..*th {
        for tx in 0..*tw {
            let (x, y) = (origin.0 + tx, origin.1 + ty);
            if x >= *w || y >= *h {
                continue;
            }
            let s = &ink[((ty * tw + tx) * 4) as usize..][..4];
            let d = &mut out[((y * w + x) * 4) as usize..][..4];
            let keep = 255 - u32::from(s[3]);
            for (dst, &src) in d.iter_mut().zip(s) {
                *dst = (u32::from(src) + (u32::from(*dst) * keep + 127) / 255).min(255) as u8;
            }
        }
    }
    out
}

/// 背景と違う画素の外接矩形（左, 上, 右, 下・両端を含む）。違う画素が無ければ `None`。
fn bbox_against(
    picture: &(u32, u32, Vec<u8>),
    background: &(u32, u32, Vec<u8>),
) -> Option<(u32, u32, u32, u32)> {
    let w = picture.0;
    picture
        .2
        .as_chunks::<4>()
        .0
        .iter()
        .zip(background.2.as_chunks::<4>().0)
        .enumerate()
        .filter(|(_, (p, q))| p != q)
        .map(|(i, _)| (i as u32 % w, i as u32 / w))
        .fold(None, |acc, (x, y)| {
            let (l, t, r, b) = acc.unwrap_or((x, y, x, y));
            Some((l.min(x), t.min(y), r.max(x), b.max(y)))
        })
}

/// 拡大率 1: 台詞の後の `dump_balloon`（省略）の画素が、背景の合成の上へ
/// 文字の面の読み戻しを、バルーンの定義の文字の領域の原点へそのまま重ねたものと一致する。
///
/// # 非空虚性
/// 文字の面に透明でない画素が在ることを先に確かめる（無ければ背景だけの比較になり何も固定しない）。
/// 原点の渡し忘れ（文字が左上へ寄る）・縦横の取り違えは画素が食い違って赤。文字を重ねないと
/// 背景だけになって赤。原点が整数であることも確かめる（期待の絵の組み方の前提）。
#[test]
fn balloon_text_lies_on_the_background_at_the_text_area_origin() {
    let mut gpu = GpuRig::new(LINE, 96);
    let spoke = speak(&mut gpu, 100);
    let text = text_surface(&gpu.rig.world, 0);
    let pending = gpu.dump_balloon(None);
    let answer = gpu.answer_of(&pending);
    let background = gpu.balloon_composed(0);
    let origin = gpu.text_area_origin(0, (background.0, background.1));
    let down = gpu.shutdown();

    let text = text.expect("台詞の後は文字の面が在る");
    assert!(has_ink(&text.1), "台詞の後の文字の面に透明でない画素が在る");
    assert_eq!(origin, (origin.0.trunc(), origin.1.trunc()), "原点は整数");
    let expected = (
        background.0,
        background.1,
        unpremultiply(&place_text(
            &background,
            &text,
            (origin.0 as u32, origin.1 as u32),
        )),
    );
    let answer = answer.expect("装着の後は上限のうちに答えが届く");
    let (is_error, body, mime, picture) = read_picture(&answer.outcome);
    assert_eq!(
        (
            spoke,
            down,
            is_error,
            body,
            mime,
            differing(&picture, &expected)
        ),
        (
            true,
            true,
            false,
            ok_text(0),
            "image/png".to_owned(),
            Some(0)
        ),
        "（字が現れ切った, 降ろせた, isError, 本文, MIME, 期待の絵と食い違った画素の数）"
    );
}

/// 動きの在る台詞で文字の面に余白が付いても、動きが終わった後の `dump_balloon` の画素は、
/// 動きの無い同じ台詞のものと一致する。
///
/// # 非空虚性
/// 動きの在る方だけ面の左と上に余白が在ることと、動きの無い方の絵に文字が載っていることを
/// 先に確かめる。余白を引かずに重ねると、文字が右下へずれて赤。
#[test]
fn balloon_text_stays_in_place_when_the_text_surface_has_a_margin() {
    let run = |line: &str| {
        let mut gpu = GpuRig::new(line, 96);
        let settled = gpu.frames_until(100, |world| {
            reveals(world)
                .filter(|&(n, _)| n == WORDS.chars().count())
                .is_some_and(|(_, last)| {
                    world.resource::<FrameTime>().0 > last + dola::TimeSpan::from_millis(1)
                })
        });
        let margin = gpu
            .rig
            .world
            .first_seat_map::<RuntimeWiring>()
            .expect("最初の席の結線")
            .runtime()
            .borrow()
            .surface(&ActorKey::from("0".to_owned()))
            .map(|surface| surface.margin());
        let pending = gpu.dump_balloon(None);
        let answer = gpu.answer_of(&pending);
        let background = gpu.balloon_composed(0);
        let down = gpu.shutdown();
        let answer = answer.expect("装着の後は上限のうちに答えが届く");
        let (is_error, body, _, picture) = read_picture(&answer.outcome);
        assert_eq!(
            (settled, down, is_error, body),
            (true, true, false, ok_text(0)),
            "（動きが終わった, 降ろせた, isError, 本文）: {line}"
        );
        let background = (background.0, background.1, unpremultiply(&background.2));
        (margin.expect("文字の面"), picture, background)
    };
    let (flat, plain, background) = run(LINE);
    let (margin, moved, _) = run(MOVING_LINE);

    assert_eq!(flat, Margin::default(), "動きの無い台詞の面に余白は無い");
    assert!(
        margin.left > 0 && margin.top > 0,
        "動きの在る台詞の面は左と上に余白を持つ: {margin:?}"
    );
    assert!(
        bbox_against(&plain, &background).is_some(),
        "動きの無い台詞の絵に文字が載っている"
    );
    assert_eq!(differing(&moved, &plain), Some(0));
}

/// 拡大率が 1 でない: 窓の `DPI` を 144 にすると、大きさは原寸（背景の合成と
/// 同じ）のままで、背景と違う画素の外接矩形が拡大率 1 のときと上下左右 1 画素以内で一致する。
///
/// # 非空虚性
/// 144 で文字の面が 96 のときより大きい（拡大した面を縮める経路を本当に通る）ことと、外接矩形が
/// 在ることを確かめる。縮める比の逆・位置のずれ（拡大した原点をそのまま使う）は外接矩形がずれて赤。
/// 拡大した大きさで返すと大きさで赤。
#[test]
fn balloon_at_dpi_144_keeps_native_size_and_text_position() {
    let run = |dpi: u16| {
        let mut gpu = GpuRig::new(LINE, dpi);
        let spoke = speak(&mut gpu, 100);
        let text_size = text_surface(&gpu.rig.world, 0).map(|(size, _)| size);
        let pending = gpu.dump_balloon(None);
        let answer = gpu.answer_of(&pending);
        let background = gpu.balloon_composed(0);
        let down = gpu.shutdown();
        let answer = answer.expect("装着の後は上限のうちに答えが届く");
        let (is_error, body, _, picture) = read_picture(&answer.outcome);
        let background = (background.0, background.1, unpremultiply(&background.2));
        (
            (spoke, down, is_error, body),
            text_size,
            (picture.0, picture.1),
            (background.0, background.1),
            bbox_against(&picture, &background),
        )
    };
    let (facts1, text1, size1, native1, bbox1) = run(96);
    let (facts15, text15, size15, native15, bbox15) = run(144);

    let ok = (true, true, false, ok_text(0));
    assert_eq!(
        (facts1, facts15, size1, size15),
        (ok.clone(), ok, native1, native15),
        "（96 の事実, 144 の事実, 96 の大きさ, 144 の大きさ）"
    );
    let (t1, t15) = (
        text1.expect("96 の文字の面"),
        text15.expect("144 の文字の面"),
    );
    assert!(
        t15.0 > t1.0 && t15.1 > t1.1,
        "144 の文字の面は 96 より大きい: {t1:?} → {t15:?}"
    );
    let (b1, b15) = (
        bbox1.expect("96 の外接矩形"),
        bbox15.expect("144 の外接矩形"),
    );
    let near = |a: u32, b: u32| a.abs_diff(b) <= 1;
    assert!(
        near(b1.0, b15.0) && near(b1.1, b15.1) && near(b1.2, b15.2) && near(b1.3, b15.3),
        "外接矩形（左, 上, 右, 下）が 1 画素以内で一致: 96 {b1:?} / 144 {b15:?}"
    );
}

/// 隠れたバルーン: 字が現れ切ってからバルーンを隠した後の `dump_balloon` が、
/// 隠す前と同じ画素を成功で返す。
///
/// # 非空虚性
/// 隠す前は可視・後は不可視であることと、隠す前の絵に文字が載っている（背景と違う）ことを確かめる。
/// 隠している間に断る・背景だけ・空の絵を返すと赤。
#[test]
fn hidden_balloon_returns_the_same_pixels() {
    // Tick を実時間ほど（1 ms ごとに 1 ms）で刻み、字が現れ切った後に隠れるようにする。
    let mut gpu = GpuRig::new(LINE_THEN_HIDE, 96);
    let spoke = speak(&mut gpu, 1);
    let visible_before = balloon_visible(&gpu.rig.world);
    let pending = gpu.dump_balloon(None);
    let before = gpu.answer_of(&pending);
    // 字は現れ切った（`speak`）ので、残りの `\_w[1500]` は Tick を大きく刻んで進める（1 ms ずつでは
    // 1,500 巡以上が要り、巡の遅い机で待ちが届かない・[`read_after_talk`] と同じ）。
    let hidden = gpu.frames_until(100, |world| balloon_visible(world) == Some(false));
    let pending = gpu.dump_balloon(None);
    let after = gpu.answer_of(&pending);
    let background = gpu.balloon_composed(0);
    let down = gpu.shutdown();

    let (b_err, b_body, _, before) = read_picture(&before.expect("隠す前").outcome);
    let (a_err, a_body, _, after) = read_picture(&after.expect("隠した後").outcome);
    let background = (background.0, background.1, unpremultiply(&background.2));
    assert!(
        bbox_against(&before, &background).is_some(),
        "隠す前の絵に文字が載っている"
    );
    assert_eq!(
        (
            spoke,
            visible_before,
            hidden,
            down,
            (b_err, b_body),
            (a_err, a_body),
            differing(&after, &before)
        ),
        (
            true,
            Some(true),
            true,
            true,
            (false, ok_text(0)),
            (false, ok_text(0)),
            Some(0)
        ),
        "（字が現れ切った, 隠す前の可視, 隠れた, 降ろせた, 前の答え, 後の答え, 前後で食い違った画素の数）"
    );
}

/// 隠れたバルーンの合成メモが捨てられた後（装置が替わった後と同じ）: `dump_balloon` が、背景を
/// 合成し直して、隠す前と同じ画素を成功で返す。
///
/// # 非空虚性
/// 捨てた後に ID の控えが残り絵だけが無いことを表示の層から確かめてから呼ぶ。控えが無いのを
/// 想定外の失敗（`NG:`）で答えると赤。
#[test]
fn hidden_balloon_after_cache_invalidation_returns_the_same_pixels() {
    let mut gpu = GpuRig::new(LINE_THEN_HIDE, 96);
    let spoke = speak(&mut gpu, 1);
    let pending = gpu.dump_balloon(None);
    let before = gpu.answer_of(&pending);
    let hidden = gpu.frames_until(100, |world| balloon_visible(world) == Some(false));
    let invalidated = gpu.invalidate_cache(balloon_target(0));
    let kept = gpu
        .rig
        .world
        .first_seat_map::<RuntimeWiring>()
        .expect("最初の席の結線")
        .presenter()
        .last_shown(balloon_target(0))
        .map(|(_, pic)| pic.is_some());
    let pending = gpu.dump_balloon(None);
    let after = gpu.answer_of(&pending);
    let down = gpu.shutdown();

    let (_, _, _, before) = read_picture(&before.expect("隠す前").outcome);
    let after = after.expect("捨てた後").outcome;
    assert!(
        !after.is_error,
        "捨てた後も成功で答える: {:?}",
        after.content.first()
    );
    let (a_err, a_body, _, after) = read_picture(&after);
    assert_eq!(
        (
            spoke,
            hidden,
            invalidated,
            kept,
            down,
            (a_err, a_body),
            differing(&after, &before)
        ),
        (
            true,
            true,
            true,
            Some(false),
            true,
            (false, ok_text(0)),
            Some(0)
        ),
        "（字が現れ切った, 隠れた, 捨てられた, 控えの絵が在るか, 降ろせた, 後の答え, 前後で食い違った画素の数）"
    );
}

/// 一度も話していないスコープ: スコープ 0 だけが話した後のスコープ 1 の
/// `dump_balloon` が、スコープ 1 のバルーンの背景の合成と一致する絵を成功で返す。
///
/// # 非空虚性
/// スコープ 0 の文字が載ったこと（台詞が届いた）を確かめる。文字の無いバルーンを断る・スコープ 0 の
/// 絵（文字入り・別の面）を返すと赤。
#[test]
fn never_spoken_scope_returns_only_the_background() {
    let mut gpu = GpuRig::new(LINE, 96);
    let spoke = speak(&mut gpu, 100);
    let pending = gpu.dump_balloon(Some(1));
    let answer = gpu.answer_of(&pending);
    let background = gpu.balloon_composed(1);
    let down = gpu.shutdown();

    let background = (background.0, background.1, unpremultiply(&background.2));
    let (is_error, body, mime, picture) =
        read_picture(&answer.expect("装着の後は上限のうちに答えが届く").outcome);
    assert_eq!(
        (
            spoke,
            down,
            is_error,
            body,
            mime,
            differing(&picture, &background)
        ),
        (
            true,
            true,
            false,
            ok_text(1),
            "image/png".to_owned(),
            Some(0)
        ),
        "（字が現れ切った, 降ろせた, isError, 本文, MIME, 背景の合成と食い違った画素の数）"
    );
}

/// スコープ 2 と邪魔をしない: 成功と判断の失敗を混ぜた一連の `dump_balloon` の前後で、
/// 偽の SHIORI の呼び出しの列が後の関所の印 1 件のほかに増えず、ERROR の記録が 0 件。スコープ 2 と
/// 負のスコープは `hide` の有無によらず `NG:No such scope in this ghost`。
///
/// # 非空虚性
/// 前後とも関所（[`GpuRig::flush_to_shiori`]）を通してから列を読む。ゴーストへイベントを送ると列が
/// 伸びて赤。判断の失敗の記録を `error!` にすると件数で赤。成功の 3 回が画像つきで答えたことと、
/// 前の列に `OnBoot` が載っている（観測口が生きている）ことも確かめる。
#[test]
fn scope_two_is_no_such_scope_and_calls_do_not_disturb_the_ghost() {
    let mut gpu = GpuRig::new(LINE, 96);
    let spoke = speak(&mut gpu, 100);
    let first = gpu.flush_to_shiori();
    let before = gpu.calls();
    let (answers, levels) = count_levels(|| {
        let marker = || vec![HideItem::BalloonMarker];
        [
            (None, vec![]),
            (Some(0), vec![]),
            (Some(1), vec![]),
            (Some(2), vec![]),
            (Some(-1), vec![]),
            (Some(2), marker()),
            (Some(-1), marker()),
        ]
        .map(|(scope, hide)| {
            let pending = gpu.dump_balloon_hiding(scope, hide);
            gpu.answer_of(&pending).map(|a| a.outcome)
        })
    });
    let second = gpu.flush_to_shiori();
    let after = gpu.calls();
    let down = gpu.shutdown();

    let booted = before
        .iter()
        .any(|c| matches!(c, RecordedCall::Get { id, .. } if id == "OnBoot"));
    let mut expected = before.clone();
    expected.push(RecordedCall::Notify {
        id: FLUSH_EVENT.to_owned(),
        references: Vec::new(),
    });
    let shapes = answers.each_ref().map(|a| {
        a.as_ref().map(|o| {
            (
                o.is_error,
                o.content.len(),
                matches!(o.content.last(), Some(ToolContent::Image { .. })),
            )
        })
    });
    let no_scope = outcome::ng("No such scope in this ghost");
    let picture = Some((false, 2, true));
    let sent = Some(RaiseOutcome::NoReply);
    assert_eq!(
        (
            spoke,
            first,
            second,
            down,
            booted,
            shapes[..3].to_vec(),
            answers[3..].to_vec(),
            levels.error,
            after
        ),
        (
            true,
            sent,
            sent,
            true,
            true,
            vec![picture; 3],
            vec![Some(no_scope); 4],
            0,
            expected
        ),
        "（字が現れ切った, 前の関所, 後の関所, 降ろせた, 前の列に OnBoot, 成功の 3 回の形, \
         スコープ 2・-1 の hide なし・ありの答え, ERROR の件数, 後の呼び出しの列）"
    );
}

/// `hide` の有無で本文だけが分かれる: 台詞の後、`hide` が空なら「最後に描いた」本文、
/// `balloonmarker`・重複・`balloonnum` なら「隠した項目なしで描き直した」本文で、絵は 4 回とも同じ。
///
/// # 非空虚性
/// `hide` を見ずに本文を片方へ決め打ちすると、空の回か空でない回のどちらかで赤。
#[test]
fn hide_switches_only_the_body_and_keeps_the_picture() {
    let mut gpu = GpuRig::new(LINE, 96);
    let spoke = speak(&mut gpu, 100);
    let hides = [
        vec![],
        vec![HideItem::BalloonMarker],
        vec![HideItem::BalloonMarker, HideItem::BalloonMarker],
        vec![HideItem::BalloonNum],
    ];
    let answers = hides.map(|hide| {
        let pending = gpu.dump_balloon_hiding(None, hide);
        gpu.answer_of(&pending)
            .map(|a| read_picture(&a.outcome))
            .expect("装着の後は上限のうちに答えが届く")
    });
    let down = gpu.shutdown();

    let redrawn = "OK:balloon of scope 0 redrawn from its current state without the hidden items (before scaling and transparency)"
        .to_owned();
    let bodies = answers
        .each_ref()
        .map(|(is_error, body, mime, _)| (*is_error, body.clone(), mime.clone()));
    let same = answers
        .iter()
        .map(|a| differing(&a.3, &answers[0].3))
        .collect::<Vec<_>>();
    let png = "image/png".to_owned();
    assert_eq!(
        (spoke, down, bodies.to_vec(), same),
        (
            true,
            true,
            vec![
                (false, ok_text(0), png.clone()),
                (false, redrawn.clone(), png.clone()),
                (false, redrawn.clone(), png.clone()),
                (false, redrawn, png),
            ],
            vec![Some(0); 4]
        ),
        "（字が現れ切った, 降ろせた, (isError, 本文, MIME) の 4 回, 最初の絵と食い違った画素の数）"
    );
}

/// 呼び出しを受けた時点の期待の絵と、そのとき受けた読み出しの口を台詞を進めてから読んだ結果。
struct ReadAfterTalk {
    /// 最初の台詞の字が現れ切った。
    spoke: bool,
    /// 呼び出しの時点の文字の面に透明でない画素が在った。
    inked: bool,
    /// 読み出しを待つ間に、文字の面の読み戻しが呼び出しの時点と違うようになった。
    changed: bool,
    /// 置き場のゴーストを降ろせた。
    down: bool,
    /// 呼び出しの時点の背景と文字から組んだ期待の絵（乗算していない RGBA）。
    expected: (u32, u32, Vec<u8>),
    /// 読み出しの口の最後の結果（読めたら仕事・失敗なら答え・期限切れは `Ok(None)`）。
    read: Result<Option<Job>, ToolOutcome>,
}

/// [`LINE_THEN_ANOTHER`] の最初の台詞を出し、そのときの背景の合成と文字の面から期待の絵を組んで、
/// 本物の `answer` から読み出しを待つ種を受け取る。次に Tick を進めて文字の面が呼び出しの時点と
/// 違うようになるまで台詞を進め、それから読み出しの口を読めるまで（有界に）呼ぶ。
fn read_after_talk() -> ReadAfterTalk {
    let mut gpu = GpuRig::new(LINE_THEN_ANOTHER, 96);
    // Tick を実時間ほどで刻み、最初の字が現れ切ってから文字を消す（[`LINE_THEN_HIDE`] と同じ）。
    let spoke = speak(&mut gpu, 1);
    let text = text_surface(&gpu.rig.world, 0).expect("台詞の後は文字の面が在る");
    let background = gpu.balloon_composed(0);
    let origin = gpu.text_area_origin(0, (background.0, background.1));
    assert_eq!(origin, (origin.0.trunc(), origin.1.trunc()), "原点は整数");
    let args = Args {
        scope: None,
        ghost_name: None,
        hide: vec![],
    };
    let Some(Step::Read(_, mut reader)) = super::answer(&gpu.rig.world, GhostSeatId::FIRST, &args)
    else {
        panic!("文字の面が在れば、答えの種は読み出しを待つ種");
    };
    let changed = gpu.frames_until(100, |world| {
        text_surface(world, 0).is_some_and(|now| now != text)
    });
    let mut read = Ok(None);
    gpu.frames_until(0, |_| {
        read = reader();
        !matches!(read, Ok(None))
    });
    let down = gpu.shutdown();

    let expected = (
        background.0,
        background.1,
        unpremultiply(&place_text(
            &background,
            &text,
            (origin.0 as u32, origin.1 as u32),
        )),
    );
    ReadAfterTalk {
        spoke,
        inked: has_ink(&text.1),
        changed,
        down,
        expected,
        read,
    }
}

/// 呼び出しを受けた時点の絵: 読み出しを待つ種を受け取った後に台詞を進めて
/// 文字の面を変えても、読み出しの口から得た仕事を走らせた絵は、呼び出しの時点の背景と文字から
/// 組んだ期待の絵と一致する。
///
/// # 非空虚性
/// 呼び出しの時点の文字の面に字が在ることと、読む前に文字の面の読み戻しが呼び出しの時点と
/// 違うようになったこと（`changed`）を確かめる。文字の面の写しを読み出しのフレームで取り直すと、
/// 後の内容（消した後の別の字）が載って画素が食い違い赤。仕事は記録を数える中で走らせ、ERROR が
/// 0 件で画像つきの成功（`is_picture`）であることも確かめる（判定と数え方は `dump_surface_tests.rs` で
/// 較正済み。仕事の中で `fail` を呼ぶと件数と判定の両方で赤）。
#[test]
fn balloon_is_the_picture_at_the_call_even_after_the_talk_moves_on() {
    let read = read_after_talk();

    let job = read
        .read
        .expect("読み出しは失敗しない")
        .expect("上限のうちに読める");
    let (answered, levels) = count_levels(|| job(Duration::ZERO));
    let (is_error, body, mime, picture) = read_picture(&answered);
    assert_eq!(
        (
            read.spoke,
            read.inked,
            read.changed,
            read.down,
            is_error,
            body,
            mime,
            differing(&picture, &read.expected),
            is_picture(&answered),
            levels.error
        ),
        (
            true,
            true,
            true,
            true,
            false,
            ok_text(0),
            "image/png".to_owned(),
            Some(0),
            true,
            0
        ),
        "（字が現れ切った, 呼び出しの時点の文字の面に字が在った, 読む前に文字の面が変わった, \
         降ろせた, isError, 本文, MIME, 期待の絵と食い違った画素の数, 画像つきの成功, ERROR の件数）"
    );
}

/// 1 字ずつ 16 行の台詞（バルーンからあふれて古い行が隠れ、上の矢印が出る・字の数は [`TALL_WORDS`]）。
const TALL_LINE: &str =
    r"\0\s[1101]あ\nい\nう\nえ\nお\nか\nき\nく\nけ\nこ\nさ\nし\nす\nせ\nそ\nた\e";
const TALL_WORDS: usize = 16;

/// 8×6 の不透明な矢印（乗算済み BGRA の赤）。
fn red_arrow() -> Arc<MarkerImage> {
    Arc::new(MarkerImage {
        asset: Default::default(),
        width: 8,
        height: 6,
        bgra: [0, 0, 255, 255].repeat(8 * 6),
    })
}

/// 矢印が出ているバルーン: あふれた台詞の後に矢印の絵を入れて提示し直すと、
/// `dump_balloon` の画素が、背景の合成の上へ文字の面を文字の領域の原点へ、さらに印の面の読み戻しを
/// 窓の原点（ずらし 0）へそのまま重ねたものと一致する。
///
/// # 非空虚性
/// 印の面が在って透明でない画素を持つこと、印を重ねない期待の絵（文字だけ）と答えが食い違うことを
/// 確かめる。印を重ねないと文字だけの絵と一致して赤。印の面を文字の領域の原点へずらすと画素が
/// 食い違って赤。
#[test]
fn balloon_with_arrows_shows_the_arrows_where_the_screen_does() {
    let mut gpu = GpuRig::new(TALL_LINE, 96);
    let spoke = speak_words(&mut gpu, 100, TALL_WORDS);
    let actor = ActorKey::from("0".to_owned());
    gpu.rig
        .world
        .first_seat_map::<RuntimeWiring>()
        .expect("最初の席の結線")
        .runtime()
        .borrow_mut()
        .set_balloon_markers(
            actor.clone(),
            MarkerPair {
                up: Some(red_arrow()),
                down: Some(red_arrow()),
            },
        );
    gpu.frames(3);
    let text = text_surface(&gpu.rig.world, 0);
    let marker = {
        let runtime = gpu
            .rig
            .world
            .first_seat_map::<RuntimeWiring>()
            .expect("最初の席の結線")
            .runtime()
            .borrow();
        runtime.marker_surface(&actor).map(|m| {
            (
                m.size(),
                m.read_back(&gpu.rig.world).expect("印の面を読める"),
            )
        })
    };
    let pending = gpu.dump_balloon(None);
    let answer = gpu.answer_of(&pending);
    let background = gpu.balloon_composed(0);
    let origin = gpu.text_area_origin(0, (background.0, background.1));
    let down = gpu.shutdown();

    let text = text.expect("台詞の後は文字の面が在る");
    let marker = marker.expect("あふれた台詞の後は印の面が在る");
    assert!(has_ink(&marker.1), "印の面に矢印が描かれている");
    assert_eq!(
        marker.0,
        (background.0, background.1),
        "拡大率 1 の印の面はバルーンの絵と同じ大きさ"
    );
    let with_text = place_text(&background, &text, (origin.0 as u32, origin.1 as u32));
    let text_only = (background.0, background.1, unpremultiply(&with_text));
    let expected = (
        background.0,
        background.1,
        unpremultiply(&place_text(
            &(background.0, background.1, with_text),
            &marker,
            (0, 0),
        )),
    );
    let answer = answer.expect("装着の後は上限のうちに答えが届く");
    let (is_error, body, _, picture) = read_picture(&answer.outcome);
    assert_ne!(
        differing(&picture, &text_only),
        Some(0),
        "文字だけの絵と違う（矢印が写っている）"
    );
    assert_eq!(
        (spoke, down, is_error, body, differing(&picture, &expected)),
        (true, true, false, ok_text(0), Some(0)),
        "（字が現れ切った, 降ろせた, isError, 本文, 期待の絵と食い違った画素の数）"
    );
}

/// 1 字を出して待った後に [`TALL_LINE`] と同じくあふれる台詞（矢印の節は待ちの後に初めて作られる）。
/// 終わりの待ちは、合成の時計が先へ進んでも、バルーンが時間切れで閉じて矢印が消えないようにする。
const LATE_TALL_LINE: &str =
    r"\0\s[1101]あ\_w[1500]\nい\nう\nえ\nお\nか\nき\nく\nけ\nこ\nさ\nし\nす\nせ\nそ\nた\_w[600000]\e";

/// 矢印の節が在って印の描画面がまだ一度も合成されていない回: 答えの種は「まだ」（次のフレームで
/// 積み直す）で、矢印を落とした絵で答えない。描画面の段を回した後の回は読み出しを待つ種になる。
///
/// # 非空虚性
/// 印の持ち主に矢印の節が在り、印の読み戻しがまだ `None` で、文字の面は積めることを先に確かめる。
/// 節の在る印の `None` を「印なし」として扱うと、まだの回に種が返って赤。
#[test]
fn arrows_not_yet_composed_wait_for_the_next_frame() {
    use bevy_ecs::hierarchy::Children;

    let mut gpu = GpuRig::new(LATE_TALL_LINE, 96);
    let first = speak_words(&mut gpu, 100, 1);
    gpu.draw_surfaces = false;
    let spoke = speak_words(&mut gpu, 100, TALL_WORDS);
    let actor = ActorKey::from("0".to_owned());
    let state = |world: &World| {
        let runtime = world
            .first_seat_map::<RuntimeWiring>()
            .expect("最初の席の結線")
            .runtime()
            .borrow();
        let text = runtime
            .surface(&actor)
            .map(|s| s.begin_read_back(world).expect("文字を積める").is_some());
        let marker = runtime.marker_surface(&actor).map(|m| {
            (
                world
                    .get::<Children>(m.owner())
                    .is_some_and(|c| !c.is_empty()),
                m.begin_read_back(world).expect("印を積める").is_some(),
            )
        });
        (text, marker)
    };
    let before = state(&gpu.rig.world);
    let args = Args {
        scope: None,
        ghost_name: None,
        hide: vec![],
    };
    let waiting = super::answer(&gpu.rig.world, GhostSeatId::FIRST, &args).is_none();
    gpu.draw_surfaces = true;
    gpu.frames(1);
    let after = state(&gpu.rig.world);
    let read = matches!(
        super::answer(&gpu.rig.world, GhostSeatId::FIRST, &args),
        Some(Step::Read(..))
    );
    let down = gpu.shutdown();

    assert_eq!(
        (first, spoke, before, waiting, after, read, down),
        (
            true,
            true,
            (Some(true), Some((true, false))),
            true,
            (Some(true), Some((true, true))),
            true,
            true
        ),
        "（最初の字, 字が現れ切った, 段の前（文字を積める, 印（節が在る, 積める））, まだと答えた, 段の後, 読み出しを待つ種, 降ろせた）"
    );
}
