//! events — ukadoc Reference 表の実装正本（イベント発火順序の単一正本）。
//!
//! 本モジュールは boot 系列・定常運転・close の各イベントについて、NOTIFY／GET の別と
//! Reference 構成を下表どおりに組み立てる
//! **純粋関数群**を提供する（副作用なし・時刻や config を引数で受け取り [`ShioriCall`] を
//! 返すだけ）。mock fixture の期待応答・状態機械の期待列・観測ハーネスの assert は
//! すべて本表から導出され、fixture・検証・実装が単一の正本を共有する。
//!
//! # 公開面（の例外）
//! `schedule/` は `pub(crate)` に閉じるが、[`crate::events`] が再び公開する Reference 表構成関数
//! （と許可集合・`SourceEvent`）だけは例外的に `pub` とする。`tests/` 配下の統合テストクレートは
//! `pub(crate)` を参照できないため、ハーネスが同一の値を fixture の期待値として再利用できるよう、
//! これらだけをクレートの公開面に露出する。再び公開しない構成関数と判定は `pub(crate)` に置く。運行状態機械の内部実装
//! （Phase／State／Action／Input／step 本体・boot/steady/close の遷移ロジック）は
//! `pub(crate)` のまま非公開である。
//!
//! # ukadoc Reference 表（本モジュールが唯一の実装点）
//! | イベント | Method | M1 送出値 |
//! |---|---|---|
//! | `OnInitialize` | NOTIFY | References なし（空 Vec）。SHIORI だけの読み直しの起動でだけ Ref0=`reload`（`boot.rs` が載せる） |
//! | `OnFirstBoot` | GET | Ref0=`vanish_count` の 10 進（記録が無ければ `"0"`） |
//! | `OnBoot` | GET | Ref0=`config.shell_name`（前回落ちたときだけ Ref1〜5=空・Ref6=`halt`・Ref7=落ちたゴースト名） |
//! | `basewareversion` | NOTIFY | Ref0=`config.baseware_version`・Ref1=`config.baseware_name`（Ref2 省略） |
//! | `OnSecondChange` | GET（talk 再生可能時）／NOTIFY（talk 再生不能時） | Ref0=`now の 100ns の数 / 36_000_000_000` の 10 進文字列・Ref1=`"0"`・Ref2=`"0"`・Ref3=`"1"`(GET)/`"0"`(NOTIFY) |
//! | `OnClose` | GET | Ref0=`reason.as_ref_str()`（"user"/"system"）・"user" のみ Ref1=Ref2=スコープ番号（ForceQuit の NOTIFY は Ref0 のみ） |
//! | `OnCloseAll` | GET／NOTIFY | `OnClose` と同じ並び（NOTIFY は Ref0 のみ・組み立ては `events_close_all.rs`） |
//! | `OnDestroy` | NOTIFY（台詞の切れ目の口の印） | Ref0=`reload`（SHIORI だけの読み直し・`areka_session::reload` が渡す列のまま） |
//! | `OnChoiceSelectEx` | GET | Ref0=ラベル・Ref1=選択肢 ID・Ref2 以降=付随参照列（空なら位置なし） |
//! | `OnChoiceSelect` | GET | Ref0=選択肢 ID |
//! | 任意名（`\q` の `On` 始まり ID） | GET | Ref0 以降=付随参照列のみ（空なら References なし） |
//! | `OnChoiceTimeout` | GET | Ref0=タイムアウトした選択肢を含むトークの起動スクリプト |
//! | `OnGhostChanging` | GET | Ref0〜3=切替先の本体側の名前・出どころ・名前・フォルダの絶対パス |
//! | `OnGhostChanged` | GET | Ref0〜3=直前のゴーストの本体側の名前・切替時の台本・名前・パス・Ref4〜6=空・Ref7=シェルのフォルダ名 |
//! | `OnGhostCalled` | GET | Ref0〜3=呼んだゴーストの本体側の名前・`OnGhostCalling` の台本・名前・パス・Ref4〜6=空・Ref7=シェルのフォルダ名 |
//! | 汎用の入口（許可表の名前） | GET／NOTIFY | 渡された列のまま |
//! | 返しのイベント（`\![get,property]` の逐語の名前） | GET | Ref0 以降=値の列（欠番は空・詰めない） |
//! | `OnInstallBegin` | GET（汎用の入口） | References なし |
//! | `OnInstallComplete` | GET（汎用の入口） | Ref0=識別子・Ref1=`install.txt` の `name`・Ref2=同梱バルーンの名前（旧仕様・渡された列のまま） |
//! | `OnInstallCompleteEx` | GET（汎用の入口） | Ref0〜2=識別子・名前・場所（複数は byte 値 1 区切り・渡された列のまま） |
//! | `OnInstallCompleteAll` | GET（汎用の入口） | Ref0〜2=識別子・名前・場所（複数は byte 値 1 区切り・渡された列のまま） |
//! | `OnInstallFailure` | GET（汎用の入口） | Ref0=失敗理由（渡された列のまま） |
//! | `OnInstallRefuse` | GET（汎用の入口） | Ref0=`accept` の名前・Ref1=識別子・Ref2=名前（渡された列のまま） |
//! | `OnGhostTermsAccept` | GET（汎用の入口） | 渡された列のまま |
//! | `OnGhostTermsDecline` | GET（汎用の入口） | 渡された列のまま |
//! | `OnUpdateProcessExec` | GET（汎用の入口） | 渡された列のまま |
//! | `OnUpdateBegin` | GET（汎用の入口） | 渡された列のまま |
//! | `OnUpdateReady` | GET（汎用の入口） | 渡された列のまま |
//! | `OnUpdate.OnDownloadBegin` | GET（汎用の入口） | 渡された列のまま |
//! | `OnUpdate.OnMD5CompareBegin` | GET（汎用の入口） | 渡された列のまま |
//! | `OnUpdate.OnMD5CompareComplete` | GET（汎用の入口） | 渡された列のまま |
//! | `OnUpdate.OnMD5CompareFailure` | GET（汎用の入口） | 渡された列のまま |
//! | `OnUpdateComplete` | GET（汎用の入口） | 渡された列のまま |
//! | `OnUpdateFailure` | GET（汎用の入口） | 渡された列のまま |
//! | `OnUpdateOtherBegin` | GET（汎用の入口） | 渡された列のまま |
//! | `OnUpdateOtherReady` | GET（汎用の入口） | 渡された列のまま |
//! | `OnUpdateOther.OnDownloadBegin` | GET（汎用の入口） | 渡された列のまま |
//! | `OnUpdateOther.OnMD5CompareBegin` | GET（汎用の入口） | 渡された列のまま |
//! | `OnUpdateOther.OnMD5CompareComplete` | GET（汎用の入口） | 渡された列のまま |
//! | `OnUpdateOther.OnMD5CompareFailure` | GET（汎用の入口） | 渡された列のまま |
//! | `OnUpdateOtherComplete` | GET（汎用の入口） | 渡された列のまま |
//! | `OnUpdateOtherFailure` | GET（汎用の入口） | 渡された列のまま |
//! | `OnUpdateResult` | GET（汎用の入口） | 渡された列のまま |
//! | `OnUpdateResultEx` | GET（汎用の入口） | 渡された列のまま |
//! | `OnShellChanging` | GET（台詞の切れ目の口の印） | Ref0〜2=切替先のシェル名・今のシェル名・切替先のパス（渡された列のまま） |
//! | `OnShellChanged` | GET（汎用の入口） | Ref0〜2=今のシェル名・ゴースト名・シェルのパス（渡された列のまま） |
//! | `OnBalloonChange` | GET（汎用の入口） | Ref0〜1=バルーン名・パス（渡された列のまま） |
//! | `OnTranslate` | GET | Ref0=展開済みの台詞・Ref1=欠番・Ref2=元のイベントの ID・Ref3=元の Reference をバイト値 1 で連ねたもの |
//! | `OnTranslate`（SSTP SEND の台本） | GET | Ref0=展開済みの台詞・Ref1=`sstp-send,owned`（Ref2 以降なし） |
//! | `OnMouseMove` | GET | Ref0/1=x/y・Ref2=`"0"`・Ref3=スコープ・Ref4=当たり判定（無ければ空）・Ref5=`"0"`・Ref6=`mouse` |
//! | `OnMouseDoubleClick` | GET | `OnMouseMove` と同じ並び・Ref5=ボタン（左 `"0"`／右 `"1"`） |
//! | `OnMouseUp`・`OnMouseClick` | GET | `OnMouseMove` と同じ並び・Ref5=ボタン（左 `"0"`／右 `"1"`／中 `"2"`） |
//! | `OnMouseUpEx`・`OnMouseClickEx` | GET | `OnMouseMove` と同じ並び・Ref5=ボタン（`middle`／`xbutton1`／`xbutton2`） |
//! | `OnMouseWheel` | GET | `OnMouseMove` と同じ並び・Ref2=回転量 |
//! | `OnMouseEnter`・`OnMouseLeave`・`OnMouseEnterAll`・`OnMouseLeaveAll`・`OnMouseHover` | GET | `OnMouseMove` と同じ並び |
//! | `OnMouseDragStart` | GET | Ref0/1=押した位置の x/y・Ref2=`"0"`・Ref3=スコープ・Ref4=当たり判定（無ければ空）・Ref5=`"0"`（左）・Ref6=`mouse` |
//! | `OnMouseDragEnd` | GET | Ref0/1=終わった位置の x/y（取り消しは押した位置）・Ref2〜6 は `OnMouseDragStart` と同じ |
//! | `OnBalloonBreak` | GET | Ref0=止めたトークの台本・Ref1=スコープ番号・Ref2=空（中断位置は作らない） |
//! | `OnBalloonClose` | GET | Ref0=閉じたバルーンに出ていた台本 |
//! | `OnBalloonTimeout` | GET | Ref0=時間切れで隠れたバルーンに出ていた台本・Ref1=`0` |
//! | `OnAnchorSelectEx` | GET | Ref0=アンカーの範囲の文字・Ref1=ID・Ref2 以降=引数（記述順・無ければ位置なし） |
//! | `OnAnchorSelect` | GET | Ref0=ID |
//! | `OnFileDrop2` | GET（汎用の入口） | Ref0=パスをバイト値 1 で連ねたもの・Ref1=スコープ・Ref2=同じ並びの MIME（渡された列のまま） |
//! | `OnDirectoryDrop` | GET（汎用の入口） | Ref0=パス・Ref1=スコープ（渡された列のまま） |
//! | `OnResetWindowPos` | GET（汎用の入口） | References なし（メニューの「シェル位置初期化」から） |
//! | `OnShellScaling` | GET（汎用の入口） | Ref0〜3=横の後・横の前・縦の後・縦の前の百分率・Ref4=シェル番号（渡された列のまま） |
//! | `OnBalloonScaling` | GET（汎用の入口） | Ref0〜3=横の後・横の前・縦の後・縦の前の百分率・Ref4=シェル番号（渡された列のまま） |
//! | `OnMoveComplete`（ID が `On` で始まればその ID） | 同期の移動は NOTIFY・非同期の移動は GET | Ref0=ID・Ref1=スコープ・Ref2=`complete`／`canceled`・Ref3/4=位置の x/y・Ref5/6=残りの x/y・Ref7=経過ミリ秒（窓が無ければ Ref3〜6 は空） |

