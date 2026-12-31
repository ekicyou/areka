# Brief: keyframe-script-control

> 文法の正本は [doc/keyframe-grammar.md](../../../doc/keyframe-grammar.md)。この spec は 5 章の台本の側と 6 章（割り込みと終わり方）を作る。

## Problem

ゴーストの作者は、話の中身に合わせてキャラクターを動かしたい。「はーい」と言いながら腕を上げる、驚いて跳ねる、呼吸を止める。シェルの側に書いた動きは表情に付いてくるだけで、台本からは始めることも止めることもできない。

## Current State

- `\!` の命令は、台本の組み立てでは長さ 0 の合図になり、時刻を進めない（`crates/areka-sakura/src/compile.rs:281-287`）。受け手は名前で自分の物を選ぶ（`\![move]` の例: `crates/areka-runtime/src/move_cue.rs:226-401`）。
- `\s` の指令と `\![…]` の指令は別の線で UI へ届き、別のフレームに割れうる（`crates/areka-runtime/src/frame.rs:273-274`）。
- **`--wait` の前例が無い**。台本の時刻を進めるのは `\_w` と文字だけ。待ちの区切りは 2 種類（`\x` と選択肢・`crates/dola/src/cue/runtime.rs:218-219`）。キーフレームの長さはシェルの定義に在り、台本の組み立ては知らない。間が無作為なら先に決まらない。
- 字句解析はカンマで必ず割り、守れるのは引数ごと `"…"` で包んだ形だけ（`crates/areka-parsers/src/sakura/lexer.rs` の `scan_bracket_args`）。
- 読み手が台本を先へ進める機能はまだ無い（`talk-fast-forward`）。dola の `conclude_tagged` は areka の使い手が 0。
- シェルの切り替えは `finish_shell`（`crates/areka-runtime/src/frame/switch.rs:654-768`）、ゴーストの切り替えは結線ごとの作り直し。
- `check_script` の表は `CANONICAL_ROWS`（`crates/areka-runtime/src/consumer_ledger.rs:339-411`）。

## Desired Outcome

`\![keyframe,start,…]` と `\![keyframe,stop,…]` が文法のとおりに働く。キーフレームを 1 つも書いていない今までのシェルでも、`\![keyframe,start,,hop]` でキャラクターが跳ねる。無い名前を書いても台詞は止まらない。

シェルに定義が無くても、`\![transition,腕,rotate,30deg,--time=400ms,--easing=ease-out]` と書けば、その element が今の値からその値へ変わり、そのまま残る。`default` で戻る。

## Approach

受け手を 1 つ足し、UI スレッドで名前を解いて、`element-keyframe-motion` の台帳に「台本が当てた動き」を足す・消す。値とオプションの読み手は `keyframe-definition` の物を使う。待ちは、合図を受けた側が「終わった」を台本の再生へ返す新しい区切りとして作る（長さを先に計算しない。無作為の間や途中の `stop` でも正しく終わる）。

## Scope

- **In**: `\![transition,…]`（行き先・時間・形だけ。`@` と `default`。値はキーフレームの下に敷く）・`start`・`stop` の読み取り・相手の探し方（固有名・アニメーションの名前・空欄）・シェル全体に当てること（位置・倍率・透過度。回転・せん断・切り抜きは余白の仕組みが動くのを見てから足す＝ここでは「まだ使えない」と記録する）・再生のオプションと `--transform-origin`・始め直し・ゆっくり止める・シェルの側の動きを止めて止めたままにする・同じ名前の絵への引き継ぎ・`option,shared` の定義を `start` したとき（頭からやり直さず、今の動きの値をその相手にも使う）と `stop` したとき（その相手だけを止め、ほかの絵の動きは続く）・相手が見えない間の時計・`--wait`・台本の終わりをまたぐこと・シェルとゴーストの切り替えで消すこと・`\s` と同じ台本の中の順（`\s[5]\![keyframe,start,腕,…]` が新しい表情の腕に当たること）・始めた台本の印（先へ進めたときに終わりの姿へ飛ばすための口）・`check_script` の表・§8 の行・決定論のテスト・実機の確かめ。
- **Out**: 相手 `balloon`（`balloon-window-keyframe`）・先へ進める機能そのもの（`talk-fast-forward`）・正典のタグの `--easing`（`window-timed-directives`）・`\![anim,…]` と `\![bind,…]`。

