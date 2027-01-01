//! I/O 層: surface／バルーンの原寸採寸。
//!
//! 起動（`ghost_session`・`runtime`）と同じ中身の公開 API 経路（シェル読み込みの権威。
//! 起動は `load_shell_target`・採寸は記録を出さない
//! `areka_emo_present::shell_target::load_shell_target_from`（`LoadMode::Measure`） → `ShellTarget::take_world` → `Composer::plan`）で、各スコープの初期 surface と
//! そのスコープが解決したバルーン面 0 を bind なし合成し、原寸
//! （物理 px [`SizePx`]）を得る。
//!
//! - 初期 surface id: スコープごとに descript の既定の面の候補の並びからシェルに在る最初の面
//!   （[`DefaultSurfaces::initial_surface`]）
//! - バルーン面 0 のファイル選択は系列解決権威
//!   [`areka_emo_present::balloon::resolve_balloon_faces`] の消費のみで行う。採寸側は
//!   接頭辞連鎖もディレクトリ走査も持たない（列挙が 2 実装に分かれると採寸窓寸と実際に
//!   合成される枠がずれる）
//! - 合成失敗したスコープは scope0 の寸法で代替し `warn!`（窓自体は生やす。寸法だけ暫定）
//! - スコープ 2 以降の採寸（バルーン面 0・k 適用）が成立しないときは、`error!` を 1 件残して
//!   そのスコープを結果から外す（窓を作らずに起動を続ける）
//! - scope0 の採寸自体／スコープ 0・1 のバルーン面 0 の採寸が成立しない場合は
//!   代替の根拠が無いため [`PlacementError::Measure`]（呼び手へ `Err` を返す。初回の
//!   起動では `main` が「起動窓を開けない」を告知して終え、ゴーストの切り替えでは切り替えの失敗になる）
//! - 採寸に使ったアセット（`EmoWorld`／`AtlasTable`／WIC デコーダ）は採寸後に破棄される。
//!   戻り値は素の数値（[`ScopeInput`]）のみ
//!   （アセット所有・装着は起動（`runtime`）の領分で、二重ロードは受容したトレードオフ）
//!
//! 呼び出しスレッドは COM 初期化済みであること（`WicDecoderArm` 前提・本番は
//! MTA UI スレッド）。wintf へは依存しない。
//!
//! # 読み手の段と記録
//!
//! 採寸は窓の大きさを知るためだけの読み込みなので、読み込みの記録（シェル・透過の宣言・
//! 系列の解決）は出さない入口（`LoadMode::Measure`・`_quiet`）を呼ぶ。記録は起動の資産の組み立ての 1 回だけが出す。
//! 採寸自身の記録（既定の面が無い・scope 0 で代える・失敗・k 適用）は残す。
//! 焼く段と面の表を組む段の記録も黙る:
//! シェルは `load_shell_target_from`（`LoadMode::Measure`・焼く段と面の表の組み方も出さない）、バルーンの面 0 は
//! `build_balloon_target_from_faces_quiet` を通る。起動を止める失敗の `error!` は出す。
//! 読み手は [`measure_native_scope_sizes`]（本物の読み手を作る）→ [`measure_with_reader`]
//! （動く絵を 1 枚目だけで読む [`first_frame::FirstFrameDecoder`] で包む・数える読み手の
//! 差し込み口）→ [`measure_baked`]（受けた読み手で焼いて測る）の 3 段で渡る。

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use areka_emo_atlas::{AtlasTable, ElementDecoder, WicDecoderArm};
use areka_emo_compose::{BindSet, Composer, EmoWorld, PatternState, ScaleRatio};
use areka_emo_present::balloon::{
    BalloonDeclarations, ResolvedFace, build_balloon_target_from_faces_quiet,
    load_balloon_declarations_quiet, resolve_balloon_faces_quiet,
};
use areka_emo_present::presenter::NativeExtent;
use areka_emo_present::shell_locator::{LoadMode, ShellSource};
use areka_emo_present::shell_target::load_shell_target_from;
use tracing::{error, warn};

use super::descript_window_keys::{DefaultSurfaces, builtin_default_surface, first_existing};
use super::display_scaling::StandardSizes;
use super::resolver::{ScopeInput, SizePx};
use crate::error::PlacementError;

// 採寸の読み手（動く絵を 1 枚目だけで読む包み）。
#[path = "measure_first_frame.rs"]
mod first_frame;

