//! 本番の SHIORI 接続手続き（`real_connect`）。
//!
//! 実行ファイル起動から応答待ち受け・読み込み確認までの一連の接続手順を、起動時に一度だけ実行される形で提供する。
//! 接続に必要なパスはマウント解決結果（`MountModel.shiori`）から取り出し、欠落時は接続失敗として扱う。
//!
//! `crates/areka-kanade/tests/kanade/real_helper_test.rs` の `connect_real_helper`
//! 実証手順（`ParentMessageWindow::create()` → `spawn` → `pump_until_hello_or` →
//! `send_request(MsgTag::Load, ..)` ack 確認）を本番結線へ昇格したものであり、
//! host-32 の語彙・IPC・プロトコルは変更せず消費のみ行う。

use std::path::{Path, PathBuf};
use std::sync::Arc;

use areka_kanade::{ShioriBackend, ShioriConnection};
use areka_parsers::charset::DefaultEncoding;
use areka_parsers::package::ShioriMount;
use areka_shiori_client::helper_select::{self, HelperSet, SelectError, Skipped};
use areka_shiori_client::{
    Charset, CharsetNegotiator, ExitKind, HelperLifecycle, HelperStatus, HostInbox,
    HostRequestSink, ParentMessageWindow, RequestError, Shiori3Client, ShioriVersion,
    ShutdownError, VersionVerdict,
};
use areka_shiori_host_ipc::frames::{LoadAck, encode_load_params};

use crate::helper_launch::{HelperLaunch, LaunchError, launch_helper};

/// 起動時の決定・後退を記録する宛先（`sylphya_wiring` と同じ `ghost-boot`）。
///
/// `RUST_LOG` は **target 名**で指定する（`ghost-boot=debug`。モジュールパス名では点かない）。
const LOG_TARGET: &str = "ghost-boot";

/// 既定の文字コードを、ファイル層（`DefaultEncoding::to_encoding`）と同じ固定写像で決める。
///
/// OS のロケール設定は読まない。ファイル層から橋渡しせず ghost 側に写像を置くのは、host-32 側の `Charset` へ
/// 渡す際に「UTF-16 でない」ことを検査する失敗腕が要り、その腕が固定写像では到達不能＝記録のない
/// 死んだ失敗経路になるため。ここには失敗経路が無い。
///
/// `DefaultEncoding` は `#[non_exhaustive]` ゆえ網羅の腕が要るが、本番の既定は `Ansi`
/// ＝Shift_JIS であり、写像は値を返すだけで失敗しない。
fn default_charset(default: DefaultEncoding) -> Charset {
    match default {
        DefaultEncoding::Ansi => Charset::SHIFT_JIS,
        DefaultEncoding::Utf8 => Charset::UTF_8,
        // `#[non_exhaustive]` が要求する腕。覆うのは将来の新しい変種だけ。
        _ => Charset::SHIFT_JIS,
    }
}

/// 最初の文字コードの候補 1 つ。
pub(crate) struct CharsetCandidate<'a> {
    pub key: &'static str,
    pub label: Option<&'a str>,
    pub forced: bool,
}

/// 最初の文字コードの決定の結果。
pub(crate) struct CharsetDecision<'a> {
    pub charset: Charset,
    pub forced: bool,
    /// 採った候補の鍵。既定値なら `"default"`。
    pub source: &'static str,
    /// 読めなかった候補（鍵・書かれたラベル・理由）を候補の順に並べる。
    pub rejected: Vec<(&'static str, &'a str, &'static str)>,
}

/// 候補の順に最初の文字コードを決める（読めない値は飛ばし、全部だめなら [`default_charset`]）。
pub(crate) fn decide_charset<'a>(
    candidates: &[CharsetCandidate<'a>],
    default: DefaultEncoding,
) -> CharsetDecision<'a> {
    let mut rejected = Vec::new();
    for &CharsetCandidate { key, label, forced } in candidates {
        let Some(label) = label else { continue };
        match Charset::for_label(label) {
            Ok(charset) => {
                return CharsetDecision {
                    charset,
                    forced,
                    source: key,
                    rejected,
                };
            }
            Err(error) => rejected.push((key, label, error.reason())),
        }
    }
    CharsetDecision {
        charset: default_charset(default),
        forced: false,
        source: "default",
        rejected,
    }
}

