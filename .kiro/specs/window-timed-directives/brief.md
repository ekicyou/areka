# Brief: window-timed-directives

> 2026-11-19 `/kiro-discovery` で起票。出どころは、ghost_dev の「ぱすた開発」セッションが開発者の発注で書いた台本「席替え」（今の SSP だけで遊べるノベル）。開発者「同じ台本を SSP でも areka でも動かす」「areka 環境に実装の起票投げておいてね」。開発者は 2026-11-19 に、この形（1 本にまとめる・v0.4.0）を承認した（「推奨で起票」）。

## Problem

- **ゴーストの作者**: 窓を「すべらせて移す」「ふっと消して現す」「大きくして戻す」を、正典のタグで書いても areka では動かない。
  - `\![move,…,--time=500]` は、時間をかけずに最終位置へすぐ飛ぶ。
  - `\![set,scaling,…]` と `\![set,alpha,…]` は、時間つきでも時間なしでも、何も起きない。
- **台本「席替え」**（ぱすたが、遊ぶ人のデスクトップを教室に見立てて、窓ごと席を移る）は、この 3 つを全部使う。SSP 2.9.34 では動く（透明度と大きさの `--time` は「ノベルゲーム(pasta)」セッションが実機で確かめた）。
- **持ち主が居ない**: 時間つきの指令は、`sakura-time-directives` が範囲から外して roadmap の覚え書きへ戻した（D 群・「消費する者が現れたら引き取る」）。`element-animation-easing` の議題 1 も「土台を誰が持つか」のまま残っていた。今回、消費する者が現れた。

## Current State

起票のときの実測（main `e382b09b0`）:

- **`\![move]`**: 位置は実装済み（完了 `areka-P0-move-canon`）。名前付きの形と旧い位置の形、基準 `screen`・`primaryscreen`・`me`・`global`・スコープの番号、参照点を解く。**時間だけが残り**で、`time>0` は最終位置へすぐ置いて `warn!`（`move_arg_substituted`）を残す（`crates/areka-runtime/src/move_cue_args.rs` の `TimedMoveImmediate`・網羅台帳 `doc/ukadoc-coverage/ledger/sakura-script.toml` の `\![move]` は `degraded`）。
- **`\![moveasync]`・`\![moveasync,cancel]`**: 受け手が無い（台帳は `absent`・持ち主は空）。
- **`\![set,scaling]`**（3 つの形）・**`\![set,alpha]`**: 受け手が無い（台帳は `absent`）。台帳の持ち主の欄は `sakura-time-directives` のままだが、同 spec は範囲から外している（同 brief の 84・116 行）。
- **倍率の土台は在る**: 表示の倍率は「アプリの倍率 × DPI の倍率」の掛け算で、アプリの倍率の席は 1 倍に固定のまま空いている（`crates/areka-emo-present/src/scale.rs` の `ScalePolicy`）。絵の拡大は GPU が行い、当たり判定は押された点を倍率で割ってから見る（`crates/areka-emo-compose/src/scale.rs`・`hit.rs`）。
- **倍率を知らせる道も在る**: `currentghost.scope(ID).scaling` と `OnShellScaling`（完了 `shell-scale-linkage`）。
- **台本の時刻**: 1 本の台本は、読んだ時に時刻の表に直す。時刻が進むのは、字と待ちのタグのぶんだけ（`crates/areka-sakura/src/compile.rs`）。時間つきの指令のぶんを進める口は無い。
- **正典（ukadoc を 2026-11-19 に引き直した）**:
  - `\![move]`・`\![moveasync]`: 「`--time=移動時間`」「移動時間はミリ秒単位。移動時間を省略、もしくは0を指定した場合は瞬時に移動」。`\![moveasync]` は「指定座標まで非同期移動」「動作途中に `\![moveasync,cancel]` で停止することができる」（`https://ukatech.shillest.net/ukadoc-spec/list_sakura_script.html#bang-moveasync.note`）。
  - `\![set,alpha,数値,オプション]`: 「0～100で透過度を変更する。0で完全透明、100で不透明。100超は100にクランプされる。負値は値変更なしの再描画のみ」「ゴースト終了まで有効」。`--time=ミリ秒`（省略時・負値は 0）・`--wait`（完了まで待つ。省略時は非同期・SSP 2.7.52 以降）（同 `#bang-set-alpha`）。
  - `\![set,scaling,倍率]`・`\![set,scaling,横倍率,縦倍率]`・`\![set,scaling,横倍率,縦倍率,オプション]`: 「単位%。ユーザの設定する倍率を100％とした倍率。負数の指定が可能で、-100でその軸方向に反転する」「ゴースト終了まで有効」。オプションは `--time`・`--wait`（同 `#bang-set-scaling`・`#bang-set-scaling-3`）。
  - どれも、変化の速さの形（イージング）は書いていない。