use crate::change::{BootOrigin, ChangeRequest, ChangedFrom, ShioriMethod};
use crate::msg::{CloseReason, EventId, KanadeConfig, MouseButton, ShioriCall};
use crate::request_origin::RequestOrigin;
use crate::shiori::real::ABSENT_REFERENCE;
use crate::status::{ExecutionSnapshot, ExecutionStatus};

/// `OnSecondChange` Ref0 の除数（100ns の数→時。正典: OS 連続起動時間 hour）。
const TICKS_PER_HOUR: i64 = 36_000_000_000;

/// Ref1（見切れ）の M1 固定値。
// SEAM: 実測供給時は ExecutionSnapshot の geometry から導出する。
const REF1_OFFSCREEN_M1: &str = "0";
/// Ref2（重なり）の M1 固定値。
// SEAM: 実測供給時は ExecutionSnapshot の geometry から導出する。
const REF2_OVERLAP_M1: &str = "0";

/// OnMouseMove Ref2（ホイール回転量）の値。
///
/// 移動の Ref2 は常に "0"（ホイールの量は `OnMouseWheel` が運ぶ）。
const REF2_WHEEL_M1: &str = "0";
/// マウス系イベント Ref6（入力デバイス種）の M1 固定値。
///
/// M1 は物理マウスのみを対象とするため常に "mouse"。touch/pen/eraser の区別は
/// α 後のシーム（呼び手がデバイス種を渡す形へ）として残す。
const REF6_DEVICE_MOUSE: &str = "mouse";

