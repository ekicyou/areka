//! `EmoWorld`: emo 専用 per-ghost `bevy_ecs` World（wintf 本体 World とは分離）。
//!
//! 正規化 Surface 定義の常駐点。面の表と付随の表（`SurfaceIndex` など・一覧は [`EmoWorld::build`] と
//! [`EmoWorld::bind_atlas`] が挿すもの）をリソースとして、`SurfaceId`／`SurfaceMaster`／`AtlasBinding` を
//! コンポーネントとして保持する。スケール前提で
//! 定義・構造のみを保持し、合成済みビットマップ（大容量）は World に永続保持しない。
//! Schedule/System を持たず、fold/compose が `&mut World`／`&World` を取る受動データストアとして使う。

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::{Arc, LazyLock};

use areka_parsers::shell::{OsuwariPoint, Shell, SortOrder};
use bevy_ecs::prelude::{Component, Entity, Resource};
use bevy_ecs::world::World;

use crate::base_image::{BaseImageReport, SurfaceImages};
use crate::keyframe::{KeyframeFold, KeyframeIssue, KeyframeReading, ShellKeyframes};
use crate::lenders::{Lenders, LentTable};
use crate::lent_keys::LentKeys;
use crate::normalized::SurfaceMaster;
use crate::pattern_word::{PatternWord, pattern_word};
use crate::surface_keys::SurfaceKeys;

/// surface 番号（entity のドメインキー・疎 id の明示）。
///
/// `SurfaceMaster.id` と同値だが、疎 id 集合を entity のクエリ／ソート単位として
/// 明示するために独立 component として持つ。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Component)]
pub struct SurfaceId(pub u32);

/// element と平行なアトラス束縛結果（`resolve` は構築時一度きり）。
///
/// `SurfaceMaster.elements` と同じ添字で並ぶ `Option<ElementId>`（`None`＝未解決）。
/// 束縛は [`EmoWorld::bind_atlas`]（`atlas_bind.rs`）が挿入する。
#[derive(Debug, Clone, PartialEq, Component)]
pub struct AtlasBinding(pub Vec<Option<areka_emo_atlas::ElementId>>);

/// 疎 surface id → `Entity` の O(1) 解決表。
///
/// entity 集合と常に一対一。画素バッファは保持しない。
#[derive(Debug, Default, Resource)]
pub struct SurfaceIndex(pub HashMap<u32, Entity>);

/// キャラクターごとの別名と面の名前の表。
///
/// 同じ持ち主の同じ鍵は後勝ち確定済み（fold が上書きする）。
#[derive(Debug, Default, Resource)]
pub struct AliasMap(pub SurfaceKeys);

/// 面の番号ごとのお座り位置（軸ごとに後の値が勝つ・書いていない面は載らない）。
#[derive(Debug, Default, Resource)]
pub(crate) struct OsuwariPoints(pub(crate) HashMap<u32, OsuwariPoint>);

/// `animation-sort`／`collision-sort` の実効ソート順キー。
///
/// いずれも未指定は `None`。既定の適用（`animation_sort` 未指定→`Descend` 等）は
/// クエリ側（[`EmoWorld::animation_sort`]）で行い、リソースは転記値をそのまま保持する。
#[derive(Debug, Default, Resource)]
pub struct ShellSettings {
    /// `animation-sort` の転記値（未指定は `None`・既定解釈はクエリ側）。
    pub animation_sort: Option<SortOrder>,
    /// `collision-sort` の転記値（未指定は `None`・既定 none＝記述順はクエリ側）。
    pub collision_sort: Option<SortOrder>,
}

/// `animation-sort` が書かれていないときの順（ukadoc 既定）。
pub(crate) static DEFAULT_ANIMATION_SORT: SortOrder = SortOrder::Descend;

/// 面の番号 → 外形（[`crate::plan::Extent`]）の表。[`EmoWorld::bind_atlas`] の最後に 1 度だけ
/// 作り、以後は読むだけ（束縛の後で外形は変わらないので、合成のたびにたどり直さない）。
#[derive(Debug, Default, Resource)]
pub(crate) struct SurfaceExtents(pub(crate) BTreeMap<u32, crate::plan::Extent>);

/// 載せるまでの既定（最初から使える定義の表だけ）。全部の面の表で分け合う。
static DEFAULT_KEYFRAMES: LazyLock<Arc<ShellKeyframes>> = LazyLock::new(Arc::default);

