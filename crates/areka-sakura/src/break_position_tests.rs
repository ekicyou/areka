//! 中断位置の檻。台本を手で送る刻みだけで進めて止め、完了の知らせに載った位置を見る。

use std::sync::mpsc;

use areka_talk::{ChoiceWaiting, StartTalk, TalkDone, TalkEndReason, TalkId};
use dola::time::testing::at_ms;

use crate::contract::{SakuraMsg, SystemVarSnapshot};
use crate::drive::strict_tests::hooks;
use crate::drive::talk_handler;
use crate::strict::StrictHooks;

const TALK: TalkId = TalkId(1);

/// 完了だけを残す受け口（選択待ちの知らせは `None`）。
struct Notice(Option<TalkDone>);

impl From<TalkDone> for Notice {
    fn from(done: TalkDone) -> Self {
        Self(Some(done))
    }
}

impl From<ChoiceWaiting> for Notice {
    fn from(_: ChoiceWaiting) -> Self {
        Self(None)
    }
}

/// 台本を進める 1 手（時刻はミリ秒）。
#[derive(Clone, Copy, Debug)]
enum Step {
    Tick(i64),
    Release(i64),
}

/// 台本を始めて `steps` を順に送り、止めたときの中断位置を返す。
///
/// ふつうの台本と strict の台本の両方で流し、同じ値になることも確かめる。
fn stopped_after(script: &str, username: &str, steps: &[Step]) -> Option<usize> {
    let plain = stopped_once(script, username, None, steps);
    let strict = stopped_once(script, username, Some(hooks()), steps);
    assert_eq!(
        strict, plain,
        "{script}: strict（左）とふつうの台本（右）で位置が違う"
    );
    plain
}

fn stopped_once(
    script: &str,
    username: &str,
    strict: Option<StrictHooks>,
    steps: &[Step],
) -> Option<usize> {
    let mut vars = SystemVarSnapshot::default();
    vars.insert("username", username);
    let start = StartTalk {
        strict: strict.is_some(),
        ..StartTalk::new(TALK, script)
    };
    let (tx, rx) = mpsc::channel::<Notice>();
    let mut handle = talk_handler(Vec::new(), vars, tx, strict);
    let msgs = steps.iter().map(|step| match *step {
        Step::Tick(ms) => SakuraMsg::Tick(at_ms(ms)),
        Step::Release(ms) => SakuraMsg::ReleaseWait {
            talk_id: TALK,
            at: at_ms(ms),
        },
    });
    for msg in std::iter::once(SakuraMsg::Start(start)).chain(msgs) {
        assert!(
            handle(msg).is_continue(),
            "{script}: 止める前にトークが終わった"
        );
    }
    assert!(handle(SakuraMsg::Close).is_break());
    let dones: Vec<TalkDone> = rx.try_iter().filter_map(|notice| notice.0).collect();
    assert_eq!(dones.len(), 1, "{script}");
    assert_eq!(dones[0].reason, TalkEndReason::Interrupted, "{script}");
    dones[0].break_position
}

/// 本番と同じ 50 ミリ秒ごとの刻みを、0 から `until` ミリ秒まで並べる。
fn ticks(until: i64) -> Vec<Step> {
    (0..=until).step_by(50).map(Step::Tick).collect()
}

/// 名前が「ポナ」の利用者の台本を、`until` ミリ秒の刻みの後で止めた位置。
fn at(script: &str, until: i64) -> Option<usize> {
    stopped_after(script, "ポナ", &ticks(until))
}

/// （台本, 止める前の最後の刻み, 位置）の表を確かめる。
fn assert_positions(table: &[(&str, i64, usize)]) {
    for &(script, until, position) in table {
        assert_eq!(at(script, until), Some(position), "{script} を {until} で");
    }
}

/// 話が 1 度も進まないうちに止めると 0。
#[test]
fn position_is_zero_before_the_first_tick() {
    assert_eq!(stopped_after(r"\s[2]あいうえお", "ポナ", &[]), Some(0));
}

/// 最後に出た字の終わりまでを、タグの綴りも入れて UTF-16 の単位で数える。
#[test]
fn text_is_counted_to_the_last_shown_glyph() {
    assert_positions(&[
        (r"\s[2]あいうえお", 0, 6),
        (r"\s[2]あいうえお", 100, 8),
        ("𠮷野", 0, 2),
        ("𠮷野", 50, 3),
    ]);
    // 刻みが字の出る時刻（100 ミリ秒）に届かなければ、次の字を数えない。
    let early = [Step::Tick(0), Step::Tick(99)];
    assert_eq!(stopped_after("あいう", "ポナ", &early), Some(2));
}

/// 組み合わせの 1 字は、作っている文字を全部数える。
#[test]
fn combined_glyph_is_counted_whole() {
    assert_positions(&[
        ("👨\u{200D}👩\u{200D}👧あ", 0, 8),
        ("👨\u{200D}👩\u{200D}👧あ", 50, 9),
        (r"か\_u[0x309A]き", 0, 12),
        (r"か\_u[0x309A]き", 50, 13),
    ]);
}