/// **スケジューラ起源**（[`crate::msg::EventId::Static`]）で送出し得るイベント ID の
/// 確定ホワイトリスト。
///
/// 本表は**正典（ukadoc）固定 ID の部分集合**である——載る ID はすべて正典に実在する固定名で、
/// 実行時に生成される任意名は 1 つも載らない（この性質は表への追加が起きても不変）。
/// `OnTalk`／`OnHour` は emo2 が OnSecondChange 内部で自発生成するため**恒久的に含めない**。
///
/// 選択関連の固定 3 ID（`OnChoiceSelectEx`／`OnChoiceSelect`／`OnChoiceTimeout`）も
/// 正典固定 ID である。一方 `\q[タイトル,OnID]` 由来の**任意名イベント**（emo2 唯一の依存形・
/// menu.pasta:15 実物）は固定 const 表には載らず、[`is_allowed_choice_event`] という
/// **出所別の受理規則**で検証する（id 型は [`crate::msg::EventId::Choice`] が
/// 任意名を逐語で運ぶ）。ゆえに本表の恒久禁止（`OnTalk`／`OnHour`）は選択起源へ波及しない
/// （禁止の根拠＝自発生成との二重駆動は、作者が明示的に書いた 1 クリック 1 回の発火に該当しない）。
pub const ALLOWED_EVENT_IDS: &[&str] = &[
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnInitialize:1
    "OnInitialize",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnFirstBoot:1
    "OnFirstBoot",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnBoot:1
    "OnBoot",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#basewareversion:1
    "basewareversion",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnSecondChange:1
    "OnSecondChange",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnClose:1
    "OnClose",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnCloseAll:1
    "OnCloseAll",
    // shiori の読み直しの 1 語。NOTIFY・Ref0=`reload`。
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnDestroy:1
    "OnDestroy",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnMouseMove:1
    "OnMouseMove",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnMouseDoubleClick:1
    "OnMouseDoubleClick",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnChoiceSelectEx:1
    "OnChoiceSelectEx",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnChoiceSelect:1
    "OnChoiceSelect",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnChoiceTimeout:1
    "OnChoiceTimeout",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnGhostChanging:1
    "OnGhostChanging",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnGhostChanged:1
    "OnGhostChanged",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnGhostCalled:1
    "OnGhostCalled",
    // インストール系の 8 語。汎用の入口から送る。送り先を他の
    // ゴーストへ移す場面は作らないので `OnInstallReroute` は載せない。
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnInstallBegin:1
    "OnInstallBegin",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnInstallComplete:1
    "OnInstallComplete",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnInstallCompleteEx:1
    "OnInstallCompleteEx",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnInstallCompleteAll:1
    "OnInstallCompleteAll",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnInstallFailure:1
    "OnInstallFailure",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnInstallRefuse:1
    "OnInstallRefuse",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnGhostTermsAccept:1
    "OnGhostTermsAccept",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnGhostTermsDecline:1
    "OnGhostTermsDecline",
    // 投げ込みの 2 語。汎用の入口から送る。
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnFileDrop2:1
    "OnFileDrop2",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnDirectoryDrop:1
    "OnDirectoryDrop",
    // ネットワーク更新の 19 語。汎用の入口から送る。`checkonly` の系の
    // `OnUpdateCheck*` 4 語・`OnUpdateResultExplorer`・作る側の `OnUpdatedata*` は載せない。
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnUpdateProcessExec:1
    "OnUpdateProcessExec",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnUpdateBegin:1
    "OnUpdateBegin",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnUpdateReady:1
    "OnUpdateReady",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnUpdate.OnDownloadBegin:1
    "OnUpdate.OnDownloadBegin",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnUpdate.OnMD5CompareBegin:1
    "OnUpdate.OnMD5CompareBegin",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnUpdate.OnMD5CompareComplete:1
    "OnUpdate.OnMD5CompareComplete",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnUpdate.OnMD5CompareFailure:1
    "OnUpdate.OnMD5CompareFailure",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnUpdateComplete:1
    "OnUpdateComplete",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnUpdateFailure:1
    "OnUpdateFailure",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnUpdateOtherBegin:1
    "OnUpdateOtherBegin",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnUpdateOtherReady:1
    "OnUpdateOtherReady",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnUpdateOther.OnDownloadBegin:1
    "OnUpdateOther.OnDownloadBegin",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnUpdateOther.OnMD5CompareBegin:1
    "OnUpdateOther.OnMD5CompareBegin",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnUpdateOther.OnMD5CompareComplete:1
    "OnUpdateOther.OnMD5CompareComplete",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnUpdateOther.OnMD5CompareFailure:1
    "OnUpdateOther.OnMD5CompareFailure",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnUpdateOtherComplete:1
    "OnUpdateOtherComplete",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnUpdateOtherFailure:1
    "OnUpdateOtherFailure",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnUpdateResult:1
    "OnUpdateResult",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnUpdateResultEx:1
    "OnUpdateResultEx",
    // シェル・バルーン切替の 3 語。
    // `OnShellChanging` は台詞の切れ目の口の印として、残り 2 語は汎用の入口から送る。
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnShellChanging:1
    "OnShellChanging",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnShellChanged:1
    "OnShellChanged",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnBalloonChange:1
    "OnBalloonChange",
    // 翻訳の 1 語。SHIORI が返した台詞を
    // 再生の前に、その台詞を返した SHIORI へ送る。
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnTranslate:1
    "OnTranslate",
    // ドラッグの 2 語。キャラクター窓を
    // 左ボタンで動かし始めたとき・終えたときに送る。
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnMouseDragStart:1
    "OnMouseDragStart",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnMouseDragEnd:1
    "OnMouseDragEnd",
    // バルーンの寿命の 3 語。利用者の
    // 中断の後・読み終えたバルーンを閉じたとき・時間切れで隠れたときに送る。クリックで閉じたことは
    // `OnBalloonClose` だけで知らせ、正典に無い `OnBalloonClick` は載せない。
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnBalloonBreak:1
    "OnBalloonBreak",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnBalloonClose:1
    "OnBalloonClose",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnBalloonTimeout:1
    "OnBalloonTimeout",
    // アンカーの 2 語。バルーンの本文の
    // アンカー（`\_a`）が押されたときに送る。`On` で始まる ID の直接の送出は選択肢の任意名と
    // 同じ道（[`is_allowed_choice_event`]）を通るので、表には載らない。
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnAnchorSelectEx:1
    "OnAnchorSelectEx",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnAnchorSelect:1
    "OnAnchorSelect",
    // シェル位置初期化の 1 語。右クリックのメニューの
    // 「シェル位置初期化」を選んだときに送る。`\![execute,resetwindowpos]` からは送らない。
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnResetWindowPos:1
    "OnResetWindowPos",
    // マウスの解放・クリック・ホイール・出入り・止まりの 10 語。ボタンを放したとき・クリックのとき・ホイールを回したとき・当たり判定
    // やキャラクター窓に出入りしたときに送る。
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnMouseUp:1
    "OnMouseUp",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnMouseUpEx:1
    "OnMouseUpEx",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnMouseClick:1
    "OnMouseClick",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnMouseClickEx:1
    "OnMouseClickEx",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnMouseWheel:1
    "OnMouseWheel",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnMouseEnter:1
    "OnMouseEnter",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnMouseLeave:1
    "OnMouseLeave",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnMouseEnterAll:1
    "OnMouseEnterAll",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnMouseLeaveAll:1
    "OnMouseLeaveAll",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnMouseHover:1
    "OnMouseHover",
    // シェル・バルーンにかかった倍率の 2 語。
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnShellScaling:1
    "OnShellScaling",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnBalloonScaling:1
    "OnBalloonScaling",
    // 他のゴーストの呼び出しと出入りの 5 語。
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnGhostCalling:1
    "OnGhostCalling",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnGhostCallComplete:1
    "OnGhostCallComplete",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnOtherGhostBooted:1
    "OnOtherGhostBooted",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnOtherGhostClosed:1
    "OnOtherGhostClosed",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnOtherGhostChanged:1
    "OnOtherGhostChanged",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnRaiseOtherFailure:1
    "OnRaiseOtherFailure",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnNotifyOtherFailure:1
    "OnNotifyOtherFailure",
    // 移動の終わりの 1 語。`On` で始まる ID はその ID の名前で送る（表には載らない）。
    // 正典: https://ukatech.shillest.net/ukadoc-spec/list_shiori_event.html#OnMoveComplete
    "OnMoveComplete",
];

