//! `AnimationTable`: SERIKO ループアニメ定義の boot 時不変スナップショット表（構築層）。
//!
//! 表示 surface id → 駆動対象アニメ（interval トリガ＋コマ列）を O(log n) で引ける boot 時不変表。
//! [`EmoWorld`]（fold 済み＝append/ターゲット展開済み）から read-only スナップショットを一度きり
//! 構築し、UI スレッドの World を実行時に参照しない（値渡し・`Send`）。
//!
//! # 採録規則
//!
//! `Interval::Random{k}`／`BindRandom{k}` と、`always` の単独（小文字の完全一致）を
//! 採録する（[`LoopTrigger`] の前 3 種）。加えて
//! `Interval::Other(語彙)` のうち **`sometimes`・`rarely` の 2 語は採録する**: `sometimes` は
//! `random,2`・`rarely` は `random,4` と同じ引き金へ読み替え、以降の手順（`k == 0` の検査・コマの
//! 整列・空の検査）へそのまま流す（小文字の完全一致）。読み替えたときは元の語（`vocab`）と読み替え先の
//! `k` を `debug!` に残す。純 `Interval::Bind`（静的着せ替え）と `Other("never")` は呼ばれるだけ
//! （[`LoopTrigger::CallOnly`]）として載せる。**それ以外の**
//! `Other` の語彙・`#[non_exhaustive]` の将来 variant は**採録せず `debug!` で記録**する。非採録の `Other` は
//! **元語彙文字列込み**で記録するため、「`yen-e` と書いたのに動かない」が診断可能になる。
//! `\i[N]`・動的 bind・talk cue は構造的に interval アニメではないため、この採録フィルタが自然に
//! 除外する。
//!
//! # `runonce`・`periodic,数値`・`talk,数値`
//!
//! 読み手が型へ写した 3 語（`Interval::Runonce`／`Periodic{secs}`／`Talk{n}`）は [`LoopTrigger`] の
//! `Runonce`・`Periodic`・`Talk` として採り、採ったときに面の番号・animation の番号・語・数値を `debug!` に 1 回残す。
//! 読み手が数値を読めなかった `talk`／`periodic`（`Other` の先頭の語がその 2 語）は採らず、元の綴りを
//! 添えた `warn!` を 1 回残す。コマ列が空なら下の縮退ガードの `warn!`。大文字混じりは「それ以外の
//! `Other`」のまま `debug!` だけ。
//!
//! # `+` の組み合わせ
//!
//! `Interval::Combined` は、始める語を単独で書いたときと同じ手順で引き金を作り、着せ替えが要るか
//! （[`LoopAnimation::needs_bind`]）と先に 1 回鳴らすか（[`LoopAnimation::once_first`]）の印を付けて採る
//! （採ったことを `debug!` に 1 行）。`bind+random,数値` は専用の引き金 `BindRandom` のままで、印も記録も
//! 足さない。`Interval::RefusedCombination` は元の綴りと理由を添えた `warn!` を 1 回残して採らない
//! （`table_combination.rs`）。
//!
//! # 縮退ガード（構築時 1 回・log-first）
//!
//! - `k == 0`（`1/0` は定義不能）→ 非採録・`warn!`。
//! - コマ列が空のアニメ → 非採録・`warn!`。
//! - 待ち時間の合計が 0 の `always`（止まらない繰り返し）→ 非採録・`warn!`（絵は合成が経過 0 として
//!   描く）。
//!
//! # 動く絵の子
//!
//! 作者のサーフェスの輪の後に、面の表の子の定義（[`EmoWorld::film_sheets`]）1 つにつき `always` を
//! 1 本（animation の番号 0・周期と回数はファイルの値・コマは絵を指す）採る。鍵は
//! [`PartKey::Film`] なので作者のサーフェスの番号とは当たらない。分解しなかった絵
//! （[`EmoWorld::film_skips`]）は 1 件ごとに相対パスと理由を `warn!` で 1 回出す。記録は表を作る
//! ときだけで、刻みごとの記録は無い。着せ替えの中の取り込んだ絵の行の子（[`PartKey::Import`]）も同じ
//! 形の `always` を 1 本ずつ持つ（`table_import.rs`）。
//!
//! # method 解決
//!
//! コマの描画メソッドは構築時に [`ComposeMethod::from_name`] で 1 回だけ解決し、完全語彙の型値として
//! 保持する（`overlay`/`add`/`bind` → [`ComposeMethod::Overlay`]・未知名 → `Unknown`）。実際の駆動は
//! 下流 plan の method ゲート（`is_implemented()`）が選別する。コマ列は pattern index 昇順に整列して
//! 保持する（疎 index 許容・kero の 0/1/3 実例）。8 語（呼び出しの 6 語・`insert`・`move`）のコマは
//! 働きのコマとして記録なしで作る（`table_calls.rs`）。