/// 採寸結果。
///
/// アセット（`EmoWorld`/`AtlasTable`）は持たず、素の物理 px 数値のみ
/// （採寸後破棄の契約を型で担保する）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MeasuredSizes {
    /// スコープごとの採寸入力（`scope_ids` と同順。採寸で外したスコープは含まない）。
    pub scopes: Vec<ScopeInput>,
    /// スコープごとの倍率を掛ける前の大きさ（`scopes` と同じスコープだけ）。
    pub natives: BTreeMap<usize, StandardSizes>,
}

/// 1 スコープの採寸時の表示スケール（[`crate::scope_scaling`] が作る）。
///
/// シェル（キャラ surface）とバルーンは作者基準 DPI（`seriko.dpi`／`dpi`）が別々に
/// 宣言され得るため、k も別軸で持つ。
/// `MeasureScaling::IDENTITY`（k=1/1）は等倍採寸と同一の出力を返す
/// （`ScaleRatio::scale_len` が恒等時に入力を素通しするため）。
#[derive(Debug, Clone, Copy)]
pub struct MeasureScaling {
    /// キャラ surface へ適用する k（primary モニタ DPI ÷ shell author_dpi）。
    pub shell: ScaleRatio,
    /// バルーン surface へ適用する k（primary モニタ DPI ÷ balloon author_dpi）。
    pub balloon: ScaleRatio,
}

impl MeasureScaling {
    /// 恒等スケール（k=1/1・等倍経路）。
    ///
    /// emo2 期待値（434×687 等）の検証に用いる。
    pub const IDENTITY: MeasureScaling = MeasureScaling {
        shell: ScaleRatio::ONE,
        balloon: ScaleRatio::ONE,
    };
}

/// k 適用対象の寸法種別（失敗 reason の帰属表示・log フィールドに用いる）。
#[derive(Debug, Clone, Copy)]
enum SizeKind {
    /// キャラ surface 寸（`ScopeInput::char_size`）。
    Char,
    /// バルーン surface 寸（`ScopeInput::balloon_size`）。
    Balloon,
}

impl SizeKind {
    /// Measure エラーの reason 接頭辞（バルーン起因の失敗だけ `balloon: ` を冠する）。
    fn reason_prefix(self) -> &'static str {
        match self {
            SizeKind::Char => "",
            SizeKind::Balloon => "balloon: ",
        }
    }
}

/// 各スコープの初期 surface（`default_surfaces` の候補の並びからシェルに在る最初の面）と
/// そのスコープが解決したバルーン面 0 を bind なし合成して原寸（物理 px）を得る。
///
/// - 合成失敗したスコープは scope0 の寸法で代替し `warn!`（窓自体は生やす）
/// - 合成シェルでは、キャラ surface の採寸は失敗しない（どのスコープも測れなければ 200×200）。残す記録は、
///   既定の面が無く組み込みの面で測ったときの `warn!` だけ
/// - スコープ 2 以降の採寸が成立しないときは `error!` を 1 件残してそのスコープを結果から外す
///   （結果の `scopes` は `scope_ids` の部分列になる）
/// - scope0 の採寸自体（shell アセット構築含む）・スコープ 0・1 のバルーン面 0 の
///   採寸が成立しない場合は代替根拠が無いため `Err(PlacementError::Measure)`
///   （呼び手へ返す。初回の起動では `main` が「起動窓を開けない」を告知して終え、
///   ゴーストの切り替えでは切り替えの失敗になる）。
///   balloon 起因の失敗は `reason` に `balloon:` 接頭辞を付け、当該スコープ番号で
///   報告する（バルーン専用 variant は持たない）
/// - 採寸に使ったアセットは return 時に破棄される
///
/// 呼び出しスレッドは COM 初期化済みであること（本番＝MTA UI スレッド）。
///
/// # 2 段構成
///
/// 1. native 採寸 [`measure_native_scope_sizes`]（per-scope ループで [`ScopeInput`] を組む）
/// 2. k 適用（そのスコープの `scaling(scope)` を `scaled_extent` 経由で char=`shell`・
///    balloon=`balloon` として各 `ScopeInput` へ個別に写像）。掛ける前の大きさは `natives` に残す
///
/// `balloon_size` は scope 別値。`MeasureScaling::IDENTITY`
/// を返す `scaling` では `ScaleRatio::scale_len` が素通しなので native 採寸の出力と厳密に同一になる。
///
/// 失敗の scope 帰属は native 段・k 適用段のいずれでも実スコープ番号で一貫する。
pub fn measure_scope_sizes(
    shell: &ShellSource<'_>,
    balloon_root: &Path,
    scope_ids: &[usize],
    default_surfaces: &DefaultSurfaces,
    scaling: &dyn Fn(usize) -> MeasureScaling,
) -> Result<MeasuredSizes, PlacementError> {
    let measured = measure_native_scope_sizes(shell, balloon_root, scope_ids, default_surfaces)?;
    let mut natives = BTreeMap::new();
    let scopes = keep_measured(measured.into_iter().map(|input| {
        let scaled = scale_scope_input(input, &scaling(input.scope))?;
        natives.insert(input.scope, standard_sizes(input));
        Ok(scaled)
    }))?;
    Ok(MeasuredSizes { scopes, natives })
}