## Desired Outcome

- `\![move]` の `--time`（と旧い形の時間の欄）で、窓が指定の時間をかけて最終位置へ移る。台本は、移り終わるまで先へ進まない。
- `\![moveasync]` で、台本を止めずに窓が移る。`\![moveasync,cancel]` で途中で止まる。
- `\![set,scaling,…]` で、そのスコープの絵の倍率が変わる（時間なし・`--time`・`--wait`）。倍率は「遊ぶ人の倍率 × タグの倍率」で、`currentghost.scope(ID).scaling` と `OnShellScaling` に出る。
- `\![set,alpha,…]` で、そのスコープの絵の透明度が変わる（時間なし・`--time`・`--wait`）。
- 倍率と透明度は、ゴーストが終わるまで残る（正典どおり）。
- 動き方は既定で等速。形を選ぶ書き方（`--easing`）は下の「件 1」（`element-animation-easing` の dola の側の語彙を使う）。
- 台本「席替え」が、SSP と同じ見た目で動く。
- 読めない値は、トークを止めずに既定へ置き換えて記録する（`\![move]` の今の決まりと同じ）。

## Approach

- **1 本にまとめる**（2026-11-19 開発者の承認）。3 つの指令は「窓の単位の値を、時間をかけて変える」という同じ仕事で、触る場所が同じ（小さい起票は触る場所でまとめる決まり）。`element-animation-easing` に入れる案は採らなかった（覚書の段の重い spec に混ざる）。
- **時刻の表に長さを書く**: 待つ形（`\![move]` の時間・`--wait`）は、読んだ時に長さが分かるので、台本の時刻をそのぶん進める（`sakura-time-directives` の D 群の設計: 「envelope duration へ転写し offset を進める・moveasync は 0」）。待たない形は、始めるだけで時刻を進めない。
- **値は台本の時計で動かす**: 途中の値は、始まりの時刻と長さから毎フレーム計算する（1 フレーム遅らせない・時刻は正確に）。途中に次の指令が来たら、そのときの途中の値から続ける。
- **倍率**: 空いている「アプリの倍率」の席に、タグの倍率を掛ける。`shell-balloon-scale-setting`（遊ぶ人の倍率）と同じ席なので、掛け算の順と持ち方を合わせる。
- **段**: v0.4.0（開発者 2026-10-17「アニメーションに絡むのは、dola の改造後」）。置く波は次の棚卸で決める。

## Scope