/// ゴーストの descript の `shiori.` の 2 キーを、優先順の候補にする。
pub(crate) fn shiori_candidates(shiori: &ShioriMount) -> [CharsetCandidate<'_>; 2] {
    [
        CharsetCandidate {
            key: "shiori.forceencoding",
            label: shiori.force_encoding.as_deref(),
            forced: true,
        },
        CharsetCandidate {
            key: "shiori.encoding",
            label: shiori.encoding.as_deref(),
            forced: false,
        },
    ]
}

/// descript の 2 キーから初期の文字コードを決め、交渉状態を組み立てる。
///
/// 優先順は `shiori.forceencoding` ＞ `shiori.encoding` ＞ 既定（[`default_charset`]）。
/// 解決できない宣言は警告ログ 1 行（キー名・ラベル・理由・採用した後退先）を出して次の
/// 優先順へ後退し、`shiori.forceencoding` が退けられたときは**強制の効力も失う**
/// （以後は応答の `Charset` ヘッダに従う）。記録なしに後退する経路は無い。
///
/// 警告の `fallback` には最終的に採用した正規名を書くため、決定を先に済ませてから警告・情報の順に記録する。
pub(crate) fn initial_charset(shiori: &ShioriMount, default: DefaultEncoding) -> CharsetNegotiator {
    let CharsetDecision {
        charset,
        forced,
        source,
        rejected,
    } = decide_charset(&shiori_candidates(shiori), default);

    for (key, label, reason) in rejected {
        tracing::warn!(
            target: LOG_TARGET,
            event = "charset_label_unresolved",
            key,
            label,
            reason,
            fallback = charset.name(),
            "descript の文字コード宣言を解決できない——無視して次の優先順へ後退する"
        );
    }
    tracing::info!(
        target: LOG_TARGET,
        event = "charset_initial",
        charset = charset.name(),
        // 記録の語は `shiori.` を付けない（`forceencoding`・`encoding`・`default`）。
        source = source.trim_start_matches("shiori."),
        "SHIORI 通信の初期の文字コードを決定した"
    );

    CharsetNegotiator::new(charset, forced)
}