/// 採寸した元の大きさ（`compose_size` が正の値だけを返す）。
pub(crate) fn standard_sizes(input: ScopeInput) -> StandardSizes {
    StandardSizes {
        char: native_extent(input.char_size),
        balloon: native_extent(input.balloon_size),
    }
}

fn native_extent(size: SizePx) -> NativeExtent {
    NativeExtent {
        w: size.w.unsigned_abs(),
        h: size.h.unsigned_abs(),
    }
}

/// 組んだシェルの面の表から、起動と同じ面（既定の面の候補のうちシェルに在る最初の面）の元の大きさを測る。
/// 合成シェルで、最初に出せる面の無いスコープは `Err`（代わりの大きさは使わない）。
pub fn measure_char_native(
    scope: usize,
    shell: (&EmoWorld, &AtlasTable),
    default_surfaces: &DefaultSurfaces,
) -> Result<NativeExtent, String> {
    let mut composer = Composer::new();
    if shell.0.lenders().is_composite() {
        return own_composite_size(&mut composer, shell, default_surfaces, scope)
            .map(native_extent)
            .ok_or_else(|| "合成シェルに、最初に出せるサーフェスが無い".to_owned());
    }
    let surface_id = initial_surface_of(shell, default_surfaces, scope);
    compose_size(&mut composer, shell.0, shell.1, surface_id).map(native_extent)
}

/// 組んだバルーンの面の表から、起動と同じ面 0 の元の大きさを測る。
pub fn measure_balloon_native(balloon: (&EmoWorld, &AtlasTable)) -> Result<NativeExtent, String> {
    compose_size(&mut Composer::new(), balloon.0, balloon.1, 0).map(native_extent)
}

/// 採寸の失敗をスコープに閉じて外せる最初のスコープ番号（0・1 の失敗は採寸全体の失敗）。
const FIRST_EXCLUDABLE_SCOPE: usize = 2;

/// 失敗をそのスコープの内側で記録するか（外せるスコープは [`keep_measured`] が 1 件だけ記録する）。
fn logs_own_failure(scope: usize) -> bool {
    scope < FIRST_EXCLUDABLE_SCOPE
}

/// スコープごとの採寸の結果を集める。スコープ 2 以降の失敗は `error!` を 1 件残してそのスコープを外し、
/// スコープ 0・1 の失敗はそのまま返す。
fn keep_measured(
    results: impl IntoIterator<Item = Result<ScopeInput, PlacementError>>,
) -> Result<Vec<ScopeInput>, PlacementError> {
    let mut kept = Vec::new();
    for result in results {
        match result {
            Ok(input) => kept.push(input),
            Err(PlacementError::Measure { scope, reason }) if !logs_own_failure(scope) => {
                error!(
                    event = "scope_measure_excluded",
                    scope,
                    reason = %reason,
                    "measure: スコープの採寸に失敗——このスコープの窓を作らずに続ける"
                );
            }
            Err(e) => return Err(e),
        }
    }
    Ok(kept)
}

