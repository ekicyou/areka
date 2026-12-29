//! 命令ごとの読み分けの檻: 当てるタグの表・区間の内と外・印の書き誤り。

use super::*;
use ParallelFault::{MarkArgument, MarkMisplaced, NestedOpen, StrayClose, Tag};
use ParallelRead::{Apply, Close, Discard, Head, Main, Open};
use areka_parsers::sakura::parse;

fn main_talk(script: &str) -> Vec<ParallelRead> {
    read_all(parse(script).iter(), false)
}

fn parallel_script(script: &str) -> Vec<ParallelRead> {
    read_all(parse(script).iter(), true)
}

/// 1 命令の綴りを、区間の外・区間の中・パラレルの 1 本の 3 通りで引く。
fn assert_tag(tag: &str, in_flow: ParallelRead) {
    assert_eq!(parse(tag).len(), 1, "tag = {tag}");
    assert_eq!(main_talk(tag), [Main], "tag = {tag}");
    assert_eq!(
        main_talk(&format!(r"\![parallel,1]{tag}\![parallel,0]{tag}")),
        [Open, in_flow, Close, Main],
        "tag = {tag}"
    );
    assert_eq!(
        parallel_script(&format!(r"\![parallel]{tag}")),
        [Head, in_flow],
        "tag = {tag}"
    );
}

#[test]
fn every_instruction_kind_is_read_in_all_three_places() {
    let kinds = [
        ("あ", Discard(Tag)),
        (r"\p[2]", Apply),
        (r"\s[10]", Apply),
        (r"\b[2]", Discard(Tag)),
        (r"\_w[100]", Apply),
        (r"\n", Discard(Tag)),
        (r"\q[題,ID]", Discard(Tag)),
        (r"\_l[1,2]", Discard(Tag)),
        (r"\e", Apply),
        (r"\c", Discard(Tag)),
        (r"\C", Discard(Tag)),
        (r"\*", Discard(Tag)),
        (r"\-", Discard(Tag)),
        ("%username", Discard(Tag)),
        (r"\![raise,OnX]", Discard(Tag)),
        (r"\f[bold,1]", Discard(Tag)),
        (r"\_a[x]", Discard(Tag)),
        (r"\_a", Discard(Tag)),
        (r"\i[1]", Apply),
        (r"\_u[0]", Discard(Tag)),
    ];
    let mut seen = Vec::new();
    for (tag, in_flow) in kinds {
        assert_tag(tag, in_flow);
        let kind = std::mem::discriminant(&parse(tag)[0]);
        assert!(!seen.contains(&kind), "same kind twice: {tag}");
        seen.push(kind);
    }
}

#[test]
fn tags_in_the_table_are_applied() {
    for tag in [
        r"\0",
        r"\1",
        r"\w5",
        r"\__w[100]",
        r"\_v[a.wav]",
        r"\_V",
        r"\8[a.wav]",
        r"\![bind,腕,伸び,1]",
        r"\![bind-noevent,腕,伸び,1]",
        r"\![anim,pause,1]",
        r"\![move,10,20]",
        r"\![moveasync,10,20]",
        r"\![moveasync,cancel]",
        r"\![sound,play,a.wav]",
        r"\v",
        r"\![set,alignmenttodesktop,top]",
        r"\![set,alignmentondesktop,top]",
        r"\![set,sticky-window,0,1]",
        r"\![reset,sticky-window]",
        r"\![execute,resetwindowpos]",
        r"\![set,zorder,1,0]",
        r"\![reset,zorder]",
        r"\![set,windowstate,stayontop]",
        r"\![set,scaling,50]",
        r"\![set,alpha,50]",
        r"\![play,pos,1]",
        r"\![play,zorder,1]",
        r"\![play,scale,1]",
        r"\![play,alpha,1]",
        r"\![play,crop,1]",
        r"\![play,sound,fade,1]",
        r"\![play,fastforward]",
        r"\![play,fastmode,1]",
        r"\![play,fastmode,0]",
    ] {
        assert_tag(tag, Apply);
    }
}