/// 本番 connect クロージャを構成する（実行は shiori アクタースレッド上・一度だけ）。
///
/// 接続手順:
/// 1. `shiori.file` が `None` なら DLL ファイル名が未解決＝即座に接続失敗（`Err`）。
/// 2. [`helper_select::select`] で読む DLL と起こす helper を選ぶ。飛ばした候補ごとに warn、
///    選べなければ error を書いて、窓もプロセスも作らずに失敗する。
/// 3. 親 message-only 窓と、helper からの問い合わせを受ける [`HostInbox`] を作る。
/// 4. 選んだ helper を `spawn` し（読み込みのフォルダは [`helper_load_dir`] で整えた形）、HELLO を
///    待ってその窓を受信窓に縛る。
/// 5. 受信窓の HWND を載せた LOAD を送り、load-ack で口を分ける: v4 は版 `Shiori4`・UTF-8 固定で
///    受信窓を接続が持つ、v3 互換は版 `Shiori3`・UTF-8 固定で受信窓を捨てる、従来の口は版の
///    確かめを 1 往復して受信窓を捨てる、失敗・読めない ack は `Err`。
///
/// 成功時は `Box<dyn ShioriBackend>`（実体は
/// `ShioriConnection { window, helper, negotiator, version, host_inbox }`）を返す。
/// 失敗は `Err(String)`（呼び出し側で `ShioriDown` へ写る）。
///
/// # 初期の文字コード
/// 初期値の決定（[`initial_charset`]）は**クロージャを返す前に**、つまり `real_connect` を呼んだスレッド上で
/// 同期に行う。起動ログが呼出スレッドの同期発火しか捕捉できないことと、接続に失敗しても決定と根拠が
/// 記録に残ることが理由。決めた交渉状態はクロージャへ move され、従来の口の接続成立時に
/// `ShioriConnection` の持ち物になる。
///
/// 交渉状態はこの呼び出しごとに新しく作られるので、ゴーストを起動し直す（SHIORI を load し直す）たびに
/// descript 由来の初期値へ戻り、前回セッションの採用結果は引き継がれない。
pub fn real_connect(
    helpers: HelperSet,
    shiori: ShioriMount,
    default_encoding: DefaultEncoding,
    sink: Arc<dyn HostRequestSink>,
) -> impl FnOnce() -> Result<Box<dyn ShioriBackend>, String> + Send + 'static {
    // クロージャを返す前に同期で決める（接続の成否に依らず記録が残る・ログが捕捉できる）。
    let negotiator = initial_charset(&shiori, default_encoding);

    move || {
        // `file` が None なら推測せず即座に失敗する。
        let Some(shiori_value) = shiori.file else {
            return Err(format!(
                "SHIORI DLL のファイル名が未解決のため接続できません（dir={}）",
                shiori.dir.display()
            ));
        };
        let load_dir = shiori.dir;
        // helper へは決定 6 の形で渡す（記録の名前は元のパスから取る）。
        let helper_dir = helper_load_dir(&load_dir).map_err(|e| {
            format!(
                "読み込みのパスを絶対パスにできない（dir={}）: {e}",
                load_dir.display()
            )
        })?;
        let ghost = ghost_label(&load_dir);

        let selection = match helper_select::select(&load_dir, &shiori_value, &helpers) {
            Ok(selection) => {
                warn_skipped(&selection.skipped);
                selection
            }
            Err(error) => {
                warn_skipped(skipped_of(&error));
                tracing::error!(
                    target: LOG_TARGET,
                    event = "shiori_dll_unselectable",
                    ghost,
                    shiori = shiori_value,
                    reason = %error,
                    "読める SHIORI DLL と起こせる helper を選べない"
                );
                return Err(format!("SHIORI DLL と helper を選べない: {error}"));
            }
        };

        let window = ParentMessageWindow::create()
            .map_err(|e| format!("親 message-only 窓生成に失敗: {e}"))?;
        let inbox = HostInbox::start(sink).map_err(|e| format!("受信窓の生成に失敗: {e:?}"))?;

        let (helper, ack) = launch_helper(
            &window,
            HelperLaunch {
                helper_exe: &selection.helper_exe,
                load_dir: &helper_dir,
                dll_name: &selection.dll_name,
                load_params: &encode_load_params(Some(inbox.hwnd_u32())),
            },
            |_| {},
            |helper_hwnd| inbox.bind_helper(helper_hwnd),
        )
        .map_err(launch_error_text)?;

        let (version, host_inbox, entry, negotiator) = match ack {
            LoadAck::V4 => (ShioriVersion::Shiori4, Some(inbox), "shiori4", fixed_utf8()),
            LoadAck::V3Compat => (
                ShioriVersion::Shiori3,
                None,
                "shiori4_v3compat",
                fixed_utf8(),
            ),
            LoadAck::Legacy | LoadAck::Failed => {
                drop(inbox);
                // 版の確かめ（SSP と同じ GET Version の 1 往復）。失敗しても 3.0 とみなして続ける。
                let mut negotiator = negotiator;
                let verdict = Shiori3Client::new(&window, &mut negotiator).probe_version();
                (record_version(&ghost, verdict), None, "legacy", negotiator)
            }
        };
        if ack != LoadAck::Legacy {
            note_charset_fixed_utf8(
                shiori.encoding.as_deref(),
                shiori.force_encoding.as_deref(),
                entry,
            );
        }
        tracing::info!(
            target: LOG_TARGET,
            event = "shiori_entry_resolved",
            ghost,
            dll = selection.dll_name,
            helper_arch = ?selection.arch,
            entry,
            "SHIORI の読んだ口を決めた"
        );

        Ok(Box::new(ShioriConnection {
            window,
            helper: HelperLifecycle::new(helper),
            // 従来の口では起動時に決めた初期値（この `real_connect` 呼び出しに 1 つ）。
            //
            // 宣言を持たない UTF-8 のゴーストでは初期値が既定の Shift_JIS になり、
            // 採用が起きるまでに `Charset: Shift_JIS` を名乗る要求が 3 本ある（片道イベントの応答は
            // 採用の根拠に用いないため）。並びは `areka-kanade` の `schedule/boot.rs` の発行点で決まる:
            // 0. この閉包の中の版の確かめ（`GET Version`）。応答は採用に回さない。
            // 1. `boot_start` が発行する `OnInitialize`＝片道の NOTIFY。応答は `client.rs` の `notify` が
            //    `ErrorLevel` を記録に残すだけで、応答ヘッダを採用へ回す手続きを呼ばない。
            // 2. `on_reply` の `BootInit` + `Notified` 腕が発行する username リソース照会＝応答待ちの GET。
            //    相手が名乗る `Charset: UTF-8` を採用するのはこの応答。
            // 3. `OnFirstBoot`（起動記録があれば `OnBoot`）の GET から UTF-8 になり、以後は変わらない。
            //
            // 本文は ASCII のみなので、`Charset` ヘッダの値だけが違う。採用の規則は交渉状態の持ち物で、
            // ここは決めた値を渡すだけ。
            negotiator,
            version,
            host_inbox,
        }) as Box<dyn ShioriBackend>)
    }
}