/// 組んだ面の表（シェルとそのスコープのバルーン）から 1 スコープの窓の大きさを測る。
///
/// キャラクターの面は `default_surfaces` の候補の並びからシェルに在る最初の面で測り、合成に
/// 失敗したらスコープ 0 の既定の面の大きさで代える（起動と同じ）。合成シェルではスコープ 0 も測れなければ、
/// 開いているスコープ `open_scopes` のうち測れる最も小さい番号、それも無ければ決まった大きさにする。
/// バルーンは面 0 で測る。
/// 倍率を掛ける前の元の大きさを返す（倍率は窓を作る時に席の今の値で掛ける）。スコープ 2 以降の失敗は
/// 記録せずに `Err` を返す（記録は呼び手が 1 件残す）。
pub fn measure_scope_in_tables(
    scope: usize,
    shell: (&EmoWorld, &AtlasTable),
    balloon: (&EmoWorld, &AtlasTable),
    default_surfaces: &DefaultSurfaces,
    open_scopes: &[usize],
) -> Result<ScopeInput, PlacementError> {
    let (shell_world, shell_atlas) = shell;
    let mut composer = Composer::new();
    let char_size = if shell_world.lenders().is_composite() {
        composite_char_size(&mut composer, shell, default_surfaces, scope, open_scopes)
    } else {
        let surface_id = initial_surface_of(shell, default_surfaces, scope);
        match compose_size(&mut composer, shell_world, shell_atlas, surface_id) {
            Ok(size) => size,
            Err(reason) => {
                warn!(
                    scope,
                    surface_id,
                    reason = %reason,
                    "measure: スコープの採寸合成に失敗（scope0 の寸法で代替）"
                );
                let scope0_id = initial_surface_of(shell, default_surfaces, 0);
                compose_size(&mut composer, shell_world, shell_atlas, scope0_id)
                    .map_err(|reason| PlacementError::Measure { scope, reason })?
            }
        }
    };
    let balloon_size = compose_size(&mut composer, balloon.0, balloon.1, 0).map_err(|reason| {
        PlacementError::Measure {
            scope,
            reason: format!("{}{reason}", SizeKind::Balloon.reason_prefix()),
        }
    })?;
    Ok(ScopeInput {
        scope,
        char_size,
        balloon_size,
    })
}

/// スコープに最初に出す面の候補の並び（前から試す・測りと表示と戻り先が同じ並びを使う）。
/// 合成シェルでは大きさがあり上限を越えない候補だけ、合成シェルでなければ [`DefaultSurfaces::candidates`] と等しい。
pub fn first_surfaces(
    scope: usize,
    world: &EmoWorld,
    default_surfaces: &DefaultSurfaces,
) -> Vec<u32> {
    let mut candidates = default_surfaces.candidates_in(scope, world.surface_keys());
    if world.lenders().is_composite() {
        // 組んで確かめると、組めない候補の `error!` がスコープごと・測りごとに出るので、外形だけで決める。
        candidates.retain(|&id| {
            let extent = world.extent(id);
            extent.w > 0 && extent.h > 0 && !extent.exceeds_limit()
        });
    }
    candidates
}

/// 候補の並びのうちシェルに在る最初の面。どれも無ければ組み込みの面で合成し、
/// 失敗の扱い（本体側は Err・相方側は本体側の大きさ）へ委ねる。
fn initial_surface_of(
    shell: (&EmoWorld, &AtlasTable),
    default_surfaces: &DefaultSurfaces,
    scope: usize,
) -> u32 {
    let world = shell.0;
    let exists = |id| world.surface(id).is_some();
    let id = first_existing(&first_surfaces(scope, world, default_surfaces), exists)
        .unwrap_or(builtin_default_surface(scope));
    // どの候補も無いときは記録せず、合成の失敗の扱いへ委ねる。
    if exists(id) {
        warn_if_default_missing(world, default_surfaces, scope, id);
    }
    id
}

/// 候補の並びの先頭がシェルに無く、後ろの候補 `used` で測るときに `warn!` を 1 件残す。
fn warn_if_default_missing(
    world: &EmoWorld,
    default_surfaces: &DefaultSurfaces,
    scope: usize,
    used: u32,
) {
    let candidates = default_surfaces.candidates_in(scope, world.surface_keys());
    if candidates
        .first()
        .is_some_and(|&id| world.surface(id).is_none())
    {
        warn!(
            event = "default_surface_missing",
            scope,
            missing = default_surfaces.surface(scope),
            to = used,
            "default_surface_missing: descript の既定の面がシェルに無い——組み込みの面で測る"
        );
    }
}

/// 合成シェルのどのスコープも測れないときの大きさ。
const EMPTY_COMPOSITE_SIZE: SizePx = SizePx { w: 200, h: 200 };

/// 合成シェルの `scope` に最初に出す面の大きさ。出せる面が無ければ `None`。
fn own_composite_size(
    composer: &mut Composer,
    shell: (&EmoWorld, &AtlasTable),
    default_surfaces: &DefaultSurfaces,
    scope: usize,
) -> Option<SizePx> {
    let (id, size) = first_composite_size(composer, shell, default_surfaces, scope)?;
    warn_if_default_missing(shell.0, default_surfaces, scope, id);
    Some(size)
}

