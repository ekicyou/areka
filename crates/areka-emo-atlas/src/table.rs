//! 成果物契約型（正本）: `AtlasTable` / `AtlasEntry` / `AtlasKey` / `AtlasPage`。
//!
//! 本層が emo-compose と共有する成果物契約を**正本として定義**する。識別子は二層で、
//! ランタイムキー＝`ElementId(u32)`（密 index・決定的採番・毎フレーム O(1) 引き）／
//! ソースキー＝`AtlasKey{ set, rel_path, kind }`（無改変相対パス＋絵の種類・重複排除／golden／
//! デバッグ逆引き用にテーブル保持）。空エントリは
//! `AtlasEntry.placement: Option<Placement>`（`None`＝転写スキップ）で表現する。
//! 頁バッファは `AtlasPage{ bytes: Arc<[u8]>, width, height, stride }`
//! （premultiplied BGRA・stride 明示）。

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use areka_parsers::shell::ElementClip;

/// ランタイムキー＝密 index（ECS エンティティ ID と同じ発想）。
/// (SetId 昇順, 相対パス昇順) で bake 時に決定的採番（golden 安定）。
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ElementId(pub u32);

/// SurfaceSet の序数（出所の識別・重複排除キーの一部）。
/// （`AtlasKey` が含むため契約層の table.rs に置き、manifest.rs はここから import する。）
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct SetId(pub u32);

/// ソースキー＝出所セット＋無改変相対パス＋絵の種類（環境非依存・デバッグ逆引き用に保持）。
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct AtlasKey {
    /// shell / balloon 等の出所（同名ファイル誤同一視を防ぐ）。
    pub set: SetId,
    /// ElementPath 無改変（サブディレクトリ含む）。
    pub rel_path: String,
    /// 同じ絵から作った通常の絵と `asis` 用の絵を分ける。
    pub kind: PictureKind,
}

/// アトラスの絵の種類。
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum PictureKind {
    /// 乗算済み・透過の扱いを当て・透明な縁を切った絵。
    Normal,
    /// `asis` で描く絵。乗算せず・透過色を抜かず・縁を切らず・α＝255 の原寸。
    Asis,
}

/// 幾何プリミティブ（wintf::types と別定義・純粋層自前）。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

/// 幾何プリミティブ（寸法）。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Size {
    pub w: u32,
    pub h: u32,
}

/// 幾何プリミティブ（矩形）。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Rect {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

/// アトラス 1 エントリ。`placement=None` は転写スキップ（全透明）。
#[derive(Clone, Debug)]
pub struct AtlasEntry {
    /// 原寸。
    pub original: Size,
    /// `None`＝空エントリ（転写スキップ）。
    pub placement: Option<Placement>,
}

/// アトラス頁への配置情報。
#[derive(Clone, Debug)]
pub struct Placement {
    /// 頁番号。
    pub page: u32,
    /// 頁内 UV（padding 非包含）。
    pub uv_rect: Rect,
    /// 原画像内 bbox 左上。
    pub trim_offset: Point,
}

/// 頁バッファ（premultiplied BGRA・stride 明示・`Arc` 共有）。
#[derive(Clone, Debug)]
pub struct AtlasPage {
    pub width: u32,
    pub height: u32,
    /// stride を明示。
    pub stride: u32,
    /// premultiplied BGRA・共有参照。
    pub bytes: Arc<[u8]>,
}

/// 繰り返し回数。APNG と WebP で同じ意味。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoopCount {
    /// 終わりなく繰り返す。
    Infinite,
    /// 全体を合計 n 回。
    Finite(std::num::NonZeroU32),
}

/// 動く絵 1 つのコマの並び。
#[derive(Clone, Debug)]
pub struct Animation {
    /// `frames[n]` が n 番のコマ。`frames[0]` は親（今までの鍵の `ElementId`）。
    pub frames: Vec<ElementId>,
    /// `delays_ms[n]` が n 番のコマの待ち時間。`frames` と同じ長さ。
    pub delays_ms: Vec<u32>,
    pub loop_count: LoopCount,
}

/// 切り抜く前の絵の番号と、その中での切り抜いた絵の左上。
type Original = (ElementId, (u32, u32));