/// 起こす手順の失敗を、接続の失敗の文にする。
fn launch_error_text(error: LaunchError) -> String {
    match error {
        LaunchError::Spawn(e) => format!("helper の spawn に失敗: {e}"),
        LaunchError::Handshake { exit } => {
            let exit = exit
                .map(|kind| format!("・helper は終わり方 {kind:?} で終わった"))
                .unwrap_or_default();
            format!("上限時間内に helper から HELLO を受領できなかった（ハンドシェイク未完{exit}）")
        }
        LaunchError::LoadRoundTrip(e) => {
            format!("LOAD の send_request が失敗（ack 未達）: {e}")
        }
        LaunchError::LoadRefused(load_ack) => {
            format!("SHIORI の LOAD が成功 ack を返さなかった（SHIORI 未確立）: {load_ack:?}")
        }
    }
}

/// shiori4 の口が話す文字コード（UTF-8 に固定・応答の `Charset` に従わない）。
fn fixed_utf8() -> CharsetNegotiator {
    CharsetNegotiator::new(Charset::UTF_8, true)
}

/// 飛ばした候補を 1 つにつき 1 行 warn で書く。
fn warn_skipped(skipped: &[Skipped]) {
    for s in skipped {
        tracing::warn!(
            target: LOG_TARGET,
            event = "shiori_dll_candidate_skipped",
            file = %s.file.display(),
            reason = ?s.why,
            "SHIORI DLL の候補を飛ばした"
        );
    }
}

fn skipped_of(error: &SelectError) -> &[Skipped] {
    match error {
        SelectError::NoUsableCandidate { skipped, .. }
        | SelectError::HelperMissing { skipped, .. }
        | SelectError::HelperMachineMismatch { skipped, .. } => skipped,
    }
}

/// UTF-8 に固めた口で、descript の文字コードの宣言を使わなかったことを 1 行書く（宣言が無ければ書かない）。
fn note_charset_fixed_utf8(encoding: Option<&str>, force_encoding: Option<&str>, entry: &str) {
    if encoding.is_none() && force_encoding.is_none() {
        return;
    }
    tracing::info!(
        target: LOG_TARGET,
        event = "charset_fixed_utf8",
        encoding,
        forceencoding = force_encoding,
        entry,
        "SHIORI の口が UTF-8 に固定なので descript の文字コードの宣言を使わない"
    );
}

/// 版の確かめの結果を 1 行記録し、話す版を返す。
///
/// 決めたら INFO、決められなければ WARN を出して 3.0 とみなす。
fn record_version(ghost: &str, verdict: VersionVerdict) -> ShioriVersion {
    match verdict {
        VersionVerdict::Decided { version, evidence } => {
            tracing::info!(
                target: LOG_TARGET,
                event = "shiori_version_decided",
                ghost,
                version = version.as_str(),
                evidence = evidence.as_str(),
                "SHIORI の版を確かめた"
            );
            version
        }
        VersionVerdict::Undecided { reason } => {
            tracing::warn!(
                target: LOG_TARGET,
                event = "shiori_version_undecided",
                ghost,
                reason = reason.as_str(),
                assumed = "SHIORI/3.0",
                "SHIORI の版を決められない——3.0 とみなして話す"
            );
            ShioriVersion::Shiori3
        }
    }
}

/// 記録に書くゴーストの名前＝`ghost\master` の 2 つ上のフォルダ名（取れなければ表示）。
///
/// `real_connect` は descript の `name` を受け取らないので、areka がゴーストを見分ける
/// フォルダ名を使う。
pub(crate) fn ghost_label(master_dir: &Path) -> String {
    master_dir
        .parent()
        .and_then(Path::parent)
        .and_then(Path::file_name)
        .map_or_else(
            || master_dir.display().to_string(),
            |name| name.to_string_lossy().into_owned(),
        )
}

