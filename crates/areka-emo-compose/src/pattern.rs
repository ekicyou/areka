//! `PatternState` / `PatternFrame`: pattern 進行状態の合成入力第一級表現（公開型正本）。
//!
//! seriko が pattern タイムライン評価から生産し、emo-compose（合成）／emo-present（提示）が
//! 消費する。animation id → 現在コマ 1 枚の写像を `BTreeMap` で保持し、正準（昇順）順序で
//! `Eq`／ハッシュを安定させる。この順序安定性は後段で `PatternState` が `ComposeKey`（emo-present の
//! 合成メモ化キー）の一部となるため、キャッシュ等価判定の決定論に直結する。
//!
//! `Default` は空＝「pattern 寄与なし」。空の `PatternState` を渡した合成・キャッシュは従来（拡張前）と
//! 観測等価。`Send + 'static` 所有でスレッド越え受け渡しに耐える。

use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

use crate::import::ImportKey;
use crate::method::ComposeMethod;
use crate::nesting::{FilmId, PartKey};

/// pattern 進行状態: animation id → 現在コマ 1 枚。
///
/// 欄の意味は 3 つ: **載っていない＝経過 0**／**コマ**（サーフェスを指す
/// [`PatternFrame`]、または動く絵の子の絵の番号）／**消えている**（`always` の途中の終わりのコマの後）。
/// 読みは [`cell`](Self::cell) が [`Cell`] で返す。seriko は経過 0 と同じコマを載せないので、空の
/// `PatternState` は「全部が経過 0」と同じ意味になる。
///
/// 内部表現は昇順の表（opaque）。`BTreeMap` の正準（キー昇順）順序により、
/// 挿入順に依存せず [`Eq`] が安定する。これは `PatternState` が emo-present の `ComposeKey` に
/// 組み込まれてキャッシュ等価判定に用いられるため決定論上必須である。
///
/// [`Default`] は空マップ＝「pattern 寄与なし」で、空を渡した合成・キャッシュは拡張前と観測等価。`Send + 'static` 所有。
///
/// 中身は `Arc` で共有し、複製は参照の数え上げだけで済む。書き換えは値が変わる時にだけ写す。
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct PatternState {
    tables: Arc<Tables>,
}