fn first_composite_size(
    composer: &mut Composer,
    shell: (&EmoWorld, &AtlasTable),
    default_surfaces: &DefaultSurfaces,
    scope: usize,
) -> Option<(u32, SizePx)> {
    let id = *first_surfaces(scope, shell.0, default_surfaces).first()?;
    let size = compose_size(composer, shell.0, shell.1, id).ok()?;
    Some((id, size))
}

/// 合成シェルの 1 スコープの窓の大きさ。相手が欠けて測れなくても窓は作る。
///
/// そのスコープの候補のうち測れる最初の面 → スコープ 0 → `others` のうち測れる最も小さい番号のスコープ →
/// [`EMPTY_COMPOSITE_SIZE`]。測れる面が無いことの記録は表示の読みが出すので、ここで残すのは
/// `scope` の既定の面が無く組み込みの面で測ったこと（[`warn_if_default_missing`]）だけ。
fn composite_char_size(
    composer: &mut Composer,
    shell: (&EmoWorld, &AtlasTable),
    default_surfaces: &DefaultSurfaces,
    scope: usize,
    others: &[usize],
) -> SizePx {
    if let Some(size) = own_composite_size(composer, shell, default_surfaces, scope) {
        return size;
    }
    let others: BTreeSet<usize> = others.iter().copied().collect();
    std::iter::once(0)
        .chain(others)
        .find_map(|scope| first_composite_size(composer, shell, default_surfaces, scope))
        .map_or(EMPTY_COMPOSITE_SIZE, |(_, size)| size)
}

/// native 採寸（k 非適用の原寸・[`measure_scope_sizes`] の第 1 段）。
///
/// 1 本の per-scope ループが、当該スコープのキャラ surface と当該スコープが解決した
/// バルーン面 0 の双方を採寸して [`ScopeInput`] を組む。
/// 失敗規約・代替規約は [`measure_scope_sizes`] のドキュメントに同じ。
fn measure_native_scope_sizes(
    shell: &ShellSource<'_>,
    balloon_root: &Path,
    scope_ids: &[usize],
    default_surfaces: &DefaultSurfaces,
) -> Result<Vec<ScopeInput>, PlacementError> {
    // COM 初期化済みスレッド前提。
    let decoder = WicDecoderArm::new().map_err(|e| {
        error!(error = ?e, "measure: WicDecoderArm 生成に失敗（COM 未初期化？）");
        PlacementError::Measure {
            scope: 0,
            reason: format!("WicDecoderArm 生成失敗: {e}"),
        }
    })?;
    measure_with_reader(&decoder, shell, balloon_root, scope_ids, default_surfaces)
}

/// 受けた読み手を採寸の読み手（動く絵を 1 枚目だけで読む）で包んで測る。
///
/// 数える読み手を差し込む口。戻り値は [`measure_baked`] に包まない読み手を渡したときと等しい。
fn measure_with_reader(
    reader: &impl ElementDecoder,
    shell: &ShellSource<'_>,
    balloon_root: &Path,
    scope_ids: &[usize],
    default_surfaces: &DefaultSurfaces,
) -> Result<Vec<ScopeInput>, PlacementError> {
    let decoder = first_frame::FirstFrameDecoder::new(reader);
    measure_baked(&decoder, shell, balloon_root, scope_ids, default_surfaces)
}

