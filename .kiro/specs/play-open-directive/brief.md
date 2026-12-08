# Brief: play-open-directive

> 決まりの正本: `doc/ideas/play-layer-folders-2026-11-28.md` の 2.8（劇を始める入口 ④）。

## Problem

- **ゴーストの作者**: デスクトップのゴーストの台詞から、劇を開きたい（例: ゴーストが「新しいお話があるよ」と言って劇を開く）。`play-package` の入口（メニュー・インストールの直後・起動の引数）は、どれも利用者の操作から始まり、台本からは開けない。

## Current State

- 劇の入れ物と入口 3 つは `play-package` が作る。
- ghost 層は play 層を引かない向きに置く（`doc/ideas/play-layer-folders-2026-11-28.md` の 1 章）。

## Desired Outcome

- ゴーストの台本の areka だけの命令（仮 `\![open,play,識別子]`。名前と形は要件の段で決める）で、識別子の劇を開ける。劇は `ghost-material-metadata` の探す順で解く。
- 命令は本体の側で受ける。ghost 層は play 層を引かない。
- どのゴーストがどの劇を開いてよいか（許諾）を決め、許されない時は開かずに記録に残す。
- 開く劇がもう開いていれば、その窓を前に出す（`play-package` の決まり）。見つからなければ開かずに記録に残す。

## Approach

台本の受け口で命令を拾い、本体の側の劇を開く口（`play-package` の入口と同じ道）へ渡す。

## Scope

- **In**: 命令の読み・受け口・本体の側へ渡す道・許諾の決まりと記録・決定論テスト。
- **Out**: 劇の入れ物と入口 3 つ（`play-package`）・全画面の許可（`fullscreen-consent`）。

## Boundary Candidates

- 命令の受け口（ghost 層）と、劇を開く口（本体の側）。
- 許諾の判断。

## Out of Boundary

- 劇の起動そのもの。

## Upstream / Downstream

- **Upstream**: `play-package`。
- **Downstream**: なし。

## Existing Spec Touchpoints

- **Extends**: なし。
- **Adjacent**: `ghost-call`（ゴーストを呼ぶ命令）・`consumer_ledger.rs`（命令の受け口の表）。

## Constraints

- 正典のタグの意味を変えない（areka だけの命令として足す）。
- 区分 A・ノベルゲーム基盤の段・入口 ①〜③ の後。

> **pasta の取り決め（取り決めの版 1）からの依頼 07「劇を開く」**（依頼書: https://github.com/ekicyou/pasta/blob/main/doc/areka-requests/07-play-open.md ・食い違えば pasta の `book/src/reference/baseware-contract.md` が正・0.7.0 には要らない・フェーズ 3 の後半）: 命令の形は `\![play,open,識別子]`（areka だけの命令）。どのゴーストがどの劇を開いてよいかは areka が決める（この spec の許諾）。取りやめること: 仮の形 `\![open,play,識別子]`（正典の `\![open,…]` の名前空間に areka の意味を足さないため）。

## 2026-12-08 申し送り: pasta の用語の読み替え

この brief は、ノベルの働きを pasta の用語表（pasta の `.kiro/steering/novel-terms.md`）の言葉で書く。日付の付いた設計メモ（`doc/ideas/` の下）と `.kiro/steering/roadmap-history.md` は古い言葉のままなので、次の読み替えで読む。

- 早送り → **進める**（読み手が押して、今の 1 本の先へ進めること。`\![play,fastforward]` は「進める命令」。areka がバルーンのクリックで先へ進めるのも同じ働き。キーを押している間の送りは「キーを押している間だけ速く進める働き」と書く）
- 高速再生 → **既読スキップ**（`\![play,fastmode,1]`・`0` は「既読スキップモードの入切」。「スキップ」は単独で使わず、必ず「既読」を付ける）
- 並走・待たない印 → **パラレル**（パラレルの流れ・パラレルの区間。綴り `\![parallel]`・`\![parallel,1]`・`\![parallel,0]` は変わらない。spec のセッションを同時に走らせる意味の「並走」は別の語で、そのまま使う）
- オートの時間 → **クリック待ち時間**（「オート」は単独の名前にせず、クリック待ちモードの値〈オート・クリック〉としてだけ使う）
- セーブ・ロード → **保存・読込**（DLL や辞書を読むことは「読み込み」と書いて分ける）
- 物語（演じている中身） → **演劇**（`type,play` の入れ物の「劇」とは別）
- 名前の種類は 3 つ: モード（「〜モード」で値を渡し、続く）・命令（その場で 1 回）・ト書き（その 1 本に効く）。要件ではこの区別で名付ける。
- pasta の取り決めの章（`book/src/reference/baseware-contract.md`）の見出しが 2 つ変わる: 「続き・早送り・高速再生」→「続き・進める・既読スキップ」、「並走」→「パラレル」。見出しへ飛ぶリンクを足すときは新しいアンカー（`#続き進める既読スキップ`・`#パラレル`）を使う。