## Boundary Candidates

- 命令の受け手と名前の解決（`areka-runtime`）。
- 待ちの区切り（`dola` の cue・`areka-sakura` の再生）。
- 台帳への出し入れと終わり方。

## Out of Boundary

- 動きの計算と描画。新しいイベント（終わりの知らせは `--wait` と `\![raise,…]` で書く）。

## Upstream / Downstream

- **Upstream**: `element-keyframe-motion`。
- **Downstream**: `balloon-window-keyframe`。

## Existing Spec Touchpoints

- **Extends**: なし。
- **Adjacent**: `window-timed-directives`（`--wait` を先に作るなら、同じ待ちの区切りを使う。先に着いた方が作る）・`talk-fast-forward`・`parallel-visual-script`（パラレルの台本から当てられるか）・`seriko-script-triggers`（`\![anim,…]`・名前で指すこと）・`check-script-arg-checks`。

## Constraints

- 無い名前・読めない値で、台詞を止めない。必ず記録する。
- `--wait` で台本が永久に止まる道を作らない（`infinite`・途中の `stop`・シェルの切り替え・相手が消えたとき）。
- 1 フレーム遅らせない。
- `transition` は dola の今の直接の口（`start_direct`。始まりを省けば今の値から）で足りる見込み。
- 規模の見立て: 23〜29 タスク。30 を越えるなら、`--wait` を要件で切り出す。

## 要件の段で決めること

1. `--wait` の間に読み手がバルーンをクリックしたとき（今の割り込みの決まりに従うか）。
2. `\s[-1]` で隠したキャラクターに当てた `--wait`（推し: 時計は進むので、そのまま終わりまで待つ）。
3. パラレルの台本（`parallel-visual-script`）から当てた動きの印（どの流れが始めたか）。

## 2026-12-23 棚卸60の再測定（main 4a5ba9dd）

- 前提の変化: 長さの先に決まらない処理を待つ区切りは、`window-timed-directives` が作った。`crates/dola/src/cue/command.rs` の `BarrierKind::WaitForRelease` で台本を止め、`CuePlayer::resolve_release` で解く。`--event=` つきの `\![move]` が使っている（`crates/areka-sakura/src/{timed, compile, drive}.rs`）。`--wait` はこれに乗せ、新しい区切りを作らない。区切りに着く前に届いた解きも 1 つ覚えるので、すぐ終わる動きでも止まらない。
- 長さの決まる `--wait`（`\![transition,…]` の `--time`）は、`TimedTiming::script_wait` のように、台本の組み立てのときに長さを足す形が前例。
- 台本が始めた変化を終わりの値へ飛ばす前例も在る（`crates/areka-runtime/src/frame/timed_window.rs` の `conclude_talk`。始めたトークの番号で見分ける）。「始めた台本の印」はこれに倣う。
- 触るファイル: `crates/areka-runtime/src/{consumer_ledger.rs 462, frame.rs}` と受け手の新しいファイル・`crates/areka-sakura/src/{timed, compile, drive}.rs`。
- 先に要るもの: `element-keyframe-motion` の設計（動きの台帳）・`keyframe-definition` の設計（値とオプションの読み手）。着手中の `parallel-visual-script` が台本の再生と待ちを何本もの流れに分けるので、その設計が main に入ってから待ちの所を設計する。
- 規模: 23〜29 タスク（`--wait` が軽くなった分、下の端に寄る）。優先度の区分: A。要件定義のモデル: Opus（待ちも飛ばしも前例に乗る）。
- 古くなった記述: Current State の「`--wait` の前例が無い」「待ちの区切りは 2 種類」「`conclude_tagged` は areka の使い手が 0」、Approach の「新しい区切りとして作る」、行の番号。

## 申し送り（`keyframe-definition` より・2026-12-30）

- 合成シェルでは、名前の表がシェルごとに 1 つ在る（`ShellKeyframes::table`＝自前・`table_of`＝書いたシェル）。借りたサーフェスに台本から当てる名前をどちらの表で引くかを、要件で決める。
- 出どころ: `completed/keyframe-definition/design.md`「fold」。