impl Default for PatternState {
    fn default() -> Self {
        static EMPTY: OnceLock<Arc<Tables>> = OnceLock::new();
        Self {
            tables: EMPTY.get_or_init(Arc::default).clone(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
struct Tables {
    /// animation id → 現在コマか「消えている」。各アニメは同時に最大 1 コマ（現在コマ 1 枚）。
    frames: BTreeMap<u32, Slot>,
    /// 部品のサーフェス番号 → animation id → 現在コマか「消えている」。
    /// 一番上の欄とは別。
    ///
    /// どれも昇順の表で、空の内側の表は持たない（入れた順・消した後に依らず [`Eq`] を安定させる）。
    parts: BTreeMap<u32, BTreeMap<u32, Slot>>,
    /// 動く絵の子 → 今のコマ（絵の番号）。子は animation を 1 本（番号 0）しか持たないので 1 子 1 欄。
    films: BTreeMap<FilmId, u32>,
    /// 取り込んだ絵の子 → 今のコマ（絵の番号）。動く絵の子の欄と同じ形。
    import_children: BTreeMap<ImportKey, u32>,
}

/// 欄 1 つに載るもの（載っていない＝経過 0 は「表に無い」で表す）。コマと「消えている」は同じ欄で
/// 入れ替わり、両方が残ることは無い。
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Slot {
    Frame(PatternFrame),
    Import(ImportFrame),
    Blank,
}

impl Slot {
    fn frame(&self) -> Option<&PatternFrame> {
        match self {
            Slot::Frame(frame) => Some(frame),
            Slot::Import(_) | Slot::Blank => None,
        }
    }

    fn cell(&self) -> Cell<'_> {
        match self {
            Slot::Frame(frame) => Cell::Frame(frame),
            Slot::Import(frame) => Cell::Imported(*frame),
            Slot::Blank => Cell::Blank,
        }
    }
}

/// 欄 1 つの読み。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cell<'a> {
    /// 載っていない（`always` なら経過 0 のコマを定義から描く）。
    Rest,
    /// サーフェスを指すコマ（今までのコマ）。
    Frame(&'a PatternFrame),
    /// 絵を直接指すコマ（動く絵の子・取り込んだ絵の子）。絵の番号。
    Picture(u32),
    /// 取り込んだ絵のコマ。
    Imported(ImportFrame),
    /// 消えている（`always` の途中の終わりのコマの後）。
    Blank,
}

/// 取り込んだ絵のコマ 1 枚（描き方は `overlay`）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ImportFrame {
    /// 絵の番号（`ElementId` の値）。
    pub picture: u32,
    /// コマの左上の X（段の位置からのずれ）。
    pub x: i64,
    /// コマの左上の Y。
    pub y: i64,
}

/// pattern の現在コマ 1 枚。表示中 surface のアニメに属する transient な合成寄与。
///
/// `surface_id` は常に 0 以上（負値センチネル `-1` 等は評価器が停止／非駆動として解決済みで、
/// コマとしてはここへ載らない）。`method` は完全語彙を保持し、描くかは
/// 下流 plan の method ゲートが `is_implemented()` で選別する。
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct PatternFrame {
    /// コマの surface_id（0 以上のみ・センチネルは評価器が解決済み）。
    pub surface_id: u32,
    /// 描画メソッド（完全語彙）。合成は `Overlay` のみ駆動、それ以外は非駆動シーム。
    pub method: ComposeMethod,
    /// コマの X 累積オフセット。
    pub x: i64,
    /// コマの Y 累積オフセット。
    pub y: i64,
}

impl PatternState {
    /// 既にある状態と同じ表を共有する状態を作る（複製と同じ参照の数の足しだけ）。
    pub fn from_shared(shared: &PatternState) -> Self {
        Self {
            tables: Arc::clone(&shared.tables),
        }
    }

    /// 中身が同じか（表を共有していれば中身を見ずに真）。
    pub fn same_content(&self, other: &PatternState) -> bool {
        Arc::ptr_eq(&self.tables, &other.tables) || self.tables == other.tables
    }

    /// 同じ表を共有しているか（中身は見ない）。
    pub fn shares_tables_with(&self, other: &PatternState) -> bool {
        Arc::ptr_eq(&self.tables, &other.tables)
    }

    /// 表をほかと共有していないか（真なら書き換えで表を写さない）。
    pub fn owns_tables(&self) -> bool {
        Arc::strong_count(&self.tables) == 1 && Arc::weak_count(&self.tables) == 0
    }

    /// 中身を写した、表をほかと共有しない状態を作る。
    pub fn unshared_copy(&self) -> Self {
        Self {
            tables: Arc::new(Tables::clone(&self.tables)),
        }
    }

    /// 中身を `src` と同じにする。表はほかと共有しない作業の表として持ち続け、在る欄と内側の表を
    /// 使い回す（中身が同じなら何も書かない）。
    pub fn copy_from(&mut self, src: &PatternState) {
        let src = &*src.tables;
        let t = self.tables_mut();
        sync_map(&mut t.frames, &src.frames);
        t.parts.retain(|id, _| src.parts.contains_key(id));
        for (&id, slots) in &src.parts {
            match t.parts.get_mut(&id) {
                Some(own) => sync_map(own, slots),
                None => {
                    t.parts.insert(id, slots.clone());
                }
            }
        }
        sync_map(&mut t.films, &src.films);
        sync_map(&mut t.import_children, &src.import_children);
    }

    /// 全部の欄が「載っていない」（＝全部が経過 0・コマも「消えている」も子のコマも持たない）か。
    /// [`Default`] は真。
    pub fn is_empty(&self) -> bool {
        self.tables.frames.is_empty()
            && self.tables.parts.is_empty()
            && self.tables.films.is_empty()
            && self.tables.import_children.is_empty()
    }

    /// 指定 animation id の現在コマを設定する（同 id の既存コマ・「消えている」は置換＝現在コマ 1 枚）。
    pub fn set(&mut self, animation_id: u32, frame: PatternFrame) {
        self.put_top(animation_id, Slot::Frame(frame));
    }

    /// 一番上の animation の今のコマを取り込んだ絵のコマにする（同じ id の欄は置換）。
    pub fn set_import(&mut self, animation_id: u32, frame: ImportFrame) {
        self.put_top(animation_id, Slot::Import(frame));
    }

    /// 一番上の animation を「消えている」にする（同 id のコマは置換）。
    pub fn set_blank(&mut self, animation_id: u32) {
        self.put_top(animation_id, Slot::Blank);
    }

    /// 指定 animation id の欄を「載っていない」へ戻す（停止・ベース復帰時のクリア。コマも
    /// 「消えている」も消える）。
    pub fn remove(&mut self, animation_id: u32) {
        if self.tables.frames.contains_key(&animation_id) {
            self.tables_mut().frames.remove(&animation_id);
        }
    }

    /// 指定 animation id の現在コマを引く（コマでなければ `None`。「消えている」もコマではない）。
    pub fn get(&self, animation_id: u32) -> Option<&PatternFrame> {
        self.tables.frames.get(&animation_id)?.frame()
    }

    /// 現在コマを animation id 昇順（正準順序）で走査する（「消えている」は現れない）。
    pub fn iter(&self) -> impl Iterator<Item = (u32, &PatternFrame)> {
        self.tables
            .frames
            .iter()
            .filter_map(|(&id, slot)| Some((id, slot.frame()?)))
    }

    /// 部品 `surface_id` の animation `animation_id` の今のコマを置く（同じ鍵の既存コマは置換）。
    ///
    /// 一番上の欄（[`set`](Self::set)）とは別の欄なので、同じ番号のサーフェスが一番上と部品の両方で
    /// 出ても混ざらない。同じ部品を何か所に置いても欄は 1 つ。
    pub fn set_part(&mut self, surface_id: u32, animation_id: u32, frame: PatternFrame) {
        self.put_part(surface_id, animation_id, Slot::Frame(frame));
    }

    /// 部品 `surface_id` の animation の今のコマを取り込んだ絵のコマにする（同じ鍵の欄は置換）。
    pub fn set_part_import(&mut self, surface_id: u32, animation_id: u32, frame: ImportFrame) {
        self.put_part(surface_id, animation_id, Slot::Import(frame));
    }

    /// 部品 `part` の animation を「消えている」にする（同じ鍵のコマは置換）。
    pub fn set_part_blank(&mut self, part: u32, animation_id: u32) {
        self.put_part(part, animation_id, Slot::Blank);
    }

    /// 部品の欄（コマと「消えている」）と動く絵の子・取り込んだ絵の子の欄を全部消す（一番上の欄は残す）。空の内側の表は
    /// 残らない。
    pub fn clear_parts(&mut self) {
        let t = &self.tables;
        if t.parts.is_empty() && t.films.is_empty() && t.import_children.is_empty() {
            return;
        }
        let t = self.tables_mut();
        t.parts.clear();
        t.films.clear();
        t.import_children.clear();
    }

    /// 部品 `surface_id` の animation `animation_id` の今のコマを引く（コマでなければ `None`）。
    pub fn part_get(&self, surface_id: u32, animation_id: u32) -> Option<&PatternFrame> {
        self.tables
            .parts
            .get(&surface_id)?
            .get(&animation_id)?
            .frame()
    }

    /// 部品 `surface_id` のコマを animation の番号の昇順に走査する（無ければ空・「消えている」は
    /// 現れない）。
    pub fn part(&self, surface_id: u32) -> impl Iterator<Item = (u32, &PatternFrame)> {
        self.tables
            .parts
            .get(&surface_id)
            .into_iter()
            .flat_map(|slots| slots.iter())
            .filter_map(|(&id, slot)| Some((id, slot.frame()?)))
    }

    /// 動く絵の子 `film` の今のコマ（絵の番号）を置く（同じ子の既存コマは置換）。
    pub fn set_film(&mut self, film: FilmId, picture: u32) {
        if self.tables.films.get(&film) != Some(&picture) {
            self.tables_mut().films.insert(film, picture);
        }
    }

    /// 動く絵の子 `film` の欄を「載っていない」（経過 0）へ戻す。
    pub fn remove_film(&mut self, film: FilmId) {
        if self.tables.films.contains_key(&film) {
            self.tables_mut().films.remove(&film);
        }
    }

    /// 欄 1 つを「載っていない」へ戻す（`part` が `None` なら一番上の欄。動く絵の子と取り込んだ絵の子は
    /// animation 0 だけを持つ）。載っていなければ何もしない。空になった部品の内側の表は残さない。
    pub fn remove_cell(&mut self, part: Option<PartKey>, animation_id: u32) {
        if !self.holds_any(part, animation_id) {
            return;
        }
        let t = self.tables_mut();
        match part {
            None => {
                t.frames.remove(&animation_id);
            }
            Some(PartKey::Surface(surface_id)) => {
                if let Some(slots) = t.parts.get_mut(&surface_id) {
                    slots.remove(&animation_id);
                    if slots.is_empty() {
                        t.parts.remove(&surface_id);
                    }
                }
            }
            Some(PartKey::Film(film)) => {
                t.films.remove(&film);
            }
            Some(PartKey::Import(key)) => {
                t.import_children.remove(&key);
            }
        }
    }

    /// 欄が表に載っているか（「消えている」も載っている）。動く絵の子と取り込んだ絵の子は animation 0 だけ。
    fn holds_any(&self, part: Option<PartKey>, animation_id: u32) -> bool {
        let t = &self.tables;
        match part {
            None => t.frames.contains_key(&animation_id),
            Some(PartKey::Surface(surface_id)) => t
                .parts
                .get(&surface_id)
                .is_some_and(|slots| slots.contains_key(&animation_id)),
            Some(PartKey::Film(film)) => animation_id == 0 && t.films.contains_key(&film),
            Some(PartKey::Import(key)) => animation_id == 0 && t.import_children.contains_key(&key),
        }
    }

    fn tables_mut(&mut self) -> &mut Tables {
        Arc::make_mut(&mut self.tables)
    }

    fn put_top(&mut self, animation_id: u32, slot: Slot) {
        if self.tables.frames.get(&animation_id) != Some(&slot) {
            self.tables_mut().frames.insert(animation_id, slot);
        }
    }

    fn put_part(&mut self, surface_id: u32, animation_id: u32, slot: Slot) {
        let current = self
            .tables
            .parts
            .get(&surface_id)
            .and_then(|slots| slots.get(&animation_id));
        if current != Some(&slot) {
            self.tables_mut()
                .parts
                .entry(surface_id)
                .or_default()
                .insert(animation_id, slot);
        }
    }

    /// 取り込んだ絵の子 `key` の今のコマ（絵の番号）を置く（同じ子の既存コマは置換）。
    pub fn set_import_child(&mut self, key: ImportKey, picture: u32) {
        if self.tables.import_children.get(&key) != Some(&picture) {
            self.tables_mut().import_children.insert(key, picture);
        }
    }

    /// この段の欄にコマ（サーフェスを指すコマか取り込んだ絵のコマ）を持つ animation の番号（昇順）。
    /// `part` が `None` なら一番上の欄。
    pub fn drawn_ids(&self, part: Option<u32>) -> impl Iterator<Item = u32> + '_ {
        let slots = match part {
            None => Some(&self.tables.frames),
            Some(surface_id) => self.tables.parts.get(&surface_id),
        };
        slots
            .into_iter()
            .flat_map(|slots| slots.iter())
            .filter(|(_, slot)| !matches!(slot, Slot::Blank))
            .map(|(&id, _)| id)
    }

    /// この段の animation `animation_id` の欄にコマ（サーフェスを指すコマか取り込んだ絵のコマ）が在るか。
    /// 子の欄の絵はこの段のコマではないので偽。
    pub fn holds(&self, part: Option<PartKey>, animation_id: u32) -> bool {
        matches!(
            self.cell(part, animation_id),
            Cell::Frame(_) | Cell::Imported(_)
        )
    }

    /// 欄の読み。`part` が `None` なら一番上の欄。動く絵の子と取り込んだ絵の子は animation 0 だけを持つので、他の番号は
    /// [`Cell::Rest`]。
    pub fn cell(&self, part: Option<PartKey>, animation_id: u32) -> Cell<'_> {
        let slot = match part {
            None => self.tables.frames.get(&animation_id),
            Some(PartKey::Surface(surface_id)) => self
                .tables
                .parts
                .get(&surface_id)
                .and_then(|slots| slots.get(&animation_id)),
            Some(PartKey::Film(film)) => {
                return match self.tables.films.get(&film) {
                    Some(&picture) if animation_id == 0 => Cell::Picture(picture),
                    _ => Cell::Rest,
                };
            }
            Some(PartKey::Import(key)) => {
                return match self.tables.import_children.get(&key) {
                    Some(&picture) if animation_id == 0 => Cell::Picture(picture),
                    _ => Cell::Rest,
                };
            }
        };
        slot.map_or(Cell::Rest, Slot::cell)
    }