/// 受けた読み手で焼いて scope ごとの原寸を測る（native 採寸の本体）。
///
/// 読み込みは記録を出さない入口で行う。採寸自身の記録は残す。
fn measure_baked(
    decoder: &impl ElementDecoder,
    shell: &ShellSource<'_>,
    balloon_root: &Path,
    scope_ids: &[usize],
    default_surfaces: &DefaultSurfaces,
) -> Result<Vec<ScopeInput>, PlacementError> {
    let (shell_world, shell_atlas) = build_shell_assets(shell, decoder)?;
    let mut composer = Composer::new();
    let shell = (&shell_world, &shell_atlas);
    let initial_surface = |scope: usize| initial_surface_of(shell, default_surfaces, scope);

    // 合成シェルは代わりの大きさも `composite_char_size` が決めるので、基準を持たない。
    let scope0_size = if shell_world.lenders().is_composite() {
        None
    } else {
        // 基準採寸。失敗は代替根拠が無いので hard Err。
        let scope0_id = initial_surface(0);
        let size = compose_size(&mut composer, &shell_world, &shell_atlas, scope0_id);
        Some(size.map_err(|reason| {
            error!(surface_id = scope0_id, reason = %reason, "measure: scope0 の採寸合成に失敗");
            PlacementError::Measure { scope: 0, reason }
        })?)
    };

    // バルーンの基層の宣言は 1 回だけ読む（記録は出さない）。
    let balloon_declarations = load_balloon_declarations_quiet(balloon_root);
    let mut measured = Vec::with_capacity(scope_ids.len());
    for &scope in scope_ids {
        let char_size = match scope0_size {
            None => composite_char_size(&mut composer, shell, default_surfaces, scope, scope_ids),
            Some(scope0_size) if scope == 0 => scope0_size,
            Some(scope0_size) => {
                let surface_id = initial_surface(scope);
                match compose_size(&mut composer, &shell_world, &shell_atlas, surface_id) {
                    Ok(size) => size,
                    Err(reason) => {
                        // 窓自体は生やすので scope0 寸法で代替する。
                        warn!(
                            scope,
                            surface_id,
                            reason = %reason,
                            "measure: スコープの採寸合成に失敗（scope0 の寸法で代替）"
                        );
                        scope0_size
                    }
                }
            }
        };
        // バルーンは当該 scope が解決した系列の面 0（全 scope 共通の 1 回へ畳まない）。
        // 失敗は代替根拠が無く、帰属は実 scope 番号（外せるかは `keep_measured` が決める）。
        let balloon_size = match measure_balloon_surface0(
            balloon_root,
            decoder,
            &mut composer,
            scope,
            balloon_declarations,
        ) {
            Err(e) if logs_own_failure(scope) => return Err(e),
            measured_size => measured_size,
        };
        measured.push(balloon_size.map(|balloon_size| ScopeInput {
            scope,
            char_size,
            balloon_size,
        }));
    }

    keep_measured(measured)
}

/// k 適用（[`measure_scope_sizes`] の第 2 段・per-scope 写像）。
///
/// native 採寸で得た各 [`ScopeInput`] を 1 件ずつ [`scale_scope_input`] へ通す。
/// バルーン寸の供給点はループ内の `input.balloon_size` で、その値は
/// [`measure_native_scope_sizes`] が scope ごとに解決した面 0 の実寸なので scope 別に異なる
/// （emo2 実 fixture では scope0=400×224・scope1=288×203）。ループ外へ「バルーンは全スコープ
/// 共通だから 1 回だけ計算する」形へ畳むと、相方側の寸が本体側の寸で上書きされる。
///
/// 純関数（I/O・COM 非依存）なので GPU/WIC 無しの単体テストで全分岐を網羅できる。
#[cfg(test)]
fn apply_scaling(
    natives: Vec<ScopeInput>,
    scaling: &MeasureScaling,
) -> Result<Vec<ScopeInput>, PlacementError> {
    natives
        .into_iter()
        .map(|input| scale_scope_input(input, scaling))
        .collect()
}

/// 1 スコープぶんの k 適用（char=`scaling.shell`・balloon=`scaling.balloon`）。
///
/// 2 軸は独立で、一方の k が他方へ漏れない（shell/balloon の author_dpi は
/// 別々に宣言され得る）。`scope` は入力の転記。
pub(crate) fn scale_scope_input(
    input: ScopeInput,
    scaling: &MeasureScaling,
) -> Result<ScopeInput, PlacementError> {
    Ok(ScopeInput {
        scope: input.scope,
        char_size: scale_size_px(input.char_size, scaling.shell, input.scope, SizeKind::Char)?,
        balloon_size: scale_size_px(
            input.balloon_size,
            scaling.balloon,
            input.scope,
            SizeKind::Balloon,
        )?,
    })
}