/// `id` が送出許可集合（[`ALLOWED_EVENT_IDS`]）に属するかを判定する。
///
/// **スケジューラ起源専用**の判定である。選択起源（[`crate::msg::EventId::Choice`]）は
/// 本判定ではなく [`is_allowed_choice_event`] を用いる。
pub fn is_allowed_event_id(id: &str) -> bool {
    ALLOWED_EVENT_IDS.contains(&id)
}

/// 許可表（[`ALLOWED_EVENT_IDS`]）と一致した綴りを `&'static str` で返す（無ければ `None`）。
///
/// 汎用の入口が外から受けた名前を [`EventId::Static`] と再生中のトークの `origin` の両方へ
/// 使える形に写す照合。判定は逐語（大小文字の揺れは補正しない）。
pub(crate) fn allowed_static(id: &str) -> Option<&'static str> {
    ALLOWED_EVENT_IDS
        .iter()
        .copied()
        .find(|allowed| *allowed == id)
}

/// 再生中に届いた GET の応答（台本）で今のトークを置き換えるか。
///
/// `OnSecondChange`・倍率の 2 語（`OnShellScaling`・`OnBalloonScaling`）・失敗の 2 語
/// （`OnRaiseOtherFailure`・`OnNotifyOtherFailure`）の応答は捨て（失敗の 2 語は列へ入れる）、それ以外（マウス・汎用の入口・`OnGhostChanging`）は置き換える。
pub(crate) fn value_replaces_active_talk(origin: &str) -> bool {
    !matches!(
        origin,
        "OnSecondChange"
            | "OnShellScaling"
            | "OnBalloonScaling"
            | "OnRaiseOtherFailure"
            | "OnNotifyOtherFailure"
    )
}

/// **選択起源**（[`crate::msg::EventId::Choice`]）の任意名イベント受理規則。
///
/// ゴースト作者が `\q` の ID に書いた名前を**事前の固定登録なしに逐語で**発火するため、判定は
/// 「`On` 接頭であること」ただ 1 条件とする（[`ALLOWED_EVENT_IDS`] への登録は要求しない）。
///
/// スケジューラ起源の恒久禁止（`OnTalk`／`OnHour`）は本規則へ**適用しない**——禁止の根拠は
/// 「ベースウェアが自発的に周期発火すると消費側ゴーストの自発生成と二重駆動する」ことであり、
/// 作者が選択肢へ明示的に書いた 1 クリック = 1 回の発火はこの根拠に該当しないため、
/// `OnTalk` も選択起源なら発火できる。
///
/// 大小文字の揺れ（`on`／`ONMENU`）は正典の書式ではないため補正せず拒否する（逐語判定）。
pub(crate) fn is_allowed_choice_event(id: &str) -> bool {
    id.starts_with("On")
}

/// `OnInitialize`（NOTIFY・References なし）。
///
/// ふつうの起動では Ref0（正典: リロード時 `reload`）を送らず空 Vec とする。SHIORI だけの読み直しの
/// 起動の Ref0=`reload` は `boot.rs` がこの呼び出しの代わりに載せる。
pub fn on_initialize(snapshot: &ExecutionSnapshot) -> ShioriCall {
    ShioriCall::Notify {
        id: EventId::Static("OnInitialize"),
        references: Vec::new(),
        status: ExecutionStatus::derive(snapshot),
    }
}

/// `OnFirstBoot`（GET・Ref0=`vanish_count` 由来）。
///
/// Ref0 は呼び手が渡す vanish 回数（永続状態由来・値なしは `0`）をそのまま 10 進文字列化して
/// 構成する。永続状態に記録が無い場合や M1（vanish 発生源が未実装）では
/// 呼び手が `0` を渡すため、従来の固定値 `"0"` と同値の運行に縮退する。
/// この応答が 204 であれば呼び手はフォールスルーして [`on_boot`] へ進む。
pub fn on_first_boot(snapshot: &ExecutionSnapshot, vanish_count: u32) -> ShioriCall {
    ShioriCall::Get {
        id: EventId::Static("OnFirstBoot"),
        references: vec![vanish_count.to_string()],
        status: ExecutionStatus::derive(snapshot),
    }
}

/// `OnBoot`（GET・Ref0=`config.shell_name`）。
///
/// 起動の由来が「前回落ちた」（[`BootOrigin::Halted`]）なら Ref1〜5＝空・Ref6＝`halt`・
/// Ref7＝落ちたゴースト名を載せる（番号を詰めない）。それ以外は Ref0 だけ。
pub fn on_boot(config: &KanadeConfig, snapshot: &ExecutionSnapshot) -> ShioriCall {
    let mut references = vec![config.shell_name.clone()];
    if let BootOrigin::Halted { ghost_name } = &config.boot_origin {
        references.resize(6, String::new());
        references.extend(["halt".to_string(), ghost_name.clone()]);
    }
    ShioriCall::Get {
        id: EventId::Static("OnBoot"),
        references,
        status: ExecutionStatus::derive(snapshot),
    }
}

