//! `LogSink`／`DiscardSink` — 診断既定の記録先コンポーネント（単一出力契約 [`areka_sakura::contract::CueSink`]（＝`dola::cue::CueSink`））。
//!
//! `LogSink` は発火内容を `tracing` へ構造化出力するだけの、複製可能（`Clone`）な診断既定実装。
//! 蓄積フィールドを一切持たない unit 相当構造体で、旧 sakura の `MockSink`（テスト用・無限蓄積）を
//! 本番へ置かないための最小実装。
//!
//! `boot` は可変長 sink（`Vec<Box<dyn BootCueSink>>`）を持つが、診断既定では登録列の**先頭だけ**を
//! `LogSink` で記録し、残りは破棄専用の `DiscardSink` で埋める。broadcast で全 cue が登録された全 sink へ
//! 配られるため、複数スロットを `LogSink` にすると 1 cue が複数回ログされる（二重ログ）。
//! `LogSink`＋`DiscardSink` の対（診断既定 `vec![LogSink, DiscardSink]` 相当）で **cue ごと 1 回ログ**にする。
//!
//! # `BootCueSink`（可変長 sink の boot 契約）
//!
//! `boot` が受け取る sink は演者数に依らない可変長 `Vec<Box<dyn BootCueSink>>` である。
//! [`BootCueSink`] は `CueSink + Clone + Send + 'static` へ blanket impl されるため、`LogSink`／`DiscardSink` 等の
//! 既存 sink は**無改変で適合**する。dispatcher は talk 起動ごとに [`BootCueSink::clone_box`] で各 sink の
//! 独立インスタンスを取得し、per-talk の `spawn_talk` へ `Vec<Box<dyn CueSink + Send>>` として手渡す
//! （登録順＝broadcast 順＝決定論）。

pub use areka_sakura::talk_path;
pub use areka_talk::{GhostPlace, ParallelId, TalkMeta, TalkRunner, TalkSender};

use areka_sakura::contract::{CueCommand, CueSink, ScriptOrigin, TalkCue, TalkId};
use areka_talk::ReleaseLine;

/// `boot` が要求する複製可能 sink。
///
/// `CueSink + Clone + Send + 'static` を満たす全ての型へ blanket impl されるため、
/// 既存の [`LogSink`]／[`DiscardSink`] や演者 sink（seriko／emo-text）は本 trait を
/// **何も実装せずに**満たす。dispatcher は保持する `Vec<Box<dyn BootCueSink>>` の各要素を
/// talk 起動ごとに [`clone_box`](BootCueSink::clone_box) で複製し、per-talk の `spawn_talk` へ
/// `Vec<Box<dyn CueSink + Send>>` として手渡す（凍結像の刻印点・登録順＝broadcast 順）。
///
/// 上位境界 `CueSink + Send` を持つため、`Box<dyn BootCueSink>` は
/// `Box<dyn CueSink + Send>` へ trait upcast できる（per-talk 手渡し時の型合わせ）。
pub trait BootCueSink: CueSink + Send {
    /// 自身の複製を trait object として返す（per-talk 複製の口。`Clone` を直接 supertrait に置けないための clone シム）。
    fn clone_box(&self) -> Box<dyn BootCueSink>;

    /// この複製が受け持つトークの番号・出どころ（`StartTalk::origin`）・付帯情報（`StartTalk::meta`）。dispatcher が
    /// トークの起動ごとに、複製の直後・最初の cue より前に 1 回だけ呼ぶ。既定は何もしない——一括の実装に乗る既存の
    /// 受け口は振る舞いが変わらない。これらが要る受け口は `Clone` を持たずに本 trait を自分で実装して上書きする。
    fn begin_talk(&mut self, _talk_id: TalkId, _origin: ScriptOrigin, _meta: &TalkMeta) {}

    /// 区切りを解く指示を dispatcher の受け箱へ入れる送り口。dispatcher が起動の時、最初の伝言を扱う前に
    /// 登録された受け口へ 1 回だけ渡す。既定は何もしない。区切りを解く札を作る受け口だけが上書きして、
    /// 送り口を自分の複製へ写す。
    fn bind_release_line(&mut self, _line: &ReleaseLine) {}

    /// この複製が受け持つパラレルの流れ。流れの複製の直後、最初の cue より前に 1 回だけ呼ぶ。
    /// 流れの複製には `begin_talk` を呼ばない。既定は何もしない。
    fn begin_flow(&mut self, _flow: ParallelId, _origin: ScriptOrigin, _meta: &TalkMeta) {}
}