#[derive(Debug, Resource)]
struct SharedRegionMasks(std::sync::Arc<crate::hit_mask::RegionMasks>);

/// emo 専用 per-ghost `bevy_ecs` World（wintf 本体 World とは分離）。
///
/// surface 1件＝entity 1件で正規化 Surface 定義を常駐させ、公開クエリを提供する受動データ
/// ストア。本 crate では Schedule/System を所有せず、fold/compose が
/// `&mut World`／`&World` を排他/共有で受けて処理する。ゴースト unload ＝本型 drop で全 entity
/// を一掃する（per-ghost lifecycle）。
///
/// **不変条件**: 復号した絵の画素を保持しない（当たりのマスクは共有の参照で載せる）。
/// `SurfaceIndex` と entity 集合は常に一対一。
pub struct EmoWorld {
    world: World,
    compose_mode: ComposeMode,
    asset_space: AssetColorSpace,
    pub(crate) lenders: Arc<Lenders>,
    keyframes: Arc<ShellKeyframes>,
}

/// 合成の色空間（ゴーストの `areka.compose`・既定は `U8`）。
///
/// emo-present が wintf の同名の値へ写す（本 crate は wintf を知らない）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ComposeMode {
    /// 1 色 8 ビット・ガンマの値のまま混ぜる。
    #[default]
    U8,
    /// 1 色 16 ビットの浮動小数・線形の値で混ぜる。
    F16,
}

/// 絵の素材の色空間（シェルとバルーンの `areka.colorspace`・既定は `Srgb`）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum AssetColorSpace {
    /// 画素はガンマの値。
    #[default]
    Srgb,
    /// 画素は線形の値。
    Linear,
}

/// 面の表を組む段の記録を出すかどうか（中身は同じ 1 本）。クレートの中だけで使う。面の表のリソースにも置き、
/// 後から面の表を読む畳み込み（箱の [`crate::fold_boxes`]）が同じ組み方を引く（黙らせる組み方の面の表なら箱の記録も出さない）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Resource)]
pub(crate) enum Records {
    Emit,
    Quiet,
}

impl Records {
    pub(crate) fn emits(self) -> bool {
        self == Records::Emit
    }
}

impl EmoWorld {
    /// `Shell` から single-pass fold で構築する（寛容・非パニック・欠落は warn ログ）。
    ///
    /// 面の画像 0 件で [`EmoWorld::build_with_images`] を呼ぶのと同じである（ファイル名だけで
    /// 置かれた絵を持たないシェル＝本仕様の適用前と同じ面の表になる）。空 `Shell` に対しては
    /// entity ゼロの空 World を返す（`surface_ids()` 空・`surface(_)` None）。
    pub fn build(shell: &Shell) -> EmoWorld {
        EmoWorld::build_with_images(shell, &BTreeMap::new())
    }

    /// 面の画像の対応（番号 → ファイル名）を渡して構築する。
    ///
    /// 畳み込み（[`EmoWorld::populate_from_shell`]）→ 土台の絵の決定
    /// （[`crate::base_image::apply_base_images`]）の順に進む。判定を畳み込みの**後**に置くので、
    /// 複数番号の見出し（`surface0,1`）は番号ごとに自分の画像を受け取り、`surface.append` が
    /// 後から足した層 0 も「層 0 が在る」に数えられる。渡した対応は [`SurfaceImages`]、決定の
    /// 結果は [`BaseImageReport`] として面の表に常駐し、以後は読むだけである
    /// （[`EmoWorld::base_images`]）。画素は持たない（不変条件のまま）。
    pub fn build_with_images(shell: &Shell, images: &BTreeMap<u32, String>) -> EmoWorld {
        EmoWorld::build_with(shell, images, Arc::default(), Records::Emit, None)
    }

    /// 記録を出さない組み方の入口。
    ///
    /// [`EmoWorld::build_with_images`] と同じ面の表を組み、畳み込み（`fold.rs`）と土台の絵の決定
    /// （`base_image.rs`）の記録だけを出さない。装着・合成・アニメーションの表の記録は対象の外。
    pub fn build_with_images_quiet(shell: &Shell, images: &BTreeMap<u32, String>) -> EmoWorld {
        EmoWorld::build_with(shell, images, Arc::default(), Records::Quiet, None)
    }

