//! 通知領域のアイコンを差し替えるタグ（`\![set,tasktrayicon,…]`）の合図の型と、引数の読み分け。

use areka_talk::TalkRunner;

/// 差し替えのタグ 1 つの頼み。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrayIconCue {
    pub directive: TrayIconDirective,
    /// 実行したゴースト（`begin_talk` で受けたもの）。
    pub runner: TalkRunner,
}

/// 差し替えのタグが通知領域のアイコンに頼むこと。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrayIconDirective {
    /// 絵と文言の差し替え。`text` の `None` は「文言を変えない」。
    Set {
        picture: PictureField,
        text: Option<String>,
    },
    /// 絵も文言も元に戻す（`--reset`）。
    Reset,
}

/// ファイル名の欄の頼み。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PictureField {
    /// 空のファイル名。絵だけを元に戻す。
    Restore,
    /// `numbered` は `--duration` が書かれていて、連番の先頭を先に探す `.ico`。
    File { written: String, numbered: bool },
}

/// 差し替えのタグの読み分けの結果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedTag<'a> {
    pub directive: TrayIconDirective,
    /// 働かせなかった再生の指定（分かれた値も含む・書かれた順）。
    pub playback: Vec<&'a str>,
    /// テキストの欄に在った `--reset` か知らない指定。
    pub text_option: Option<&'a str>,
    /// どれでもない余りの引数。
    pub extra: Vec<&'a str>,
}

/// 差し替えのタグを断る理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TagRefusal<'a> {
    /// ファイル名の欄そのものが無い。
    NoFileField,
    /// ファイル名の欄に、再生の指定か知らない指定が書かれている。
    OptionInFileField(&'a str),
}

/// 差し替えのタグの引数（`tasktrayicon` より後ろ）を読み分ける。
pub fn parse_tray_icon<'a>(args: &[&'a str]) -> Result<ParsedTag<'a>, TagRefusal<'a>> {
    let (&written, rest) = args.split_first().ok_or(TagRefusal::NoFileField)?;
    let mut playback = Vec::new();
    let mut text_option = None;
    let mut extra = Vec::new();
    if written == "--reset" {
        return Ok(ParsedTag {
            directive: TrayIconDirective::Reset,
            playback,
            text_option,
            extra,
        });
    }
    if option_name(written).is_some() {
        return Err(TagRefusal::OptionInFileField(written));
    }

    let mut text = None;
    let mut after_interval = false;
    for (index, &arg) in rest.iter().enumerate() {
        let name = option_name(arg);
        let interval_value = after_interval && name.is_none();
        after_interval = name == Some("interval");
        if interval_value || matches!(name, Some("duration" | "runcount" | "interval")) {
            playback.push(arg);
        } else if index > 0 {
            extra.push(arg);
        } else if name.is_some() {
            text_option = Some(arg);
        } else if !arg.is_empty() {
            text = Some(arg.to_string());
        }
    }

    let picture = if written.is_empty() {
        PictureField::Restore
    } else {
        PictureField::File {
            written: written.to_string(),
            numbered: written.to_ascii_lowercase().ends_with(".ico")
                && rest.iter().any(|arg| option_name(arg) == Some("duration")),
        }
    };
    Ok(ParsedTag {
        directive: TrayIconDirective::Set { picture, text },
        playback,
        text_option,
        extra,
    })
}

/// 指定の形（`--` の直後が ASCII の英字）なら、`=` より前の名前を返す。
fn option_name(arg: &str) -> Option<&str> {
    let body = arg.strip_prefix("--")?;
    body.starts_with(|c: char| c.is_ascii_alphabetic())
        .then(|| body.split('=').next().unwrap_or(body))
}

#[cfg(test)]
#[path = "tray_icon_cue_tests.rs"]
mod tests;
