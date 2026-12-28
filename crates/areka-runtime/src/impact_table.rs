//! 影響の段の表（さくらスクリプトのタグの影響が届く範囲）。
//!
//! 段は、正典の書くとおりに動いたときの影響の範囲で決める。実装の有無・出どころ・引数の値の
//! 善し悪しでは変えない。どの綴りにも当たる行は高々 1 つで、行の並びに優先順位は無い。

use areka_parsers::sakura::{Instruction, Read, ReadNote};

/// 影響の段（低い方から順）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Impact {
    /// 演技の範疇。
    Low,
    /// ベースウェアの中で、演技を超えて残る。
    Medium,
    /// ベースウェアの外。
    High,
}

impl Impact {
    /// 記録と答えに書く語（`"low"`・`"medium"`・`"high"`）。
    pub fn as_str(self) -> &'static str {
        match self {
            Impact::Low => "low",
            Impact::Medium => "medium",
            Impact::High => "high",
        }
    }
}

/// `\!` の第 2 引数の条件。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Second {
    /// 問わない。
    Any,
    /// この語と同じ。
    Is(&'static str),
    /// 在って空でない。
    Written,
    /// 無いか空。
    Omitted,
}

/// 段の表の 1 行が当たる綴り。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TagForm {
    /// `\![name,first,second,…]`。`first` が `None` なら第 1 引数を問わない。
    Command {
        name: &'static str,
        first: Option<&'static str>,
        second: Second,
    },
    /// `\!` でないタグ（`\` を除いた綴り。引数を問わない）。
    Tag(&'static str),
    /// `%` で始まる変数の全部。
    Variable,
    /// 地の文。
    Text,
}

/// 段の表の 1 行。
pub struct ImpactRow {
    pub form: TagForm,
    pub impact: Impact,
}

const fn high(form: TagForm) -> ImpactRow {
    ImpactRow {
        form,
        impact: Impact::High,
    }
}

const fn medium(form: TagForm) -> ImpactRow {
    ImpactRow {
        form,
        impact: Impact::Medium,
    }
}

const fn low(form: TagForm) -> ImpactRow {
    ImpactRow {
        form,
        impact: Impact::Low,
    }
}

const fn bang(name: &'static str) -> TagForm {
    TagForm::Command {
        name,
        first: None,
        second: Second::Any,
    }
}

const fn bang_arg(name: &'static str, first: &'static str) -> TagForm {
    bang_second(name, first, Second::Any)
}

const fn bang_second(name: &'static str, first: &'static str, second: Second) -> TagForm {
    TagForm::Command {
        name,
        first: Some(first),
        second,
    }
}

const fn tag(spelling: &'static str) -> TagForm {
    TagForm::Tag(spelling)
}

