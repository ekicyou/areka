//! 旧 SERIKO 1.x の書式で書いたシェルが、新しい書式の同じ中身と同じ表になることの檻。

use crate::test_support::{table_and_logs, table_of, warns};
use dola::TimeSpan;

// ukadoc の descript_shell_surfaces の「新旧定義の違い」（caption_seriko-redefine）。
// 正典の旧定義の例は `2pattern6,101,70,overlay,0,0` と書くが、新定義の例と前後のコマは 200,100 に置く。
// 誤記として新定義に合わせた。
const LEGACY: &str = "surface1
{
0interval,rarely
0pattern0,0,0,alternativestart,[1,2]

1interval,never
1pattern0,101,70,overlay,200,100
1pattern1,102,70,overlay,200,100
1pattern2,101,70,overlay,200,100
1pattern3,-1,70,overlay,0,0

2interval,never
2pattern0,101,70,overlay,200,100
2pattern1,102,70,overlay,200,100
2pattern2,101,70,overlay,200,100
2pattern3,-1,70,overlay,0,0
2pattern4,101,70,overlay,200,100
2pattern5,102,70,overlay,200,100
2pattern6,101,70,overlay,200,100
2pattern7,-1,70,overlay,0,0
}
";

const MODERN: &str = "descript
{
version,1
}
surface1
{
animation0.interval,rarely
animation0.pattern0,alternativestart,(1,2)

animation1.interval,never
animation1.pattern0,overlay,101,700,200,100
animation1.pattern1,overlay,102,700,200,100
animation1.pattern2,overlay,101,700,200,100
animation1.pattern3,overlay,-1,700,0,0

animation2.interval,never
animation2.pattern0,overlay,101,700,200,100
animation2.pattern1,overlay,102,700,200,100
animation2.pattern2,overlay,101,700,200,100
animation2.pattern3,overlay,-1,700,0,0
animation2.pattern4,overlay,101,700,200,100
animation2.pattern5,overlay,102,700,200,100
animation2.pattern6,overlay,101,700,200,100
animation2.pattern7,overlay,-1,700,0,0
}
";

#[test]
fn canon_legacy_and_modern_examples_make_the_same_table() {
    let legacy = table_of(LEGACY);
    let modern = table_of(MODERN);
    assert_eq!(legacy.animations(1).len(), 3);
    assert_eq!(legacy.animations(1), modern.animations(1));
}

/// 正典の例の 1 コマの待ちを範囲にしても、旧書式の両端の 10 倍が新しい書式の範囲と同じ表になる。
#[test]
fn canon_examples_with_a_wait_range_make_the_same_table() {
    let legacy =
        table_of(&LEGACY.replacen("1pattern1,102,70,overlay", "1pattern1,102,5-30,overlay", 1));
    let modern = table_of(&MODERN.replacen(
        "animation1.pattern1,overlay,102,700",
        "animation1.pattern1,overlay,102,50-300",
        1,
    ));
    let ranged = &legacy.animations(1)[1].frames[1].wait;
    assert_eq!(
        (ranged.min(), ranged.max()),
        (TimeSpan::from_millis(50), TimeSpan::from_millis(300))
    );
    assert_eq!(legacy.animations(1), modern.animations(1));
}

/// 旧書式の呼び出しの語の相手が番号として読めないと、新しい書式と同じ表になり、同じ記録が 1 度だけ出る。
#[test]
fn legacy_call_with_an_unreadable_target_is_warned_once_like_the_modern_one() {
    let legacy_text = "surface10\n{\n\
        0interval,random,2\n\
        0pattern0,100,5,overlay,0,0\n\
        0pattern1,0,0,start,abc\n}\n";
    let modern_text = "descript\n{\nversion,1\n}\nsurface10\n{\n\
        animation0.interval,random,2\n\
        animation0.pattern0,overlay,100,50,0,0\n\
        animation0.pattern1,start,abc\n}\n";
    let (legacy, logs) = table_and_logs(legacy_text);
    assert_eq!(legacy.animations(10), table_of(modern_text).animations(10));
    let warns = warns(&logs);
    assert_eq!(warns.len(), 1, "{warns:#?}");
    for field in ["pattern=1", "word=\"start\"", "target=\"abc\""] {
        assert!(warns[0].contains(field), "{field}: {}", warns[0]);
    }
}
