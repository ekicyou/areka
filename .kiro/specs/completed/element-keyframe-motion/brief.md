# Brief: element-keyframe-motion

> 文法の正本は [doc/keyframe-grammar.md](../../../../doc/keyframe-grammar.md)。この spec は、シェルの側（element とアニメーションの行）で当てたキーフレームの、数の値を動かして見せる所を作る。

## Problem

シェルの作者は、髪が揺れる・体が呼吸する・表情が出たときに跳ねる、といった滑らかな動きをシェルだけで付けたい。今できるのは、絵のコマを描いて切り替えることだけで、コマとコマの間はつながらない。

## Current State

- SERIKO は animation の番号ごとに「今のコマ 1 枚」と整数の位置を渡すだけ（`crates/areka-emo-compose/src/pattern.rs:47-128`）。合成のメモの鍵は面・着せ替え・コマで、容量は 3（`crates/areka-emo-present/src/cache.rs:53-63`）。動く値をここに入れると毎フレーム外れる。
- 面の切り替えは `\s` → `DisplayCommand::Show{scope, surface_id, binds, pattern}` → `apply_show`（`crates/areka-emo-present/src/presenter/show.rs:59`）。「切り替えか、コマ送りか」も時刻も運ばない。同じ相手への連続した指令は最後の 1 件に畳む（`crates/areka-runtime/src/frame/drain_resnap.rs:165-203`）ので、1 フレームの中の A→B→A は見えない。
- 面をまたいで時計を続ける前例は、部品の時計だけ（`crates/areka-seriko/src/parts.rs`）。element 単位の時計は無い。
- wintf の `tick_dola_animators_in_world`（`crates/wintf/src/ecs/dola/mod.rs:218`）は World の全部を刻むので、席ごとに回る相の中には置けない。

## Desired Outcome

`--keyframe,ゆれ` と書いた element と、`animation10.keyframe,ゆれ` と書いたまとまりが、文法のとおりに動く。いくつ当てても決まった順に重なる。表情が替わっても呼吸は続きから動き、回数の決まった動きは絵が出るたびに頭から動く。`option,shared` の定義は、スコープの中で動きが 1 つだけ作られ、その名前を当てた絵の全部が同じ値で動く。表情が替わっても頭に戻らず、無作為の間も揃ったまま続く。何も当てていないシェルでは、今と費用も見え方も同じ。

## Approach

動き 1 つごとに dola の変数を 1 つ持たせ、出てきた値を重ねる計算だけを areka が持つ。出た答えは、計画を作り直さずに `element-transform-draw` の口へ渡して節に直に当てる。動きの台帳は「サーフェスの切り替えをまたぐ物」として、スコープごとに持つ。

## Scope

- **In**: 動きの台帳（相手・名前・始まり・出どころ）・重ね方（`add`・`replace`・順）・単位の換算（`em`・`%`・割合）・変形の中心・`clipping`・`alpha` の収め方・シェルの側で当てた動きの始まりと引き継ぎと頭からのやり直し・`option,shared` の定義の動きを分け合うこと（台帳の見分けの鍵を「スコープとキーフレームの名前」にする・その名前を当てた絵が初めて出たときに始め、シェルかゴーストが替わるまで続ける・無作為の間は動きが 1 回ごとに引いた物を全部の絵が使う・変形の中心は絵ごと）・子エレメントの中の動き・アニメーションのまとまり・サーフェス自身（`keyframe,名前` の行。位置・倍率・透過度で、変形の中心の既定は足元）・シェルの切り替えで消すこと・フレームの起床（動いていないときは起こさない）・決定論のテスト（時刻を注入）・画素の読み戻しのテスト・§8 の行。
- **Out**: `image`（`element-keyframe-image`）・台本から当てること（`keyframe-script-control`）・バルーン（`balloon-window-keyframe`）・行き先へ変える正典のタグ（`window-timed-directives`）。

## Boundary Candidates

- 重ねる計算（純粋な関数）。
- 動きの台帳と引き継ぎ。
- 節へ当てるフレームの相。

## Out of Boundary

- 値を時間で変える式（dola）。文字の読み取り（`keyframe-definition`）。

## Upstream / Downstream

