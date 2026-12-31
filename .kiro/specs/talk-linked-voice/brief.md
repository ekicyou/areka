# Brief: talk-linked-voice

> 声を 1 本の台詞に結び付ける。クリック待ちモードがオートのときは「文字の表示の終わり」と「声の終わり」の遅いほうから続きの時間を数え、クリックで進めたら声を止め、バックログから聞き直せるようにする。

## Problem

- **開発者**（2026-12-19 `/kiro-discovery`）: 「サウンドノベルと言えば、トークに同期したボイス再生もありますねぇ。ボイス再生が終わることをトリガーに次のトークへ移る自動再生モードとかよくありますね」。
- **ゲームの作者**: 今の取り決めでも、正典の `\_V`（`\_v` の音が終わるまで待つ）と続きの命令で、声が終わってから次へ進む台本は書ける。
  - 書ける例: `\_v[voice/a001.ogg]今日はいい天気ですわね。\_V\![play,next,800]`
  - ただし、次の 3 つができない。
    1. 文字の表示が声より長いときにも、声の終わりだけで進んでしまう。
    2. クリック待ちモードがクリックのとき、待っている間のクリックの扱いと、進めたときに声を止めるか続けるかを、SHIORI が台本を書き分けて表すしかない。
    3. 声と台詞の結び付きが無いので、次へ進んだときに止める声も、バックログから聞き直す声も決まらない。

## Current State

- pasta の取り決め（取り決めの版 1）では、オートのときのクリック待ち時間は続きの命令 `\![play,next,ミリ秒,…]` の引数で決まる。クリック待ちモードなどの設定値は SHIORI が持つ。クリック送り・進める・`\x`・続きの命令は `talk-fast-forward` が持つ。
- 「台詞と結び付く声」と「バックログからの聞き直し」は、ロードマップの「利用統計とノベルゲーム基盤」の節で、取り決め 1 の依頼に無いとして引き受け先の無いまま置いてあった。この spec が引き受ける。
- dola の `CuePlayer` のバリアは `WaitForInput` と `WaitForChoice` だけで、「外の完了を待つ」バリアは無い（`crates/dola/src/cue/command.rs`）。
- 声の終わりの正確な時刻は ✅ `flele` が出す（2026-12-23 着地）。

## Desired Outcome

- 声を 1 本の台詞に結び付けられる。結び付けの書き方（正典の `\_v` をそのまま結び付けるか、areka の命令を足すか）は、要件の段で pasta のセッションと相談して決める。
- クリック待ちモードがオートのとき、続きの命令の時間を「文字の表示の終わり」と「声の終わり」の遅いほうから数える。
- クリックで進めたら、結び付いた声を止める。止めずに続けるかは SHIORI が持つ設定に従う。
- 既読スキップと進める働きでの扱いは、取り決め（音は時間で進む・進める働きは中身を見ない）と食い違わない。
- バックログの項目から、その台詞の声を聞き直せる。
- 声の位置を話し手の窓の位置から決めるか（`flele-spatial-effects` の定位を使うか）を、要件の段で決める。

## Approach

- 声の終わりは `flele` の通知を dola の時刻で受け、台本の側のバリアか続きの命令の時計につなぐ。dola にバリアの種類を足すか、続きの命令の時計の起点を動かすかは設計の段で決める。
- 新しい命令が要るなら pasta の取り決めの版を上げる相談が先になるので、要件の段の最初に pasta のセッションへ相談する。

## Scope

- **In**: 声と台詞の結び付き・オートの基準・クリックで進めたときの止め方・既読スキップと進める働きでの扱い・バックログからの聞き直しの口・命令（要るなら）の受け口と受け口の表の行・決定論のテスト。
- **Out**:
  - 声の再生そのもの（`flele`）
  - 正典の `\_v`・`\_V` の働き（`sound-canon-tags`）
  - クリック送り・続きの命令の仕組み（`talk-fast-forward`）
  - バックログの置き場と一覧の窓（`backlog-canon-store`・`backlog-viewer`）
  - 口パク（`voice-lip-sync`）