/// `OnGhostChanging`（GET・Ref0〜3＝切替先の本体側の名前・出どころ・名前・フォルダの絶対パス）。
///
/// 本体側の名前が無ければ Ref0 は空のまま位置を保つ。
pub fn on_ghost_changing(req: &ChangeRequest, snapshot: &ExecutionSnapshot) -> ShioriCall {
    ShioriCall::Get {
        id: EventId::Static("OnGhostChanging"),
        references: vec![
            req.target.sakura_name.clone(),
            req.origin.as_ref_str().to_string(),
            req.target.name.clone(),
            req.target.dir.clone(),
        ],
        status: ExecutionStatus::derive(snapshot),
    }
}

/// `OnGhostChanged`（GET・Ref0〜3＝直前のゴーストの本体側の名前・切替時の台本・名前・パス、
/// Ref4〜6＝空、Ref7＝シェルのフォルダ名）。
///
/// 切替時の台本が無ければ Ref1 は空のまま位置を保つ。
pub(crate) fn on_ghost_changed(
    from: &ChangedFrom,
    shell_folder: &str,
    snapshot: &ExecutionSnapshot,
) -> ShioriCall {
    ShioriCall::Get {
        id: EventId::Static("OnGhostChanged"),
        references: vec![
            from.sakura_name.clone(),
            from.script.clone(),
            from.name.clone(),
            from.dir.clone(),
            String::new(),
            String::new(),
            String::new(),
            shell_folder.to_string(),
        ],
        status: ExecutionStatus::derive(snapshot),
    }
}

/// `OnGhostCalled`（GET・Ref0〜3＝呼んだゴーストの本体側の名前・`OnGhostCalling` の台本・名前・パス、
/// Ref4〜6＝空、Ref7＝呼ばれたゴーストのシェルのフォルダ名）。
pub(crate) fn on_ghost_called(
    from: &ChangedFrom,
    shell_folder: &str,
    snapshot: &ExecutionSnapshot,
) -> ShioriCall {
    ShioriCall::Get {
        id: EventId::Static("OnGhostCalled"),
        references: vec![
            from.sakura_name.clone(),
            from.script.clone(),
            from.name.clone(),
            from.dir.clone(),
            String::new(),
            String::new(),
            String::new(),
            shell_folder.to_string(),
        ],
        status: ExecutionStatus::derive(snapshot),
    }
}

/// 汎用の入口の組み立て（GET／NOTIFY・渡された列をそのまま Reference にする）。
///
/// 欠番は呼び手が空文字で埋める（本関数は詰めも補いもしない）。`id` は許可表の綴りか呼び手の
/// 定数のまま（本関数は検査しない）——汎用の入口と台詞の切れ目の見張りの印は [`allowed_static`] を
/// 通した綴り、読み直しの `OnInitialize` と起動の根の [`BootOrigin::Updated`] は
/// 呼び手の定数。許可表の最終の検査は送出点（`actor::round_trip_raw`）が行う。
pub fn raise(
    id: &'static str,
    references: Vec<String>,
    method: ShioriMethod,
    snapshot: &ExecutionSnapshot,
) -> ShioriCall {
    let id = EventId::Static(id);
    let status = ExecutionStatus::derive(snapshot);
    match method {
        ShioriMethod::Get => ShioriCall::Get {
            id,
            references,
            status,
        },
        ShioriMethod::Notify => ShioriCall::Notify {
            id,
            references,
            status,
        },
    }
}

/// `basewareversion`（NOTIFY・Ref0=バージョン／Ref1=本体識別）。
///
/// Ref2（詳細数値・SSP のみ）は省略する。
pub fn baseware_version(config: &KanadeConfig, snapshot: &ExecutionSnapshot) -> ShioriCall {
    ShioriCall::Notify {
        id: EventId::Static("basewareversion"),
        references: vec![
            config.baseware_version.clone(),
            config.baseware_name.clone(),
        ],
        status: ExecutionStatus::derive(snapshot),
    }
}

/// `OnSecondChange`（talk 再生可能なら GET・不能なら NOTIFY）。
///
/// GET/NOTIFY の別・Ref3・`Status.talking` を**単一の [`ExecutionSnapshot`] から**導出する。
/// `talk_playable = !snapshot.talk_active` ゆえ「Ref3=`"1"` かつ `Status: talking`」
/// という不整合の組み合わせは構造的に発生しない。
///
/// - Ref0: `now` の 100ns の数 / 36_000_000_000 の 10 進文字列（正典: OS 連続起動時間 hour・眠りの間は数えない）。
/// - Ref1: [`REF1_OFFSCREEN_M1`]（見切れ・emo 領分ゆえ M1 固定）。
/// - Ref2: [`REF2_OVERLAP_M1`]（重なり・同上）。
/// - Ref3: talk 再生可否——`talk_playable==true` なら `"1"`（GET・status 空）、`false` なら
///   `"0"`（NOTIFY・status `talking`）。
///
/// talk 再生中（再生不能時）は NOTIFY（Ref3=0）で発行し、返却スクリプトは構造的に
/// 破棄される（active talk 中に Value が届く経路を発生源から塞ぐ）。
pub fn on_second_change(now: dola::TimePoint, snapshot: &ExecutionSnapshot) -> ShioriCall {
    let talk_playable = !snapshot.talk_active;
    let hours = (now.as_ticks() / TICKS_PER_HOUR).to_string();
    let ref3 = if talk_playable { "1" } else { "0" };
    let references = vec![
        hours,
        REF1_OFFSCREEN_M1.to_string(),
        REF2_OVERLAP_M1.to_string(),
        ref3.to_string(),
    ];
    let status = ExecutionStatus::derive(snapshot);
    if talk_playable {
        ShioriCall::Get {
            id: EventId::Static("OnSecondChange"),
            references,
            status,
        }
    } else {
        ShioriCall::Notify {
            id: EventId::Static("OnSecondChange"),
            references,
            status,
        }
    }
}

/// `OnClose`（GET・Ref0=`reason.as_ref_str()`・利用者起因は Ref1／Ref2＝スコープ番号）。
///
/// 利用者起因（[`CloseReason::User`]）は、終了操作を受けた窓のスコープ番号を Ref1 と Ref2 の
/// 両方へ載せる（例: 相方側の窓なら `["user","1","1"]`）。`system` はスコープを持たないため
/// Ref0 のみ。
pub fn on_close(reason: CloseReason, snapshot: &ExecutionSnapshot) -> ShioriCall {
    let mut references = vec![reason.as_ref_str().to_string()];
    if let CloseReason::User { scope } = reason {
        references.extend([scope.to_string(), scope.to_string()]);
    }
    ShioriCall::Get {
        id: EventId::Static("OnClose"),
        references,
        status: ExecutionStatus::derive(snapshot),
    }
}

