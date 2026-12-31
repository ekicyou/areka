//! アンカーの見た目の決め（バルーンの定義の値・台本の指定による上書き・描く結果）。

use areka_parsers::balloon::{BalloonAnchor, BalloonCursor, CursorColor};

use crate::color::{
    AnchorText, ChoiceMarkerOverride, ChoicePaint, ColorWords, MarkerDef, MarkerFont, MarkerItem,
    MarkerMethod, MarkerOverride, MarkerPen, MarkerSet, MarkerShape, Rgb, complement, mix_disabled,
};

/// アンカーの 3 つの状態の印の上書き（空が既定）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct AnchorMarkerOverride {
    /// 選択中（`anchor…`）。
    pub selected: MarkerOverride,
    /// 非選択中（`anchornotselect…`）。
    pub not_selected: MarkerOverride,
    /// 訪問済み（`anchorvisited…`）。
    pub visited: MarkerOverride,
    /// `\f[anchor.font.color]`。
    pub font: Option<Rgb>,
}

/// 台本の印の上書きの一式（選択肢とアンカー）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct MarkerOverrides {
    /// 選択肢の上書き。
    pub choice: ChoiceMarkerOverride,
    /// アンカーの上書き。
    pub anchor: AnchorMarkerOverride,
}

impl MarkerOverrides {
    /// `\f` の 1 件を入れる。`cursor*` の 12 個と `anchor*` の 19 個のキーでなければ `None`。
    pub fn apply(
        &mut self,
        key: &str,
        values: &[&str],
        words: &ColorWords,
    ) -> Option<Result<MarkerSet, &'static str>> {
        // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html#_5cf_5banchor.font.color_2c_8272_6307_5b9a_5d:1
        if key == "anchor.font.color" {
            let mut over = MarkerOverride {
                font: self.anchor.font,
                ..Default::default()
            };
            let result = over.set(MarkerItem::Font, values, words);
            self.anchor.font = over.font;
            return Some(result);
        }
        let (state, suffix) = if let Some(suffix) = key.strip_prefix("anchornotselect") {
            (&mut self.anchor.not_selected, suffix)
        } else if let Some(suffix) = key.strip_prefix("anchorvisited") {
            (&mut self.anchor.visited, suffix)
        } else if let Some(suffix) = key.strip_prefix("anchor") {
            (&mut self.anchor.selected, suffix)
        } else {
            return self.choice.apply(key, values, words);
        };
        let item = MarkerItem::of_suffix(suffix)?;
        Some(state.set(item, values, words))
    }
}

/// 押したことのある飛び先（ID と続く引数の組）。
#[derive(Debug, Default)]
pub struct VisitedAnchors(Vec<(String, Vec<String>)>);

impl VisitedAnchors {
    /// 新しく足したら `true`。
    pub fn insert(&mut self, id: &str, references: &[String]) -> bool {
        let new = !self.contains(id, references);
        if new {
            self.0.push((id.to_owned(), references.to_vec()));
        }
        new
    }

    /// 同じ ID と同じ引数の並びを覚えているか。
    pub fn contains(&self, id: &str, references: &[String]) -> bool {
        self.0.iter().any(|(i, r)| i == id && r == references)
    }

    /// 覚えた飛び先の数。
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// 1 つも覚えていないか。
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// アンカーの状態。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnchorState {
    /// 選択中（マウスが乗っている）。
    Selected,
    /// 非選択中。
    NotSelected,
    /// 訪問済み（押したことのある飛び先）。
    Visited,
}

/// バルーンに書かれたアンカーの値（書かれていない項目を埋める前）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AnchorStyle {
    /// `None` はアンカーの指定が無いバルーン。
    written: Option<WrittenAnchor>,
    /// 選択肢の選択中の定義の値。
    cursor: MarkerDef,
    /// 普通の文字の色。
    plain: Rgb,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct WrittenAnchor {
    selected: WrittenState,
    not_selected: WrittenState,
    visited: WrittenState,
    /// 3 つの状態に効く描画方法。
    method: MarkerMethod,
}

