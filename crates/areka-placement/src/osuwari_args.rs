//! お座りのオプションの読み。
//!
//! 台本の `\![set,alignmenttodesktop,osuwari,…]` と descript の `osuwari,…` の値を、同じ読みで
//! 1 つの [`OsuwariSpec`] へ読む。読めなかった項目は [`OsuwariNote`] として値で返し、記録は
//! スコープを知る受け口が `warn!` で出す。
//!
//! 純粋（`World`・`tracing`・wintf の窓を綴らない）・決定論・panic しない。

/// 読み終えたお座りのオプション一式（省略した項目は正典の既定）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OsuwariSpec {
    pub target: OsuwariTarget,
    pub origin: Origin,
    /// `None` は `--origin=` と同じ側。
    pub target_origin: Option<TargetOrigin>,
    /// 作者基準の px。
    pub x: i32,
    pub y: i32,
    /// 10 未満は 10 に上げて持つ。
    pub interval_ms: u32,
    pub xmove: bool,
    pub ymove: bool,
    pub noclip: bool,
    pub area: OsuwariArea,
    pub side: OsuwariSide,
    /// 物理 px。
    pub margin: Margin,
    pub zorder: OsuwariZOrder,
}

impl Default for OsuwariSpec {
    fn default() -> Self {
        Self {
            target: OsuwariTarget::Active,
            origin: Origin {
                x: OriginX::Osuwari,
                y: OriginY::Osuwari,
            },
            target_origin: None,
            x: 0,
            y: 0,
            interval_ms: DEFAULT_INTERVAL_MS,
            xmove: false,
            ymove: false,
            noclip: false,
            area: OsuwariArea::WorkArea,
            side: OsuwariSide::Center,
            margin: Margin {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            },
            zorder: OsuwariZOrder::Front,
        }
    }
}

const DEFAULT_INTERVAL_MS: u32 = 100;
const MIN_INTERVAL_MS: u32 = 10;

/// お座りの相手（`--target=`）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OsuwariTarget {
    Active,
    Fix,
    /// `@文字列` の `@` の後ろ。
    Title(String),
    /// `#数値` の数値。
    Handle(i64),
}

/// 窓の点の X 軸（`--origin=`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OriginX {
    Left,
    Right,
    Center,
    Base,
    Osuwari,
}

/// 窓の点の Y 軸（`--origin=`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OriginY {
    Top,
    Bottom,
    Center,
    Base,
    Osuwari,
}

/// キャラクターの窓の中の点。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Origin {
    pub x: OriginX,
    pub y: OriginY,
}

/// 相手の矩形の点の X 軸（`--target-origin=`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetX {
    Left,
    Right,
    Center,
}

/// 相手の矩形の点の Y 軸（`--target-origin=`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetY {
    Top,
    Bottom,
    Center,
}

/// 座る相手の矩形の中の点。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TargetOrigin {
    pub x: TargetX,
    pub y: TargetY,
}

/// 基準の範囲（`--area=`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OsuwariArea {
    WorkArea,
    Desktop,
}

/// 基準のどの辺に座るか（`--side=`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OsuwariSide {
    Center,
    Top,
    Left,
    Right,
    Bottom,
}

/// 見切れの判定の余裕（`--margin=`・左・上・右・下）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Margin {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

/// 相手の窓との前後の順（`--zorder=`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OsuwariZOrder {
    Front,
    Back,
}

/// 読めなかった項目（受け口が警告の記録を 1 行出す）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OsuwariNote {
    /// 書かれたままのオプション名（`--` を除く。`--` で始まらない項目は項目全体）。
    pub option: String,
    /// 書かれたままの値（無ければ空）。
    pub value: String,
    pub reason: OsuwariNoteReason,
}

/// 読めなかった理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OsuwariNoteReason {
    UnknownOption,
    UnreadableValue,
}

/// 台本の読み手が区切った値の列を読む（ここでカンマで区切り直さない）。
pub fn parse_osuwari_tokens<S: AsRef<str>>(tokens: &[S]) -> (OsuwariSpec, Vec<OsuwariNote>) {
    let mut spec = OsuwariSpec::default();
    let mut notes = Vec::new();
    for token in tokens.iter().map(AsRef::as_ref).filter(|t| !t.is_empty()) {
        read_token(token, &mut spec, &mut notes);
    }
    (spec, notes)
}

/// descript の値（`osuwari,…`）の最初の項目の後ろをカンマで区切って読む。
pub fn parse_descript_osuwari(raw: &str) -> (OsuwariSpec, Vec<OsuwariNote>) {
    let tokens: Vec<&str> = raw.split(',').skip(1).map(str::trim).collect();
    parse_osuwari_tokens(&tokens)
}

fn read_token(token: &str, spec: &mut OsuwariSpec, notes: &mut Vec<OsuwariNote>) {
    let Some(body) = token.strip_prefix("--") else {
        notes.push(note(token, "", OsuwariNoteReason::UnknownOption));
        return;
    };
    let (name, value) = match body.split_once('=') {
        Some((name, value)) => (name, Some(value)),
        None => (body, None),
    };
    let read = match name.to_ascii_lowercase().as_str() {
        "target" => value.and_then(read_target).map(|v| spec.target = v),
        "origin" => value.and_then(read_origin).map(|v| spec.origin = v),
        "target-origin" => value
            .and_then(read_target_origin)
            .map(|v| spec.target_origin = Some(v)),
        "x" => value.and_then(|v| v.parse().ok()).map(|v| spec.x = v),
        "y" => value.and_then(|v| v.parse().ok()).map(|v| spec.y = v),
        "interval" => value
            .and_then(|v| v.parse::<u32>().ok())
            .map(|v| spec.interval_ms = v.max(MIN_INTERVAL_MS)),
        "xmove" => read_flag(value).map(|v| spec.xmove = v),
        "ymove" => read_flag(value).map(|v| spec.ymove = v),
        "noclip" => read_flag(value).map(|v| spec.noclip = v),
        "area" => value.and_then(read_area).map(|v| spec.area = v),
        "side" => value.and_then(read_side).map(|v| spec.side = v),
        "margin" => value.and_then(read_margin).map(|v| spec.margin = v),
        "zorder" => value.and_then(read_zorder).map(|v| spec.zorder = v),
        _ => {
            notes.push(note(
                name,
                value.unwrap_or(""),
                OsuwariNoteReason::UnknownOption,
            ));
            return;
        }
    };
    if read.is_none() {
        notes.push(note(
            name,
            value.unwrap_or(""),
            OsuwariNoteReason::UnreadableValue,
        ));
    }
}