/// 物理 px 寸法の k 倍（丸めは [`ScaleRatio::scaled_extent`] 単一権威）。
///
/// 自前の丸め・`as f32` 乗算は行わない（消費点ごとの個別丸めが見切れ／隙間を生む）。
///
/// # 失敗（silent wrap しない）
///
/// - k 適用前の寸法が負値（u32 表現不能）
/// - k 倍後の寸法が物理 px 通貨 i32 を超過（`scale_len` は `u32::MAX` へ飽和するのみで
///   i32 域検査は呼び手＝本関数の責務）
///
/// いずれも `error!` のうえ [`PlacementError::Measure`] を返す。
/// バルーン起因は reason へ `balloon:` 接頭辞を冠し、`scope` は当該スコープ番号を
/// 載せる（per-scope 写像なので帰属が確定する）。
fn scale_size_px(
    size: SizePx,
    k: ScaleRatio,
    scope: usize,
    kind: SizeKind,
) -> Result<SizePx, PlacementError> {
    let fail = |reason: String| {
        if logs_own_failure(scope) {
            error!(
                scope,
                kind = ?kind,
                k = k.as_f32(),
                reason = %reason,
                "measure: k 適用に失敗（物理 px 通貨へ収まらない）"
            );
        }
        PlacementError::Measure {
            scope,
            reason: format!("{}{reason}", kind.reason_prefix()),
        }
    };

    let (Ok(w), Ok(h)) = (u32::try_from(size.w), u32::try_from(size.h)) else {
        return Err(fail(format!("k 適用前の寸法が負値: {}x{}", size.w, size.h)));
    };
    // round half away from zero・非ゼロは最小 1px。
    let (sw, sh) = k.scaled_extent(w, h);
    let (Ok(w), Ok(h)) = (i32::try_from(sw), i32::try_from(sh)) else {
        return Err(fail(format!(
            "k={} 倍後の寸法が i32 を超過: {sw}x{sh}",
            k.as_f32()
        )));
    };
    Ok(SizePx { w, h })
}

/// 読み込みの対象から採寸用の `(EmoWorld, AtlasTable)` を組む（シェル読み込みの権威を呼ぶだけ）。
///
/// 一覧・`surfaces.txt` と分けたファイルの読取と解析・「番号 → 面の画像」の決定・bake はすべて
/// [`load_shell_target_from`]（ここでは記録を出さない [`LoadMode::Measure`]）が行う。起動時の資産組立（`areka_runtime::assets::build_shell_assets`）も
/// 同じ入口を通るので、採寸した窓寸と実際に合成される枠が食い違わない（列挙の規則が
/// 2 実装に分かれると実機でしか現れない欠陥になる。`measure_balloon_surface0` の説明と同じ理由）。
///
/// 失敗の 3 種（一覧・読取・surface 0 個）はいずれも代替の根拠が無いので
/// [`PlacementError::Measure`]（`scope: 0`）へ畳む。真因のログは権威が `error!` で既に出して
/// いるので、ここでは出し直さない。
fn build_shell_assets(
    shell: &ShellSource<'_>,
    decoder: &impl ElementDecoder,
) -> Result<(EmoWorld, AtlasTable), PlacementError> {
    let mut target =
        load_shell_target_from(shell, decoder, LoadMode::Measure).map_err(|reason| {
            PlacementError::Measure {
                scope: 0,
                reason: reason.to_string(),
            }
        })?;
    let atlas = target.atlas().clone();
    Ok((target.take_world(), atlas))
}