use std::collections::{BTreeMap, BTreeSet};

use std::num::NonZeroU32;

use dola::TimeSpan;

use areka_emo_compose::{
    ComposeMethod, EmoWorld, FilmId, FilmSheet, FilmSkip, ImportKey, NestTable, PartKey,
};
use areka_parsers::shell::Interval;

pub use crate::pace::{FrameWait, LapLength};
pub use crate::table_calls::FrameAct;

/// 駆動トリガ（採録はこの 7 種のみ）。
///
/// `k` は 1/N 抽選の頻度パラメータ（`k == 0` は構築時ガードで弾かれるため、採録済み値は常に `k >= 1`）。
/// `runonce`・`periodic,数値`・`talk,数値` は抽選しない（乱数を引かない）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoopTrigger {
    /// `interval,random,K`。
    Random {
        /// 頻度パラメータ K（採録済みは `>= 1`）。
        k: u32,
    },
    /// `interval,bind+random,K`。
    BindRandom {
        /// 頻度パラメータ K（採録済みは `>= 1`）。
        k: u32,
    },
    /// `interval,always`・動く絵の子: そのサーフェスである間ずっと繰り返す（抽選しない）。
    Always {
        /// 1 周の長さ（固定は 0 より長い。手書きは待ち時間の合計・子はコマの待ち時間の合計）。
        lap: LapLength,
        /// 合計の回数（`None` は終わりなし。手書きは常に `None`）。
        laps: Option<NonZeroU32>,
    },
    /// `interval,runonce`: 面に切り替わった瞬間に 1 回。
    Runonce,
    /// `interval,periodic,秒`: 面に切り替わった時刻を起点に `period` ごと。
    Periodic {
        /// 周期（書かれた秒そのまま。採録済みは 1 秒以上）。
        period: TimeSpan,
    },
    /// `interval,talk,文字数`: `every` 文字が現れるごと。
    Talk {
        /// 区切りの文字数（採録済みは `>= 1`）。
        every: NonZeroU32,
    },
    /// 純 `interval,bind`・`interval,never`: 抽選も引き金の判定もせず、働きのコマに呼ばれたときだけ
    /// 再生する。
    CallOnly,
}

/// 1 コマ（method は構築時解決済みの完全形）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoopFrame {
    /// コマの参照 surface id。負値センチネルを保持する（`-1` 停止・他負値は非駆動）。
    pub surface_id: i64,
    /// 絵を直接指すコマなら絵の番号（動く絵の子だけ）。作者の pattern定義のコマは `None`。
    pub picture: Option<u32>,
    /// 描画メソッド（完全語彙）。描けるかどうかは下流 method ゲートが選別する。
    pub method: ComposeMethod,
    /// コマの働き（描くコマか働きのコマか）。働きのコマは
    /// 描く面を持たない（`method` は記録なしの `Unknown`・`picture` は `None`）。
    pub act: FrameAct,
    /// 前コマからこのコマへの遅延。
    pub wait: FrameWait,
    /// コマの X オフセット。
    pub x: i64,
    /// コマの Y オフセット。
    pub y: i64,
}

