//! ゴーストの説明書。
//!
//! 説明書を開く要求、開くファイルの決め方（ゴースト descript の `readme` キー）、
//! World への結線と要求の取り出しを置く。開く系の要求も
//! 同じ取り出しを通り、説明書も含めて開く処理の 1 か所（[`opener::submit_for_talk`]・[`opener::submit`]）へ渡す。
//! メニューにも入力配線にも依存しない葉の module である。
//!
//! 開くファイルは決めて渡すだけで、中身も `readme.charset` も読まない。

use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;

use areka_input::input_slot::InputSlot;
use areka_parsers::package::{README_NAMES, is_markdown_name, readme_candidates};
use areka_placement::seat::{
    GhostSeatId, GhostSeatMap, in_seat_map, put_in_seat_map, seat_ghost_name, take_from_seat_map,
};
use areka_runtime::script_impact::ImpactStamp;
use areka_talk::TalkRunner;
use bevy_ecs::schedule::{IntoScheduleConfigs, Schedules};
use bevy_ecs::world::World;
use wintf::ecs::Input;
use wintf::ecs::pointer::dispatch_pointer_events;

/// 台本の受け口から届く要求。
// 要求は台本のタグ 1 つにつき 1 つで、溜まらない。箱に入れても得が無い。
#[allow(clippy::large_enum_variant)]
pub enum ReadmeRequest {
    /// 引数なしの `\![open,readme]`。
    ///
    /// 中身を持たないのは、開くファイルが要求ごとではなく起動時に決まるからである
    /// （引数付きの `\![open,readme,種類,名前]` は送出側が警告して捨てる）。
    Readme,
    /// 開く系の行き先と、そのトークの実行するゴースト。
    Open {
        dest: destination::Destination,
        runner: TalkRunner,
        impact: Option<ImpactStamp>,
    },
    /// 台本の `\![open,configurationdialog,ID]`（ID は第 2 引数・無ければ `None`）。
    Settings { id: Option<String> },
}

/// 台本の説明書の要求の綴り（記録の `tag`）。
const SCRIPT_README_TAG: &str = "\\![open,readme]";
/// メニューの「説明書」の印（記録の `tag`）。
pub const MENU_TAG: &str = "menu:readme";
/// 説明書の窓のリンクの印（記録の `tag`）。
const LINK_TAG: &str = "readme:link";

/// 説明書のファイルの候補を決める。
///
/// ゴースト定義の `readme` キーの値、続けて既定名の順（`readme_candidates`）を、ゴーストのフォルダの根
/// （起動引数で渡した根）の直下で解決する。実在するかはここでは見ない（[`existing_path`]）。
pub(crate) fn resolve_path(ghost_root: &Path, key: Option<&str>) -> Vec<PathBuf> {
    readme_candidates(key)
        .into_iter()
        .map(|name| ghost_root.join(name))
        .collect()
}

/// 説明書の持ち物（席の表 `GhostSeatMap` に席ごとに置く・UI スレッド所有）。
///
/// `missing_logged` を [`Cell`] にしているのは、メニューの供給関数が `&World` しか持たない
/// まま [`is_available`] を呼ぶためである（共有借用のまま初回の記録を覚える）。
pub struct ReadmeWiring {
    /// 起動時に決めた説明書のファイルの候補（[`resolve_path`] の結果・最初に在るものを使う）。
    candidates: Vec<PathBuf>,
    /// 台本からの要求の受信端（送出端は `ReadmeCueSink` が持つ）。
    rx: Receiver<ReadmeRequest>,
    /// 「ファイルが無い」を 1 度でも記録したか（初回だけ記録するため）。
    missing_logged: Cell<bool>,
}

/// 起動は席を据えるより先に走るので、説明書の持ち物は席を据えるまでここで預かる。
struct PendingReadme(ReadmeWiring);