- **In**: `\![move]` の時間（名前付きの `--time` と旧い形の時間の欄）・`\![moveasync]`・`\![moveasync,cancel]`・`\![set,scaling]` の 3 つの形・`\![set,alpha]`・`--time` と `--wait`・台本の時刻を進める所・途中の値の計算（等速）・倍率と透明度をゴーストの終わりまで持つ所・`currentghost.scope(ID).scaling` と `OnShellScaling` への反映・読めない値の置き換えと記録・`check_script` の表（`consumer_ledger.rs`）への登記・網羅台帳の持ち主の付け替えと `doc/COMPAT_ARCHITECTURE.md` の行・決定論のテスト。
- **Out**: 速さの形の語彙・式・読み手そのもの（`element-animation-easing`＝dola の側。台本の `--easing` は件 1 で In）・遊ぶ人の倍率の設定（`shell-balloon-scale-setting`）・演劇の舞台（ウィンドウモード）の中のアクターの位置・大きさ・透明度（pasta の取り決め `novel-areka-contract` の `play` の命令と転換＝`shell-multi-compose`）。**舞台を開かない演劇**（デスクトップに浮いたまま 1 行ずつ進む）は、位置・大きさ・透明度を正典のタグで出す、と 2026-11-19 に開発者が決めた（pasta の骨子 `final-model-2026-11-19.md` の 8 章・議題 5）ので、その分はこの spec が受ける（In）。前の文面「演劇では正典の `--time` を使わない」は、議論の途中の案で、決定ではなかった・`\![sound,wait]`・`\![wait,syncobject]`（C 群の残り）・SERIKO のコマ間をつなぐ書き方。

## Boundary Candidates

- 引数の読みと、時刻の表へ長さを書く所（`crates/areka-sakura/src/compile.rs`・`crates/areka-runtime/src/move_cue_args.rs`）。
- 時間をかけた移動（`crates/areka-runtime/src/move_cue*.rs`・`crates/areka-placement/`）。
- 倍率の席と透明度（`crates/areka-emo-present/src/scale.rs`・表示の経路）。
- 倍率の知らせ（`crates/areka-runtime/src/scope_scale.rs`・`crates/areka/src/ghost_session_scope_scale.rs`）。

## Out of Boundary

- 窓の位置の決まり（参照点・基準・吸い付き）は `areka-P0-move-canon` のまま変えない。
- 絵の拡大の式と当たり判定の逆算（`ScaleRatio`）は変えない。

## Upstream / Downstream

- **Upstream**: v0.2.0 の時刻の土台（✅ `dola-interrupt-ticks`）。完了済みの `areka-P0-move-canon`・`shell-scale-linkage`・`areka-P0-window-link-directives`（組にした窓は一緒に動く）。
- **Upstream（棚卸54から）**: `element-animation-easing`（dola の口・`DolaAnimator` の結線・速さの形の語彙と読み手）。
- **Downstream**: `shell-balloon-scale-setting`（表示倍率 × タグの倍率）・`currentghost-property-others`（途中の値を返すかどうか）・台本「席替え」。

## Existing Spec Touchpoints

- **Extends**: なし（完了済みの `areka-P0-move-canon` の「時間の部分」の残りを引き取る）。
- **Adjacent**: `sakura-time-directives`（台本の時刻のほかの指令・同じ `compile.rs`）・`element-animation-easing`・`shell-balloon-scale-setting`・`parallel-visual-script`（パラレルの側に `\![move]` を書けるかは同 brief の議題）・`talk-fast-forward`（進める時の時間つきの指令の扱い）・`scope-currentmonitor-property`（席替えの台本が一緒に使う）。

## Constraints

- 区分 A（開発者が起票を頼んだ）・v0.4.0。
- 規模の見立て: M（12〜16 タスク）。Opus。
- 意味は ukadoc から輸入する。ukadoc で読めない点は、議題にする前に SSP の MCP で測る（下の議題）。
- 1 フレーム遅らせる解は取らない。時刻は正確に扱う。
- 失敗を黙って捨てない（読めない値・効かなかった指令は記録に出す）。メッセージボックスは出さない。
- 台本「席替え」の本文は ghost_dev のリポジトリの物で、areka のリポジトリへ写さない。

## 要件の段で決めること（議題の候補）