/// 1 本の採録済みループアニメ（interval トリガ＋非空コマ列）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoopAnimation {
    /// animation ID（コマ・時計・合成整列のキー）。
    pub id: u32,
    /// 着せ替えの鍵（着せ替えの集合と比べるのはこちら。借りていないサーフェスでは `id` と同じ）。
    pub gate: u32,
    /// 駆動トリガ（[`LoopTrigger`] の 7 種のどれか）。
    pub trigger: LoopTrigger,
    /// 着せ替えが有効な間だけ動くか（`BindRandom` は引き金が自分で持つので偽）。
    pub needs_bind: bool,
    /// 見え始めに 1 回鳴らしてから `trigger` の決まりで続けるか。
    pub once_first: bool,
    /// 当たり判定に乗っている間だけ動く（hover の語）なら、結び付けた当たり判定の名前（書いたまま）。
    pub hover: Option<Box<str>>,
    /// option の写し（書いていない animation は既定）。
    pub options: crate::table_options::LoopOptions,
    /// pattern index 昇順・非空保証のコマ列（構築時ガード）。
    pub frames: Vec<LoopFrame>,
}

impl LoopAnimation {
    /// 呼ばれずに自分で動きうるか（呼ばれるだけの animation は偽・動く部品の数えに使う）。
    pub(crate) fn moves_by_itself(&self) -> bool {
        self.trigger != LoopTrigger::CallOnly
    }

    /// コマの待ちのどれかが範囲を持つか。
    pub fn has_range(&self) -> bool {
        self.frames.iter().any(|f| !f.wait.is_fixed())
    }

    /// `always` の 1 周の長さ（範囲を持つ周は静止の選びで読む長さ＝待ちの最小の合計・それが 0 なら最大の
    /// 合計＝0 にならない）。範囲を持つ周を再生の選びで数える所は [`crate::pace::Pace::lap_head`] を通る。
    pub(crate) fn lap_period(&self, lap: LapLength) -> TimeSpan {
        match lap {
            LapLength::Fixed(period) => period,
            LapLength::Paced => match total_wait(&self.frames) {
                TimeSpan::ZERO => self
                    .frames
                    .iter()
                    .fold(TimeSpan::ZERO, |sum, f| sum + f.wait.max()),
                shortest => shortest,
            },
        }
    }
}

/// 表示 surface id → 採録済みループアニメ列の boot 時不変表。
///
/// 内部表現は `BTreeMap<u32, Vec<LoopAnimation>>`（キー＝表示 surface id）。実行中に変化しない
/// （ghost 再読込は再構築＝spawn し直し）。`Send`・全アニメ frames 非空・`k >= 1` を事後条件とする。
///
/// 入れ子のために、構築のときに
/// 面の表の [`NestTable`] の写しと「動く部品が在るか」を持つ。seriko は実行中に `EmoWorld` を
/// 見ない（写しだけを引く）。部品で動く animation は [`AnimationTable::animations`] を部品の番号で
/// 引いたものそのまま（一番上に表示したときと同じ列）。
#[derive(Debug, Clone, Default)]
pub struct AnimationTable {
    animations: BTreeMap<u32, Vec<LoopAnimation>>,
    /// 表示 surface id → `animations` の位置を、排他のアニメーションを先に、それぞれ animation id の昇順に
    /// 並べたもの（抽選の固定順）。
    lottery: BTreeMap<u32, Vec<usize>>,
    /// 動く絵の子 → その `always` 1 本。
    films: BTreeMap<FilmId, LoopAnimation>,
    /// 着せ替えの中の取り込んだ絵の行の子 → その `always` 1 本。
    imports: BTreeMap<ImportKey, LoopAnimation>,
    nest: NestTable,
    has_animated_parts: bool,
    /// `always` を 1 本以上採ったか（手書き・子のどちらでも）。
    has_always: bool,
    /// `runonce`・`periodic`・`talk` の判定を通る animation（先の 1 回を含む）を 1 本以上採ったか（一番上でも
    /// 部品でも）。
    has_triggers: bool,
    /// `talk` を 1 本以上採ったか。
    has_talk: bool,
    /// 着せ替えが要る（`needs_bind`）animation を 1 本以上採ったか。
    has_bound: bool,
    /// 純 `bind` の（サーフェスの番号, animation の番号）。引き金は `never` と同じ `CallOnly` なので別に持つ。
    pure_binds: BTreeSet<(u32, u32)>,
    /// 全部の面の当たり判定の名前（hover の語の名前の照合に使う）。
    collision_names: BTreeSet<Box<str>>,
}

