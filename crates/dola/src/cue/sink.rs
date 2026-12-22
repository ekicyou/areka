//! 出力契約（sink）— 演者非依存の**単一**出力契約トレイトと relevance 単一権威。
//!
//! cue 再生ランタイム（`CuePlayer`）から演者への受け渡し口は、**どの演者にも実装できる
//! 単一のトレイト** [`CueSink`] へ統合する。
//! 配送は全 cue を登録 sink 群へ **broadcast** し、どの action を
//! 演じるかの選別は**演者側の relevance 判定**で行うため、型で出力先を 2 分岐する必要が
//! ない（役割分割は broadcast＋演者側 relevance の下では不要）。
//!
//! relevance 判定の権威は [`cue_target_of`] **単一**とし、全演者がこの分類器を共有する
//! （中央 router による事前振り分けに依存しない）。

use std::sync::Arc;

use super::command::{CueCommand, CueTarget, TalkCue};
use super::schedule::OriginNotice;

/// 演者非依存の**単一**出力契約。全表現者（seriko／emo-text／将来の演者）がこの 1 本を
/// 各自 1 実装として持つ。
///
/// `CuePlayer` は登録された全 [`CueSink`] へ cue を **broadcast** する。演者は受け取った
/// 任意の搬送体について、自分が action するか否かを**演者側の relevance 判定**
/// （[`cue_target_of`] が単一権威）で決める——中央 router が事前に振り分けはしない。
/// 担当外の cue でも [`TalkCue::duration`] は honor する（action を無視しても
/// duration は落とさない）。
///
/// `emit` は infallible（`Result` 化しない）。本番アダプタは送出失敗を `tracing::error!` で
/// 観測する（ログ規律は各演者実装の領分）。
pub trait CueSink {
    /// 1 発火を演者へ届ける（[`TalkCue`] は `at`・`actor`・`duration` 込み）。
    ///
    /// broadcast ゆえ演者は自分の担当外 cue も受け取る。action の選別は演者が
    /// [`cue_target_of`] で行い、担当外でも duration は honor する。
    fn emit(&mut self, cue: TalkCue);

    /// strict の台本の合図: `probe` はこの合図の台本の位置に結びついた知らせの口。
    /// 既定は [`emit`](Self::emit) を呼ぶだけ（知らせない・上書きしない受け手の動きは変わらない）。
    /// 上書きする受け手も `emit` と同じ送り出しをちょうど 1 回する（知らせの有無で配送を変えない）。
    fn emit_with(&mut self, cue: TalkCue, probe: &CueProbe) {
        let _ = probe;
        self.emit(cue);
    }

    /// 先渡し: 登録の時点で 1 度だけ呼ばれる。`upcoming` は、この受け手にこれから
    /// [`emit`](Self::emit) で届く合図の全部（配る順・`emit` と同じ値）。区切りと配送の制御は
    /// 含まない。既定は何もしない（上書きしない受け手の動きは変わらない）。
    fn preview(&mut self, upcoming: &[TalkCue]) {
        let _ = upcoming;
    }

    /// 選択待ちの始まり: 再生が選択待ちに入り、その事実を完了の口へ送り終えた後に 1 回だけ
    /// [`CuePlayer::announce_choice_wait`](super::CuePlayer::announce_choice_wait) から呼ばれる。
    /// 再生器の状態の移り（`tick`）の中では呼ばれない。既定は何もしない（上書きしない受け手の
    /// 動きは変わらない）。
    fn choice_wait_began(&mut self) {}

    /// 選択待ちを次の台本へ引き継ぐ（この受け口のトークが終わっても待ちは続く）。既定は何もしない。
    fn choice_wait_kept(&mut self) {}

    /// 引き継ぐはずだった選択待ちが、始まらないまま終わった。既定は何もしない。
    fn choice_wait_dropped(&mut self) {}

    /// 起点の知らせ: 登録の時に最初の起点（[`OriginNotice::first`]）を、どの合図よりも前に 1 度、
    /// その後は起点が置き直されるたびに、合図と同じくその場で登録順に呼ばれる。既定は何もしない
    /// （上書きしない受け手の動きは変わらない）。
    fn origin_set(&mut self, notice: OriginNotice) {
        let _ = notice;
    }
}

/// 合図の受け手が返す知らせ 1 件。dola は中身を解釈しない（どれも不透明な文字列）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CueFinding {
    /// 検出点の名前。
    pub point: &'static str,
    /// 種類の名前（例 `"missing_surface"`）。
    pub kind: &'static str,
    /// 文面。
    pub message: &'static str,
}

