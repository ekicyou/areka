//! `\![actor,…]` の引数の読み分けの檻。

use super::*;

fn enter<'a>(who: &'a str, scope: &str) -> Option<CastDirective<'a>> {
    Some(CastDirective::Enter {
        who,
        scope: ActorKey::from(scope),
    })
}

#[test]
fn parse_reads_each_argument_shape() {
    let leave = |who| Some(CastDirective::Leave { who });
    let bad = || Some(CastDirective::Malformed);
    let long = "長".repeat(10_000);
    let long_tokens = ["enter", long.as_str(), "0"];
    let table: Vec<(&[&str], Option<CastDirective<'_>>)> = vec![
        (&["enter", "さくら", "0"], enter("さくら", "0")),
        (&["leave", "さくら"], leave("さくら")),
        (&["leave"], Some(CastDirective::LeaveAll)),
        // 名前とスコープは前後の空白を落とす。
        (&["enter", " さくら　", " 1 "], enter("さくら", "1")),
        (&["leave", " さくら "], leave("さくら")),
        // 名前は中身を調べない。
        (&["enter", "a,\nb", "0"], enter("a,\nb", "0")),
        (&long_tokens, enter(&long, "0")),
        // 鍵は読んだ数の綴り。
        (&["enter", "a", "00"], enter("a", "0")),
        (&["enter", "a", "+0"], enter("a", "0")),
        (&["enter", "a", "4294967295"], enter("a", "4294967295")),
        (&["enter", "a", "4294967296"], bad()),
        (&["enter", "a", "-1"], bad()),
        (&["enter", "a", "1.0"], bad()),
        (&["enter", "a", "０"], bad()),
        (&["enter", "a", "x"], bad()),
        // 足りない・空。
        (&["enter"], bad()),
        (&["enter", "a"], bad()),
        (&["enter", "a", ""], bad()),
        (&["enter", "", "0"], bad()),
        (&["enter", " ", "0"], bad()),
        (&["leave", ""], bad()),
        (&["leave", " "], bad()),
        // 多い引数は読まない。
        (&["enter", "a", "1", "x"], enter("a", "1")),
        (&["leave", "a", ""], leave("a")),
        // 担当外。第 1 引数の空白は落とさない。
        (&[], None),
        (&[""], None),
        (&["dance", "a", "0"], None),
        (&["Enter", "a", "0"], None),
        (&[" enter", "a", "0"], None),
        (&["leave ", "a"], None),
    ];
    for (tokens, expected) in table {
        assert_eq!(parse(tokens), expected, "{tokens:?}");
    }
}