/// 索引表＋頁群（bake の成果物・channel 非依存）。
///
/// `entries`/`keys` は `ElementId`（= index）で整列した密 `Vec`（毎フレーム O(1)）。
/// `bake` が一度構築し以後不変（immutable snapshot）。欄は全部 `Arc` で共有するので、`Clone` は `Arc` の写しだけ。
#[derive(Clone, Debug)]
pub struct AtlasTable {
    /// index == ElementId.0（デバッグ逆引き・ツリーダンプ用）。
    keys: Arc<[AtlasKey]>,
    /// index == ElementId.0（ランタイム正準参照）。
    entries: Arc<[AtlasEntry]>,
    /// 構築時の一度きり用（(set, rel_path)→ElementId）。
    resolve: Arc<HashMap<AtlasKey, ElementId>>,
    pages: Arc<[AtlasPage]>,
    /// 動く絵の親の `ElementId`→コマの並び（静止画と 2 枚目以降のコマは載らない）。
    animations: Arc<HashMap<ElementId, Animation>>,
    /// コマが 2 枚以上の GIF を 1 枚目だけで焼いた絵。
    animated_gifs: Arc<HashSet<ElementId>>,
    /// `(親の番号, 切り抜きの矩形)`→切り抜いた絵の番号。
    clipped: Arc<HashMap<(ElementId, ElementClip), ElementId>>,
    /// 切り抜いた絵の番号（その動く絵の全コマの番号も）→元の絵の番号と、元の絵の中の左上。
    views: Arc<HashMap<ElementId, Original>>,
}

impl AtlasTable {
    /// 動く絵の無い索引表を組む（テストの入口）。`with_frames` に空のコマを渡すのと同じ。
    ///
    /// `keys` と `entries` はともに `ElementId`（= index）で整列した密 `Vec` であり、
    /// 同じ鍵が複数あるときは `with_frames` と同じく小さい方の番号を `resolve` の答えにする。
    ///
    /// # Panics
    /// `keys.len() != entries.len()` のとき panic する（契約違反・呼び出し側のバグ）。
    pub fn new(keys: Vec<AtlasKey>, entries: Vec<AtlasEntry>, pages: Vec<AtlasPage>) -> Self {
        Self::with_frames(keys, entries, pages, Vec::new())
    }

    /// 動く絵つきの表を組む（`bake` とテストの入口）。
    ///
    /// 2 枚目以降のコマは鍵のエントリの後ろに並び、鍵の欄には親と同じ `AtlasKey` が入る。
    /// ゆえに同じ鍵が複数あるときは、いちばん小さい番号（＝親・0 番のコマ）を `resolve`
    /// の答えにする。
    ///
    /// # Panics
    /// `keys.len() != entries.len()`、コマの並びが 2 未満か待ち時間と長さが違う、
    /// コマの先頭が親でない、コマの番号が表の外、のいずれかで panic する（契約違反・呼び出し側のバグ）。
    pub fn with_frames(
        keys: Vec<AtlasKey>,
        entries: Vec<AtlasEntry>,
        pages: Vec<AtlasPage>,
        animations: Vec<(ElementId, Animation)>,
    ) -> Self {
        assert_eq!(
            keys.len(),
            entries.len(),
            "AtlasTable::with_frames: keys.len() ({}) != entries.len() ({}) — both are indexed by ElementId",
            keys.len(),
            entries.len(),
        );
        for (parent, a) in &animations {
            assert!(
                a.frames.len() >= 2 && a.frames.len() == a.delays_ms.len(),
                "AtlasTable::with_frames: animation {parent:?} has {} frames and {} delays (need equal and >= 2)",
                a.frames.len(),
                a.delays_ms.len(),
            );
            assert!(
                a.frames[0] == *parent,
                "AtlasTable::with_frames: animation {parent:?} frame 0 is not the parent ({:?})",
                a.frames[0],
            );
            assert!(
                a.frames.iter().all(|f| (f.0 as usize) < entries.len()),
                "AtlasTable::with_frames: animation {parent:?} has a frame outside the table ({} entries)",
                entries.len(),
            );
        }
        let mut resolve = HashMap::new();
        for (i, k) in keys.iter().enumerate() {
            // 先に入った（小さい）番号を残す。
            resolve.entry(k.clone()).or_insert(ElementId(i as u32));
        }
        Self {
            keys: keys.into(),
            entries: entries.into(),
            resolve: Arc::new(resolve),
            pages: pages.into(),
            animations: Arc::new(animations.into_iter().collect()),
            animated_gifs: Arc::default(),
            clipped: Arc::default(),
            views: Arc::default(),
        }
    }