1. **負の倍率（反転）**: 正典は「-100 でその軸方向に反転」。絵の裏返しと当たり判定の逆算が要る。この spec に入れるか、追跡の spec に分けるか。
2. **透明度と当たり判定**: 窓を薄くしたとき、クリックの当たり（今は絵の α ≥ 0.5）に透明度を掛けるか。SSP で測る。
3. **待つ `\![move]` の途中のクリック**: 読み手が台本を先へ進めたときは、最終位置へ飛ばす（決定・[doc/keyframe-grammar.md](../../../doc/keyframe-grammar.md) の 6 章）。中断のときの扱いは残る。
4. **バルーン**: 倍率と透明度をバルーンにも掛けるか（SSP で測る。倍率は `shell-balloon-scale-setting` の「バルーンも連携する」と合わせる）。
5. **途中の値**: 変化の途中に `currentghost.scope(ID).scaling` を読んだら、途中の値か終わりの値か。`OnShellScaling` を途中で送るか。
6. **ゴーストの切り替え・終了・`\![reset]`** のときの、動いている途中の指令と、残っている倍率・透明度の扱い。
7. （決定）**`--easing` の名前と値の書き方**（件 1）: 名前は `--easing`。値は CSS のイージング関数だけ。カンマを含む値は、引数ごと二重引用符で包む形（`"--easing=cubic-bezier(0.2,0,0,1)"`）で受ける。書かなければ等速。正典のタグに areka だけのオプションを足してよい（書いたときだけ働き、正典の意味は変えない）。正本は [doc/keyframe-grammar.md](../../../doc/keyframe-grammar.md) の 5 章。
8. （決定）**読めない `--easing`**（件 1）: 等速で動かし、記録する。

> **2026-11-20 開発者との議論の決め**（全文は `doc/ideas/novel-decisions-2026-11-20.md`）: 値を時間で変える仕組みは、dola が持つ（開発者「イージングはdolaの仕事」）。この spec の Approach の「途中の値は、始まりの時刻と長さから毎フレーム計算する」は、areka の中に手書きする意味ではなく、dola の口を使う形で読む。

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

## 件 1: 台本の --easing（2026-12-09 棚卸54で `element-animation-easing` から移した・区分 C）

出どころは `element-animation-easing` の段 2（2026-10-12 開発者「さくらスクリプトからエレメントにイージング指示が出せたらよいのに」）。棚卸54で同 spec を dola の側だけに組み直し、台本の側をこの spec へ移した（時間をかける指令の持ち主がここなので、引数を読む所が同じ）。

### Problem

- ゴーストの作者が、時間をかける指令に速さの形を添えられない。例えば、窓を「すっと動き出してゆっくり止まる」ように寄せたいとき、`\![move,--X=-200,--Y=0,--time=800,--base=me,"--easing=cubic-bezier(0.2,0,0,1)"]` や、ふっと消える `\![set,alpha,0,--time=600,--easing=ease-in]` と書きたいが、正典に形の指定は無く、この spec の本体だけでは等速でしか動かない。

### Current State

- ukadoc の `\![move]`・`\![moveasync]`・`\![set,alpha]`・`\![set,scaling]` は、どれも速さの形を書いていない（上の Current State の正典の節）＝`--easing` は areka 独自の書き方になる。
- 台本の引数を読む所（`crates/areka-runtime/src/move_cue_args.rs`）は `--easing` を知らない。`\![set,alpha]`・`\![set,scaling]` の読み手はこの spec の本体が作る。
- 速さの形の型・式・文字列の読み手は、まだ無い（dola の `crates/dola/src/easing.rs` は名前つき 31 語と 1 次元のベジェだけで、CSS の形を読めない）。これを持つのは `element-animation-easing`（dola の側）。

### Desired Outcome