/// helper の `load` へ渡すフォルダのパス＝絶対パス・`\` の区切り・末尾に `\` が 1 つ
///
/// 華和梨などはこれにファイル名をそのままつなげて辞書を開くので、区切りの混在や末尾の
/// 区切りなし（`…\ghost/master`）では読めない。
pub(crate) fn helper_load_dir(dir: &Path) -> std::io::Result<PathBuf> {
    // 部品を集め直すと区切りが `\` にそろい、末尾の区切りも落ちる。
    let mut shaped: PathBuf = std::path::absolute(dir)?.components().collect();
    // 空を足すと末尾に区切りが 1 つだけ付く（既にあれば足さない）。
    shaped.push("");
    Ok(shaped)
}

/// 何を聞かれても中身なしで答える SHIORI（`--option dontloadmodule`）。
///
/// 問い合わせには中身なし（204）、知らせには成功、終わりにはきれいな終了、状態には
/// 動いている、で答える。起動の問い合わせの 204 は台本なしで次へ進み、終了の問い合わせの 204 は終わる
/// ——どちらも kanade の今の決まりのまま。
pub struct EmptyShiori;

impl ShioriBackend for EmptyShiori {
    fn get(
        &mut self,
        _id: &str,
        _references: &[String],
        _status: Option<&str>,
    ) -> Result<Option<String>, RequestError> {
        Ok(None)
    }

    fn notify(
        &mut self,
        _id: &str,
        _references: &[String],
        _status: Option<&str>,
    ) -> Result<(), RequestError> {
        Ok(())
    }

    fn unload(&mut self) -> Result<ExitKind, ShutdownError> {
        Ok(ExitKind::Clean)
    }

    fn status(&mut self) -> HelperStatus {
        HelperStatus::Running
    }
}

/// `ShioriWiring::Custom` に渡す [`EmptyShiori`] の閉包。
///
/// 窓もプロセスも作らず、`descript.txt` の SHIORI の行（`mount.shiori`）を読まないので、
/// SHIORI の行が無い・読めない SHIORI を指すゴーストでも起動は失敗にならない。
pub fn empty_connect() -> impl FnOnce() -> Result<Box<dyn ShioriBackend>, String> + Send + 'static {
    || Ok(Box::new(EmptyShiori) as Box<dyn ShioriBackend>)
}

#[cfg(test)]
mod tests {
    use areka_parsers::charset::DefaultEncoding;
    use temp_path_kit::TempPath;

    use areka_shiori_client::{HandshakeError, RejectingHostSink, SendError, SpawnError};

    use super::*;

    /// `ghost/master/descript.txt` に `shiori,<name>` 行が有れば `file: Some(name)`、
    /// 無ければ `file: None` になる（`resolve` の実装どおり・推測しない）。
    fn build_shiori_mount(shiori_line: Option<&str>) -> (TempPath, ShioriMount) {
        let descript = shiori_line.map_or(String::new(), |name| format!("shiori,{name}\n"));
        crate::test_support::shiori_mount("ghost-shiori-wiring", &descript)
    }

    fn no_helpers() -> HelperSet {
        HelperSet::explicit(None, None, None)
    }

    fn rejecting_sink() -> Arc<dyn HostRequestSink> {
        Arc::new(RejectingHostSink)
    }

    /// `shiori.file` が `None`（DLL ファイル名未解決）なら、選び分けにも進まず即座に接続失敗となる。
    #[test]
    fn missing_shiori_file_fails_immediately_without_spawning() {
        let (_temp, shiori) = build_shiori_mount(None);
        assert_eq!(
            shiori.file, None,
            "fixture は shiori 行なし＝file:None のはず"
        );

        let result = real_connect(
            no_helpers(),
            shiori,
            DefaultEncoding::Ansi,
            rejecting_sink(),
        )();

        match result {
            Err(err) => assert!(
                err.contains("ファイル名"),
                "エラーはファイル名未解決が理由であることを示すはず: {err}"
            ),
            Ok(_) => panic!("file: None は接続失敗になるはず"),
        }
    }