/// 2 文字の綴りと文字の番号のタグは、綴りの全部を数える。
#[test]
fn escaped_and_numbered_glyphs_are_counted_by_their_spelling() {
    assert_positions(&[
        (r"あ\\い\%う", 0, 1),
        (r"あ\\い\%う", 50, 3),
        (r"あ\\い\%う", 100, 4),
        (r"あ\\い\%う", 150, 6),
        (r"あ\\い\%う", 200, 7),
        (r"\_u[0x3042]い", 0, 11),
        (r"\_u[0x3042]い", 50, 12),
        (r"\_m[0x41]い", 0, 9),
    ]);
}

/// 置き換わる語は 1 字目で綴りの全部を数える。知らない名前も同じで、空の値はタグと同じに数える。
#[test]
fn replaced_word_is_counted_by_its_spelling() {
    assert_positions(&[
        (r"%usernameさん", 0, 9),
        (r"%usernameさん", 50, 9),
        (r"%usernameさん", 100, 10),
        (r"%selfnameさん", 0, 9),
        (r"%selfnameさん", 400, 9),
        (r"%selfnameさん", 450, 10),
    ]);
    let empty = |script: &str, until| stopped_after(script, "", &ticks(until));
    assert_eq!(empty(r"%usernameあい", 0), Some(10));
    assert_eq!(empty(r"\q[はい,OnYes]%username\e", 0), Some(21));
}

/// 待っているタグは、待ちの間ずっと終わりまでを数える。
#[test]
fn waiting_tag_is_counted_while_it_waits() {
    assert_positions(&[
        (r"あ\w9い", 0, 1),
        (r"あ\w9い", 50, 4),
        (r"あ\w9い", 450, 4),
        (r"あ\w9い", 500, 5),
        (r"あ\_w[300]い", 300, 9),
        (r"\w9あ", 0, 3),
    ]);
}

/// 達したタグは、字を出さないものも終わりまで数える。選択肢の待ちの間は `\e`・`\-` を数えない。
#[test]
fn reached_tags_are_counted_and_the_end_of_script_is_not() {
    assert_positions(&[
        (r"\q[はい,OnYes]\e", 0, 12),
        (r"\q[はい,OnYes]\e", 1000, 12),
        (r"\q[はい,OnYes]\-", 1000, 12),
        (r"\q[はい,OnYes]\1\e", 1000, 14),
        (r"\q[はい,OnYes]\0\e", 1000, 14),
        (r"\q[はい,OnYes]\n\e", 1000, 14),
        (r"\q[はい,OnYes]\![nosuch]\e", 1000, 22),
        (r"あ\0い", 0, 1),
        (r"あ\0い", 50, 4),
        (r"あ\nい", 0, 1),
        (r"あ\nい", 50, 4),
        (r"あ\n\w9い", 50, 6),
        (r"\_a[x]あ\_aい", 0, 7),
        (r"\_a[x]あ\_aい", 50, 11),
    ]);
}

/// 何も起きないタグは、後ろの字に達したときに初めて数える。
#[test]
fn inert_tag_is_counted_only_after_something_later_is_reached() {
    for (tag, len) in [
        (r"\*", 2),
        (r"\i[1]", 5),
        (r"\_u[0]", 6),
        (r"\C", 2),
        (r"\_a", 3),
        (r"\![parallel,1]\![parallel,0]", 28),
    ] {
        let between = format!("あ{tag}い");
        assert_eq!(at(&between, 0), Some(1), "{between}");
        assert_eq!(at(&between, 50), Some(1 + len + 1), "{between}");
        let last = format!(r"\q[はい,OnYes]{tag}\e");
        assert_eq!(at(&last, 1000), Some(12), "{last}");
    }
}

/// 始まったパラレルの区間は、区間の進みによらず閉じる印まで、印が無ければ `\e` の前か終わりまで数える。
#[test]
fn started_section_is_counted_whole() {
    assert_positions(&[
        (r"\q[はい,OnYes]\![parallel,1]\s[1]\![parallel,0]\e", 0, 45),
        (
            r"\q[はい,OnYes]\![parallel,1]\w9\s[1]\![parallel,0]\e",
            0,
            48,
        ),
        (r"\q[はい,OnYes]\![parallel,1]\s[1]\e", 0, 31),
        (r"\q[はい,OnYes]\![parallel,1]\s[1]", 0, 31),
        // 区間の終わりに在る読み捨ての字も、区間の綴りとして数える。
        (r"\q[はい,OnYes]\![parallel,1]\s[1]あい\e", 0, 33),
        (r"\q[はい,OnYes]\![parallel,1]\s[1]%username", 0, 40),
        (r"\![parallel,1]\s[1]\![parallel,0]あい", 0, 34),
        (r"\![parallel,1]\s[1]\![parallel,0]あい", 50, 35),
        (r"あ\![parallel,1]\s[1]\![parallel,0]い", 0, 1),
        (r"あ\![parallel,1]\s[1]\![parallel,0]い", 50, 35),
    ]);
}