## Boundary Candidates

- 声と台詞の結び付き（台本の 1 本ごとの寿命）。
- 声の終わりと台本の時計の継ぎ目（オートの基準）。
- バックログからの聞き直しの口。

## Out of Boundary

- 設定値（クリック待ちモード・声を続けるか）の持ち主は SHIORI。areka は設定画面を持たない。

## Upstream / Downstream

- **Upstream**: `flele`・`sound-canon-tags`・`talk-fast-forward`・`backlog-canon-store`（聞き直しの分）・pasta の取り決めの相談。
- **Downstream**: `voice-lip-sync`（話し手と声の結び付きを使う場合）・`backlog-viewer`（聞き直しの操作）。

## Existing Spec Touchpoints

- **Extends**: なし。
- **Adjacent**: `talk-fast-forward`・`sound-canon-tags`・`backlog-canon-store`・`backlog-viewer`・`parallel-visual-script`（パラレルの台本の声を結び付けるか）。

## Constraints

- 区分 A。版はノベルゲーム基盤（v0.5.0・暫定）で、`play` の命令を使うなら v0.3.0 より後（済み）。
- 規模の見立て: M（10〜14 タスク）。Opus（dola のバリアに触るなら、設計の段で Fable にするかを決め直す）。
- 時刻は正確に（声の終わりと文字の終わりを丸めない・更新が遅れたら過ぎた分だけ進める）。
- 失敗を黙って捨てない。メッセージボックスは出さない。

## 申し送り（flele-spatial-effects より・2026-12-26）

- **定位の口**: `Mixer::set_placement(id, Some(Placement { side, distance }))` と、鳴らす前の `PlayRequest::effects.placement`。`side` は -100（左）〜100（右）、`distance` は 1 までが元の大きさで、それより遠いと距離に反比例して小さくなり、高い音もこもる。`None` で外す。変更は約 30 ミリ秒かけて移る。
- **聞こえ方**: 定位を付けたステレオの音は、左右を平均した 1 つの点から聞こえる。鳴るのは前の左右のスピーカーだけ。バランスは定位の上に重なる。
- **論点**: 窓の位置から `side` と `distance` を求める式は `flele` に無い。声の位置を話し手の窓から決めるなら、この spec が持つ。
- 参照: `.kiro/specs/completed/flele-spatial-effects/design.md` と `crates/flele/README.md` の「Effects」。

## 2026-12-31 棚卸69の再測定（main 137efa233）

- 前提の変化: 先に要る 4 本（`sound-canon-tags`・`click-wait-tag`・`talk-fast-forward`・`backlog-canon-store`）の設計が全部 `main` に在る。この spec の要件と設計は、実装の着地を待たずに書ける。
- 続きの時間を延ばす所は決まっている。`click-wait-tag` の設計は「`WaitSpec::timeout` の数え始めを `WaitTracker::due` の 1 か所で動かす」と書いている。dola に新しい区切りは足さない（`BarrierKind::WaitForRelease` が在る）。
- **見つけた穴**: `sound-canon-tags` の設計は、音に話し手のスコープも台詞の番号も持たせず、声も `Bus::Effect` で鳴らす。声と台詞の結び付きは、この spec が `areka-sound` の一覧に足す。`voice-lip-sync` も同じ結び付きを使う。
- `sakura-embed-directive` の設計は、`TalkMeta::follows_up` を立てる条件を変える。設計で読む。
- 触るファイル: `crates/areka-sound/src/`、待ちの帳簿 `WaitTracker` の在る所、`areka-ghost` の `backlog_store.rs`・`backlog_sink.rs`、新しい命令を作るなら `consumer_ledger.rs`・`impact_table.rs`。
- 規模: 10〜14 タスク。先に要るもの: 上の 4 本の着地（実装の前）。優先度の区分: A。要件定義のモデル: Opus。
- 要件の最初に、pasta のセッションへ相談する。答えを待つ間は、設計が進まない。
