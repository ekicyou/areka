//! 追記の台本の頭の読みの檻。同じ台本を組み立てた結果と、選択肢の ID・待ち時間が食い違わない。

use super::*;
use crate::compile::compile_carrying;
use crate::contract::SystemVarSnapshot;
use areka_talk::{ChoiceCarry, TalkEndReason};
use dola::TimeDelta;
use dola::cue::{BarrierKind, CueCommand, CuePayload};
use dola::time::testing::delta_ms;

fn head(ids: &[&str], choice_timeout: Option<Option<TimeDelta>>) -> Option<AppendHead> {
    Some(AppendHead {
        choice_ids: ids.iter().map(ToString::to_string).collect(),
        choice_timeout,
    })
}

#[test]
fn append_script_yields_written_choices_and_last_timeout() {
    let zero = Some(Some(delta_ms(0)));
    for (script, want) in [
        (r"\C", head(&[], None)),
        (r"\Cあ\e", head(&[], None)),
        (r"\C\q[題,A]\q[題,OnB,r0]\e", head(&["A", "OnB"], None)),
        (r"\C\q[題,A]\q[題,A]\q[題]", head(&["A", "A", ""], None)),
        (r"\C\q[題,script:\s[1\]]\e", head(&[r"script:\s[1]"], None)),
        (r"\C\q[題,%username]\e", head(&["%username"], None)),
        (r"\C\*\e", head(&[], zero)),
        (r"\C\*\q[題,A]\e", head(&["A"], zero)),
        (
            r"\C\*\![set,choicetimeout,1500]\e",
            head(&[], Some(Some(delta_ms(1500)))),
        ),
        (r"\C\![set,choicetimeout,1500]\*\e", head(&[], zero)),
        (r"\C\*\![set,choicetimeout]\e", head(&[], Some(None))),
        (r"\C\*\![set,choicetimeout,abc]\e", head(&[], Some(None))),
        // `\c` が消す選択肢も書かれたまま返す。
        (r"\C\q[題,A]\c\q[題,B]\e", head(&["A", "B"], None)),
        // `\e` の後ろは読まない。
        (r"\C\q[題,A]\e\q[題,B]\*\-", head(&["A"], None)),
        (r"\C\C\q[題,A]\e", head(&["A"], None)),
        // 区間の中の命令は読まず、区間の外は読む。
        (
            r"\C\![parallel,1]\-\q[中,X]\*\![parallel,0]\e",
            head(&[], None),
        ),
        (
            r"\C\q[題,A]\![set,choicetimeout,1500]\![parallel,1]\q[中,X]\*\![set,choicetimeout]\-\![parallel,0]\q[題,B]\e",
            head(&["A", "B"], Some(Some(delta_ms(1500)))),
        ),
        (r"\C\![parallel,1]\q[中,X]", head(&[], None)),
        // 区間の中でも `\e` は台本の終わり。
        (
            r"\C\q[題,A]\![parallel,1]\e\![parallel,0]\q[題,B]\-",
            head(&["A"], None),
        ),
    ] {
        assert_eq!(read_append(script), want, "{script}");
    }
}

#[test]
fn other_scripts_and_quitting_append_do_not_carry() {
    for script in [
        "",
        r"\e",
        r"\e\C",
        r"\q[題,A]\*\e",
        r"あ\C\q[題,A]\e",
        r"\s[0]\C\e",
        r"\*\C\e",
        r"\C\-",
        r"\C\q[題,A]\*\-",
        r"\Cあ\-\e",
    ] {
        assert_eq!(read_append(script), None, "{script}");
    }
}

/// 引き継ぎの値と台本の指定を見分けるため、台本に書かない値を引き継がせて組み立てる。
#[test]
fn head_agrees_with_the_compiled_talk() {
    let carried = Some(delta_ms(98_765));
    for script in [
        r"\C",
        r"\C\q[題,A]\1\q[題,OnB,r0]\w9\e",
        r"\C\q[題,script:\s[1\]]\q[題,%username]",
        r"\C\*\q[題,A]\e",
        r"\C\q[題,A]\![set,choicetimeout,1500]\e",
        r"\C\![set,choicetimeout,-1]\*\![set,choicetimeout, 700 ]\e",
        r"\C\*\![set,choicetimeout]\e",
        r"\C\![set,choicetimeout,abc]\e",
        r"\C\q[題,A]\c\C\q[題,B]\e\q[題,Z]\*\-",
        r"\C\q[題,A]\*\-",
        r"\C\q[題,A]\![parallel,1]\q[中,X]\*\-\![parallel,0]\q[題,B]\e",
        r"\C\q[題,A]\![parallel,1]\q[中,X]\*\-",
        r"\C\q[題,A]\![parallel,1]\e\![parallel,0]\q[題,B]\-",
        r"\C\q[題,A]\![parallel,0]\q[題,B]\*\e",
    ] {
        let talk = compile_carrying(
            &areka_parsers::sakura::parse(script),
            &SystemVarSnapshot::default(),
            Some(&ChoiceCarry {
                timeout_directive: carried,
                ..Default::default()
            }),
        );
        let Some(head) = read_append(script) else {
            assert_eq!(talk.end, TalkEndReason::Quit, "{script}");
            continue;
        };
        assert_eq!(talk.end, TalkEndReason::Ended, "{script}");
        let cues = talk.sheet.cues();
        let ids: Vec<String> = cues
            .iter()
            .filter_map(|cue| match &cue.payload {
                CuePayload::Command(CueCommand::Choice { id, .. }) => Some(id.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(head.choice_ids, ids, "{script}");
        assert_eq!(
            cues.last().expect("区切りがある").payload,
            CuePayload::Barrier(BarrierKind::WaitForChoice {
                timeout: head.choice_timeout.unwrap_or(carried),
            }),
            "{script}"
        );
    }
}

/// 組み立てなら警告になる綴りを含む台本でも、読むだけでは記録を残さない。
#[test]
fn reading_leaves_no_record() {
    let (head, events) = log_capture_kit::capture(|| {
        read_append(r"\C\![set,choicetimeout,abc]\_a[X]\_u[zz]\nosuch[1]\q[題,A]\c\e")
    });
    assert!(head.is_some());
    assert!(events.is_empty(), "{events:?}");
}