#[test]
fn commands_outside_the_table_are_discarded() {
    for tag in [
        r"\![play,sound]",
        r"\![play,sound,stop]",
        r"\![play,fastmode]",
        r"\![play,fastmode,2]",
        r"\![play]",
        r"\![set]",
        r"\![set,balloonoffset,1,2]",
        r"\![set,balloonalign,left]",
        r"\![set,choicetimeout,100]",
        r"\![set,balloontimeout,100]",
        r"\![set,property,a,b]",
        r"\![execute,resetballoonpos]",
        r"\![lock,balloonmove]",
        r"\![unlock,balloonmove]",
        r"\![enter,nouserbreakmode]",
        r"\![leave,nouserbreakmode]",
        r"\![text,reveal,1]",
        r"\![*]",
        r"\![notify,OnX]",
        r"\![embed,OnX]",
        r"\![raiseother,g,OnX]",
        r"\![notifyother,g,OnX]",
        r"\![change,ghost,g]",
        r"\![reload,shell]",
        r"\![open,sliderinput]",
        r"\j[ID]",
        r"\![unheard-of]",
        r"\![actor,enter,さくら,0]",
        r"\![actor,leave]",
    ] {
        assert_tag(tag, Discard(Tag));
    }
}

#[test]
fn a_bare_mark_is_misplaced_everywhere_in_a_main_talk() {
    assert_eq!(
        main_talk(r"\![parallel]\s[1]\![parallel]\![parallel,1]\![parallel]\s[1]"),
        [
            Discard(MarkMisplaced),
            Main,
            Discard(MarkMisplaced),
            Open,
            Discard(MarkMisplaced),
            Apply
        ]
    );
    assert_eq!(main_talk(r#"\!["parallel"]"#), [Discard(MarkMisplaced)]);
}

#[test]
fn a_nested_open_does_not_deepen_the_section() {
    assert_eq!(
        main_talk(r"\![parallel,1]\![parallel,1]\s[1]\![parallel,0]\s[1]\![parallel,0]\s[1]"),
        [
            Open,
            Discard(NestedOpen),
            Apply,
            Close,
            Main,
            Discard(StrayClose),
            Main
        ]
    );
}

#[test]
fn a_mark_with_another_argument_changes_nothing_around_it() {
    for mark in [
        r"\![parallel,2]",
        r"\![parallel,on]",
        r"\![parallel,]",
        r"\![parallel,1,1]",
    ] {
        let bad = Discard(MarkArgument);
        assert_eq!(
            main_talk(&format!(
                r"{mark}\s[1]\![parallel,1]{mark}\s[1]\![parallel,0]"
            )),
            [bad, Main, Open, bad, Apply, Close],
            "mark = {mark}"
        );
        assert_eq!(
            parallel_script(&format!(r"\![parallel]{mark}\s[1]")),
            [Head, bad, Apply],
            "mark = {mark}"
        );
    }
}

#[test]
fn marks_inside_a_parallel_script_are_misplaced() {
    assert_eq!(
        parallel_script(r"\![parallel]\![parallel,1]\s[1]\![parallel,0]\s[1]\![parallel]\s[1]"),
        [
            Head,
            Discard(MarkMisplaced),
            Apply,
            Discard(MarkMisplaced),
            Apply,
            Discard(MarkMisplaced),
            Apply
        ]
    );
}

#[test]
fn an_unclosed_section_runs_to_the_end_and_reading_goes_past_the_end_tag() {
    assert_eq!(
        main_talk(r"\s[1]\![parallel,1]\s[1]\eあ"),
        [Main, Open, Apply, Apply, Discard(Tag)]
    );
    assert_eq!(
        main_talk(r"\e\![parallel,1]\s[1]\e\![parallel,0]\s[1]"),
        [Main, Open, Apply, Apply, Close, Main]
    );
    assert_eq!(
        parallel_script(r"\![parallel]\e\s[1]あ"),
        [Head, Apply, Apply, Discard(Tag)]
    );
}