    /// 「載っていない」以外の欄を全部、読むだけで走査する（表示層が回数つきの子の欄を外す・perf の
    /// 鍵へ混ぜるのに使う）。順は一番上 → 部品（番号の昇順）→ 動く絵の子（番号の昇順）→ 取り込んだ絵の
    /// 子（鍵の昇順）、各々
    /// animation の番号の昇順。子の animation の番号は 0。
    pub fn cells(&self) -> impl Iterator<Item = (Option<PartKey>, u32, Cell<'_>)> {
        let top = self
            .tables
            .frames
            .iter()
            .map(|(&id, slot)| (None, id, slot.cell()));
        let parts = self.tables.parts.iter().flat_map(|(&surface_id, slots)| {
            slots
                .iter()
                .map(move |(&id, slot)| (Some(PartKey::Surface(surface_id)), id, slot.cell()))
        });
        let films = self
            .tables
            .films
            .iter()
            .map(|(&film, &picture)| (Some(PartKey::Film(film)), 0, Cell::Picture(picture)));
        let imports = self
            .tables
            .import_children
            .iter()
            .map(|(&key, &picture)| (Some(PartKey::Import(key)), 0, Cell::Picture(picture)));
        top.chain(parts).chain(films).chain(imports)
    }
}

/// `dst` の中身を `src` と同じにする。`clear` で作り直さず、要らない欄を外して足りない欄を足す
/// （`BTreeMap` は空になっても葉を持ち続けるので、同じ形の中身なら確保しない）。
fn sync_map<K: Ord + Clone, V: Clone + PartialEq>(dst: &mut BTreeMap<K, V>, src: &BTreeMap<K, V>) {
    dst.retain(|k, _| src.contains_key(k));
    for (k, v) in src {
        match dst.get_mut(k) {
            Some(own) if own == v => {}
            Some(own) => own.clone_from(v),
            None => {
                dst.insert(k.clone(), v.clone());
            }
        }
    }
}