/// 説明書の持ち物を作って預ける（席を据えるとき [`bind_pending_readme`] がその席の表へ移す・取り出しの登録は [`register_readme_drain`]）。
///
/// 呼び手は `runtime_boot::install_lines`（実行系の成立の後）。
pub fn wire_readme(world: &mut World, candidates: Vec<PathBuf>, rx: Receiver<ReadmeRequest>) {
    world.insert_non_send(PendingReadme(ReadmeWiring {
        candidates,
        rx,
        missing_logged: Cell::new(false),
    }));
}

/// 預かった説明書の持ち物をその席の表へ移す（ほかの席の持ち物には触らない）。
pub fn bind_pending_readme(world: &mut World, seat: GhostSeatId) {
    let Some(PendingReadme(wiring)) = world.remove_non_send::<PendingReadme>() else {
        return;
    };
    // 古い要求は新しい受信端へ移せない（送出端は古い台本の受け口だけが持つ）ので、捨てた数を残す。
    if let Some(old) = take_from_seat_map::<ReadmeWiring>(world, seat) {
        let requests = old.rx.try_iter().count();
        if requests > 0 {
            tracing::warn!(
                event = "readme_requests_dropped",
                seat = %seat,
                ghost = seat_ghost_name(world, seat),
                requests,
                "据え直す席の説明書の受信端に汲んでいない要求が残っていたので捨てました"
            );
        }
    }
    put_in_seat_map(world, seat, wiring);
}

/// 説明書の置き場だけを動作中に差し替える（descript の読み直し）。不在の記録は新しい置き場で数え直す。
///
/// 持ち物を作り直さないのは、受信端の送出端が走っている dispatcher の中にあり作り直せないため。
pub(crate) fn set_path(world: &mut World, seat: GhostSeatId, candidates: Vec<PathBuf>) {
    let Some(wiring) = areka_placement::seat::in_seat_map_mut::<ReadmeWiring>(world, seat) else {
        tracing::warn!(
            event = "readme_set_path_no_wiring",
            seat = %seat,
            ?candidates,
            "[readme] ReadmeWiring absent: the readme path is not replaced"
        );
        return;
    };
    wiring.candidates = candidates;
    wiring.missing_logged.set(false);
}

/// 要求の取り出しを入力の段へ登録し、開く専用のスレッドの持ち物（[`opener::Opener`]）が
/// 無ければ 1 度だけ起こして入れる（説明書の持ち物は置かない）。
///
/// 起こせなければ `error!` を残し、以後は入口（[`opener::submit_for_talk`]・[`opener::submit`]）が要求ごとに `error!` を残す。
///
/// 並びは `dispatch_pointer_events` の後——同じ tick のうちに届いた要求をその tick で
/// 処理する（`crates/areka-input/src/choice_drain.rs` の `register_choice_drain` と同型）。
///
/// 呼び手は `ghost_session::register_systems`（プロセスに 1 回）。
pub(crate) fn register_readme_drain(world: &mut World) {
    world.resource_mut::<Schedules>().add_systems(
        Input,
        drain_readme_requests
            .after(dispatch_pointer_events)
            .after(InputSlot::AfterBalloonLeave)
            .after(crate::ghost_switch::drain_change_requests),
    );
    if world.contains_resource::<opener::Opener>() {
        return;
    }
    match opener::Opener::spawn() {
        Ok(opener) => world.insert_resource(opener),
        Err(error) => tracing::error!(
            event = "open_external_spawn_failed",
            %error,
            "[readme] could not start the open-external thread: open requests will be dropped"
        ),
    }
}

impl ReadmeWiring {
    /// 起動時に決めた説明書のファイルの最初の候補（テスト専用の読み口）。
    #[cfg(any(test, feature = "test-support"))]
    pub fn path(&self) -> &Path {
        &self.candidates[0]
    }

    /// 候補のうち最初に実在するもの。
    fn existing(&self) -> Option<&PathBuf> {
        self.candidates.iter().find(|path| path.is_file())
    }