/// 1 つの状態に書かれた値。
#[derive(Clone, Copy, Debug, PartialEq)]
struct WrittenState {
    shape: Option<MarkerShape>,
    brush: CursorColor,
    pen: CursorColor,
    font: CursorColor,
}

impl WrittenState {
    fn read(marker: &BalloonCursor) -> WrittenState {
        WrittenState {
            shape: marker
                .style()
                .and_then(|word| MarkerShape::parse(&word.to_ascii_lowercase())),
            brush: marker.brush_color(),
            pen: marker.pen_color(),
            font: marker.font_color(),
        }
    }
}

impl AnchorStyle {
    /// バルーンの定義から、書かれた値を取り出す（`cursor` は選択肢の選択中、`plain` は普通の文字の色）。
    pub fn resolve(anchor: &BalloonAnchor, cursor: MarkerDef, plain: Rgb) -> AnchorStyle {
        let written = (*anchor != BalloonAnchor::default()).then(|| WrittenAnchor {
            selected: WrittenState::read(&anchor.selected),
            not_selected: WrittenState::read(&anchor.not_selected),
            visited: WrittenState::read(&anchor.visited),
            method: anchor
                .selected
                .blendmethod()
                .and_then(|word| MarkerMethod::parse(&word.to_ascii_lowercase()))
                .unwrap_or(MarkerMethod::Plain),
        });
        AnchorStyle {
            written,
            cursor,
            plain,
        }
    }

    /// アンカーの色の語が引く色（アンカーの指定が無いか、文字の色を決めない状態は普通の文字の色）。
    pub fn words(&self) -> AnchorText {
        let text = |state| match self.def(state, None, self.plain).font {
            MarkerFont::Fixed(color) if self.written.is_some() => color,
            _ => self.plain,
        };
        AnchorText {
            selected: text(AnchorState::Selected),
            not_selected: text(AnchorState::NotSelected),
            visited: text(AnchorState::Visited),
        }
    }

    /// 1 つのアンカーを描く結果。`originals` は範囲の字の元の色（先頭の字の色を先頭に置く）。
    pub fn paint(
        &self,
        state: AnchorState,
        over: &AnchorMarkerOverride,
        originals: &[Rgb],
    ) -> ChoicePaint {
        let marker = match state {
            AnchorState::Selected => &over.selected,
            AnchorState::NotSelected => &over.not_selected,
            AnchorState::Visited => &over.visited,
        };
        self.paint_marker(state, over.font, marker, originals)
    }

    fn paint_marker(
        &self,
        state: AnchorState,
        script_font: Option<Rgb>,
        over: &MarkerOverride,
        originals: &[Rgb],
    ) -> ChoicePaint {
        let original = originals.first().copied().unwrap_or(self.plain);
        let def = self.def(state, script_font, original);
        let mut paint = def.paint(over);

        // 指定の無いバルーンの選択中は、台本の上書きが無い間、選択肢の印の見た目を変えない。
        let nobody_chose_text = over.font.is_none()
            && match (&self.written, state) {
                (Some(written), AnchorState::Visited) => is_unwritten(written.visited.font),
                (None, AnchorState::Selected) if *over == MarkerOverride::default() => false,
                _ => !matches!(def.font, MarkerFont::Fixed(_)),
            };
        if let Some(fill) = paint.fill
            && nobody_chose_text
            && paint
                .text
                .map_or(originals.contains(&fill), |text| text == fill)
        {
            paint.text = Some(complement(fill));
        }

        let line_follows_text = self.written.is_none()
            && !(state == AnchorState::Selected && self.cursor.shape.has_underline());
        if line_follows_text && over.pen.is_none() && paint.underline.is_some() {
            paint.underline = Some(if over.font.is_none() {
                MarkerPen::Glyph
            } else {
                // 状態ごとの文字の色のキーは線の色を変えないので、そのキーの無いときの字の色で引く。
                let without_font = MarkerOverride {
                    font: None,
                    ..*over
                };
                let text = self
                    .paint_marker(state, script_font, &without_font, originals)
                    .text;
                MarkerPen::Fixed(text.unwrap_or(original))
            });
        }
        paint
    }