- **Upstream**: `dola-keyframe-playback`・`keyframe-definition`・`element-transform-draw`・`surface-overflow-draw`。
- **Downstream**: `element-keyframe-image`・`keyframe-script-control`・`balloon-window-keyframe`。

## Existing Spec Touchpoints

- **Extends**: なし。
- **Adjacent**: `seriko-animation-options`（`shared-index` で面をまたいで続ける）・`seriko-interval-combinations`・`shell-hover-animation`（seriko の再生）・`shell-multi-compose`。

## Constraints

- 1 フレーム遅らせない。面が替わったフレームで、動きの値も同じフレームに乗ること。
- 動いている間はサーフェスの面を描き直す。待機の負荷の門を悪くしない（呼吸のように終わらない動きが常に在るシェルを想定して測る）。
- 部品ごとに別の時計を持たない。全部が 1 つのフレームの時刻から決まる。
- SERIKO の再生とキーフレームの動きは、型も台帳も別に持つ（コマが替われば合成の計画を作り直し、キーフレームの値は計画を作り直さずに毎フレーム節に当てるため）。揃えるのは 3 つ: 時刻は同じ 1 つのフレームの時刻から決める・値を時間で変える式は dola に置く（SERIKO のコマの待ちは移さない）・`\s` をまたいで続く物（SERIKO の `shared-index` とキーフレームの `option,shared`）はスコープごとに持ち、シェルかゴーストが替わったら消す。
- サーフェス自身の変形の中心は、`--transform-origin` が書いていなければ `point.basepos`（書いていなければ幅の真ん中・下端）。宣言された `point.basepos` を読む仕事は `surfaces-basepos` の持ち物で、先に着いていなければ既定の足元だけを使う。
- 規模の見立て: 22〜28 タスク。

## 要件の段で決めること

1. 「絵が出るたびに頭から」の判定をどこで行うか（1 フレームの中の A→B→A を、描く側だけでは見落とす）。
2. 同じサーフェスをもう一度指したとき（`\s[0]` の最中に `\s[0]`）に、回数の決まった動きをやり直すか（推し: やり直さない。絵は出たまま）。
3. 窓を隠している間・最小化の間の扱い（推し: 時計は進み、描かない）。
4. 終わらない動きが在るときのフレームの速さ（毎フレームか、刻みを粗くするか）。測ってから決める。
5. 分け合う動きを当てた絵が 1 つも見えていない間も、動きを台帳に残すか（推し: 残す。時計は進み、描かない。消すのはシェルかゴーストが替わったときだけ）。

## 申し送り（element-transform-draw より・2026-12-23）

`element-transform-draw` は着地した。設計は `completed/element-transform-draw/design.md`。

- 値を渡す口は `EmoPresenter::set_target_looks`（`crates/areka-emo-present/src/presenter/looks.rs`）。毎回、その対象に当てる値の全部を渡す（組から消えた対象は、値を外したことになる）。表示の指令の後、同じフレームの相の中で呼ぶ。本番に呼び手はまだ無く、実機の画面で確かめるのはこの spec が初めてになる。
- 値が前と同じなら描き直さない。値だけが変われば計画を組み直さない（合成メモが捨てられた直後の 1 回を除く）。まとまりや全体に値が付くとコマごとに節の形が変わり、メモリの確保が起きる。終わらない動きの負荷を測るときに見る。
- 対象を隠している間に置いた値は、次に表示したときから効く。それまで `dump_surface` は、隠す前に最後に映した値で描く。論点: 「窓を隠している間の扱い」（要件の段で決めること 3）で、この見え方でよいか。
- 論点: まとまりとサーフェス全体の `clipping` は、対象の範囲の左上から数える（同 spec の要件 9.9）。`doc/keyframe-grammar.md` の 3 章は element の数え方（元の画像の中の位置）しか書いていないので、使えるようになる版で書き足すかを決める。
- 論点: 2 枚以上の絵を持つまとまりの中の 1 枚を切り抜き、親を拡大すると、切り口が補間でぼける（同 9.9 の例外）。
- 実 GPU で 1 度だけ試したとき、斜めに回した切り抜きの縁の近くで 1 画素だけ α が 247（期待 255）だった。WARP では出ない。原因は調べていない。回した絵を実機で確かめるときに見る。
- `blend-dither` の絵を動かしても、点の並びはその場に残る（`dissolve-dots-fixed-to-target` が直した）。描くたびに、絵が掛かる 256 画素の格子 1 つにつき作業用の絵を 2 回描く。1 フレームで描き直す範囲が 2 つ以上に分かれると、点の絵を作り直すことがある。費用は測っていないので、`blend-dither` の絵が動き続ける場面の負荷を測る。