fn note(option: &str, value: &str, reason: OsuwariNoteReason) -> OsuwariNote {
    OsuwariNote {
        option: option.to_string(),
        value: value.to_string(),
        reason,
    }
}

fn read_flag(value: Option<&str>) -> Option<bool> {
    let Some(v) = value else {
        return Some(true);
    };
    if v.eq_ignore_ascii_case("true") || v == "1" {
        Some(true)
    } else if v.eq_ignore_ascii_case("false") || v == "0" {
        Some(false)
    } else {
        None
    }
}

fn read_target(v: &str) -> Option<OsuwariTarget> {
    if v.eq_ignore_ascii_case("active") {
        Some(OsuwariTarget::Active)
    } else if v.eq_ignore_ascii_case("fix") {
        Some(OsuwariTarget::Fix)
    } else if let Some(title) = v.strip_prefix('@') {
        (!title.is_empty()).then(|| OsuwariTarget::Title(title.to_string()))
    } else {
        v.strip_prefix('#')?.parse().ok().map(OsuwariTarget::Handle)
    }
}

fn read_origin(v: &str) -> Option<Origin> {
    let v = v.to_ascii_lowercase();
    let (x, y) = match v.as_str() {
        "tl" => ("left", "top"),
        "tr" => ("right", "top"),
        "bl" => ("left", "bottom"),
        "br" => ("right", "bottom"),
        "base" | "osuwari" => (v.as_str(), v.as_str()),
        _ => v.split_once('.').unwrap_or((v.as_str(), "top")),
    };
    let x = match x {
        "left" => OriginX::Left,
        "right" => OriginX::Right,
        "center" => OriginX::Center,
        "base" => OriginX::Base,
        "osuwari" => OriginX::Osuwari,
        _ => return None,
    };
    let y = match y {
        "top" => OriginY::Top,
        "bottom" => OriginY::Bottom,
        "center" => OriginY::Center,
        "base" => OriginY::Base,
        "osuwari" => OriginY::Osuwari,
        _ => return None,
    };
    Some(Origin { x, y })
}

fn read_target_origin(v: &str) -> Option<TargetOrigin> {
    let origin = read_origin(v)?;
    let x = match origin.x {
        OriginX::Left => TargetX::Left,
        OriginX::Right => TargetX::Right,
        OriginX::Center => TargetX::Center,
        OriginX::Base | OriginX::Osuwari => return None,
    };
    let y = match origin.y {
        OriginY::Top => TargetY::Top,
        OriginY::Bottom => TargetY::Bottom,
        OriginY::Center => TargetY::Center,
        OriginY::Base | OriginY::Osuwari => return None,
    };
    Some(TargetOrigin { x, y })
}

/// 座る相手の矩形の点（`--target-origin=` を省略したときは `--origin=` と同じ側）。
pub fn resolved_target_origin(spec: &OsuwariSpec) -> TargetOrigin {
    if let Some(target_origin) = spec.target_origin {
        return target_origin;
    }
    let x = match spec.origin.x {
        OriginX::Left => TargetX::Left,
        OriginX::Right => TargetX::Right,
        OriginX::Center | OriginX::Base | OriginX::Osuwari => TargetX::Center,
    };
    let y = match spec.origin.y {
        OriginY::Top => TargetY::Top,
        OriginY::Bottom => TargetY::Bottom,
        OriginY::Center | OriginY::Base | OriginY::Osuwari => TargetY::Center,
    };
    TargetOrigin { x, y }
}

fn read_area(v: &str) -> Option<OsuwariArea> {
    match v.to_ascii_lowercase().as_str() {
        "workarea" => Some(OsuwariArea::WorkArea),
        "desktop" => Some(OsuwariArea::Desktop),
        _ => None,
    }
}

fn read_side(v: &str) -> Option<OsuwariSide> {
    match v.to_ascii_lowercase().as_str() {
        "center" => Some(OsuwariSide::Center),
        "top" => Some(OsuwariSide::Top),
        "left" => Some(OsuwariSide::Left),
        "right" => Some(OsuwariSide::Right),
        "bottom" => Some(OsuwariSide::Bottom),
        _ => None,
    }
}

fn read_zorder(v: &str) -> Option<OsuwariZOrder> {
    match v.to_ascii_lowercase().as_str() {
        "front" => Some(OsuwariZOrder::Front),
        "back" => Some(OsuwariZOrder::Back),
        _ => None,
    }
}

fn read_margin(v: &str) -> Option<Margin> {
    let parts: Vec<i32> = v
        .split([' ', '_'])
        .filter(|p| !p.is_empty())
        .map(|p| p.parse().ok())
        .collect::<Option<_>>()?;
    let [left, top, right, bottom] = parts[..] else {
        return None;
    };
    Some(Margin {
        left,
        top,
        right,
        bottom,
    })
}

#[cfg(test)]
#[path = "osuwari_args_tests.rs"]
mod tests;
