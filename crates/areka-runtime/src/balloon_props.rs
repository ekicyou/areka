//! バルーンのプロパティの表（面ごとの値・台本の順の今の面・名前の値）。

use std::collections::BTreeMap;
use std::sync::{Arc, PoisonError, RwLock};

/// 今のバルーンの名前の値（descript に無い名前は空の文字）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BalloonNames {
    pub name: String,
    /// バルーンのフォルダの絶対パス（末尾は区切り）。
    pub path: String,
    pub craftman: String,
    pub craftmanw: String,
    pub craftmanurl: String,
    pub homeurl: String,
}

/// 面 1 つのプロパティの値の束（長さと点は画像の画素）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FaceProps {
    pub validwidth: i32,
    pub validwidth_initial: i32,
    pub validheight: i32,
    pub validheight_initial: i32,
    pub lines: u32,
    pub lines_initial: u32,
    pub basepos: (i32, i32),
    pub char_width: Option<u32>,
    pub background: Option<(u8, u8, u8)>,
    pub vertical: bool,
}

/// スコープごとに表が答える量。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BalloonQuantity {
    Num,
    Count,
    ValidWidth,
    ValidWidthInitial,
    ValidHeight,
    ValidHeightInitial,
    Lines,
    LinesInitial,
    BaseposX,
    BaseposY,
    CharWidth,
    BackgroundColor,
    Vertical,
}

/// 今のバルーンの名前の値の鍵。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BalloonNameKey {
    Name,
    Path,
    Craftman,
    Craftmanw,
    Craftmanurl,
    Homeurl,
}

/// 合図 1 つの結果（記録とテストのため）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FaceRequest {
    /// 今の面になった。
    Selected,
    /// そのスコープの今のバルーンに無い面（今の面はそのまま）。
    AbsentFace,
    /// まだ装着されていないスコープ（装着の時に当てる）。
    Pending,
}

struct ScopeRow {
    faces: BTreeMap<u32, FaceProps>,
    selected: u32,
    image_count: u32,
}

#[derive(Default)]
struct Inner {
    rows: BTreeMap<u32, ScopeRow>,
    requested: BTreeMap<u32, u32>,
    names: Option<Arc<BalloonNames>>,
}

/// バルーンのプロパティの表の取っ手。複製は同じ表を指す（Send + Sync）。
#[derive(Clone, Default)]
pub struct BalloonPropsTable {
    inner: Arc<RwLock<Inner>>,
}

impl BalloonPropsTable {
    fn read<T>(&self, f: impl FnOnce(&Inner) -> T) -> T {
        f(&self.inner.read().unwrap_or_else(PoisonError::into_inner))
    }

    fn write<T>(&self, f: impl FnOnce(&mut Inner) -> T) -> T {
        f(&mut self.inner.write().unwrap_or_else(PoisonError::into_inner))
    }

    /// 台本のスレッド: 数の `\b[ID]` が流れた。
    pub fn note_requested(&self, scope: u32, face: u32) -> FaceRequest {
        self.write(|inner| {
            inner.requested.insert(scope, face);
            match inner.rows.get_mut(&scope) {
                None => FaceRequest::Pending,
                Some(row) if row.faces.contains_key(&face) => {
                    row.selected = face;
                    FaceRequest::Selected
                }
                Some(_) => FaceRequest::AbsentFace,
            }
        })
    }

    /// UI スレッド: スコープの面ごとの値を入れる（入れ替える）。採った面を返す。空の束は入れず None。
    pub fn install(
        &self,
        scope: u32,
        faces: BTreeMap<u32, FaceProps>,
        image_count: u32,
    ) -> Option<u32> {
        let first = *faces.keys().next()?;
        self.write(|inner| {
            let previous = inner.rows.get(&scope).map(|row| row.selected);
            let selected = [inner.requested.get(&scope).copied(), previous, Some(0)]
                .into_iter()
                .flatten()
                .find(|face| faces.contains_key(face))
                .unwrap_or(first);
            inner.rows.insert(
                scope,
                ScopeRow {
                    faces,
                    selected,
                    image_count,
                },
            );
            Some(selected)
        })
    }

    /// UI スレッド: 今のバルーンの名前の値を入れる。
    pub fn set_names(&self, names: Arc<BalloonNames>) {
        self.write(|inner| inner.names = Some(names));
    }

    /// UI スレッド: スコープを忘れる（頼まれた面も消す）。
    pub fn forget(&self, scope: u32) {
        self.write(|inner| {
            inner.rows.remove(&scope);
            inner.requested.remove(&scope);
        });
    }

    /// 読み: スコープの量を文字で。行が無い・欄が無いは None。
    pub fn scope_text(&self, scope: u32, quantity: BalloonQuantity) -> Option<String> {
        self.read(|inner| {
            let row = inner.rows.get(&scope)?;
            let face = row.faces.get(&row.selected)?;
            Some(match quantity {
                BalloonQuantity::Num => row.selected.to_string(),
                BalloonQuantity::Count => row.image_count.to_string(),
                BalloonQuantity::ValidWidth => face.validwidth.to_string(),
                BalloonQuantity::ValidWidthInitial => face.validwidth_initial.to_string(),
                BalloonQuantity::ValidHeight => face.validheight.to_string(),
                BalloonQuantity::ValidHeightInitial => face.validheight_initial.to_string(),
                BalloonQuantity::Lines => face.lines.to_string(),
                BalloonQuantity::LinesInitial => face.lines_initial.to_string(),
                BalloonQuantity::BaseposX => face.basepos.0.to_string(),
                BalloonQuantity::BaseposY => face.basepos.1.to_string(),
                BalloonQuantity::CharWidth => face.char_width?.to_string(),
                BalloonQuantity::BackgroundColor => {
                    let (r, g, b) = face.background?;
                    format!("{r},{g},{b}")
                }
                BalloonQuantity::Vertical => u8::from(face.vertical).to_string(),
            })
        })
    }

    /// 読み: 名前の値。まだ入っていなければ None。入っていれば空の文字も Some。
    pub fn name_text(&self, key: BalloonNameKey) -> Option<String> {
        self.read(|inner| {
            let names = inner.names.as_deref()?;
            Some(
                match key {
                    BalloonNameKey::Name => &names.name,
                    BalloonNameKey::Path => &names.path,
                    BalloonNameKey::Craftman => &names.craftman,
                    BalloonNameKey::Craftmanw => &names.craftmanw,
                    BalloonNameKey::Craftmanurl => &names.craftmanurl,
                    BalloonNameKey::Homeurl => &names.homeurl,
                }
                .clone(),
            )
        })
    }
}

#[cfg(test)]
#[path = "balloon_props_tests.rs"]
mod tests;