    /// 関連付けの道で渡すファイル。既定の名前は Markdown でないものを先に見る（`.md` に関連付けの無いパソコンがあるため）。
    ///
    /// 2 つ目は、在るはずのキーのファイルが無くて既定の名前から選んだときの、キーに書かれた値。
    fn existing_for_association(&self) -> Option<(&PathBuf, Option<&Path>)> {
        // 候補は [`resolve_path`] の並び＝キーの値（在れば 1 つ）の後に既定の名前。
        let (key, defaults) = self
            .candidates
            .split_at(self.candidates.len().saturating_sub(README_NAMES.len()));
        if let Some(path) = key.iter().find(|path| path.is_file()) {
            return Some((path, None));
        }
        let mut defaults: Vec<&PathBuf> = defaults.iter().collect();
        defaults.sort_by_key(|path| is_markdown_name(&path.to_string_lossy()));
        let chosen = defaults.into_iter().find(|path| path.is_file())?;
        let written = key.first().map(|path| {
            chosen
                .parent()
                .and_then(|root| path.strip_prefix(root).ok())
                .unwrap_or(path)
        });
        Some((chosen, written))
    }
}

/// 説明書のファイル（候補のうち最初に実在するもの）。持ち物が無い・どれも無いときは None。
pub fn existing_path(world: &World, seat: GhostSeatId) -> Option<PathBuf> {
    in_seat_map::<ReadmeWiring>(world, seat)?
        .existing()
        .cloned()
}

/// 説明書のファイルがあるか。
///
/// 無いときは「説明書」を灰色で出すための `false` を返し、**初めて無いと分かったときだけ**
/// `debug!` で記録する（メニューの写しを取るたびの照会で記録が溢れない）。置き場を替えると記録は数え直す。持ち物が無いときも `false`。
pub fn is_available(world: &World, seat: GhostSeatId) -> bool {
    let Some(wiring) = in_seat_map::<ReadmeWiring>(world, seat) else {
        tracing::trace!(
            event = "readme_available_no_wiring",
            seat = %seat,
            "[readme] ReadmeWiring absent: the readme item stays disabled"
        );
        return false;
    };
    if wiring.existing().is_some() {
        return true;
    }
    // 直前の値が false のときだけ記録する（`replace` は古い値を返す）。
    if !wiring.missing_logged.replace(true) {
        tracing::debug!(
            event = "readme_missing",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            candidates = ?wiring.candidates,
            "[readme] readme file not found: the menu item stays disabled"
        );
    }
    false
}

/// 決めたファイルを開く処理の 1 か所へ渡す。
///
/// メニューの「説明書」（`tag`＝[`MENU_TAG`]）と台本の `\![open,readme]`（台本の綴り）の両方が
/// ここへ届く。OS は直接呼ばず、絶対パスにした行き先を [`opener::submit`] へ渡す。開けなかった
/// 失敗は開く専用のスレッドが記録するので、ゴーストの動作はそのまま続ける。
///
/// 説明書のファイルが無ければ渡さず、要求 1 件につき 1 行を `warn!` で記録して戻る。
/// [`is_available`] は呼ばない——メニュー側の初回だけの `debug!` を奪うため。
pub fn open_from_world(world: &World, seat: GhostSeatId, tag: &str) {
    let Some(wiring) = in_seat_map::<ReadmeWiring>(world, seat) else {
        tracing::warn!(
            event = "readme_open_no_wiring",
            seat = %seat,
            "[readme] ReadmeWiring absent: nothing to open"
        );
        return;
    };
    let Some((existing, missing_key)) = wiring.existing_for_association() else {
        tracing::warn!(
            event = "readme_open_skipped_missing",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            candidates = ?wiring.candidates,
            "[readme] readme file not found: nothing to open, the ghost keeps running"
        );
        return;
    };
    if let Some(written) = missing_key {
        tracing::warn!(
            event = "readme_key_missing",
            seat = %seat,
            written = %written.display(),
            chosen = %existing.file_name().unwrap_or_default().display(),
            "[readme] the file named by the descript readme key is missing: a default name is used"
        );
    }
    // ghost/master 基準の解決に吸われないよう絶対パスにして渡す。
    let path = std::path::absolute(existing).unwrap_or_else(|_| existing.clone());
    let written = path.to_string_lossy().into_owned();
    opener::submit(
        world,
        seat,
        destination::Destination {
            target: destination::Target::Path(written.clone()),
            written,
            tag: tag.to_owned(),
        },
    );
}