    /// 切り抜いた絵の索引を足す（`bake` の入口・テストの入口）。
    ///
    /// 切り抜いた動く絵の `Animation` は先に `with_frames` で登記しておく。
    ///
    /// # Panics
    /// 切り抜いた絵の番号が表の外のとき panic する（契約違反・呼び出し側のバグ）。
    pub fn with_clips(mut self, views: Vec<((ElementId, ElementClip), ElementId)>) -> Self {
        let mut originals = HashMap::new();
        for ((parent, clip), view) in &views {
            assert!(
                (view.0 as usize) < self.entries.len(),
                "AtlasTable::with_clips: clipped view {view:?} is outside the table ({} entries)",
                self.entries.len(),
            );
            let corner = [clip.left, clip.top].map(|v| v.clamp(0, u32::MAX.into()) as u32);
            let frames = |id| self.animations.get(id).map_or(&[][..], |a| &a.frames);
            originals.insert(*view, (*parent, corner.into()));
            for (n, &frame) in frames(view).iter().enumerate() {
                let original = frames(parent).get(n).unwrap_or(parent);
                originals.insert(frame, (*original, corner.into()));
            }
        }
        self.clipped = Arc::new(views.into_iter().collect());
        self.views = Arc::new(originals);
        self
    }

    /// 【構築時のみ】親 `parent` を `clip` で切り抜いた絵（動く絵なら 0 番のコマの切り抜いた絵）。
    /// 重ならない・作っていないなら `None`。
    pub fn clipped(&self, parent: ElementId, clip: ElementClip) -> Option<ElementId> {
        self.clipped.get(&(parent, clip)).copied()
    }

    /// 切り抜いた絵のエントリか（動く切り抜いた絵の 1 番以降のコマを含む）。
    pub fn is_clipped_view(&self, id: ElementId) -> bool {
        self.views.contains_key(&id)
    }

    /// 【ランタイム】切り抜いた絵 `view` の元の絵と、`view` の左上が元の絵のどこか。切り抜いた絵でなければ `None`。
    /// 動く絵のコマは元の同じ番のコマ、`asis` 用の絵は元の `asis` 用の絵を答える。
    pub fn unclipped(&self, view: ElementId) -> Option<(ElementId, (u32, u32))> {
        self.views.get(&view).copied()
    }

    /// 動く GIF の絵の番号を足す（`bake` の入口・テストの入口）。
    pub fn with_animated_gifs(mut self, ids: Vec<ElementId>) -> Self {
        Arc::make_mut(&mut self.animated_gifs).extend(ids);
        self
    }

    /// 【構築時のみ】コマが 2 枚以上の GIF を 1 枚目だけで焼いた絵か（areka は動く GIF を動かさない）。
    pub fn is_animated_gif(&self, id: ElementId) -> bool {
        self.animated_gifs.contains(&id)
    }

    /// 【ランタイム】`id` が動く絵の親なら `Some`。静止画と 2 枚目以降のコマの `id` には
    /// `None`。
    pub fn animation(&self, id: ElementId) -> Option<&Animation> {
        self.animations.get(&id)
    }

    /// 【ランタイム正準・毎フレーム】`ElementId`→エントリ（O(1) Vec index）。
    ///
    /// `id` は本テーブルの `resolve`／列挙由来のみを前提とする（密 index の契約）。
    ///
    /// # Panics
    /// 範囲外 `id`（本テーブル由来でない）のとき panic する（契約不変違反）。
    pub fn entry(&self, id: ElementId) -> &AtlasEntry {
        &self.entries[id.0 as usize]
    }

    /// 【構築時のみ】(set, 相対パス)→通常の絵の `ElementId`（emo-compose が自ツリー構築時に一度
    /// resolve し、以後 `ElementId` を保持）。既知は `Some`・未知は `None`。
    pub fn resolve(&self, set: SetId, rel_path: &str) -> Option<ElementId> {
        self.lookup(set, rel_path, PictureKind::Normal)
    }

    /// 【構築時のみ】(set, 相対パス)→`asis` 用の絵の `ElementId`。`asis` で参照されない絵は `None`。
    pub fn resolve_asis(&self, set: SetId, rel_path: &str) -> Option<ElementId> {
        self.lookup(set, rel_path, PictureKind::Asis)
    }

    fn lookup(&self, set: SetId, rel_path: &str, kind: PictureKind) -> Option<ElementId> {
        // AtlasKey は借用キーで引けないため一時キーを組む（構築時の一度きりゆえ許容）。
        let key = AtlasKey {
            set,
            rel_path: rel_path.to_owned(),
            kind,
        };
        self.resolve.get(&key).copied()
    }

    /// 【デバッグ】`ElementId`→ソースキー逆引き（画像生成ツリーのダンプ・
    /// 「頁の矩形→元画像」追跡）。
    ///
    /// # Panics
    /// 範囲外 `id`（本テーブル由来でない）のとき panic する（契約不変違反）。
    pub fn key(&self, id: ElementId) -> &AtlasKey {
        &self.keys[id.0 as usize]
    }