/// 長さ 0 の字の直後の字は、同じ話者なら 1 字分遅れて出る。話者が違うか、`\c` をはさめば遅れない。
#[test]
fn glyph_after_an_instant_glyph_waits_for_its_turn() {
    assert_positions(&[
        (r"\![*]あい", 0, 5),
        (r"\![*]あい", 50, 6),
        (r"%*あい", 0, 2),
        (r"%*あい", 50, 3),
        (r"\q[はい,OnYes]あ\e", 0, 12),
        (r"\q[はい,OnYes]あ\e", 50, 13),
        (r"\![*]\1あい", 0, 8),
        (r"\![*]\cあい", 0, 8),
        (r"\![*]\1\0あい", 0, 9),
    ]);
}

/// 追記の台本は、その台本の先頭から数える。
#[test]
fn append_script_is_counted_from_its_own_head() {
    assert_positions(&[(r"\Cあい", 0, 3), (r"\Cあい", 50, 4)]);
}

/// 知らせを待つ区切りの後ろのタグは、待ちが解け、その時刻が来るまで数えない。
#[test]
fn tag_after_a_release_wait_is_counted_only_after_the_release() {
    let script = r"あ\![move,--X=10,--time=100,--event=OnX]\0いう";
    for (rest, position) in [
        (&[][..], 39),
        (&[Step::Tick(9000)][..], 39),
        (&[Step::Tick(5000), Step::Release(5010)][..], 39),
        (
            &[Step::Tick(5000), Step::Release(5010), Step::Tick(5050)][..],
            42,
        ),
    ] {
        let steps = [&[Step::Tick(0), Step::Tick(50)][..], rest].concat();
        assert_eq!(
            stopped_after(script, "ポナ", &steps),
            Some(position),
            "{steps:?}"
        );
    }
}

/// 並べる綴り。後ろの全部を区間や引数に変えてしまう、閉じの無い綴りは入れない。
const SPELLINGS: &[&str] = &[
    "あいう",
    "𠮷",
    "👨\u{200D}👩\u{200D}👧",
    r"\\",
    r"\_u[0x3042]",
    r"\_u[0x309A]",
    r"\_u[0]",
    "%username",
    "%selfname",
    "%*",
    r"\![*]",
    r"\q[はい,OnYes]",
    r"\s[2]",
    r"\0",
    r"\1",
    r"\p[2]",
    r"\n",
    r"\c",
    r"\C",
    r"\*",
    r"\_a[x]",
    r"\_a",
    r"\w2",
    r"\_w[30]",
    r"\![move,10,0,60]",
    r"\![move,--X=10,--time=60,--event=OnX]",
    r"\![move,--X=10,--event=OnX]",
    // 待ちの直後の話者の切り替えは項目を作らないので、解けた時に位置が戻りやすい。
    r"\![move,--X=10,--time=60,--event=OnX]\0",
    r"\![move,--X=10,--event=OnX]\1",
    r"\![parallel,1]\w9\s[1]\![parallel,0]",
];

struct Random(u64);

impl Random {
    fn below(&mut self, count: usize) -> usize {
        // xorshift64
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        ((self.0 >> 16) % count as u64) as usize
    }
}

/// 時刻の戻らない刻みと解きの列。解きは最後の刻みより後の時刻にもなり、最後の刻みまでに
/// `waits` 個の待ちが必ず解ける。
fn random_steps(random: &mut Random, waits: usize) -> Vec<Step> {
    let mut now = 0;
    let mut steps = vec![Step::Tick(now)];
    for _ in 0..30 {
        now += random.below(80) as i64;
        steps.push(if random.below(4) == 0 {
            Step::Release(now)
        } else {
            Step::Tick(now)
        });
    }
    for _ in 0..waits {
        steps.extend([Step::Tick(now + 10_000), Step::Release(now + 10_010)]);
        now += 10_010;
    }
    steps.push(Step::Tick(now + 10_000));
    steps
}

/// どう並べた台本でも、刻みと解きが進む間に位置は戻らず、選択肢を待つ間は `\e` の直前に着く。
#[test]
fn position_never_goes_back_and_ends_just_before_the_end_tag() {
    const PARTS: usize = 6;
    let mut random = Random(0x9E37_79B9_7F4A_7C15);
    for _ in 0..100 {
        let mut script: String = (0..PARTS)
            .map(|_| SPELLINGS[random.below(SPELLINGS.len())])
            .collect();
        script.push_str(r"\q[z,z]");
        let before_end = script.encode_utf16().count();
        script.push_str(r"\e");

        let steps = random_steps(&mut random, PARTS);
        let mut last = Some(0);
        for sent in 1..=steps.len() {
            let position = stopped_after(&script, "ポナ", &steps[..sent]);
            assert!(
                position >= last,
                "{script}: {last:?} から {position:?} へ戻った {:?}",
                &steps[..sent]
            );
            last = position;
        }
        assert_eq!(last, Some(before_end), "{script}");
    }
}