/// 段の表（1 行 1 タグ）。
pub static IMPACT_ROWS: &[ImpactRow] = &[
    // 外のアプリやファイルを開く
    high(tag("j")),
    high(bang_arg("open", "file")),
    high(bang_arg("open", "browser")),
    high(bang_arg("open", "mailer")),
    high(bang_arg("open", "editor")),
    high(bang_arg("open", "explorer")),
    high(bang_arg("open", "help")),
    // HTTP など
    high(bang_arg("execute", "http-get")),
    high(bang_arg("execute", "http-post")),
    high(bang_arg("execute", "http-head")),
    high(bang_arg("execute", "http-put")),
    high(bang_arg("execute", "http-delete")),
    high(bang_arg("execute", "http-patch")),
    high(bang_arg("execute", "http-options")),
    high(bang_arg("execute", "rss-get")),
    high(bang_arg("execute", "rss-post")),
    high(bang_arg("execute", "ical-get")),
    high(bang_arg("execute", "ical-post")),
    high(bang_arg("execute", "whois-get")),
    high(bang_arg("execute", "rdap-get")),
    high(bang_arg("execute", "ping")),
    high(bang_arg("execute", "nslookup")),
    // WebSocket
    high(bang_arg("execute", "websocket")),
    high(bang_arg("send", "websocket")),
    high(bang_arg("send", "websocket-binary")),
    high(bang_arg("close", "websocket")),
    // 外へ取りに行くイベント
    high(bang_arg("execute", "headline")),
    high(bang_arg("execute", "calendarplugin")),
    high(bang("biff")),
    high(tag("7")),
    high(bang("executesntp")),
    // 接続と時計
    high(bang_arg("execute", "network")),
    high(tag("6")),
    // OS の状態
    high(bang_arg("execute", "emptyrecyclebin")),
    high(bang_arg("set", "wallpaper")),
    high(bang_arg("restore", "wallpaper")),
    high(bang_arg("create", "shortcut")),
    // 外のファイル（出力先を書いた形）
    high(bang_arg("execute", "filewatch")),
    high(bang_second("execute", "createnar", Second::Written)),
    high(bang_second("execute", "createupdatedata", Second::Written)),
    // 他のアプリの窓
    high(tag("m")),
    // 入れる・消す
    medium(bang_arg("execute", "install")),
    medium(bang_second("execute", "dropdefault", Second::Is("url"))),
    medium(bang("vanishbymyself")),
    // 更新する
    medium(bang("updatebymyself")),
    medium(bang("update")),
    medium(bang("updateother")),
    // 管理するフォルダへ書く（出力先を書かない形）
    medium(bang_arg("execute", "extractarchive")),
    medium(bang_arg("execute", "compressarchive")),
    medium(bang_arg("execute", "dumpsurface")),
    medium(bang_arg("execute", "dumpballoon")),
    medium(bang_second("execute", "createnar", Second::Omitted)),
    medium(bang_second("execute", "createupdatedata", Second::Omitted)),
    // 共有の予定表
    medium(bang_arg("execute", "schedule-add")),
    medium(bang_arg("execute", "schedule-delete")),
    // 本体の設定と状態
    medium(bang_arg("set", "shioridebugmode")),
    medium(bang("timemachine")),
    // 話し手と絵
    low(tag("0")),
    low(tag("1")),
    low(tag("h")),
    low(tag("u")),
    low(tag("p")),
    low(tag("s")),
    low(tag("i")),
    low(bang("anim")),
    low(bang("bind")),
    low(bang("bind-noevent")),
    low(bang_arg("actor", "enter")),
    low(bang_arg("actor", "leave")),
    low(bang("effect")),
    low(bang("effect2")),
    low(bang("filter")),
    low(bang_arg("lock", "repaint")),
    low(bang_arg("unlock", "repaint")),
    // 窓の位置と見え方
    low(tag("4")),
    low(tag("5")),
    low(bang("move")),
    low(bang("moveasync")),
    low(bang_arg("set", "position")),
    low(bang_arg("reset", "position")),
    low(bang_arg("set", "alignmentondesktop")),
    low(bang_arg("set", "alignmenttodesktop")),
    low(bang_arg("set", "scaling")),
    low(bang_arg("set", "alpha")),
    low(bang_arg("set", "zorder")),
    low(bang_arg("reset", "zorder")),
    low(bang_arg("set", "sticky-window")),
    low(bang_arg("reset", "sticky-window")),
    low(bang_arg("execute", "resetwindowpos")),
    low(bang_arg("set", "windowstate")),
    low(tag("v")),
    // バルーン
    low(tag("b")),
    low(tag("_b")),
    low(bang_arg("set", "balloonoffset")),
    low(bang_arg("set", "balloonalign")),
    low(bang_arg("set", "balloonmarker")),
    low(bang_arg("set", "balloonnum")),
    low(bang_arg("set", "balloontimeout")),
    low(bang_arg("set", "balloonwait")),
    low(bang_arg("set", "autoscroll")),
    low(bang_arg("set", "serikotalk")),
    low(bang_arg("execute", "resetballoonpos")),
    low(bang_arg("lock", "balloonmove")),
    low(bang_arg("unlock", "balloonmove")),
    low(bang_arg("lock", "balloonrepaint")),
    low(bang_arg("unlock", "balloonrepaint")),
    low(tag("__v")),
    low(tag("_!")),
    low(tag("_?")),
    // 文字
    low(TagForm::Text),
    low(tag("n")),
    low(tag("_n")),
    low(tag("c")),
    low(tag("C")),
    low(tag("_l")),
    low(tag("f")),
    low(tag("_u")),
    low(tag("_m")),
    low(tag("&")),
    low(bang("*")),
    low(bang_arg("text", "reveal")),
    // 時間と進み方
    low(tag("w")),
    low(tag("_w")),
    low(tag("__w")),
    low(tag("x")),
    low(tag("t")),
    low(tag("_q")),
    low(tag("_s")),
    low(bang("quicksection")),
    low(bang_arg("wait", "syncobject")),
    low(bang_arg("set", "syncobject")),
    low(bang_arg("reset", "syncobject")),
    low(bang("parallel")),
    low(tag("e")),
    low(tag("a")),
    low(tag("z")),
    // 選択肢
    low(tag("q")),
    low(tag("__q")),
    low(tag("*")),
    low(bang_arg("set", "choicetimeout")),
    low(tag("_a")),
    // 終了と切替
    low(tag("-")),
    low(tag("+")),
    low(tag("_+")),
    low(bang_arg("change", "ghost")),
    low(bang_arg("change", "shell")),
    low(bang_arg("change", "balloon")),
    low(bang_arg("change", "calendarskin")),
    low(bang_arg("call", "ghost")),
    // 読み直し
    low(bang_arg("reload", "ghost")),
    low(bang_arg("reload", "shiori")),
    low(bang_arg("reload", "shell")),
    low(bang_arg("reload", "balloon")),
    low(bang_arg("reload", "descript")),
    low(bang_arg("reload", "makoto")),
    low(bang_arg("reload", "aigraph")),
    low(bang("reloadsurface")),
    low(bang_arg("load", "shiori")),
    low(bang_arg("load", "makoto")),
    low(bang_arg("unload", "shiori")),
    low(bang_arg("unload", "makoto")),
    // イベント
    low(bang("raise")),
    low(bang("notify")),
    low(bang("embed")),
    low(bang("embedrestart")),
    low(bang("raiseother")),
    low(bang("notifyother")),
    low(bang("raiseplugin")),
    low(bang("notifyplugin")),
    low(bang("timerraise")),
    low(bang("timernotify")),
    low(bang("timerraiseother")),
    low(bang("timernotifyother")),
    low(bang("timerraiseplugin")),
    low(bang("timernotifyplugin")),
    low(bang_arg("set", "otherghosttalk")),
    low(bang_arg("set", "othersurfacechange")),
    // 音
    low(tag("8")),
    low(tag("_v")),
    low(tag("_V")),
    low(bang_arg("sound", "play")),
    low(bang_arg("sound", "load")),
    low(bang_arg("sound", "cdplay")),
    low(bang_arg("sound", "loop")),
    low(bang_arg("sound", "wait")),
    low(bang_arg("sound", "pause")),
    low(bang_arg("sound", "resume")),
    low(bang_arg("sound", "stop")),
    low(bang_arg("sound", "option")),
    // 入力欄と選ぶ窓
    low(tag("__t")),
    low(tag("__c")),
    low(bang_arg("open", "teachbox")),
    low(bang_arg("open", "communicatebox")),
    low(bang_arg("open", "inputbox")),
    low(bang_arg("open", "textareabox")),
    low(bang_arg("open", "dialog")),
    low(bang_arg("close", "teachbox")),
    low(bang_arg("close", "communicatebox")),
    low(bang_arg("close", "inputbox")),
    low(bang_arg("close", "textareabox")),
    low(bang_arg("close", "dialog")),
    low(bang_arg("open", "passwordinput")),
    low(bang_arg("open", "dateinput")),
    low(bang_arg("open", "sliderinput")),
    low(bang_arg("open", "timeinput")),
    low(bang_arg("open", "ipinput")),
    low(bang_arg("open", "addressbar")),
    // areka 自身の窓
    low(bang_arg("open", "readme")),
    low(bang_arg("open", "configurationdialog")),
    low(bang_arg("open", "terms")),
    low(bang_arg("open", "calendar")),
    low(bang_arg("open", "messenger")),
    low(bang_arg("open", "ghostexplorer")),
    low(bang_arg("open", "shellexplorer")),
    low(bang_arg("open", "balloonexplorer")),
    low(bang_arg("open", "headlinesensorexplorer")),
    low(bang_arg("open", "pluginexplorer")),
    low(bang_arg("open", "calendarskinexplorer")),
    low(bang_arg("open", "calendarpluginexplorer")),
    low(bang_arg("open", "dressupexplorer")),
    low(bang_arg("open", "rateofusegraph")),
    low(bang_arg("open", "rateofusegraphballoon")),
    low(bang_arg("open", "rateofusegraphtotal")),
    low(bang_arg("open", "surfacetest")),
    low(bang_arg("open", "aigraph")),
    low(bang_arg("open", "developer")),
    low(bang_arg("open", "shiorirequest")),
    low(bang_arg("open", "errorlog")),
    low(bang_arg("open", "pictureviewer")),
    low(bang_arg("open", "archiveviewer")),
    low(bang_arg("open", "backlogviewer")),
    low(bang_second("execute", "dropdefault", Second::Is("file"))),
    // タスクトレイ
    low(bang_arg("set", "tasktrayicon")),
    low(bang_arg("set", "trayballoon")),
    // モードと入力
    low(bang_arg("enter", "nouserbreakmode")),
    low(bang_arg("leave", "nouserbreakmode")),
    low(bang_arg("enter", "onlinemode")),
    low(bang_arg("enter", "passivemode")),
    low(bang_arg("enter", "inductionmode")),
    low(bang_arg("enter", "selectmode")),
    low(bang_arg("enter", "collisionmode")),
    low(bang_arg("leave", "onlinemode")),
    low(bang_arg("leave", "passivemode")),
    low(bang_arg("leave", "inductionmode")),
    low(bang_arg("leave", "selectmode")),
    low(bang_arg("leave", "collisionmode")),
    low(bang_arg("gamepad", "keyassign")),
    low(bang_arg("gamepad", "keyunassign")),
    low(bang_arg("gamepad", "keyclear")),
    // 値を読む・覚えない値を書く
    low(TagForm::Variable),
    low(bang_arg("get", "property")),
    low(bang_arg("set", "property")),
    low(bang_arg("execute", "schedule-get")),
    low(bang_arg("save", "wallpaper")),
    // 始めたことをやめる
    low(bang_arg("cancel", "http")),
    low(bang_arg("cancel", "websocket")),
    low(bang_arg("cancel", "ical")),
    low(bang_arg("cancel", "whois-get")),
    low(bang_arg("cancel", "rdap-get")),
    low(bang_arg("cancel", "filewatch")),
];