    /// 借り口の表と鍵の表を載せ、キーフレームの行をサーフェスへ割り当てて構築する。
    ///
    /// 面の表は [`EmoWorld::build_with_images`] の後に [`EmoWorld::set_lenders`] を呼んだものと同じ。
    /// 借りたサーフェスの崩れの記録だけが、相手のフォルダと相手での番号を書いた `debug!` になる。
    /// `emit_records` は面の表を組む記録を出すかだけを決める。キーフレームの記録は、出さずに必ず返す。
    pub fn build_with_keyframes(
        shell: &Shell,
        images: &BTreeMap<u32, String>,
        lenders: Arc<Lenders>,
        keys: LentKeys,
        reading: KeyframeReading,
        emit_records: bool,
    ) -> (EmoWorld, Vec<KeyframeIssue>) {
        let records = if emit_records {
            Records::Emit
        } else {
            Records::Quiet
        };
        let mut fold = reading.fold();
        let mut world =
            EmoWorld::build_with(shell, images, lenders.clone(), records, fold.as_mut());
        world.set_lenders(lenders, keys);
        let folded = fold.map(KeyframeFold::into_folded);
        let (keyframes, issues) = reading.finish(folded);
        world.set_keyframes(Arc::new(keyframes));
        (world, issues)
    }

    /// 面の表を組む中身（入口が共有する 1 本）。`records` は記録の行を出すかどうかだけを切り替える。
    fn build_with(
        shell: &Shell,
        images: &BTreeMap<u32, String>,
        lenders: Arc<Lenders>,
        records: Records,
        keyframes: Option<&mut KeyframeFold<'_>>,
    ) -> EmoWorld {
        let mut world = World::new();
        world.insert_resource(SurfaceIndex::default());
        world.insert_resource(AliasMap::default());
        world.insert_resource(ShellSettings {
            animation_sort: shell.animation_sort.clone(),
            collision_sort: shell.collision_sort.clone(),
        });
        world.insert_resource(SurfaceImages(images.clone()));
        world.insert_resource(records);
        world.insert_resource(LentTable(lenders.clone()));

        let mut emo = EmoWorld {
            world,
            compose_mode: ComposeMode::default(),
            asset_space: AssetColorSpace::default(),
            lenders,
            keyframes: DEFAULT_KEYFRAMES.clone(),
        };
        emo.populate_from_shell(shell, records, keyframes);
        let report = crate::base_image::apply_base_images(&mut emo.world, images, records);
        emo.world.insert_resource(report);
        crate::hit_import::attach_hit_regions(&mut emo, records);
        let steps = crate::bind_steps::BindSteps::build(&emo);
        emo.world.insert_resource(steps);
        emo
    }

    /// 面の表を組んだときの記録の出し分け（[`EmoWorld::build_with_images_quiet`] なら `Quiet`）。
    pub(crate) fn records(&self) -> Records {
        self.world
            .get_resource::<Records>()
            .copied()
            .unwrap_or(Records::Emit)
    }

    /// 面 `surface` の着せ替え animation `animation` の描く手順（`bind` 種でなければ空）。
    pub(crate) fn bind_steps(
        &self,
        surface: u32,
        animation: u32,
    ) -> &[crate::bind_steps::BindStep] {
        self.world
            .get_resource::<crate::bind_steps::BindSteps>()
            .map_or(&[], |s| s.get(surface, animation))
    }

    /// 当たり判定に使う領域の列。子から持ち込んだ分が在ればその列
    /// （［持ち込み］→［直接書いた領域］）、無ければ転記のままの `SurfaceMaster.collisions`。
    /// 存在しない番号は `None`。
    pub fn hit_regions(&self, id: u32) -> Option<&[areka_parsers::shell::Collision]> {
        let entity = *self.world.resource::<SurfaceIndex>().0.get(&id)?;
        if let Some(regions) = self.world.get::<crate::hit_import::HitRegions>(entity) {
            return Some(&regions.list);
        }
        self.world
            .get::<SurfaceMaster>(entity)
            .map(|m| m.collisions.as_slice())
    }