/// 当該 scope が解決したバルーン系列の面 0 を採寸する。
///
/// # ファイル選択は権威の消費のみ
///
/// どのファイルが当該 scope の面 0 かは系列解決権威
/// [`resolve_balloon_faces`]（`areka-emo-present`）だけが決める。採寸側は接頭辞連鎖も
/// ディレクトリ走査も固定名も持たない。列挙規則が
/// 独立 2 実装へ分かれると「採寸した窓寸 ≠ 実際に合成された枠」という実機でしか現れない
/// 欠陥になる。合成も権威の
/// [`build_balloon_target_from_faces_quiet`]（記録を出さない兄弟の入口）をそのまま用い、
/// synthetic surfaces.txt の書式まで含めて実装を 1 本に保つ（起動時資産構築と採寸が同じ絵を見る保証）。
///
/// 採寸に要るのは面 0 のみなので、権威が返した採用面列から面 0 だけを構築へ渡す
/// （他の面を bake しない）。面 0 の必在は権威側の単一施行点が保証するのでここでは
/// 再判定しない。面 0 を欠く入力では `resolve_balloon_faces` が既に `error!`＋`Err` を
/// 返しており、万一の空列も構築側のガードが受け止める。
///
/// # 失敗
///
/// `error!`＋[`PlacementError::Measure`]（`reason` に `balloon:` 接頭辞）。scope ループ内から
/// 呼ばれるため、帰属は実 scope 番号。
///
/// placement 層の scope 通貨は `usize`（[`ScopeInput::scope`]・[`PlacementError::Measure`]）。
/// 境界変換を呼び手へ散らさないため本関数が `usize` を受け、権威呼び出しの直前で 1 度だけ u32 へ変換する。
fn measure_balloon_surface0(
    balloon_root: &Path,
    decoder: &impl ElementDecoder,
    composer: &mut Composer,
    scope: usize,
    declarations: BalloonDeclarations,
) -> Result<SizePx, PlacementError> {
    let balloon_err = |reason: String| {
        if logs_own_failure(scope) {
            error!(
                balloon_root = %balloon_root.display(),
                scope,
                reason = %reason,
                "measure: scope のバルーン面 0 の採寸に失敗"
            );
        }
        PlacementError::Measure {
            scope,
            reason: format!("{}{reason}", SizeKind::Balloon.reason_prefix()),
        }
    };

    // 権威の scope 通貨は u32（`areka-emo-present`）。表現できない scope は無言で
    // 切り詰めず失敗として報告する（別 scope の系列を採ってしまわないように）。
    let scope_key = u32::try_from(scope)
        .map_err(|_| balloon_err(format!("scope 番号が u32 に収まらない: {scope}")))?;

    let faces = resolve_balloon_faces_quiet(balloon_root, scope_key)
        .map_err(|e| balloon_err(format!("系列解決に失敗: {e}")))?;
    let face0: Vec<ResolvedFace> = faces.into_iter().filter(|f| f.surface_id == 0).collect();

    let (world, atlas) = build_balloon_target_from_faces_quiet(
        balloon_root,
        decoder,
        &face0,
        declarations,
        areka_emo_compose::ComposeMode::U8,
    )
    .map_err(|e| balloon_err(format!("面 0 の採寸資産の構築に失敗: {e}")))?;

    compose_size(composer, &world, &atlas, 0).map_err(balloon_err)
}

/// `surface_id` を bind なし（`BindSet::default()`）で計画し、その外形を原寸（物理 px）で返す。
///
/// 失敗（surface 不在・空合成・0 寸・i32 変換不能）は理由文字列で返し、
/// warn/error への昇格と scope 帰属は呼び手が決める。
fn compose_size(
    composer: &mut Composer,
    world: &EmoWorld,
    atlas: &AtlasTable,
    surface_id: u32,
) -> Result<SizePx, String> {
    // 静的採寸経路なので SERIKO ループは駆動せず、空 pattern（`PatternState::default()`）で合成する。
    let plan = composer
        .plan(
            world,
            atlas,
            surface_id,
            &BindSet::default(),
            &PatternState::default(),
        )
        .map_err(|e| format!("surface {surface_id} の合成失敗: {e}"))?;
    let (w, h) = (plan.extent.w, plan.extent.h);
    if w == 0 || h == 0 {
        return Err(format!("surface {surface_id} の合成外形が 0 寸: {w}x{h}"));
    }
    // 物理 px は i32 通貨（resolver 契約）。表現不能な巨寸は採寸失敗として報告する。
    let (Ok(w), Ok(h)) = (i32::try_from(w), i32::try_from(h)) else {
        return Err(format!(
            "surface {surface_id} の合成外形が i32 を超過: {w}x{h}"
        ));
    };
    Ok(SizePx { w, h })
}

#[cfg(test)]
#[path = "measure_tests.rs"]
mod tests;

/// `areka-runtime` のテストが呼ぶ私有の関数への口（`test-support` のときだけ）。
#[cfg(feature = "test-support")]
#[path = "measure_test_support.rs"]
pub mod test_support;

// 採寸と表示の外形の一致（検体 2 体）と、読み込みの複製が戻っていないことの本文走査。
#[cfg(test)]
#[path = "measure_template_tests.rs"]
mod template_tests;

// 測りが descript の既定の面で合成することの 3 通り。
#[cfg(test)]
#[path = "measure_default_surface_tests.rs"]
mod default_surface_tests;

// スコープ 2 以降の採寸の失敗をそのスコープに閉じることと、組んだ面の表からの 1 スコープの測り。
#[cfg(test)]
#[path = "measure_scope_exclude_tests.rs"]
mod scope_exclude_tests;

// 合成シェルの測り（借りた面・欠けたときの大きさ・記録）と、合成シェルでないシェルが変わらないこと。
#[cfg(test)]
#[path = "measure_composite_tests.rs"]
mod composite_tests;

// 採寸の読み手 FirstFrameDecoder の檻。
#[cfg(test)]
#[path = "measure_first_frame_tests.rs"]
mod first_frame_tests;