    /// 使える DLL が無ければ、選び分けの段で窓もプロセスも作らずに失敗する。飛ばした候補ごとに
    /// warn を 1 行、失敗に error を 1 行書く。
    #[test]
    fn unselectable_dll_fails_at_selection_with_skip_warnings() {
        let (_temp, shiori) = build_shiori_mount(Some("whatever.dll"));
        let suffixed = helper_select::dll_candidates("whatever.dll", helper_select::HOST_ARCH)
            .into_iter()
            .find(|name| name != "whatever.dll");
        if let Some(name) = &suffixed {
            std::fs::write(shiori.dir.join(name), b"not a dll").expect("候補を置ける");
        }

        let mut result = None;
        let events = crate::test_log_capture::capture_events(|| {
            result = Some(real_connect(
                no_helpers(),
                shiori,
                DefaultEncoding::Ansi,
                rejecting_sink(),
            )());
        });

        match result.expect("閉包を呼んだ") {
            Err(e) => assert!(
                e.contains("SHIORI DLL と helper を選べない"),
                "選び分けの段で落ちるはず: {e}"
            ),
            Ok(_) => panic!("使える DLL が無ければ失敗するはず"),
        }
        let count = |name: &str, level: tracing::Level| {
            events
                .iter()
                .filter(|e| {
                    e.target == LOG_TARGET && e.level == level && e.field_str("event") == Some(name)
                })
                .count()
        };
        assert_eq!(
            count("shiori_dll_candidate_skipped", tracing::Level::WARN),
            usize::from(suffixed.is_some())
        );
        assert_eq!(count("shiori_dll_unselectable", tracing::Level::ERROR), 1);
    }

    /// 起こす手順の失敗は、段ごとに決まった文になる。
    #[test]
    fn launch_errors_keep_their_texts() {
        for (error, text) in [
            (
                LaunchError::Spawn(SpawnError::Spawn(std::io::Error::other("無い"))),
                "helper の spawn に失敗: failed to spawn helper process: 無い",
            ),
            (
                LaunchError::Handshake { exit: None },
                "上限時間内に helper から HELLO を受領できなかった（ハンドシェイク未完）",
            ),
            (
                LaunchError::Handshake {
                    exit: Some(ExitKind::Clean),
                },
                "上限時間内に helper から HELLO を受領できなかった\
                 （ハンドシェイク未完・helper は終わり方 Clean で終わった）",
            ),
            (
                LaunchError::LoadRoundTrip(SendError::Handshake(HandshakeError::Incomplete)),
                "LOAD の send_request が失敗（ack 未達）: send rejected by handshake gate: \
                 handshake incomplete: helper HWND not yet established",
            ),
            (
                LaunchError::LoadRefused(vec![0]),
                "SHIORI の LOAD が成功 ack を返さなかった（SHIORI 未確立）: [0]",
            ),
        ] {
            assert_eq!(launch_error_text(error), text);
        }
    }

    /// descript の文字コードの宣言は、UTF-8 に固めた口では使わなかったことを 1 行書く。
    /// 宣言が無ければ書かない。
    #[test]
    fn fixed_utf8_notes_the_unused_declarations_only_when_present() {
        let events = crate::test_log_capture::capture_events(|| {
            note_charset_fixed_utf8(Some("Shift_JIS"), None, "shiori4");
            note_charset_fixed_utf8(None, None, "shiori4");
        });
        let hits: Vec<_> = events
            .iter()
            .filter(|e| e.field_str("event") == Some("charset_fixed_utf8"))
            .collect();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].level, tracing::Level::INFO);
        assert_eq!(hits[0].field_str("encoding"), Some("Shift_JIS"));
        assert_eq!(hits[0].field_str("entry"), Some("shiori4"));
    }
}

#[cfg(test)]
#[path = "shiori_wiring_charset_tests.rs"]
mod shiori_wiring_charset_tests;

#[cfg(test)]
#[path = "shiori_wiring_empty_tests.rs"]
mod shiori_wiring_empty_tests;

#[cfg(test)]
#[path = "shiori_wiring_version_tests.rs"]
mod shiori_wiring_version_tests;

#[cfg(test)]
#[path = "shiori_wiring_handshake_tests.rs"]
mod shiori_wiring_handshake_tests;

#[cfg(test)]
#[path = "shiori_wiring_decide_charset_tests.rs"]
mod shiori_wiring_decide_charset_tests;