/// 汎用の運び手の名前と引数（第 1 引数から）の段。表に無ければ `None`。
///
/// 名前の頭が `\` なら、残りの綴りで `\!` でないタグの行を引く。
pub fn impact_of_command(name: &str, params: &[&str]) -> Option<Impact> {
    if let Some(spelling) = name.strip_prefix('\\') {
        return impact_of_tag(spelling);
    }
    let written = params.get(1).copied().unwrap_or_default();
    impact_where(|form| match *form {
        TagForm::Command {
            name: row_name,
            first,
            second,
        } => {
            row_name == name
                && first.is_none_or(|first| params.first() == Some(&first))
                && match second {
                    Second::Any => true,
                    Second::Is(word) => written == word,
                    Second::Written => !written.is_empty(),
                    Second::Omitted => written.is_empty(),
                }
        }
        TagForm::Tag(_) | TagForm::Variable | TagForm::Text => false,
    })
}

/// 読んだ命令 1 つの段。表に無い・閉じていない・書けない名前なら `None`。
pub fn impact_of(read: &Read) -> Option<Impact> {
    match &read.instruction {
        Instruction::GenericCommand { name, raw_args } => {
            let params: Vec<&str> = raw_args.iter().map(String::as_str).collect();
            impact_of_command(name, &params)
        }
        Instruction::Raw(raw) => {
            if !read.notes.contains(&ReadNote::UnknownTag) {
                return None;
            }
            let head = raw.split('[').next()?;
            impact_of_tag(head.strip_prefix('\\')?)
        }
        Instruction::SpeakerScope { .. } => impact_of_tag("p"),
        Instruction::Surface(_) => impact_of_tag("s"),
        Instruction::BalloonSurface(_) => impact_of_tag("b"),
        Instruction::Wait(_) => impact_of_tag("w"),
        Instruction::NewLine(_) => impact_of_tag("n"),
        Instruction::Choice(_) => impact_of_tag("q"),
        Instruction::Cursor { .. } => impact_of_tag("_l"),
        Instruction::End => impact_of_tag("e"),
        Instruction::Clear => impact_of_tag("c"),
        Instruction::Append => impact_of_tag("C"),
        Instruction::NoChoiceTimeout => impact_of_tag("*"),
        Instruction::Quit => impact_of_tag("-"),
        Instruction::Font { .. } => impact_of_tag("f"),
        Instruction::Anchor(_) | Instruction::AnchorEnd => impact_of_tag("_a"),
        Instruction::CharCodeDropped { .. } => impact_of_tag("_u"),
        Instruction::SystemVar(_) => impact_where(|form| *form == TagForm::Variable),
        Instruction::Text(_) => impact_where(|form| *form == TagForm::Text),
    }
}

fn impact_of_tag(spelling: &str) -> Option<Impact> {
    impact_where(|form| matches!(form, TagForm::Tag(row) if *row == spelling))
}

fn impact_where(hits: impl Fn(&TagForm) -> bool) -> Option<Impact> {
    IMPACT_ROWS
        .iter()
        .find(|row| hits(&row.form))
        .map(|row| row.impact)
}

#[cfg(test)]
#[path = "impact_table_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "impact_table_catalog_tests.rs"]
mod catalog_tests;