    /// [`EmoWorld::hit_regions`] の列のうち、広げ・縮めて裏返した入れ子から持ち込んだ `region` の
    /// （列の中の番号, 写し）を番号の昇順に。写しの無い `region` は欄の位置にそのまま置く。
    pub fn hit_region_maps(&self, id: u32) -> &[(usize, crate::hit_map::RegionMap)] {
        self.world
            .resource::<SurfaceIndex>()
            .0
            .get(&id)
            .and_then(|&entity| self.world.get::<crate::hit_import::HitRegions>(entity))
            .map_or(&[], |regions| &regions.maps)
    }

    /// 土台の絵の決定の結果（層 0 として使った画像と、`element0` が在って使わなかった画像）。
    ///
    /// 構築時に一度決まり、以後変わらない。記録を出すのは上流の権威で、本型は結果を渡すだけである。
    pub fn base_images(&self) -> &BaseImageReport {
        self.world.resource::<BaseImageReport>()
    }

    /// 相手の面が存在しないコマの「(コマを持つ面, 相手の番号)」の集合。
    ///
    /// 母集合は全部の面の全部の `animation` の全部の `pattern` のうち、`surface_id` が 0 以上で、
    /// かつ描画メソッドが 8 語（欄 2 がアニメーションの番号になる `start`・`stop`・`alternativestart`・
    /// `alternativestop`・`parallelstart`・`parallelstop`・`insert` の 7 語と、サーフェスの番号を無視する
    /// `move`）のどれでもない（見分けは [`pattern_word`] の 1 本・外形と入れ子の辺と同じ）。停止を表す
    /// 負の番号（`-1`・`-2`）は相手に数えない。画像だけで存在する面は、構築のときに面の表へ
    /// 載っているので「在る」に数える（[`EmoWorld::build_with_images`]）。
    ///
    /// 面の表を 1 度なめるだけで、毎フレームの経路ではない。本メソッドは記録を 1 本も出さず
    /// （`warn!` を出すのは上流の権威）、重複を除く鍵は `(u32, u32)` の
    /// 組で、文字列へ連結しない。
    pub fn dangling_pattern_targets(&self) -> BTreeSet<(u32, u32)> {
        let existing: BTreeSet<u32> = self.surface_ids().collect();
        let mut dangling = BTreeSet::new();
        for id in &existing {
            let Some(master) = self.surface(*id) else {
                continue;
            };
            for animation in &master.animations {
                for pattern in &animation.patterns {
                    if pattern_word(pattern.method.as_str()) != PatternWord::Draw {
                        continue;
                    }
                    let Ok(target) = u32::try_from(pattern.surface_id) else {
                        continue;
                    };
                    if !existing.contains(&target) {
                        dangling.insert((*id, target));
                    }
                }
            }
        }
        dangling
    }

    /// サーフェスごとの静的な参照の表。ファイル名の慣習だけで建つ面も「在る」に数える。
    ///
    /// 面の表を 1 度なめるだけで、毎フレームの経路ではない。記録は出さない。
    pub fn nest_table(&self) -> crate::nesting::NestTable {
        crate::nesting::NestTable::from_world(self)
    }

    /// 入れ子の無い番号と循環の報告。ファイル名の慣習だけで建つ面も
    /// 「在る」に数える。面の表を 1 度なめるだけで、記録は出さない（出すのは fs を触る入口）。
    pub fn nest_report(&self) -> crate::nesting::NestReport {
        crate::nesting::NestReport::from_world(self)
    }

    /// fold による entity 常駐段（single-pass fold への唯一の呼び出し口）。
    ///
    /// 空 `Shell`（surface/append/alias 皆無）に対しては何も積まず、World を空のまま保つ。
    /// plain `surface` ヘッダの展開（無い id は新設・既にある id へは行を足す）・append・alias は
    /// [`crate::fold::fold_shell_with_keyframes`] が 1 度の畳み込みで担う。
    fn populate_from_shell(
        &mut self,
        shell: &Shell,
        records: Records,
        keyframes: Option<&mut KeyframeFold<'_>>,
    ) {
        crate::fold::fold_shell_with_keyframes(&mut self.world, shell, records, keyframes);
    }

