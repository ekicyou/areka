# Brief: voice-lip-sync

> 口パク。声の音量に合わせて、話している人の口のサーフェスを動かす。声が無いときは今どおり文字の表示で動かす。

## Problem

- **開発者**（2026-12-19 `/kiro-discovery`）: 「トークに同期した」声の話の中で、口パクを起票に含めると決めた（「含める」）。
- **ゲームの作者**: ボイスつきのノベルでは、声の大きさに合わせて立ち絵の口が開き閉じする演出が定番になっている。今の areka は、文字の表示に合わせて口を動かす正典の `talk` のアニメーションしか持たない。

## Current State

- 正典の SERIKO の `talk` アニメーションは、文字の表示に合わせて口を動かす（areka は `areka-seriko` で再生する）。
- 声の音量は `flele-spatial-effects` の音量計が時刻つきで出す（未着手）。

## Desired Outcome

- 声が鳴っている間は、その声の音量で話し手の口のサーフェスを切り替える（何段で切り替えるか・閾値・滑らかさは要件の段で決める）。
- 声が無いときは、今どおり文字の表示で口を動かす。両方あるときにどちらを使うかを決めてある。
- どの声がどの話し手（スコープ）のものかの結び付きを決めてある（`talk-linked-voice` の結び付きを使うか、声を鳴らしたときのスコープを使うか）。
- 口のサーフェスをシェルの作者がどこに書くか（正典の `talk` の定義を流用するか、areka の拡張のキーを足すか）を決めてある。

## Approach

- 音量の値は `flele-spatial-effects` の音量計から UI の側へ送り、SERIKO の側で毎フレーム読む。値の送り方（プッシュかプルか）は「変わった時点が分かるならプッシュ」の決まりで設計の段に決める。
- 正典の `talk` との兼ね合いとシェルの書き方は、ukadoc を引き直してから要件の段で決める。

## Scope

- **In**: 音量から口のサーフェスへの写し方・声と話し手の結び付き・`talk` のアニメーションとの切り替え・シェルの書き方（要るなら拡張のキー）・決定論のテスト。
- **Out**: 音量計そのもの（`flele-spatial-effects`）・声の再生（`flele`）・声と台詞の結び付き（`talk-linked-voice`）・音素から口の形を決めること（母音の解析）。

## Boundary Candidates

- 音量の受け渡し（音声のスレッドから UI の側へ）。
- 口のサーフェスの切り替え（SERIKO の側）。

## Out of Boundary

- 表情の切り替え（台本の `\s` の意味は変えない）。

## Upstream / Downstream

- **Upstream**: `flele-spatial-effects`（音量計）・`talk-linked-voice`（話し手との結び付きを使う場合）。
- **Downstream**: なし。

## Existing Spec Touchpoints

- **Extends**: なし。
- **Adjacent**: `areka-seriko` の `talk` のアニメーションを触る spec・`actor-enter`（スコープの人の入れ替え）。

## Constraints

- 区分 A。版はノベルゲーム基盤（v0.5.0・暫定）で、`flele-spatial-effects` の後。
- 規模の見立て: M（8〜12 タスク）。Opus。
- 描画は GPU（D2D）の今の経路のまま。音量を読むために毎フレームの重い処理を足さない。
- 失敗を黙って捨てない。音量が届かないときは文字の表示で動かす。

## 申し送り（flele-spatial-effects より・2026-12-26）

- **音量の口**: 音量は `Mixer::loudness(id)` で読む（呼び手が読みに行く形で、通知は来ない）。`PlayRequest::effects.metered` か `Mixer::set_metered` で、測るよう先に頼んでおく。
- **値**: 0〜100 の大きさ（RMS・いちばん大きいチャンネル）と、測った時刻（`flele::now()` と同じ時計）。音声の処理の区切り（ふつう 10 ミリ秒）ごとに変わる。EQ とこもらせるフィルタの後、定位と音量の前で測るので、声の音量を下げても値は変わらない。
- **0 と `None`**: 一時停止とシークの間は 0。読み込み中・デバイスが無い・測るよう頼んでいない・加工を作れなかったときは `None`（分からない）。`None` のとき口をどう動かすか（文字の表示へ戻すか）は、この spec の要件の段で決める。
- 参照: `.kiro/specs/completed/flele-spatial-effects/design.md` と `crates/flele/README.md` の「Effects」。

## 2026-12-31 棚卸69の再測定（main 137efa233）

- 前提の変化: `flele-spatial-effects` は着地した。`sound-canon-tags` の設計も `main` に在る。
- **見つけた穴**: `sound-canon-tags` の設計のままでは、この spec に要る物が 3 つ足りない。どれもこの spec が足す。
  1. 音の受け口は合図のスコープを見ない。どの話し手の声かが残らない。
  2. `\_v` もループ以外の音も同じ系統 `Bus::Effect` で鳴る。声と効果音の見分けが無い。
  3. `Mixer` は `areka-sound` の中に閉じている。音量を頼む口（`set_metered`）と読む口（`loudness`）を外へ出し、背骨のどの層がつなぐかを決める。`areka-runtime` は `areka-sound` を使わない約束である。
- 触るファイル: `crates/areka-sound/src/`（受け口・一覧・公開の口）、`areka-seriko`（`talk.rs`・`actor.rs`）、つなぐ層（`areka-session` の見込み）、シェルの書き方を足すなら `areka-parsers`。`talk.rs` は `choice-marker-styling` が書き換え、`talk-flow-tags` も触る。
- 規模: 8〜12 タスク。先に要るもの: `sound-canon-tags` の着地（実装の前）。話し手との結び付きは、`talk-linked-voice` と同じ形にする。先に設計した側が決める。優先度の区分: A。要件定義のモデル: Opus。