/// `OnClose`（**NOTIFY**・ForceQuit の best-effort 通知・Ref0=`reason.as_ref_str()`）。
///
/// 通常握手の [`on_close`] は **GET** を返すので、NOTIFY を要する `force_quit` 用に別に持つ。
/// 通常握手と違い、利用者起因でもスコープ番号（Ref1／Ref2）は載せない（Ref0 のみ）。
/// snapshot は Unloading へ遷移後の会話なしの作り方（`State::snapshot_without_talk`）を渡す。
pub fn on_close_notify(reason: CloseReason, snapshot: &ExecutionSnapshot) -> ShioriCall {
    ShioriCall::Notify {
        id: EventId::Static("OnClose"),
        references: vec![reason.as_ref_str().to_string()],
        status: ExecutionStatus::derive(snapshot),
    }
}

/// `OnMouseMove`（GET・Ref0..6 正典 layout）。
///
/// 撫で入力を SSP/NINIX 準拠の正典 Reference layout で組み立てる純粋関数（副作用なし）。
/// Reference 数は常に 7。
///
/// - Ref0=`x`（ローカル x 座標・**縮約後サーフェス px**・下記「座標空間」節）。
/// - Ref1=`y`（ローカル y 座標・同上）。
/// - Ref2=[`REF2_WHEEL_M1`]（ホイール回転量・M1 固定 "0"）。
/// - Ref3=`scope`（対象スコープ・本体 0／相方 1）。
/// - Ref4=`region`（当たり判定の識別子・不透明転写・`None`→空文字）。
/// - Ref5=`"0"`（移動はボタン押下を伴わないため常に "0"）。
/// - Ref6=[`REF6_DEVICE_MOUSE`]（入力デバイス種・M1 固定 "mouse"）。
///
/// `region` は collision resolver 由来の領域名を意味解釈せず不透明転写する（kanade は
/// 当たり判定名を解釈しない）。
///
/// # 座標空間
///
/// Ref0/Ref1 の値は **縮約後のサーフェス px**（作者定義の合成座標系）であり、Ref4 の当たり判定
/// 識別子が解決された空間と**同一**である。窓 client 物理 px ではない——÷k（実適用の表示スケール）は
/// `areka-emo-present` の `EmoPresenter::hit_region_client` ただ 1 箇所が吸収し、本関数は呼び手
/// （[`crate::msg::MouseInput`] の `x`/`y`）から受けた値を**無変換で** Reference へ載せるだけである。座標契約の
/// 正本は `areka_runtime::hit_region` モジュール冒頭 doc。正典（ukadoc）の `OnMouseMove`
/// Reference0/1 は「ローカル座標」としか規定せず空間を定義していないため、サーフェス px を採ることは
/// areka 側の裁定である。k=1.0 では縮約が恒等ゆえ従前の配信値と完全に一致する。
pub fn on_mouse_move(
    x: i64,
    y: i64,
    scope: u32,
    region: Option<&str>,
    snapshot: &ExecutionSnapshot,
) -> ShioriCall {
    mouse_get(
        "OnMouseMove",
        x,
        y,
        REF2_WHEEL_M1,
        scope,
        region,
        "0",
        snapshot,
    )
}

/// `OnMouseDoubleClick`（GET・Ref0..6 正典 layout）。
///
/// ダブルクリック入力を SSP/NINIX 準拠の正典 Reference layout で組み立てる純粋関数
/// （副作用なし）。Reference 数は常に 7。[`on_mouse_move`] と同一の Reference 構造で、
/// Ref2 が常に "0"・Ref5 がボタン識別（左 "0"／右 "1"）である点のみ異なる。
///
/// - Ref0=`x`／Ref1=`y`（座標・**縮約後サーフェス px**・[`on_mouse_move`] の「座標空間」節と同一契約）。
/// - Ref2=`"0"`（正典で常に "0"）。
/// - Ref3=`scope`（対象スコープ・本体 0／相方 1）。
/// - Ref4=`region`（当たり判定の識別子・不透明転写・`None`→空文字）。
/// - Ref5=`button`（左 [`MouseButton::Left`]→"0"／右 [`MouseButton::Right`]→"1"）。
/// - Ref6=[`REF6_DEVICE_MOUSE`]（入力デバイス種・M1 固定 "mouse"）。
///
/// 座標は Ref4 の当たり判定識別子と同一空間（作者定義のサーフェス px）に揃う。÷k は
/// `areka-emo-present` の `EmoPresenter::hit_region_client` が吸収済みで、本関数は無変換で転写する
/// （正本＝`areka_runtime::hit_region` モジュール冒頭 doc・areka 側の裁定）。
pub fn on_mouse_double_click(
    x: i64,
    y: i64,
    scope: u32,
    region: Option<&str>,
    button: MouseButton,
    snapshot: &ExecutionSnapshot,
) -> ShioriCall {
    let button_ref5 = match button {
        MouseButton::Left => "0",
        MouseButton::Right => "1",
    };
    mouse_get(
        "OnMouseDoubleClick",
        x,
        y,
        "0",
        scope,
        region,
        button_ref5,
        snapshot,
    )
}

/// `OnMouseDragStart`（GET・Ref0..6 正典 layout）。
///
/// [`on_mouse_double_click`] の左ボタンと同じ並び `[x, y, "0", scope, region, "0", "mouse"]`
/// で組み立てる純粋関数。座標は押した位置を呼び手から受け、無変換で載せる（座標空間の契約は
/// [`on_mouse_move`] の「座標空間」節と同一）。今のドラッグは左ボタンでだけ始まるので Ref5 は常に "0"。
pub fn on_mouse_drag_start(
    x: i64,
    y: i64,
    scope: u32,
    region: Option<&str>,
    snapshot: &ExecutionSnapshot,
) -> ShioriCall {
    mouse_get("OnMouseDragStart", x, y, "0", scope, region, "0", snapshot)
}

/// `OnMouseDragEnd`（GET・Ref0..6 正典 layout）。
///
/// 中身は [`on_mouse_drag_start`] と名前だけが違う。座標は終わった位置（離したときは離した位置・
/// 取り消しのときは押した位置）を呼び手から受け、無変換で載せる。
pub fn on_mouse_drag_end(
    x: i64,
    y: i64,
    scope: u32,
    region: Option<&str>,
    snapshot: &ExecutionSnapshot,
) -> ShioriCall {
    mouse_get("OnMouseDragEnd", x, y, "0", scope, region, "0", snapshot)
}