    /// エントリ数（== keys 数）。
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// エントリが空か。
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// 頁バッファ。範囲外は `None`。
    pub fn page(&self, index: u32) -> Option<&AtlasPage> {
        self.pages.get(index as usize)
    }

    /// 全頁スライス。
    pub fn pages(&self) -> &[AtlasPage] {
        &self.pages
    }
}

#[cfg(test)]
#[path = "table_frames_tests.rs"]
mod table_frames_tests;

#[cfg(test)]
#[path = "table_clip_tests.rs"]
mod table_clip_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    /// 頁バッファを手組みで生成（premultiplied BGRA・4byte/px）。
    fn page(width: u32, height: u32) -> AtlasPage {
        let stride = width * 4;
        AtlasPage {
            width,
            height,
            stride,
            bytes: Arc::from(vec![0u8; (stride * height) as usize]),
        }
    }

    /// set 0 に 2 エントリ（1 つは placement あり・1 つは空）を持つ小テーブル。
    fn sample_table() -> AtlasTable {
        let keys = vec![
            AtlasKey {
                set: SetId(0),
                rel_path: "surface0.png".into(),
                kind: PictureKind::Normal,
            },
            AtlasKey {
                set: SetId(0),
                rel_path: "surface1.png".into(),
                kind: PictureKind::Normal,
            },
        ];
        let entries = vec![
            AtlasEntry {
                original: Size { w: 100, h: 80 },
                placement: Some(Placement {
                    page: 0,
                    uv_rect: Rect {
                        x: 4,
                        y: 4,
                        w: 60,
                        h: 50,
                    },
                    trim_offset: Point { x: 10, y: 12 },
                }),
            },
            AtlasEntry {
                original: Size { w: 32, h: 32 },
                placement: None,
            },
        ];
        AtlasTable::new(keys, entries, vec![page(64, 64)])
    }

    /// 既知 path→Some・未知 path→None・別 SetId→None（set がキーの一部）。
    #[test]
    fn resolve_known_unknown_and_set_scoped() {
        let t = sample_table();
        assert_eq!(t.resolve(SetId(0), "surface0.png"), Some(ElementId(0)));
        assert_eq!(t.resolve(SetId(0), "surface1.png"), Some(ElementId(1)));
        assert_eq!(t.resolve(SetId(0), "missing.png"), None);
        assert_eq!(t.resolve(SetId(1), "surface0.png"), None);
    }

    /// known-with-placement / known-empty / unknown の 3 分岐。
    #[test]
    fn entry_placement_three_way() {
        let t = sample_table();

        let id0 = t.resolve(SetId(0), "surface0.png").unwrap();
        let e0 = t.entry(id0);
        assert_eq!(e0.original, Size { w: 100, h: 80 });
        let p = e0.placement.as_ref().expect("placement present");
        assert_eq!(p.page, 0);
        assert_eq!(
            p.uv_rect,
            Rect {
                x: 4,
                y: 4,
                w: 60,
                h: 50
            }
        );
        assert_eq!(p.trim_offset, Point { x: 10, y: 12 });

        let id1 = t.resolve(SetId(0), "surface1.png").unwrap();
        assert!(t.entry(id1).placement.is_none());

        assert_eq!(t.resolve(SetId(0), "nope.png"), None);
    }

    /// key(id) 逆引きが元の AtlasKey を返す（デバッグツリーダンプ）。
    #[test]
    fn key_reverse_lookup_round_trip() {
        let t = sample_table();
        let id = t.resolve(SetId(0), "surface1.png").unwrap();
        assert_eq!(
            t.key(id),
            &AtlasKey {
                set: SetId(0),
                rel_path: "surface1.png".into(),
                kind: PictureKind::Normal,
            }
        );
        assert_eq!(t.len(), 2);
        assert!(!t.is_empty());
    }

    /// AtlasTable / AtlasPage が Send + Sync（スレッド間安全手渡し）。
    #[test]
    fn table_and_page_are_send_sync() {
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<AtlasTable>();
        assert_send_sync::<AtlasPage>();
    }

    /// page 取得・stride 明示・範囲外は None・pages() スライス長一致。
    #[test]
    fn page_accessors() {
        let t = sample_table();
        let p = t.page(0).expect("page 0 present");
        assert_eq!(p.width, 64);
        assert_eq!(p.height, 64);
        assert_eq!(p.stride, 64 * 4);
        assert_eq!(p.bytes.len(), (p.stride * p.height) as usize);

        assert!(t.page(1).is_none());
        assert_eq!(t.pages().len(), 1);
    }
}