impl<T> BootCueSink for T
where
    T: CueSink + Clone + Send + 'static,
{
    fn clone_box(&self) -> Box<dyn BootCueSink> {
        Box::new(self.clone())
    }
}

/// 診断既定の sink。発火のたびに `tracing::info!(target: "ghost-sink", ...)` で
/// `at`（発火時刻）・`actor`（話者スコープ）・`command_kind`（コマンド種別）を
/// 構造化出力するだけで、状態を一切蓄積しない（無限に稼働し続けても安全）。
///
/// 演者非依存の**単一の出力契約** [`areka_sakura::contract::CueSink`]（＝`dola::cue::CueSink`）を実装する
/// （`boot` の broadcast 登録先が要求する形）。broadcast された全 cue を構造化ログへ落とすだけ。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LogSink;

impl LogSink {
    /// 新しい `LogSink` を生成する（保持する状態はない）。
    pub fn new() -> Self {
        Self
    }
}

impl CueSink for LogSink {
    fn emit(&mut self, cue: TalkCue) {
        tracing::info!(
            target: "ghost-sink",
            event = "emit",
            fire_time = %cue.fire_time,
            at = %cue.at,
            actor = %cue.actor,
            command_kind = command_kind(&cue.command),
            "talk cue emitted (production default LogSink)"
        );
    }
}

/// 破棄専用の診断 sink（単一出力契約 [`areka_sakura::contract::CueSink`] を実装する）。
///
/// `boot` の可変長 sink 列のうち、診断既定の非記録スロットを埋める no-op sink。診断既定 boot は
/// `vec![LogSink, DiscardSink]` 相当で結線し、`LogSink` を単一の記録先として **cue ごと 1 回ログ**を成立させる
/// （複数スロットを `LogSink` にすると二重ログになる）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DiscardSink;

impl DiscardSink {
    /// 新しい `DiscardSink` を生成する（保持する状態はない）。
    pub fn new() -> Self {
        Self
    }
}

impl CueSink for DiscardSink {
    fn emit(&mut self, _cue: TalkCue) {}
}

