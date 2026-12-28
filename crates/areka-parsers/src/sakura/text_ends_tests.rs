//! 本文の綴りの、字ごとの終わりの単体テスト（`parse_noted` の読みと突き合わせる）。

use super::{Instruction, parse_noted, text_char_ends};

/// 本文になる綴りを混ぜた台本（`か\u{3099}` は結合文字、家族の絵文字は ZWJ の組）。
const SCRIPTS: &[&str] = &[
    "こんにちは",
    r"\0前\\後\%名\w5\\\\\%%username末",
    r"あ\_u[0x3042]い\_m[0x41]\_u[12356]\\",
    r"\_u[0xD842]\_u[0xDFB7]𠮷\_m[0xD83D]\_u[0xDE00]終",
    r"あ\_u[0xD842]い\_u[0]う\_m[abc]え",
    "\\s[0]か\u{3099}\\%👨\u{200D}👩\u{200D}👧\\_u[0x3099]\\n家",
    r"\q[ID][題\]あと\_u[0x3042,x]\\",
];

#[test]
fn every_text_has_one_end_per_char_and_each_end_cuts_after_that_char() {
    for script in SCRIPTS {
        let mut texts = 0;
        for read in parse_noted(script) {
            let Instruction::Text(text) = read.instruction else {
                continue;
            };
            texts += 1;
            let spelling = &script[read.span];
            let ends = text_char_ends(spelling);
            assert_eq!(ends.len(), text.chars().count(), "{spelling:?}");
            assert_eq!(ends.last(), Some(&spelling.len()), "{spelling:?}");
            assert!(ends.is_sorted_by(|a, b| a < b), "{spelling:?}: {ends:?}");
            for (n, &end) in ends.iter().enumerate() {
                let head: String = text.chars().take(n + 1).collect();
                let reads = parse_noted(&spelling[..end]);
                assert_eq!(reads.len(), 1, "{spelling:?} の {end} まで");
                assert_eq!(reads[0].instruction, Instruction::Text(head));
            }
        }
        assert!(texts > 0, "本文が無い: {script:?}");
    }
}

#[test]
fn ends_are_byte_offsets_after_the_whole_spelling_of_each_char() {
    assert_eq!(text_char_ends(r"あ\\\%b"), [3, 5, 7, 8]);
    assert_eq!(text_char_ends(r"\_u[0x3042]い"), [11, 14]);
    assert_eq!(text_char_ends(r"\_u[0xD842]\_m[0xDFB7]a"), [22, 23]);
    assert_eq!(text_char_ends("か\u{3099}"), [3, 6]);
    assert!(text_char_ends("").is_empty());
}