- `\![move]`（名前付きの形）・`\![moveasync]`・`\![set,alpha]`・`\![set,scaling]` の `--time` に並べて `--easing=…` を書くと、その形で値が変わる。書かなければ今までどおり等速。
- 値は CSS のイージング関数と同じ意味（`linear`・`ease`・`ease-in`・`ease-out`・`ease-in-out`・`cubic-bezier(…)`・`steps(…)`・`linear(…)`）で読む。読む仕事は `element-animation-easing` の読み手 1 つに任せ、ここで別の読み手を作らない。
- 読めない値は、トークを止めずに記録を残す。
- `check_script` が `--easing` を知っている引数として扱う。網羅台帳と `doc/COMPAT_ARCHITECTURE.md` §8 に areka 独自の書き方として載る。

### 決めること

- 名前（`--easing` か CSS のプロパティ名の形か）と、カンマを含む値の包み方 → 上の議題 7。
- 読めない値の扱い → 上の議題 8。
- 旧い位置の形の `\![move]`（名前の無い欄の並び）にも形を添えられるようにするか（欄を足すと正典の欄の数とずれる）。推しは名前付きの形だけ。

### Scope

- **In**: 4 つの指令の `--easing` を読むこと・dola の口へ形を渡すこと・読めない値の記録・`check_script` の表への登記・網羅台帳と §8 の行・決定論のテスト（時刻を注入して途中の値が形どおりか）。
- **Out**: 速さの形の語彙・式・読み手（`element-animation-easing`）。pattern定義のコマ間の形（後の使い手）。

### 触るファイル

- `crates/areka-runtime/src/move_cue_args.rs` と、この spec の本体が作る `\![set,alpha]`・`\![set,scaling]`・`\![moveasync]` の引数の読み手。
- `crates/areka-runtime/src/consumer_ledger.rs`（引数の表）・網羅台帳 `doc/ukadoc-coverage/ledger/sakura-script.toml`・`doc/COMPAT_ARCHITECTURE.md` §8。

### 規模

- 4〜6 タスク（この spec の全体は 15〜21）。

### 制約

- `element-animation-easing` の dola の側の語彙と読み手を使う＝同 spec が先に着地する。
- 時刻は正確に扱う（値は始まりからの経過時間の純粋な関数）。行き過ぎて戻る形（`cubic-bezier` の y が 0〜1 の外）は、位置と倍率ではそのまま行き過ぎ、透明度は 0〜100 に丸める。

## 申し送り（element-animation-easing より）

- dola の `DolaRuntime` に直の遷移の口が入った: `start_direct`（`DirectRequest`・`DirectTarget`・`direct_tag`）／`conclude_tagged(u64)`／`stop_variable(&str, TimePoint)`／`value(&str)`。wintf の `DolaAnimator` が同じ 4 つを委譲し、要求の結果に関わらず `ANIM` の起床を立てる。フレームの途中で刻むときは `tick_dola_animators_in_world(&mut World)` を要求の後・値の書き込みの前に置く（`.kiro/specs/completed/element-animation-easing/design.md`）。
- 保持値の表（`SubscriptionManager` の `held_values`）は変数の名前ごとに 1 件で、縮まない（設計で「変数の名前の数で上限がある」として受け入れた）。窓ごと・要素ごとに変数の名前をその場で作る使い方をすると表が伸び続ける。変数の名前を固定の集まりにするか、要るなら表から外す口を足すかを、この spec の設計で決めること。
- 拒まれた要求は `RuntimeError::DirectRejected { variable, reason: DirectRejection }`（7 つの腕）で返る。台本の `--easing` の文字列は `"ease-out"`・`"cubic-bezier(…)"`・`"steps(…)"`・`"linear(…)"` を `CssEasing` の `FromStr` で読めば、誤りの位置（バイト）つきの `CssParseError` が出る。

## 申し送り（キーフレームの文法より）