/// 合図 1 つに結びついた知らせの口。複製でき、別のスレッドへ渡せる（UI で決まる知らせのため）。
/// 等しさは同じ口か（`Arc` の指す先）で決める。
#[derive(Clone)]
pub struct CueProbe(Arc<dyn Fn(CueFinding) + Send + Sync>);

impl CueProbe {
    /// 知らせを受け取る関数から口を作る。
    pub fn new(report: impl Fn(CueFinding) + Send + Sync + 'static) -> Self {
        Self(Arc::new(report))
    }

    /// 知らせ 1 件を口の持ち主へ渡す。
    pub fn report(&self, finding: CueFinding) {
        (self.0)(finding);
    }
}

impl PartialEq for CueProbe {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for CueProbe {}

impl std::fmt::Debug for CueProbe {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("CueProbe")
            .field(&Arc::as_ptr(&self.0).cast::<()>())
            .finish()
    }
}

/// `CueCommand` → 配送先スロットの relevance 分類（**単一権威**）。
///
/// broadcast された全 cue のうち、どれが**どの演者の担当か**を判定する唯一の場所。
/// 全演者（seriko＝`Shell`／emo-text＝`Balloon`）がこの分類器を共有し、各自の action
/// ゲートをこの分類に一致させる（中央 router に依存しない・演者側 relevance）。
///
/// - `Emote` / `BalloonSurface` → [`CueTarget::Shell`]、
/// - `Text` / `NewLine` / `Clear` / `ClearAll` / `Choice` / `Cursor` / `AnchorBegin` /
///   `AnchorEnd` → [`CueTarget::Balloon`]、
/// - `Custom`（`\!` 汎用コマンドキャリア）は**型レベルでは** `None`。ただしこれは
///   「誰も action しない」ではなく、**消費者の名前自己選別**への委譲を意味する——
///   dola はコマンド名の語彙を一切持たず、実際の担当消費者は結線層（areka）の各消費者が
///   自らのコマンド名リテラルで自己選別して決める。
/// - **どの演者の担当でもない `Wait`**（action を持たず duration のみ）も `None`。ただし
///   こちらは委譲でなく**真に担当演者が居ない**（Custom の `None` とは理由が異なる）。
///
/// バルーン面切替（`BalloonSurface`）はサーフェス消費系＝表示系（seriko 行き）ゆえ
/// [`CueTarget::Shell`] へ分類する。文字状態機械（`Balloon`＝emo-text）へ流すのは
/// 誤配線。`Custom`／`Wait` を除き、全域写像で `None`（配送不能）へは落ちない。
///
/// なお文字の層（emo-text）は `\s`（`Emote`）と名前の形の `\b`（数値として読めない
/// `BalloonSurface`）を、行き先を決めるために読む（演じるのではない）。分類は `Shell` のまま
/// で、演じるのは seriko だけ。
///
/// 明示的な variant ごとの match（catch-all を置かない）により、将来 variant を追加した
/// 際にコンパイラが本関数の網羅性を強制的に再検討させる（分類漏れを型で塞ぐ）。
pub fn cue_target_of(command: &CueCommand) -> Option<CueTarget> {
    match command {
        CueCommand::Emote { .. } => Some(CueTarget::Shell),
        CueCommand::BalloonSurface { .. } => Some(CueTarget::Shell), // 表示系＝seriko
        CueCommand::ShowSurface { .. } => Some(CueTarget::Shell),
        CueCommand::Text(..) => Some(CueTarget::Balloon),
        CueCommand::NewLine { .. } => Some(CueTarget::Balloon),
        CueCommand::Clear => Some(CueTarget::Balloon),
        // 全スコープ消去はテキスト表現者（バルーン）の担当（Clear と同系）。
        CueCommand::ClearAll => Some(CueTarget::Balloon),
        CueCommand::Choice { .. } => Some(CueTarget::Balloon),
        // カーソル位置指定（`\_l`）はバルーン系表現者（emo-text）が消費する。
        CueCommand::Cursor { .. } => Some(CueTarget::Balloon),
        // アンカーの開き・閉じ（`\_a`）は文字の層（emo-text）が範囲として消費する。
        CueCommand::AnchorBegin { .. } => Some(CueTarget::Balloon),
        CueCommand::AnchorEnd => Some(CueTarget::Balloon),
        // Custom（`\!` 汎用キャリア）の型レベル分類は None＝担当未定。ただし
        // 「誰も action しない」ではなく、消費側が名前で自己選別する（dola は
        // コマンド名の語彙を持たない）。
        CueCommand::Custom { .. } => None,
        // Wait は action を持たない純粋な待ち＝どの演者の担当でもない（全員が action を
        // 無視し duration のみ honor する）。委譲先を持つ Custom とは別理由で `None`＝
        // 真に担当演者が居ない。
        CueCommand::Wait => None,
    }
}