    /// アトラス束縛（`resolve` は本呼び出しの一度きり）。`set` は自前の絵の組で、借りた絵は借り口の組から引く。
    ///
    /// `build` 後・compose 前に一度呼ぶ。全 surface entity の
    /// `SurfaceMaster.elements` を `AtlasTable::resolve` で `ElementId` へ解決し、平行な
    /// [`AtlasBinding`] を各 entity へ挿入する。未解決 element はパニックせず `debug!`＋`None`（脱落は読み込みの入口が error で 1 度出している）。
    /// 束縛後の compose 経路に `resolve` は現れない（毎フレーム O(1) の `entry` 引き）。
    ///
    /// 束縛の次に動く絵を子へ分解し（[`crate::film`]）、`import` の行を絵のコマの列へ解く（[`crate::import`]）。**同じ面の表に呼ぶのは
    /// 1 度だけ**（2 度目は画像でなくなった element を束縛し直さず、子の定義が古いアトラスのまま
    /// 残る）。
    ///
    /// 最後に全部の面の外形を求めて表（[`SurfaceExtents`]）に置く（合成とシェルの外形はそこから引く）。
    /// 行ごとの描く大きさと反転の表（[`ElementFits`]）は、画像と動く絵の行を外形の前に、入れ子の面の行を
    /// 外形と一緒に求める。広げ・裏返した入れ子の行が在れば、その大きさで持ち込む当たり判定の領域を組み直す
    /// （記録は構築のときに出ているので黙らせる）。
    ///
    /// [`ElementFits`]: crate::fit::ElementFits
    pub fn bind_atlas(&mut self, atlas: &areka_emo_atlas::AtlasTable, set: areka_emo_atlas::SetId) {
        debug_assert!(
            self.world
                .query::<&AtlasBinding>()
                .iter(&self.world)
                .next()
                .is_none(),
            "bind_atlas は同じ面の表に 1 度だけ呼ぶ"
        );
        crate::atlas_bind::bind_atlas(&mut self.world, &self.lenders, atlas, set);
        crate::film::decompose(&mut self.world, atlas);
        crate::import::bind_imports(&mut self.world, &self.lenders, atlas, set);
        let pictures = crate::fit::ElementFits::of_pictures(self, atlas);
        self.world.insert_resource(pictures);
        let (extents, nested) = crate::plan::build_extents(self, atlas);
        self.world.insert_resource(extents);
        let sized_nests = !nested.0.is_empty();
        self.world
            .resource_mut::<crate::fit::ElementFits>()
            .0
            .extend(nested.0);
        if sized_nests {
            crate::hit_import::attach_hit_regions(self, Records::Quiet);
        }
    }

    /// 面 `id` の外形（束縛のときに求めた表から引く）。表に無い（[`EmoWorld::bind_atlas`] の前・面が無い）
    /// なら 0×0。
    pub fn extent(&self, id: u32) -> crate::plan::Extent {
        self.world
            .get_resource::<SurfaceExtents>()
            .and_then(|t| t.0.get(&id).copied())
            .unwrap_or(crate::plan::Extent { w: 0, h: 0 })
    }

    /// 面 `surface` の element の並びの `row` 番目の、描く大きさと反転（元の大きさのまま描く行は `None`）。
    pub(crate) fn element_fit(&self, surface: u32, row: usize) -> Option<crate::fit::Fit> {
        self.world
            .get_resource::<crate::fit::ElementFits>()?
            .0
            .get(&(surface, row))
            .copied()
    }

    /// 動く絵の子の定義（無ければ `None`）。`ElementKind::Film(id)` の element が在れば必ず `Some`。
    pub fn film_sheet(&self, id: crate::nesting::FilmId) -> Option<&crate::film::FilmSheet> {
        self.world
            .get_resource::<crate::film::FilmSheets>()?
            .sheets
            .get(&id)
    }

    /// 動く絵の子の定義を番号の昇順に。
    pub fn film_sheets(&self) -> impl Iterator<Item = &crate::film::FilmSheet> {
        self.world
            .get_resource::<crate::film::FilmSheets>()
            .into_iter()
            .flat_map(|f| f.sheets.values())
    }

    /// 取り込んだ絵の表（[`EmoWorld::bind_atlas`] の前・`import` の無いシェルでは空の表）。
    pub fn import_table(&self) -> &crate::import::ImportTable {
        self.world
            .get_resource::<crate::import::ImportTable>()
            .unwrap_or(&crate::import::EMPTY_TABLE)
    }