## 申し送り（`overlap-offscreen-events` より・2026-12-24）

- 絵へ後から当てる値（位置・倍率・回転）を、見切れと重なりの判定に入れるかは、この spec の設計で決める。`overlap-offscreen-events` の判定は、値を当てる前の絵だけを見る。
- 入れるなら、`OutlinePx` を求める段で値を矩形に掛け、値の変化を次の判定から反映する。
- 出どころ: `overlap-offscreen-events/design.md`「設計の議論で決めたこと」の 5。

## 申し送り（`keyframe-definition` より・2026-12-24）

- 次の 2 つの記録は、動かす側であるこの spec が残す。相手が受けられない `target` と、1 回が 100 ミリ秒より短い `infinite` である。受けられる値は相手で決まり、1 回の長さは当てる側のオプションで変わる。短すぎる `infinite` は dola の再生の口が断るので、断られたときに記録する。`keyframe-definition` は、受けられない `target` の参照もそのまま渡す。`time` の行が無い定義は `keyframe-definition` が読み込みのときに記録し、長さ 0 で渡すので、`--time` を書かずに `infinite` で当てれば短すぎる `infinite` にも当たる。
- 定義は `ShellTarget::keyframes()`（`areka-emo-present`）か `EmoWorld::keyframes()` が返す `ShellKeyframes` の `surface(id)` で引く。部品として置かれたサーフェスも、その番号で同じ値を引く。
- 定義の身元（`KeyframeDef` の `shell` と `name` の組）は、1 度の読み込みの中でだけ通じる。`shell` の `SetId` は、その読み込みでシェルを並べた位置だからである。
- `alpha` の値は、負の値や `100%` を超える値も書かれたまま渡る（`%` の無い 1 を超える数だけは `keyframe-definition` が捨てる）。0%〜100% に収めるのはこの spec である。
- 出どころ: `completed/keyframe-definition/requirements.md` の「決めたこと」10、`completed/keyframe-definition/design.md`「動かす側への渡し方」。

## 申し送り（`surface-overflow-draw` より・2026-12-26）

はみ出しに要る余白の見積もりと、余白をいつ広げ、いつ戻すかは、この spec が決める。出どころは `surface-overflow-draw` の `requirements.md`「Boundary Context」と `design.md`「TargetOverflow」。

### 決まり

- 見えている間は、余白をなるべく変えない。余白はできれば対象が見える前に決め、変える回数を少なくする。呼吸のように値が行き来する動きでは、動きの全体が収まる余白を 1 度渡し、コマごとに渡し直さない。

### 呼ぶ口

- `EmoPresenter::set_target_overflow(world, target, OverflowMargin { left, top, right, bottom })`（`crates/areka-emo-present/src/presenter/overflow.rs`）。原寸のピクセル・絵の向き。上限に収めた後の値が `Ok` で返る。装着していない対象では `error!` を残して `PresentError::TargetNotAttached` を返す。今の値は `target_overflow(target)` で読める。
- 呼ぶ位置: `Update` の中で、表示の指令の後、`UISetup` より前。`set_target_looks` と続けて呼ぶ（2 つの順は問わない）。シェルの中の箱も同じフレームで合わせるには、`run_text_scale_phase` より前に呼ぶ。後に呼ぶと箱だけ次のフレームになる。
- 呼んだ後、同じ相で当たりを尋ねない（描き直すまで前の絵が残る）。フレームを起こす（`TickWaker`）のは呼び手である。
- 余白は次に渡すまで保たれ、シェルかゴーストが替わると 0 に戻る。同じ値を渡し直しても、窓の書き込みも描き直しも起きない。
- 一度表示した後に隠れている対象では、その場で効く。見える前に余白を決めるときは、隠れている間に渡す。
- 一度も表示していない対象へ渡すと 0 が返り、値は最初の表示と同じフレームに効く。
- 話し始めに手前へ出す判定（`full_screen_over`）は、余白を含まない立つ矩形でモニタを決める。余白だけが隣のモニタに載り、そこで全画面のアプリが前面に在ると、はみ出した絵がその上に出うる。
- 上限: 1 辺は外形の長い方の辺の長さ。全体は、原寸でも表示の倍率を掛けた後でも一辺 16,384 px・面積 2^25 px（この値のまま変えない）。サーフェスか倍率が変わると、渡した値から計算し直すので、上限のために渡し直さなくてよい。