/// マウスの GET の共通の組み立て（Ref0..6 の固定の並び `[x, y, ref2, scope, region, ref5, "mouse"]`・
/// Ref4 の `None` は空文字）。マウスの GET の組み立てはすべてこれを呼ぶ。
#[allow(clippy::too_many_arguments)]
pub(super) fn mouse_get(
    id: &'static str,
    x: i64,
    y: i64,
    ref2: &str,
    scope: u32,
    region: Option<&str>,
    ref5: &str,
    snapshot: &ExecutionSnapshot,
) -> ShioriCall {
    ShioriCall::Get {
        id: EventId::Static(id),
        references: vec![
            x.to_string(),
            y.to_string(),
            ref2.to_string(),
            scope.to_string(),
            region.unwrap_or("").to_string(),
            ref5.to_string(),
            REF6_DEVICE_MOUSE.to_string(),
        ],
        status: ExecutionStatus::derive(snapshot),
    }
}

// ---------------------------------------------------------------------------
// 選択関連イベント（`\q` 選択確定の 4 構築関数）
// ---------------------------------------------------------------------------
//
// # 空参照列の規約（マウス系とは**非対称**）
//
// 付随参照列が空のときは、対応する Reference **位置そのものを作らない**（空文字で埋めない）。
// これは [`on_mouse_move`]／[`on_mouse_double_click`] の Ref4（`region: None` → `""` と
// 転写し**位置は保持**する）とは**逆**の規約である。マウス系は正典 layout が固定長で後続
// Reference（Ref5/Ref6）が続くため位置を維持せねばならないのに対し、選択関連の付随参照列は
// 末尾可変長であり、正典では「位置ごと存在しない」形が定義であるため。
// 両者が同一ファイルに同居する以上、この非対称は意図であって漏れではない。
//
// # 共通リクエストヘッダ
//
// 4 関数すべてが `snapshot: &ExecutionSnapshot` を**必須引数**として受け取り、
// [`ExecutionStatus::derive`] で自ら共通ヘッダを構成する（既存構築関数と同一規律）。
// ヘッダ欠落は「引数を渡さない」という書き方が存在しないため構造上起こらない。

/// `OnChoiceSelectEx`（GET・Ref0=ラベル／Ref1=ID／Ref2 以降＝付随参照列）。
///
/// 正典形（`On` 始まりでない選択肢 ID）カスケードの**先行段**。
///
/// - Ref0=`label`（表示ラベル・不透明転写）。
/// - Ref1=`id`（選択肢 ID・不透明転写）。
/// - Ref2..=`references`（付随参照列を**記述順**のまま）。
///
/// `references` が空なら Ref2 以降の位置を作らず、Reference は Ref0/Ref1 の 2 個で終わる
/// （空文字で埋めない。上記「空参照列の規約」を参照）。
///
/// ラベル・ID・参照列はいずれも意味解釈せず逐語で転写する（トリム・正規化・空要素除去を
/// しない）。
pub fn on_choice_select_ex(
    label: &str,
    id: &str,
    references: &[String],
    snapshot: &ExecutionSnapshot,
) -> ShioriCall {
    select_ex_get("OnChoiceSelectEx", label, id, references, snapshot)
}

/// `OnChoiceSelect`（GET・Ref0=選択肢 ID のみ）。
///
/// 正典形カスケードの**後続段**（先行 `OnChoiceSelectEx` が 204 のときのみ発行）。
/// Reference は常に 1 個で、付随参照列・表示ラベルは載せない。
pub fn on_choice_select(id: &str, snapshot: &ExecutionSnapshot) -> ShioriCall {
    select_get("OnChoiceSelect", id, snapshot)
}

/// `OnAnchorSelectEx`（GET・Ref0=範囲の文字／Ref1=ID／Ref2 以降＝引数）。
///
/// `On` で始まらない ID のアンカーが押されたときに最初に送る。
/// 並びは [`on_choice_select_ex`] と同じで、Ref0 が選択肢のラベルの代わりにアンカーの範囲に
/// 表示された文字になる。引数（`\_a[ID,r2,r3...]` の 2 番目以降）は記述順のまま逐語で載せ、
/// 無ければ Ref2 以降の位置を作らない（上記「空参照列の規約」を参照）。
pub(crate) fn on_anchor_select_ex(
    text: &str,
    id: &str,
    references: &[String],
    snapshot: &ExecutionSnapshot,
) -> ShioriCall {
    select_ex_get("OnAnchorSelectEx", text, id, references, snapshot)
}

/// `OnAnchorSelect`（GET・Ref0=ID のみ）。
///
/// 先に送った `OnAnchorSelectEx` が 204 のときだけ続けて送る。
/// Reference は常に 1 個で、範囲の文字・引数は載せない。
pub(crate) fn on_anchor_select(id: &str, snapshot: &ExecutionSnapshot) -> ShioriCall {
    select_get("OnAnchorSelect", id, snapshot)
}

/// 選択肢とアンカーの「Ex」の共通の組み立て（Ref0=表示された文字・Ref1=ID・Ref2 以降＝引数）。
fn select_ex_get(
    event: &'static str,
    text: &str,
    id: &str,
    references: &[String],
    snapshot: &ExecutionSnapshot,
) -> ShioriCall {
    let mut refs = Vec::with_capacity(2 + references.len());
    refs.push(text.to_string());
    refs.push(id.to_string());
    refs.extend(references.iter().cloned());
    ShioriCall::Get {
        id: EventId::Static(event),
        references: refs,
        status: ExecutionStatus::derive(snapshot),
    }
}

/// 選択肢とアンカーの無印の共通の組み立て（Ref0=ID の 1 個だけ）。
fn select_get(event: &'static str, id: &str, snapshot: &ExecutionSnapshot) -> ShioriCall {
    ShioriCall::Get {
        id: EventId::Static(event),
        references: vec![id.to_string()],
        status: ExecutionStatus::derive(snapshot),
    }
}

/// 任意名イベント（GET・イベント名＝選択肢 ID 逐語・Ref0 以降＝付随参照列のみ）。
///
/// `On` 始まり選択肢 ID の**直接発火 1 段のみ**（先行 Ex／無印を発行しない）。
/// `id` は [`EventId::Choice`] として運ぶ——ゴースト作者が書いた名前を事前登録なしで逐語発火
/// する選択起源カテゴリであり、スケジューラ起源の固定表（[`ALLOWED_EVENT_IDS`]）には載らない。
/// 本関数は `EventId::Choice` を構成する events.rs 側の唯一点である。
///
/// - Ref0..=`references`（付随参照列を**記述順**のまま）。
/// - 表示ラベルと選択肢 ID は Reference に**含めない**（ID はイベント名側が運ぶ）。
///
/// `references` が空なら Reference を 1 個も作らない（空 Vec）。
pub fn on_choice_named(
    id: String,
    references: &[String],
    snapshot: &ExecutionSnapshot,
) -> ShioriCall {
    ShioriCall::Get {
        id: EventId::Choice(id),
        references: references.to_vec(),
        status: ExecutionStatus::derive(snapshot),
    }
}