    /// `import` の行を、欄 2 のパスから絵のコマの列を引く答えで解く（[`EmoWorld::bind_atlas`] の取り込んだ絵の段と
    /// 同じ規則・アトラスを持たない層のテストが表を組む入口）。
    #[doc(hidden)]
    pub fn bind_imports_with(
        &mut self,
        mut resolve: impl FnMut(
            &str,
        ) -> Option<(
            crate::import::ImportSheet,
            Option<crate::import::FirstFrameReason>,
        )>,
    ) {
        crate::import::bind_imports_by(&mut self.world, |_, path| resolve(path));
    }

    /// 分解しなかった動く絵と理由（相対パスの昇順）。
    pub fn film_skips(&self) -> &[crate::film::FilmSkip] {
        self.world
            .get_resource::<crate::film::FilmSheets>()
            .map_or(&[], |f| f.skipped.as_slice())
    }

    /// 正規化 Surface 定義の公開クエリ（存在しない id は `None`）。
    pub fn surface(&self, id: u32) -> Option<&SurfaceMaster> {
        let entity = *self.world.resource::<SurfaceIndex>().0.get(&id)?;
        self.world.get::<SurfaceMaster>(entity)
    }

    /// 面 `id` のお座り位置（`point.osuwaripos` を書いていない面は `None`）。
    pub fn osuwari_point(&self, id: u32) -> Option<OsuwariPoint> {
        self.world
            .get_resource::<OsuwariPoints>()?
            .0
            .get(&id)
            .copied()
    }

    /// 常駐する surface id を昇順（決定的）で列挙する。
    pub fn surface_ids(&self) -> impl Iterator<Item = u32> + '_ {
        let mut ids: Vec<u32> = self
            .world
            .resource::<SurfaceIndex>()
            .0
            .keys()
            .copied()
            .collect();
        ids.sort_unstable();
        ids.into_iter()
    }

    /// alias 解決表を所有権ごと取り出す（`resolve_alias` と同一の `AliasMap` を複製）。
    ///
    /// 別スレッドで動く seriko アクターが所有する Send スナップショット（[`EmoWorld`] 自身は
    /// `World`（bevy_ecs）を内包し `Send`／`Sync` を実装しないため move 不可）。二重定義せず
    /// [`AliasMap`] を直接クローンするため、借用解決結果からドリフトしない。
    pub fn alias_snapshot(&self) -> SurfaceKeys {
        self.world.resource::<AliasMap>().0.clone()
    }

    /// 面の指定に使う名前の表。
    pub fn surface_keys(&self) -> &SurfaceKeys {
        &self.world.resource::<AliasMap>().0
    }

    /// そのキャラクターの別名の解決（未解決は warn ログ＋`None`）。
    pub fn resolve_alias(&self, character: u32, key: &str) -> Option<&[u32]> {
        match self
            .world
            .resource::<AliasMap>()
            .0
            .character_alias(character, key)
        {
            Some(ids) => Some(ids),
            None => {
                tracing::warn!(target: "areka_emo_compose", character, key, "alias キー未解決");
                None
            }
        }
    }

    /// シェル自身の実効 animation ソート順（未指定は ukadoc 既定 `Descend`）。合成のたびに読むので
    /// 写さずに借りる（知らない値でも確保しない）。
    pub fn animation_sort(&self) -> &SortOrder {
        self.world
            .resource::<ShellSettings>()
            .animation_sort
            .as_ref()
            .unwrap_or(&DEFAULT_ANIMATION_SORT)
    }

    /// 実効 collision ソート順（未指定は `None`＝記述順）。
    pub fn collision_sort(&self) -> Option<SortOrder> {
        self.world
            .resource::<ShellSettings>()
            .collision_sort
            .clone()
    }

    /// 合成の色空間（載せていなければ `U8`）。
    pub fn compose_mode(&self) -> ComposeMode {
        self.compose_mode
    }

    /// 合成の色空間を載せる。
    pub fn set_compose_mode(&mut self, compose_mode: ComposeMode) {
        self.compose_mode = compose_mode;
    }

    /// 絵の素材の色空間（載せていなければ `Srgb`）。
    pub fn asset_space(&self) -> AssetColorSpace {
        self.asset_space
    }

    /// 絵の素材の色空間を載せる。
    pub fn set_asset_space(&mut self, asset_space: AssetColorSpace) {
        self.asset_space = asset_space;
    }

    /// `region` のマスクの集まりを共有の参照で載せる（同じ実体を複数の面の表で分け合う）。
    pub fn set_region_masks(&mut self, masks: std::sync::Arc<crate::hit_mask::RegionMasks>) {
        self.world.insert_resource(SharedRegionMasks(masks));
    }

    /// 載せた `region` のマスクの集まり（載せていなければ `None`）。
    pub fn region_masks(&self) -> Option<&std::sync::Arc<crate::hit_mask::RegionMasks>> {
        self.world.get_resource::<SharedRegionMasks>().map(|m| &m.0)
    }

    /// 割り当てたキーフレームを共有の参照で載せる（同じ実体を複数の面の表で分け合う）。
    pub fn set_keyframes(&mut self, keyframes: Arc<ShellKeyframes>) {
        self.keyframes = keyframes;
    }

    /// 割り当てたキーフレーム（載せていなければ、最初から使える定義の表だけを持つ値）。
    pub fn keyframes(&self) -> &Arc<ShellKeyframes> {
        &self.keyframes
    }

    /// 中の `World` を読む口（`atlas_bind.rs`・`plan.rs` が面の component を引く）。
    pub fn world(&self) -> &World {
        &self.world
    }

    /// 中の `World` を書く口（`hit_import.rs` が当たり判定の領域を面へ書く）。
    pub fn world_mut(&mut self) -> &mut World {
        &mut self.world
    }
}