    /// 1 つの状態の定義の値（`script_font` は `\f[anchor.font.color]`、`original` は範囲の先頭の字の色）。
    fn def(&self, state: AnchorState, script_font: Option<Rgb>, original: Rgb) -> MarkerDef {
        let plain = self.plain;
        let Some(written) = &self.written else {
            return match state {
                AnchorState::Selected => MarkerDef {
                    shape: if self.cursor.shape.has_rect() {
                        MarkerShape::SquareUnderline
                    } else {
                        MarkerShape::Underline
                    },
                    font: script_font.map_or(self.cursor.font, MarkerFont::Fixed),
                    ..self.cursor
                },
                AnchorState::NotSelected | AnchorState::Visited => MarkerDef {
                    shape: MarkerShape::Underline,
                    brush: plain,
                    font: script_font.map_or(MarkerFont::Original, MarkerFont::Fixed),
                    pen: script_font.unwrap_or(original),
                    method: MarkerMethod::Plain,
                },
            };
        };
        let selected = &written.selected;
        let method = written.method;
        match state {
            AnchorState::Selected => MarkerDef {
                shape: selected.shape.unwrap_or(MarkerShape::Underline),
                brush: color_or(selected.brush, plain),
                font: match script_font {
                    Some(color) => MarkerFont::Fixed(color),
                    None if is_unwritten(selected.font) => MarkerFont::Original,
                    None => MarkerFont::Fixed(color_or(selected.font, plain)),
                },
                pen: color_or(
                    selected.pen,
                    script_font.unwrap_or(color_or(selected.font, self.cursor.pen)),
                ),
                method,
            },
            AnchorState::NotSelected => {
                let own = &written.not_selected;
                let font = match script_font {
                    Some(color) => MarkerFont::Fixed(color),
                    None if is_unwritten(own.font) && is_unwritten(selected.font) => {
                        MarkerFont::Original
                    }
                    None => MarkerFont::Fixed(color_or(own.font, color_or(selected.font, plain))),
                };
                let text = match font {
                    MarkerFont::Fixed(color) => color,
                    _ if is_unwritten(own.pen) && is_unwritten(selected.pen) => original,
                    _ => plain,
                };
                MarkerDef {
                    shape: own.shape.unwrap_or(MarkerShape::None),
                    brush: color_or(own.brush, color_or(selected.brush, plain)),
                    font,
                    pen: color_or(own.pen, color_or(selected.pen, text)),
                    method,
                }
            }
            AnchorState::Visited => {
                let own = &written.visited;
                let base = script_font
                    .filter(|_| is_unwritten(own.font))
                    .unwrap_or(color_or(selected.font, (0, 0, 0)));
                let text = color_or(own.font, mix_disabled(base, plain));
                MarkerDef {
                    shape: own.shape.unwrap_or(MarkerShape::None),
                    brush: color_or(own.brush, plain),
                    font: MarkerFont::Fixed(text),
                    pen: color_or(own.pen, text),
                    method,
                }
            }
        }
    }
}

/// 書かれた成分を採り、欠けた成分を `base` の同じ成分で埋める。
pub(crate) fn color_or(color: CursorColor, base: Rgb) -> Rgb {
    (
        color.r().unwrap_or(base.0),
        color.g().unwrap_or(base.1),
        color.b().unwrap_or(base.2),
    )
}

/// 3 成分のどれも書かれていないか。
pub(crate) fn is_unwritten(color: CursorColor) -> bool {
    color == CursorColor::default()
}

#[cfg(test)]
#[path = "anchor_look_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "anchor_look_paint_tests.rs"]
mod paint_tests;