### 実機で測った結果

環境は Intel Arc（メモリを CPU と分け合う）、200%（主）と 150%。断りの無い項目の手順と値は、`surface-overflow-draw` の `verification/README.md` に在る。

- ずれ: 見えている間に左か上の余白を 120 回替え、11 回で絵が余白の幅だけ 1 コマ（7.7〜8.8 ms）ずれた。次のコマで戻り、立つ矩形は変わらない。
- 所要: 窓の大きさの変更 1 回は、途中に倍率の知らせが届いた回だけ 120 Hz の 1 コマ（8.3 ms）を越えた（最大 11 ms）。検体 `pilot-window-overflow` で測った。
- GPU のメモリ: 面積の上限まで広げる（5472×6132 px）と、余白 0 より待ちで 349.7 MiB、動きで 580.0 MiB 増える（`Shared Usage`）。負荷はほぼ同じだった。

### 確かめていないこと

- 100% の画面。
- 表示の倍率を設定で変えたときに、倍率の知らせがいつ届き、モニタの倍率の読みが新しい値を返すか。
- メモリが独立した GPU でのメモリと負荷。

### 見直しが要る論点

- 傾けたまとめの縁の薄さ: 縦横とも傾けたまとめ（回転や `skew`）の中の絵は、逆行列の `f32` の誤差で、縁の画素が 1/16 ほど薄くなりうる。余白の有無によらない。まとめの 1 枚の範囲は `sheet_aabb`（`crates/wintf/src/ecs/graphics/visual/draw/builder.rs`）が同じ誤差を丸めるが、中の絵の項は丸めていない。直すと、動かしていない傾いた絵の画素も変わる。この spec は傾けたまとめを動かすので、直すかどうかと、画素が変わってよい範囲を決める。

## 2026-12-31 棚卸69の再測定（main 137efa233）

- 前提の変化: `keyframe-definition` が着地した。設計が当てにする型（`ShellKeyframes`・`KeyframeDef`・`PlayOptions`・`TargetKeyframes`・`ElementKey`・`AppliedKeyframe`）は、設計のとおりの名前と形で `crates/areka-emo-compose/src/keyframe/` に在る。`ShellTarget::keyframes()` と `EmoWorld::keyframes()` は `&Arc<ShellKeyframes>` を返す。`AppliedKeyframe` の中身は `def()` と `options()` で読む。
- 見つけた穴: `talk-fast-forward` の設計も、`frame/drain_resnap.rs` の同じ畳みの部分（`PresentDrainBuffers`・`DrainFold`・`drain_present_commands`・`MAX_DRAIN_PER_FRAME`）を `frame/present_drain.rs` へ移す。この spec の移し先は `frame/drain_fold.rs`。先に着地した側のファイルを後の側が使い、2 つ作らない。
- 触るファイル: 移すテストの 4 つの木（本体の `runtime_tests/`・`session_tests/`・`placement_tests/`、runtime の `placement_tests/`）には触らない。`areka-runtime` の `lib.rs` と `frame.rs` のテストの宣言は、`crate-tangle-tests-home` も直す。
- 順: `text-reveal-keyframe` とは dola の `timeline_manager/keyframe.rs`・`facade_keyframe.rs` と `keyframe/{mod,stack}.rs` が重なる。先に着地した側の `stack` を、後の側が使う。
- 規模: 51 タスク。初めの 1.4・1.5 と終わりの 11.2 は、静かな PC での測り（1 回 7 分）。1.4 の結果で続けるかを決める。