/// `CueCommand` の variant 名を返す（ログの `command_kind` フィールド用）。
///
/// 明示的な variant ごとの match により、dola が将来 variant を追加した際に
/// コンパイラが再検討を強制する（catch-all を置かない・`contract::cue_target_of`
/// と同じ流儀）。
fn command_kind(command: &CueCommand) -> &'static str {
    match command {
        CueCommand::Text(_) => "Text",
        CueCommand::Clear => "Clear",
        CueCommand::Emote { .. } => "Emote",
        CueCommand::Choice { .. } => "Choice",
        CueCommand::Custom { .. } => "Custom",
        CueCommand::NewLine { .. } => "NewLine",
        CueCommand::BalloonSurface { .. } => "BalloonSurface",
        CueCommand::ShowSurface { .. } => "ShowSurface",
        CueCommand::Cursor { .. } => "Cursor",
        CueCommand::Wait => "Wait",
        CueCommand::ClearAll => "ClearAll",
        CueCommand::AnchorBegin { .. } => "AnchorBegin",
        CueCommand::AnchorEnd => "AnchorEnd",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use areka_sakura::contract::ActorKey;
    use dola::{TimePoint, TimeSpan};
    use log_capture_kit::CapturedEvent as CanonicalEvent;
    // `actor` は `%cue.actor`（Display 経由）で `record_debug` に届くので `field_str` では落ちる。
    use crate::test_log_capture::label_of;
    use tracing::Level;

    // ---- テスト専用ログ捕捉ヘルパ ----
    // 捕捉窓は crate 内の唯一の窓口 `crate::test_log_capture::capture_events` へ寄せ、共有 crate
    // `log-capture-kit` へ委譲する。自前の `with_default` 捕捉は、別スレッドが先に発行点を踏むと callsite の
    // interest が `never` へ焼き付いて捕捉 0 件になり得る（機序は `log_capture_kit` の crate doc）。

    #[derive(Debug, Clone)]
    struct CapturedEvent {
        target: String,
        level: Level,
        at: Option<TimeSpan>,
        actor: Option<String>,
        command_kind: Option<String>,
    }

    impl CapturedEvent {
        /// 共有機構の正準イベントから、本テストが照合する形へ変換する。
        ///
        /// `at` は `Display` の字面（7 桁の秒）で載るので、`FromStr` で型へ戻す（読めない値なら `None` になり、テストは落ちる）。
        fn from_canonical(ev: &CanonicalEvent) -> Self {
            Self {
                target: ev.target.clone(),
                level: ev.level,
                at: label_of(ev, "at").and_then(|value| value.parse::<TimeSpan>().ok()),
                actor: label_of(ev, "actor"),
                command_kind: label_of(ev, "command_kind"),
            }
        }
    }

    /// `f` を実行し、その間にテストスレッドで発行された `tracing` イベントを捕捉して返す。
    fn capture<F: FnOnce()>(f: F) -> Vec<CapturedEvent> {
        crate::test_log_capture::capture_events(f)
            .iter()
            .map(CapturedEvent::from_canonical)
            .collect()
    }

    fn sample_cue(at: TimeSpan, actor: &str, command: CueCommand) -> TalkCue {
        TalkCue::scheduled(
            TimePoint::ZERO,
            at,
            ActorKey::from(actor),
            command,
            TimeSpan::ZERO,
        )
    }

    /// `CueSink::emit` が構造化ログを 1 件発火し、`at`／`actor`／`command_kind` が期待どおり載ることを検証する。
    #[test]
    fn emit_logs_structured_event_with_at_actor_and_command_kind() {
        let mut sink = LogSink::new();
        let cue = sample_cue(
            TimeSpan::from_millis(1500),
            "0",
            CueCommand::Text("hello".into()),
        );

        let events = capture(|| {
            CueSink::emit(&mut sink, cue.clone());
        });

        assert_eq!(events.len(), 1, "1 回の emit で 1 件のログが出ること");
        let event = &events[0];
        assert_eq!(event.target, "ghost-sink");
        assert_eq!(event.level, Level::INFO);
        assert_eq!(event.at, Some(TimeSpan::from_millis(1500)));
        assert_eq!(event.actor.as_deref(), Some("0"));
        assert_eq!(event.command_kind.as_deref(), Some("Text"));
    }

    /// 別の cue（`NewLine`）でも `CueSink::emit` が同じ構造化ログを出すことを検証する。
    #[test]
    fn emit_logs_structured_event_for_newline_cue() {
        let mut sink = LogSink::new();
        let cue = sample_cue(
            TimeSpan::from_millis(3250),
            "1",
            CueCommand::NewLine { ratio: 1.0 },
        );

        let events = capture(|| {
            CueSink::emit(&mut sink, cue.clone());
        });

        assert_eq!(events.len(), 1);
        let event = &events[0];
        assert_eq!(event.target, "ghost-sink");
        assert_eq!(event.at, Some(TimeSpan::from_millis(3250)));
        assert_eq!(event.actor.as_deref(), Some("1"));
        assert_eq!(event.command_kind.as_deref(), Some("NewLine"));
    }

    /// 全 `CueCommand` variant が期待どおりの `command_kind` へ写ることを確認する。本体の `command_kind` は
    /// catch-all を持たないので、variant が増えるとコンパイラが直しを迫る。このテストへの追加は手で行う。
    #[test]
    fn command_kind_covers_every_cue_command_variant() {
        assert_eq!(command_kind(&CueCommand::Text("x".into())), "Text");
        assert_eq!(command_kind(&CueCommand::Clear), "Clear");
        assert_eq!(
            command_kind(&CueCommand::Emote {
                key: "smile".into()
            }),
            "Emote"
        );
        assert_eq!(
            command_kind(&CueCommand::Choice {
                id: "yes".into(),
                text: "はい".into(),
                references: vec![],
            }),
            "Choice"
        );
        assert_eq!(
            command_kind(&CueCommand::Custom {
                command: "fade".into(),
                params: dola::DynamicValue::Null,
            }),
            "Custom"
        );
        assert_eq!(command_kind(&CueCommand::NewLine { ratio: 1.0 }), "NewLine");
        assert_eq!(
            command_kind(&CueCommand::BalloonSurface { key: "2".into() }),
            "BalloonSurface"
        );
        assert_eq!(
            command_kind(&CueCommand::ShowSurface { id: 2100 }),
            "ShowSurface"
        );
        assert_eq!(
            command_kind(&CueCommand::Cursor {
                x: "5em".into(),
                y: "2lh".into(),
            }),
            "Cursor"
        );
        assert_eq!(command_kind(&CueCommand::Wait), "Wait");
        assert_eq!(command_kind(&CueCommand::ClearAll), "ClearAll");
        assert_eq!(
            command_kind(&CueCommand::AnchorBegin {
                id: "OnJump".into(),
                references: vec![],
            }),
            "AnchorBegin"
        );
        assert_eq!(command_kind(&CueCommand::AnchorEnd), "AnchorEnd");
    }
}