#[cfg(test)]
#[path = "pattern_parts_tests.rs"]
mod parts_tests;

#[cfg(test)]
#[path = "pattern_remove_tests.rs"]
mod remove_tests;

#[cfg(test)]
#[path = "pattern_cell_tests.rs"]
mod cell_tests;

#[cfg(test)]
#[path = "pattern_import_tests.rs"]
mod import_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan_test_support::frame;

    /// 共有で据えた状態は同じ表を指し、中身の比べは別々に組んだ同じ中身でも真になる。
    #[test]
    fn from_shared_keeps_table_and_same_content_compares_values() {
        let mut a = PatternState::default();
        a.set(1, frame(2, 0, 0));
        let b = PatternState::from_shared(&a);
        assert!(Arc::ptr_eq(&a.tables, &b.tables));
        let mut c = PatternState::default();
        c.set(1, frame(2, 0, 0));
        assert!(!Arc::ptr_eq(&a.tables, &c.tables));
        assert!(a.same_content(&c));
        c.set(1, frame(3, 0, 0));
        assert!(!a.same_content(&c));
    }

    /// 作業の表は写し込みと書き換えを何度しても自分の表のまま（共有の表を写し直さない）。
    #[test]
    fn copy_from_keeps_its_own_table_across_rewrites() {
        let mut open = PatternState::default();
        open.set_part(3, 1, frame(5, 0, 0));
        let mut closed = open.clone();
        closed.set(0, frame(2106, 0, 0));
        let closed = closed.unshared_copy();
        assert!(!closed.shares_tables_with(&open));

        let mut draft = PatternState::default();
        draft.copy_from(&open);
        assert!(draft.owns_tables());
        let own = Arc::as_ptr(&draft.tables);
        for src in [&closed, &open, &closed, &open] {
            draft.copy_from(src);
            assert_eq!(&draft, src);
            draft.set(0, frame(2110, 0, 0));
            draft.remove(0);
            assert_eq!(Arc::as_ptr(&draft.tables), own);
            assert!(draft.owns_tables());
        }
        let shared = draft.clone();
        assert!(!draft.owns_tables());
        drop(shared);
        assert!(draft.owns_tables());
    }

    /// 既定値は空＝「pattern 寄与なし」（完了状態の明示契約）。
    #[test]
    fn default_is_empty() {
        assert!(PatternState::default().is_empty());
    }

    /// `set` した現在コマを `get` で往復できる。
    #[test]
    fn set_then_get_round_trips() {
        let mut state = PatternState::default();
        let f = PatternFrame {
            surface_id: 1410,
            method: ComposeMethod::Overlay,
            x: 12,
            y: -34,
        };
        state.set(7, f.clone());
        assert!(!state.is_empty());
        assert_eq!(state.get(7), Some(&f));
        assert_eq!(state.get(8), None);
    }

    /// 同一 id への二度目の `set` は置換する（現在コマ 1 枚）。
    #[test]
    fn set_twice_same_id_replaces() {
        let mut state = PatternState::default();
        state.set(3, frame(100, 0, 0));
        state.set(3, frame(200, 0, 0));
        assert_eq!(state.get(3).map(|f| f.surface_id), Some(200));
        assert_eq!(state.iter().count(), 1);
    }

    /// `remove` は当該コマをクリアする（停止・ベース復帰）。
    #[test]
    fn remove_clears_frame() {
        let mut state = PatternState::default();
        state.set(5, frame(42, 0, 0));
        state.remove(5);
        assert_eq!(state.get(5), None);
        assert!(state.is_empty());
    }

    /// `iter` は animation id 昇順（正準順序）で走査する。
    #[test]
    fn iter_yields_ascending_id_order() {
        let mut state = PatternState::default();
        state.set(9, frame(1, 0, 0));
        state.set(2, frame(2, 0, 0));
        state.set(5, frame(3, 0, 0));
        let ids: Vec<u32> = state.iter().map(|(id, _)| id).collect();
        assert_eq!(ids, vec![2, 5, 9]);
    }

    /// `PatternState` が `Send + 'static` であることをコンパイル時に固定する（スレッド越え所有）。
    #[test]
    fn pattern_state_is_send_static() {
        fn assert_send_static<T: Send + 'static>() {}
        assert_send_static::<PatternState>();
    }

    #[test]
    fn clone_shares_tables_until_a_value_changes() {
        let f = PatternFrame {
            surface_id: 1410,
            method: ComposeMethod::Overlay,
            x: 0,
            y: 0,
        };
        let mut base = PatternState::default();
        base.set(7, f.clone());
        base.set_part(3, 1, f.clone());

        let mut copy = base.clone();
        copy.set(7, f.clone());
        copy.set_part(3, 1, f.clone());
        copy.remove(99);
        copy.remove_cell(Some(PartKey::Surface(3)), 2);
        assert!(Arc::ptr_eq(&base.tables, &copy.tables));

        copy.set_blank(7);
        assert!(!Arc::ptr_eq(&base.tables, &copy.tables));
        assert_eq!(base.get(7), Some(&f));
        assert_eq!(copy.get(7), None);
    }
}