// 記録を出さない組み方の入口の檻。
#[cfg(test)]
#[path = "world_quiet_tests.rs"]
mod quiet_tests;

#[cfg(test)]
mod tests {
    use super::*;

    /// 空 `Shell`（surface/append/alias 皆無・sort 未指定）。
    fn empty_shell() -> Shell {
        Shell {
            surfaces: Vec::new(),
            appends: Vec::new(),
            aliases: Vec::new(),
            animation_sort: None,
            collision_sort: None,
            definitions: Vec::new(),
        }
    }

    /// 空 `Shell` から構築した World は entity ゼロ: `surface_ids()` 空・`surface(_)` None。
    #[test]
    fn empty_shell_yields_empty_world() {
        let world = EmoWorld::build(&empty_shell());
        assert_eq!(world.surface_ids().count(), 0);
        assert_eq!(world.surface(0), None);
        assert_eq!(world.surface(1000), None);
    }

    /// `animation_sort` 未指定は ukadoc 既定 `Descend`・`collision_sort` 未指定は `None`。
    #[test]
    fn default_sort_orders() {
        let world = EmoWorld::build(&empty_shell());
        assert_eq!(world.animation_sort(), &SortOrder::Descend);
        assert_eq!(world.collision_sort(), None);
    }

    /// 転記された sort 値はそのまま実効値になる（既定に潰さない）。
    #[test]
    fn explicit_sort_orders_are_preserved() {
        let mut shell = empty_shell();
        shell.animation_sort = Some(SortOrder::Ascend);
        shell.collision_sort = Some(SortOrder::Descend);
        let world = EmoWorld::build(&shell);
        assert_eq!(world.animation_sort(), &SortOrder::Ascend);
        assert_eq!(world.collision_sort(), Some(SortOrder::Descend));
    }

    /// 未解決 alias キーは `None`（パニックしない）。
    #[test]
    fn resolve_missing_alias_returns_none() {
        let world = EmoWorld::build(&empty_shell());
        assert_eq!(world.resolve_alias(0, "nope"), None);
    }

    /// `alias_snapshot()` の表は、キャラクターごとに借用ベース `resolve_alias(character, key)` と
    /// 一致する（スナップショットが `AliasMap` から静かにドリフトしないための檻）。
    #[test]
    fn alias_snapshot_matches_resolve_alias() {
        let world = EmoWorld::build(&crate::sample_test_support::emo2_shell());
        let snap = world.alias_snapshot();

        // 非自明性: emo2 は alias を含む（空の表の vacuous pass を防ぐ）。
        assert!(!snap.is_empty(), "emo2 fixture は alias を含む");
        assert_eq!(snap, world.world.resource::<AliasMap>().0);
        for character in [0, 1] {
            for key in ["100", "通常"] {
                assert_eq!(
                    world.resolve_alias(character, key),
                    snap.character_alias(character, key),
                    "キャラクター {character} の `{key}`",
                );
            }
        }
        assert!(snap.character_alias(1, "100").is_some());
    }
}