/// 説明書のリンクとして開いてよい行き先か（`http://`・`https://`・`mailto:`）。
pub fn is_openable_link(url: &str) -> bool {
    destination::classify_link(url).is_some()
}

/// 説明書のリンクを開く処理へ渡す。開いてよい行き先でなければ記録だけ残す。
pub fn open_link(world: &World, url: &str, runner: TalkRunner) {
    let Some(target) = destination::classify_link(url) else {
        tracing::error!(
            target: crate::log_history::TARGET_ERROR,
            ghost = %runner.name,
            event = "readme_link_refused",
            destination = %url,
            "[readme] refused to open a readme link: not http, https or mailto"
        );
        return;
    };
    opener::submit_for_talk(
        world,
        destination::Destination {
            target,
            written: url.to_owned(),
            tag: LINK_TAG.to_owned(),
        },
        runner,
        None,
    );
}

/// 溜まっている要求を、席を起きた順・席の中は届いた順に全件取り出す（開く処理は呼び手が行う）。
///
/// 受け口を空にするのを 1 か所に閉じ、「全件取り出して 1 件も残さない」を OS に触れずに
/// 確かめられるようにする（渡す処理そのものは [`drain_readme_requests`] 側）。
fn take_pending(world: &World) -> Vec<(GhostSeatId, ReadmeRequest)> {
    let Some(map) = world.get_non_send::<GhostSeatMap<ReadmeWiring>>() else {
        tracing::trace!(
            event = "readme_drain_no_wiring",
            "[readme] ReadmeWiring absent: the drain degrades to a no-op"
        );
        return Vec::new();
    };
    map.iter()
        .flat_map(|(seat, wiring)| wiring.rx.try_iter().map(move |request| (seat, request)))
        .collect()
}

/// 溜まった要求を届いた順に全件取り出し、開く処理へ渡す（Input スケジュールの system）。
///
/// 説明書は台本の綴りで本体の口 `open_readme` へ、開く系は入口 [`opener::submit_for_talk`] へ。
pub(crate) fn drain_readme_requests(world: &mut World) {
    for (seat, request) in take_pending(world) {
        match request {
            ReadmeRequest::Readme => (crate::body_systems::BodySystems::of(world).open_readme)(
                world,
                seat,
                SCRIPT_README_TAG,
            ),
            ReadmeRequest::Open {
                dest,
                runner,
                impact,
            } => opener::submit_for_talk(world, dest, runner, impact),
            ReadmeRequest::Settings { id } => (crate::body_systems::BodySystems::of(world)
                .open_settings)(
                world, seat, id.as_deref()
            ),
        }
    }
}

pub mod os_port;

// 行き先の規則。台本の受け口と台本からの取り出しが同じ関数を呼ぶ。
pub(crate) mod destination;

mod opener;
pub use opener::runner_of;

/// `\![open,…]` の受け口。
pub mod readme_cue;

#[cfg(test)]
mod opener_test_support;

// クレートの中のほかのテストにだけ見せる（本番の見え方は変えない）。
#[cfg(test)]
pub(crate) use opener::{OpenJob, Opener, serve};
#[cfg(test)]
pub(crate) use opener_test_support::{
    FakeOs, build_ghost_root, dest_of, open_context, write_descript,
};

#[cfg(test)]
#[path = "readme_tests.rs"]
pub(crate) mod readme_tests;

#[cfg(test)]
#[path = "readme_seat_pair_tests.rs"]
mod seat_pair_tests;