/// コマの待ちの最小の合計（固定の列では `always` の 1 周）。
pub(crate) fn total_wait(frames: &[LoopFrame]) -> TimeSpan {
    frames
        .iter()
        .fold(TimeSpan::ZERO, |sum, f| sum + f.wait.min())
}

/// 手書きの `always` の引き金（固定の列は周期がコマの待ちの合計・範囲を持つ列は周ごとに選ぶ）。
/// 待ちの最大の合計が 0 なら止まらない繰り返しになるので採らず `warn!` を出す（絵は合成が経過 0 として描く）。
pub(crate) fn always_trigger(
    surface_id: u32,
    animation_id: u32,
    frames: &[LoopFrame],
) -> Option<LoopTrigger> {
    let ranged = frames.iter().any(|f| !f.wait.is_fixed());
    let longest = frames
        .iter()
        .fold(TimeSpan::ZERO, |sum, f| sum + f.wait.max());
    if longest == TimeSpan::ZERO {
        tracing::warn!(
            surface_id,
            animation_id,
            "seriko table: always の待ち時間の合計が 0 ゆえ非採録（1 周だけ評価した絵のまま）"
        );
        return None;
    }
    let lap = if ranged {
        LapLength::Paced
    } else {
        LapLength::Fixed(longest)
    };
    Some(LoopTrigger::Always { lap, laps: None })
}

/// `talk`／`periodic` の数値が正の整数として読めなかった animation を採らない記録（表を組むときに
/// 1 回・`vocab` は元の綴り）。
fn warn_invalid_number(surface_id: u32, animation_id: u32, vocab: &str) {
    tracing::warn!(
        surface_id,
        animation_id,
        vocab,
        "seriko table: talk/periodic の数値が無効ゆえ非採録"
    );
}

impl AnimationTable {
    /// 空表を返す（scope 資産が空のときの明示的な既定）。
    pub fn empty() -> AnimationTable {
        AnimationTable::default()
    }

    /// [`EmoWorld`] から read-only スナップショットを一度きり構築する。
    ///
    /// 全 surface を昇順に走査し、各 surface の SERIKO animation 群から [`LoopTrigger`] の 7 種を採る
    /// （`random,2`／`random,4` へ読み替える `Other("sometimes")`／`Other("rarely")` を含む）。
    /// 純 `Bind` と `Other("never")` は呼ばれるだけ（`CallOnly`）として載せる。先頭の語が
    /// `talk`・`periodic` の `Other` と、動かさない `+` の組み合わせは `warn!`、それ以外の `Other`・将来 variant は
    /// `debug!` で記録して非採録（`Other` は元語彙込み）。`k == 0`・数値が 0 の `periodic`・`talk`・コマ列空・待ちの合計が
    /// 0 の `always` は `warn!` で記録して非採録。method は [`ComposeMethod::from_name`] で構築時
    /// 1 回解決し、コマ列は pattern index 昇順へ整列する。面種非依存（シェル/バルーン双方に同型適用）。
    pub fn from_world(world: &EmoWorld) -> AnimationTable {
        AnimationTable::from_world_and_films(world, world.film_sheets(), world.film_skips())
    }