/// 元のイベント（台詞を返させた GET の ID と Reference の並び）。
///
/// GET を送った時点で控え、応答の後まで覚えておく。`id` は選択肢の任意名も逐語のまま運ぶ
/// （[`EventId::Choice`]）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceEvent {
    pub id: EventId,
    pub references: Vec<String>,
}

/// `OnTranslate`（GET）。
///
/// Ref0＝展開済みの台詞、Ref1＝欠番（[`ABSENT_REFERENCE`]・areka には出所が無い）、
/// Ref2＝元のイベントの ID、Ref3＝元のイベントの Reference をバイト値 1 で連ねたもの
/// （0 個なら空文字列）。Status は呼び手が渡した値をそのまま載せる。要求の出どころは元のイベントの
/// 出どころを引き継ぎ、送り手は areka。
pub fn on_translate(expanded: &str, source: &SourceEvent, status: ExecutionStatus) -> ShioriCall {
    ShioriCall::Get {
        id: EventId::Translate(RequestOrigin::for_translated(&source.id)),
        references: vec![
            expanded.to_string(),
            ABSENT_REFERENCE.to_string(),
            source.id.as_str().to_string(),
            source.references.join("\u{1}"),
        ],
        status,
    }
}

/// SSTP SEND の台本の `OnTranslate` の Ref1（出所＝SSTP SEND・送り手が台本を持つ）。
pub(crate) const REF1_SSTP_SEND_OWNED: &str = "sstp-send,owned";

/// 外から頼まれた任意の名前の GET（`EventId::Sstp`・渡された Reference をそのまま・頼んだ者の出どころ）。
///
/// 許可表に在る名前でも Reference を補わない（0 個なら 0 個）。
/// 本関数は `EventId::Sstp` を構成する唯一点である。
pub(crate) fn sstp_notify(
    id: String,
    references: Vec<String>,
    origin: crate::request_origin::RequestOrigin,
    snapshot: &ExecutionSnapshot,
) -> ShioriCall {
    ShioriCall::Get {
        id: EventId::Sstp(id, origin),
        references,
        status: ExecutionStatus::derive(snapshot),
    }
}

/// `\![get,property]` の返しのイベントの往復に殻が載せる記録の名札（固定のラベル）。
pub(crate) const PROPERTY_EVENT_ORIGIN: &str = "PropertyEvent";

/// `\![get,property]` の返しのイベントの GET（`EventId::Property`・渡された Reference をそのまま）。
///
/// 名前は逐語（`On` で始まらなくてよい）、Reference は欠番を詰めず台本の順。名前と Reference の検査は
/// 呼び手（`change::on_property_event`）が済ませている。本関数は `EventId::Property` を構成する唯一点である。
pub(crate) fn property_event(
    id: String,
    references: Vec<String>,
    snapshot: &ExecutionSnapshot,
) -> ShioriCall {
    ShioriCall::Get {
        id: EventId::Property(id),
        references,
        status: ExecutionStatus::derive(snapshot),
    }
}

/// SSTP SEND の台本の `OnTranslate`（GET・Ref0＝展開済み・Ref1＝[`REF1_SSTP_SEND_OWNED`]・
/// Ref2 以降なし）。
///
/// Ref2・3 の欠番は列を Ref1 で止めて表す。イベントへの応答の翻訳は
/// [`on_translate`] のまま。要求の出どころは台本を頼んだ者のもの。
pub(crate) fn on_translate_sstp(
    expanded: &str,
    origin: RequestOrigin,
    status: ExecutionStatus,
) -> ShioriCall {
    ShioriCall::Get {
        id: EventId::Translate(origin),
        references: vec![expanded.to_string(), REF1_SSTP_SEND_OWNED.to_string()],
        status,
    }
}

/// `OnChoiceTimeout`（GET・Ref0=タイムアウトした選択肢を含むトークの起動スクリプト）。
///
/// Reference は常に 1 個。`script` は選択肢を含むトークの起動スクリプト（`ActiveTalk.script`）
/// を不透明転写する。
pub fn on_choice_timeout(script: &str, snapshot: &ExecutionSnapshot) -> ShioriCall {
    ShioriCall::Get {
        id: EventId::Static("OnChoiceTimeout"),
        references: vec![script.to_string()],
        status: ExecutionStatus::derive(snapshot),
    }
}

// ---------------------------------------------------------------------------
// バルーンの寿命の 3 イベント
// ---------------------------------------------------------------------------
//
// どれも GET。送るかどうかの判断は `schedule/balloon_events.rs` が持ち、本節は
// Reference の並びだけを持つ。Status は送る時点の状態から導く（[`on_choice_timeout`] と同じ）。

/// `OnBalloonBreak`（GET・Ref0=止めたトークの台本・Ref1=スコープ番号の十進・Ref2=空）。
///
/// Reference は常に 3 個。Ref2（中断位置）は今は作らず空で送り、位置は保つ。
// ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnBalloonBreak:1
pub(crate) fn on_balloon_break(
    script: &str,
    scope: u32,
    snapshot: &ExecutionSnapshot,
) -> ShioriCall {
    ShioriCall::Get {
        id: EventId::Static("OnBalloonBreak"),
        references: vec![script.to_string(), scope.to_string(), String::new()],
        status: ExecutionStatus::derive(snapshot),
    }
}

/// `OnBalloonClose`（GET・Ref0=閉じたバルーンに出ていた台本）。
///
/// Reference は常に 1 個。
// ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnBalloonClose:1
pub(crate) fn on_balloon_close(script: &str, snapshot: &ExecutionSnapshot) -> ShioriCall {
    ShioriCall::Get {
        id: EventId::Static("OnBalloonClose"),
        references: vec![script.to_string()],
        status: ExecutionStatus::derive(snapshot),
    }
}

/// `OnBalloonTimeout`（GET・Ref0=時間切れで隠れたバルーンに出ていた台本・Ref1=`0`）。
///
/// 時間切れの時点で待ち時間の残りは無いので Ref1 は常に `0`。
// ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnBalloonTimeout:1
pub(crate) fn on_balloon_timeout(script: &str, snapshot: &ExecutionSnapshot) -> ShioriCall {
    ShioriCall::Get {
        id: EventId::Static("OnBalloonTimeout"),
        references: vec![script.to_string(), "0".to_string()],
        status: ExecutionStatus::derive(snapshot),
    }
}

#[cfg(test)]
#[path = "events_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "events_change_tests.rs"]
mod change_tests;

#[cfg(test)]
#[path = "events_balloon_tests.rs"]
mod balloon_tests;

#[cfg(test)]
#[path = "events_anchor_tests.rs"]
mod anchor_tests;