- 変化の途中に次の指令が来たら、その時の途中の値から、新しい長さと形で向かう。X だけの指令は、途中の Y を邪魔しない。
- `keyframe-script-control` も台本を待たせる `--wait` を持つ。あちらは長さが先に決まらない（間が無作為・途中で止まる）ので、「終わったら知らせる」待ちの区切りが要る。先に着いた方が区切りを作り、もう一方は使う。この spec の長さは先に分かるので、時刻を進める形で足りるなら区切りを待たなくてよい。
- 窓に当てる `--easing` は行き先へ変える形（値が残る）で、キーフレーム（終わると元に戻る）とは別の物。両方が同じ窓に当たったら、キーフレームのずれが上に重なる。

## 2026-12-19 棚卸58の再測定（main f4274d0dd）
- 前提の変化: `window-snap`（PR#652）が着地した。`\![move]` の適用（`crates/areka-runtime/src/move_cue_place.rs`）は、吸い付きの射影を直に呼ばず、振り分け口 `place_anchored(…, PlaceCause::Script)`（`crates/areka-placement/src/follow/osuwari_seat.rs`）を通し、お座りの窓は書けたときだけ比率と前回の位置を確定する（`commit_osuwari_move`）。大きさの着地（`frame/move_base_wait.rs` の `Landed::reusing`）は、表示層が掛けた倍率を窓ごとの `ShownShellScale` に書き、倍率が変わったお座りの窓を座り直させる（`resit_osuwari`）。`window-snap` は `frame.rs`・`frame/dpi.rs` を変えず、`move_cue.rs`・`drain_resnap.rs` の変わりは数行。倍率の席（`emo-present/src/scale.rs`・描く倍率は「表示倍率 × DPI の倍率」で合計 400% が上限）・`compile.rs`・`move_cue_args.rs`（時間は今も `TimedMoveImmediate` で即時）は変わっていない。タグの倍率は表示倍率の道（`frame/display_scaling.rs` → `frame/rescale.rs` → `frame/scale_notice.rs`）に「表示倍率 × タグの倍率」として乗せる形のまま。
- 触るファイル（必ず・行数は今）: `crates/areka-sakura/src/compile.rs`(589)・`crates/areka-runtime/src/{move_cue.rs(426),move_cue_args.rs(256),move_cue_place.rs(253),frame.rs(575),frame/drain_resnap.rs(910),frame/move_hold.rs(503),frame/dpi.rs(581),frame/scale_notice.rs(188),scope_scale.rs(129),consumer_ledger.rs(434),consumer_ledger_test_support.rs(178),lib.rs(781)}`・`crates/areka-emo-present/src/{scale.rs(265),presenter/hub.rs(336),presenter/refresh.rs(257)}`・時間をかける指令の新しいファイル・網羅台帳 `sakura-script.toml`・`doc/COMPAT_ARCHITECTURE.md` §8。`drain_resnap.rs` は 1,000 行の手前＝足す分は新しいファイルへ。
- 触るファイル（決め次第）: お座りの窓を途中で確定するなら `crates/areka-placement/src/follow/osuwari_seat.rs`(739)・タグの倍率で表示の倍率を変えるなら `crates/areka-runtime/src/frame/{display_scaling.rs(467),rescale.rs(136),move_base_wait.rs(233)}`・窓を動かす今の口で足りなければ `crates/areka-placement/src/follow/window_move.rs`(893)・途中の値の見せ方で `crates/areka-session/src/ghost_session_scope_scale.rs`(122)・縦横別の倍率なら `crates/areka-emo-compose/src/scale.rs` と `crates/areka-emo-present/src/{mount.rs,presenter/{hit,read,show,target}.rs}`。クレートの依存の足し外しと emo-text の新しいファイルは無い。
- 規模: 20〜27 タスク（棚卸57の 19〜26 に、お座りの窓との関わりを 1 足した・反転は入れない数え方）。30 の内。分割の案: なし（議題 1 の反転は追跡の spec へ分けるのを推す）。
- 先に要るもの: 無し（先頭・`window-snap` の着地で待つ物は無くなった）。同じウェーブに置かない相手: `window-snap-other-windows`（`frame.rs`）・`parallel-visual-script`（`compile.rs`・`consumer_ledger.rs`・`move_hold.rs`）・`talk-fast-forward`・`sakura-time-directives`（`compile.rs`）・`balloon-dpi-switch-redraw`（`frame/dpi.rs`・`scale_notice.rs`）。`seriko-animation-options`・`mouse-hover-event`・`end-task-helper-tree` とは 0（同じウェーブの約束: `crates/areka-emo-present/src/presenter_test_support.rs` は書き換えない＝`seriko-animation-options` が `Animation` の欄を足すときに書き換える）。
- 優先度の区分: A（11-19 開発者の依頼）。要件定義のモデル: Opus（時間で値を変える仕組みは dola の口を呼ぶだけ・台本の時刻は今の走査に長さを足すだけ・倍率は表示倍率の道に乗る・お座りは `place_anchored` の今の口を使う）。
- 見つけた穴（棚卸57から続く）: ⑴ `\![set,scaling,横倍率,縦倍率]` の縦横別は、今の 1 つの倍率（`ScaleRatio`・`ScopeScaleCells`）と Out of Boundary の「拡大の式と逆算は変えない」と食い違う＝要件で決める。⑵ 刻む関数は「1 フレームに 1 回・頼みの後・値を書く前」だが、`frame_system` はゴーストごとに段を一続きに回す＝頼みを全員ぶん先に集めるか、刻む所を分けるかを設計で決める。⑶ `DolaAnimator` をキャラクターの窓ごとに 1 つ付け、変数の名前を位置・倍率・透明度の決まった数だけにすれば、保持値の表は伸びない。⑷ タグの倍率を合計 400% の上限に含めるか、100% 未満と負の倍率をどう掛けるかを要件で決める。議題 4（バルーン）は「バルーンも連携する」の設定に従う形が近い。交代モードで隠れた後も途中の動きを進めるかを要件で確かめる。
- 見つけた穴（新しく）: ⑸ 時間をかけた `\![move]` でお座りの窓を毎フレーム `place_anchored` に通して確定するか、行き先だけを通して途中は素の位置で書き、着いた時に 1 回だけ確定するかを設計で決める。⑹ 時間をかけた倍率は毎フレーム `ShownShellScale` を変え、お座りの窓を毎フレーム座り直させる＝途中の座り直しを許すか、着いた時だけにするかを決める。⑺ 動きの途中に画面の構成が変わったとき、`frame/work_area_sync.rs` の 4 辺への沿わせ直しと途中の動きのどちらを先にするかを決める。
- 古くなった記述: Approach の「空いている「アプリの倍率」の席」と、Upstream／Downstream の `shell-balloon-scale-setting` は済んだ。Boundary Candidates の `crates/areka/src/ghost_session_scope_scale.rs` は今 `crates/areka-session/src/ghost_session_scope_scale.rs`。議題 2 の当たり判定は、窓の透明度（wintf の `Visual` の `opacity`）を見る所が在る＝要件で確かめる。

## `reactor-settings-window` からの申し送り（2026-12-20 着地）

- 消費者台帳の正準の表（`crates/areka-runtime/src/consumer_ledger.rs`）に `open`・`configurationdialog` の 1 行が入った（`mailer` の行の後）。この spec が同じ表へ行を足すときは、その行を取り込んだうえで足す。
- 設定の窓は、席の `DisplayScaling` が入り直した時点（`Insert<DisplayScaling>`）で表示倍率の欄を送り直す（`crates/areka/src/settings/mod.rs` の observer）。`\![set,scaling]` の時間をかけた倍率が `DisplayScaling` を毎フレーム入れ直す形になると、開いている設定の窓へ毎フレーム中身が送られる。台本の倍率を `DisplayScaling` に載せるか、別の値に持つかを設計で決めるときの論点にする。