    /// [`AnimationTable::from_world`] の中身。子の定義と分解しなかった絵を引数で受ける（seriko は
    /// 読み込みの側に依存しないので、テストは分解の結果と同じ形の値を手で組んで渡す）。
    pub(crate) fn from_world_and_films<'a>(
        world: &EmoWorld,
        sheets: impl Iterator<Item = &'a FilmSheet>,
        skips: &[FilmSkip],
    ) -> AnimationTable {
        let mut table: BTreeMap<u32, Vec<LoopAnimation>> = BTreeMap::new();
        let mut pure_binds = BTreeSet::new();

        for surface_id in world.surface_ids() {
            let Some(master) = world.surface(surface_id) else {
                continue;
            };

            for anim in &master.animations {
                // 組み合わせは始める語だけを下の変換へ渡し、残りは印で運ぶ。
                let (interval, needs_bind, once_first) = match &anim.interval {
                    Interval::Combined(c) => (&c.word, c.bind, c.once),
                    Interval::RefusedCombination(refused) => {
                        combination::warn_refused(surface_id, anim.id, refused);
                        continue;
                    }
                    single => (single, false, false),
                };
                let hover = interval.hover().map(|h| Box::from(h.region.as_str()));
                // `always` は周期が要るので、コマを並べた後で引き金を作る（下・`None`）。
                let trigger = match interval {
                    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#always:1
                    i if i.is_always() => None,
                    Interval::Hover(h) => hover::trigger(h),
                    Interval::Random { k } => Some(LoopTrigger::Random { k: *k }),
                    Interval::BindRandom { k } => Some(LoopTrigger::BindRandom { k: *k }),
                    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#runonce:1
                    Interval::Runonce => Some(LoopTrigger::Runonce),
                    // 読み手は 1 以上だけを型へ写すが、型は 0 を持てるので 0 は無効の数値として扱う。
                    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#periodic_2c_6570_5024:1
                    Interval::Periodic { secs } => {
                        match TimeSpan::try_from_millis(u64::from(*secs) * 1000) {
                            Ok(period) if period > TimeSpan::ZERO => {
                                Some(LoopTrigger::Periodic { period })
                            }
                            _ => {
                                warn_invalid_number(surface_id, anim.id, "periodic,0");
                                continue;
                            }
                        }
                    }
                    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#talk_2c_6570_5024:1
                    Interval::Talk { n } => match NonZeroU32::new(*n) {
                        Some(every) => Some(LoopTrigger::Talk { every }),
                        None => {
                            warn_invalid_number(surface_id, anim.id, "talk,0");
                            continue;
                        }
                    },
                    // 純 `bind` は呼ばれるだけ。
                    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#bind:1
                    Interval::Bind => {
                        pure_binds.insert((surface_id, anim.id));
                        Some(LoopTrigger::CallOnly)
                    }
                    // 純 `bind` と同じく呼ばれるだけ。
                    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#never:1
                    Interval::Other(vocab) if &**vocab == "never" => Some(LoopTrigger::CallOnly),
                    Interval::Other(vocab) => {
                        // `sometimes`／`rarely` は `random,2`／`random,4` と同じ引き金へ読み替えて
                        // 採録する（小文字の完全一致）。先頭の語が `talk`／`periodic` のもの（読み手が
                        // 数値を読めなかった綴り）は `warn!` で非採録。他の語は元語彙込みで記録して
                        // 非採録＝「yen-e と書いたのに動かない」の診断は残る語について生きる。
                        let rewritten = match &**vocab {
                            // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#sometimes:1
                            "sometimes" => Some(2),
                            // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#rarely:1
                            "rarely" => Some(4),
                            _ => None,
                        };
                        match rewritten {
                            Some(k) => {
                                tracing::debug!(
                                    surface_id,
                                    animation_id = anim.id,
                                    vocab = &**vocab,
                                    k,
                                    "seriko table: 間隔の語を random,K と同じ引き金へ読み替えて採録"
                                );
                                Some(LoopTrigger::Random { k })
                            }
                            None if matches!(
                                vocab.split(',').next(),
                                Some("talk" | "periodic")
                            ) =>
                            {
                                warn_invalid_number(surface_id, anim.id, vocab);
                                continue;
                            }
                            None => {
                                tracing::debug!(
                                    surface_id,
                                    animation_id = anim.id,
                                    vocab = &**vocab,
                                    "seriko table: 未駆動 interval 語彙ゆえ非採録（元語彙保持）"
                                );
                                continue;
                            }
                        }
                    }
                    other => {
                        tracing::debug!(
                            surface_id,
                            animation_id = anim.id,
                            interval = ?other,
                            "seriko table: 未知 interval variant は非採録（将来 additive シーム）"
                        );
                        continue;
                    }
                };

                // 縮退ガード（構築時 1 回・log-first）: k==0 は 1/0 定義不能ゆえ非採録。
                if let Some(LoopTrigger::Random { k: 0 } | LoopTrigger::BindRandom { k: 0 }) =
                    trigger
                {
                    tracing::warn!(
                        surface_id,
                        animation_id = anim.id,
                        "seriko table: k==0 は 1/N 抽選が定義不能ゆえ非採録"
                    );
                    continue;
                }

                // コマ列を pattern index 昇順へ整列（疎 index 許容）し、method と働きを構築時 1 回
                // 解決する（完全語彙の型値）。
                let mut patterns: Vec<&areka_parsers::shell::Pattern> =
                    anim.patterns.iter().collect();
                patterns.sort_by_key(|p| p.index);
                let frames: Vec<LoopFrame> = patterns
                    .iter()
                    .map(|p| crate::table_calls::loop_frame(p))
                    .collect();

                // 縮退ガード: コマ列空のアニメは非採録。
                if frames.is_empty() {
                    tracing::warn!(
                        surface_id,
                        animation_id = anim.id,
                        "seriko table: コマ列が空のアニメは非採録"
                    );
                    continue;
                }

                let trigger = match trigger {
                    Some(t) => t,
                    // 周期は `import` の行を広げた後に決める（`table_import::expand`）。
                    None if crate::table_import::has_import(anim) => LoopTrigger::Always {
                        lap: LapLength::Fixed(TimeSpan::ZERO),
                        laps: None,
                    },
                    None if hover.is_some()
                        && frames.iter().all(|f| f.wait.max() == TimeSpan::ZERO) =>
                    {
                        hover::STILL
                    }
                    None => match always_trigger(surface_id, anim.id, &frames) {
                        Some(t) => t,
                        None => continue,
                    },
                };

                // 3 語を採ったことを語と数値つきで 1 回残す（数値は書かれたまま・`runonce` は数値なし）。
                let adopted: Option<(&str, Option<u64>)> = match trigger {
                    LoopTrigger::Runonce => Some(("runonce", None)),
                    LoopTrigger::Periodic { period } => {
                        Some(("periodic", Some(period.to_std().as_secs())))
                    }
                    LoopTrigger::Talk { every } => Some(("talk", Some(u64::from(every.get())))),
                    LoopTrigger::Random { .. }
                    | LoopTrigger::BindRandom { .. }
                    | LoopTrigger::Always { .. }
                    | LoopTrigger::CallOnly => None,
                };
                if let Some((vocab, value)) = adopted {
                    tracing::debug!(
                        surface_id,
                        animation_id = anim.id,
                        vocab,
                        value,
                        "seriko table: 引き金の語を採録"
                    );
                }

                table.entry(surface_id).or_default().push(LoopAnimation {
                    id: anim.id,
                    gate: world.lenders().gate(surface_id, anim.id),
                    trigger,
                    needs_bind,
                    once_first,
                    hover,
                    options: crate::table_options::loop_options(&anim.options, &patterns),
                    frames,
                });
            }
        }

        // 8 語の誤りを読み込みのときに 1 度だけ記録する。
        crate::table_calls::check_calls(world, &mut table);
        // 8 語の検査はコマを pattern定義の位置で引くので、行を広げるのはその後。
        crate::table_import::expand(world, &mut table);
        combination::log_adopted(world, &table);

        // 動く絵の子: 子 1 つにつき `always` を 1 本（animation の番号 0）。pattern i の待ちはコマ i−1 の
        // 待ち時間（pattern 0 は 0）、周期はコマの待ち時間の合計、回数はファイルの値。
        let mut films: BTreeMap<FilmId, LoopAnimation> = BTreeMap::new();
        for sheet in sheets {
            let waits = std::iter::once(0)
                .chain(sheet.delays_ms.iter().copied())
                .map(FrameWait::fixed);
            let frames: Vec<LoopFrame> = sheet
                .frames
                .iter()
                .zip(waits)
                .map(|(&picture, wait)| LoopFrame {
                    // 絵を指すコマはサーフェスを指さない（番号の経路へ渡っても何も描かない値）。
                    surface_id: -1,
                    picture: Some(picture),
                    method: ComposeMethod::Overlay,
                    act: FrameAct::Draw,
                    wait,
                    x: 0,
                    y: 0,
                })
                .collect();
            // 周期は最後のコマの待ちも含む（コマ i の待ちは pattern i+1 が持つので、frames からは数えない）。
            let period = sheet
                .delays_ms
                .iter()
                .fold(TimeSpan::ZERO, |sum, &d| sum + TimeSpan::from_millis(d));
            if period == TimeSpan::ZERO {
                // 分解の検査が合計 0 を落とすので起きないはず（記録の無い失敗の経路を作らない）。
                tracing::warn!(
                    path = sheet.path.as_str(),
                    "seriko table: 動く絵の子の待ち時間の合計が 0 ゆえ非採録（1 枚目の絵のまま）"
                );
                continue;
            }
            films.insert(
                sheet.id,
                LoopAnimation {
                    id: 0,
                    gate: 0,
                    trigger: LoopTrigger::Always {
                        lap: LapLength::Fixed(period),
                        laps: sheet.laps,
                    },
                    needs_bind: false,
                    once_first: false,
                    hover: None,
                    options: Default::default(),
                    frames,
                },
            );
        }
        // 分解しなかった絵: 1 件ごとに 1 回（面の表は絵ごとに 1 件だけ載せる）。
        for skip in skips {
            tracing::warn!(
                path = skip.path.as_str(),
                reason = ?skip.reason,
                "seriko table: 動く絵を分解しないので動かさない（1 枚目の静止画）"
            );
        }
        let imports = crate::table_import::child_animations(world);
        crate::table_import::warn_issues(world);

        // 部品になりうるサーフェス: 参照の表の子・着せ替えの pattern0 の先・`always` の経過 0 の先と、
        // 採った animation のコマが指す 0 以上の番号（描画メソッドでは絞らない。広めに取っても
        // 偽にすべき表を真にするだけで、部品の経路の答えは変わらない）。
        // 動く絵の子を置いたサーフェスが在れば、子は `always` を持つので真。
        let nest = world.nest_table();
        let rows = || world.surface_ids().filter_map(|id| nest.parts(id));
        let nested = rows().flat_map(|p| {
            p.children
                .iter()
                .copied()
                // 表に採らない `bind+random,0` のための経路。
                .chain(p.bind_targets.iter().map(|&(_, target)| target))
                .chain(p.always_rest.iter().map(|&(_, target)| target))
        });
        // 働きのコマの欄 2 は面の番号として数えない。呼ばれる
        // だけの animation しか無い面は、呼ぶコマも同じ面に在るので自分では動かない。
        let framed = table
            .values()
            .flatten()
            .flat_map(|a| &a.frames)
            .filter(|f| f.act == FrameAct::Draw)
            .filter_map(|f| u32::try_from(f.surface_id).ok());
        let parts: BTreeSet<u32> = nested.chain(framed).collect();
        crate::table_options::log_part_exclusive(world, &table, &parts);
        let has_animated_parts = parts.iter().any(|id| {
            table
                .get(id)
                .is_some_and(|a| a.iter().any(LoopAnimation::moves_by_itself))
        }) || rows()
            .any(|p| p.films.iter().any(|f| films.contains_key(f)))
            || !imports.is_empty();
        let has_always = !films.is_empty()
            || table
                .values()
                .flatten()
                .any(|a| matches!(a.trigger, LoopTrigger::Always { .. }));
        let has_talk = table
            .values()
            .flatten()
            .any(|a| matches!(a.trigger, LoopTrigger::Talk { .. }));
        let has_bound = table.values().flatten().any(|a| a.needs_bind);
        let has_triggers = table.values().flatten().any(LoopAnimation::has_word);

        let lottery = table
            .iter()
            .map(|(&sid, anims)| {
                let mut order: Vec<usize> = (0..anims.len()).collect();
                order.sort_by_key(|&i| (anims[i].options.exclusive.is_none(), anims[i].id));
                (sid, order)
            })
            .collect();
        AnimationTable {
            animations: table,
            lottery,
            films,
            imports,
            nest,
            has_animated_parts,
            has_always,
            has_triggers,
            has_talk,
            has_bound,
            pure_binds,
            collision_names: hover::collision_names(world),
        }
    }

    /// 指定 surface id の採録済みアニメ列を引く（不在は空スライス）。
    pub fn animations(&self, surface_id: u32) -> &[LoopAnimation] {
        self.animations
            .get(&surface_id)
            .map_or(&[][..], Vec::as_slice)
    }

    /// 指定 surface id のアニメを抽選の固定順（排他のアニメーションが先・それぞれ animation id の昇順）で引く。
    pub(crate) fn lottery_order(&self, surface_id: u32) -> impl Iterator<Item = &LoopAnimation> {
        let anims = self.animations(surface_id);
        let order = self.lottery.get(&surface_id).map_or(&[][..], Vec::as_slice);
        order.iter().map(move |&i| &anims[i])
    }

    /// 部品の animation の列（作者のサーフェスでも動く絵の子でも・不在は空スライス）。
    pub fn part_animations(&self, part: PartKey) -> &[LoopAnimation] {
        match part {
            PartKey::Surface(id) => self.animations(id),
            PartKey::Film(film) => self.films.get(&film).map_or(&[][..], std::slice::from_ref),
            PartKey::Import(key) => self.imports.get(&key).map_or(&[][..], std::slice::from_ref),
        }
    }

    /// 繰り返しの経路を通す表か: 動く部品が在る・`always` を 1 本以上採った・`runonce`／`periodic`／
    /// `talk` を 1 本以上採った・着せ替えが要る animation を 1 本以上採った（着せ替えの変化が切り替えの
    /// 経路を通るため）、のどれか（偽の表では足した経路を通らない）。
    pub fn is_continuous(&self) -> bool {
        self.has_animated_parts || self.has_always || self.has_triggers || self.has_bound()
    }

    /// `runonce`・`periodic`・`talk` の判定を通る animation（先の 1 回を含む）を 1 本でも採ったか（部品の引き金を
    /// 判定するかの門・一番上でも部品でも）。
    pub(crate) fn has_triggers(&self) -> bool {
        self.has_triggers
    }

    /// `talk` を 1 本でも採ったか（文字の cue を写すかの門・一番上でも部品でも）。
    pub(crate) fn has_talk(&self) -> bool {
        self.has_talk
    }

    /// 作者のサーフェスの採録済みアニメを 1 本も持たない（表が空）か（動く絵の子の行は数えない）。
    pub fn is_empty(&self) -> bool {
        self.animations.is_empty()
    }

    /// 構築のときに受け取った面の表の参照の表の写し（入れ子の無いシェルでは空）。
    pub fn nest_table(&self) -> &NestTable {
        &self.nest
    }

    /// 部品になりうるサーフェスのうち、採った animation を 1 本でも持つものが在るか
    /// （偽なら刻みも切り替えも部品の経路を通らない）。
    pub fn has_animated_parts(&self) -> bool {
        self.has_animated_parts
    }
}

#[path = "table_combination.rs"]
mod combination;
pub(crate) use combination::SlotGates;

#[path = "table_hover.rs"]
mod hover;

#[cfg(test)]
#[path = "table_interval_words_tests.rs"]
mod interval_words_tests;

#[cfg(test)]
#[path = "table_parts_tests.rs"]
mod parts_tests;

#[cfg(test)]
#[path = "table_always_tests.rs"]
mod always_tests;

#[cfg(test)]
#[path = "table_film_tests.rs"]
mod film_tests;

#[cfg(test)]
#[path = "table_trigger_tests.rs"]
mod trigger_tests;

#[cfg(test)]
#[path = "table_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "table_legacy_tests.rs"]
mod legacy_tests;

#[cfg(test)]
#[path = "table_hover_tests.rs"]
mod hover_tests;
