# Brief: anim-script-control

> 2026-12-22 `/kiro-discovery` で起票。ukadoc の網羅台帳のうち、持ち主のいない項目を数え直して選んだ 4 本の 4 本目。開発者が 4 本の起票を承認した。

## Problem

- **ゴーストの作者**: シェルのアニメーションを台本から操れない。止める・一時停止する・ずらす・重ねる・終わるまで台詞を待たせる指令が、記録以外に何も起こさない。
- `seriko-script-triggers` は `\i[ID番号]` で「始める」ところまでを持ち、待ちと `\![anim,…]` を範囲の外に置いた。始めた後を操る側に、持ち主がいない。

## Current State

起票のときの実測（main `779b57e8e`）:

- 網羅台帳 `doc/ukadoc-coverage/ledger/sakura-script.toml` の 8 行（`\i[ID,wait]`・`\__w[animation,ID]`・`\![anim,clear,ID]`・`\![anim,stop,ID]`・`\![anim,pause,ID]`・`\![anim,resume,ID]`・`\![anim,offset,ID,x座標,y座標]`・`\![anim,add,overlay,ID]`）は `absent`・持ち主なし。
- `crates/` を `"anim"` で grep して 0 件。命令の受け手の表（`crates/areka-runtime/src/consumer_ledger.rs` の `CANONICAL_ROWS`）に行が無い。
- アニメーションの再生は `crates/areka-seriko/src/` が持つ。台本の合図は `actor.rs` の `SerikoMsg::Cue` で届き、自分宛ての名前（`bind` ほか）だけを開封する。`looper.rs` は 933 行・`state.rs` は 919 行で、上限の 1,000 行に近い。
- 台本の再生を外から解くまで止める区切りは、dola に在る（`crates/dola/src/cue/command.rs` の `BarrierKind::WaitForRelease`）。長さの先に決まらない処理を待つための物で、アニメーションの終わりを待つのに使える見込み。

正典（ukadoc を 2026-12-22 に引いた・要旨。頁は https://ukatech.shillest.net/ukadoc-spec/list_sakura_script.html ）:

- `\i[ID,wait]`: アニメーションを表示し、終わるまで待つ。`\__w[animation,ID]`: 指定したアニメーションが終わるまで待つ。
- `\![anim,clear,ID]`: 再生中でも終わらせる。`\![anim,stop,ID]` は `clear` と同じ。
- `\![anim,pause,ID]`・`resume`: 一時停止と解除。一時停止はサーフェスの変更まで続く。
- `\![anim,offset,ID,x,y]`: 位置をずらす。着せ替えにも効く。サーフェスの変更まで続く。
- `\![anim,add,overlay,ID]`: 指定した番号のサーフェスを重ねる。`overlayfast`・`base`・`move`、座標、表示時間の列の形も同じ項目に書いてある。
- `animation*.name` の名前を、番号の代わりに使える（`\i[]`・`\![anim]`）。

## Desired Outcome

- 8 行の指令が正典どおりに働く。番号と名前のどちらでも指せる。
- 指したアニメーションが今のサーフェスに無いときは、記録を残して何もしない。待つ指令なら、待たずに進む。
- 終わらないアニメーション（`always` など）を待つ台本が、止まったままにならない。
- 一時停止とずらしが、サーフェスの変更で消える。

## Approach

- `\![anim,…]` は、`\![bind,…]` と同じ汎用の運び手で seriko へ届け、受け手の表に行を足す。
- 待つ 2 つの指令は、組み立てで `WaitForRelease` の区切りを置く。seriko がアニメーションの終わりを知らせ、その知らせで区切りを解く。
- `\![anim,add,…]` は、シェルの定義に無いアニメーションをその場で 1 つ作り、ふつうの再生の列に載せる。ほかの指令の後に最後の段として作る。
- 実装は `looper.rs`・`state.rs` に足さず、新しいファイルに置く。

採らなかった分け方: `seriko-script-triggers` に書き足す。同 spec は、待ちと `\![anim,…]` を規模を理由に範囲の外と決めている。

## Scope

- **In**: 網羅台帳の 8 行・`check_script` の表・網羅台帳と `doc/COMPAT_ARCHITECTURE.md` §8 の行・決定論のテスト・検体での実機の確かめ。
- **Out**: `\i[ID番号]`・`animation*.name` の読み・`yen-e`・`never`（`seriko-script-triggers`）。`\![anim,add,text,…]`（対応が CROW だけ）。`\![effect,…]`・`\![effect2,…]`・`\![filter,…]`（プラグインの読み込みが要る）。`OnSurfaceChange`・`OnSurfaceRestore`。キーフレームの動きを始める・止める指令（`keyframe-script-control`）。

## Boundary Candidates

- 指令の読み取りと、相手の解決（番号・名前）。
- 再生中のアニメーションへの操作（終える・止める・戻す・ずらす）。
- 終わりの知らせと、台本の区切りの解き方。
- その場で作るアニメーション（`add`）。

## Out of Boundary

- シェルの書式（surfaces.txt）は広げない。
- 自動の再生の決まり（間隔・抽選・排他）は変えない。

## Upstream / Downstream

- **Upstream**: `seriko-script-triggers`（`\i[ID番号]`・名前の読み・seriko へ届ける腕を作る）。
- **Downstream**: `keyframe-script-control`（止める指令の言葉を揃える。同 spec は `\![anim,…]` を範囲の外に置いている）。

## Existing Spec Touchpoints

- **Extends**: なし。
- **Adjacent**: `talk-flow-tags`（`\__w[時間]`・`\__w[clear]` を持つ。`\__w` の腕を分け合う）・`parallel-visual-script`（並べて流れる台本からも同じ指令が届く）・`element-keyframe-motion`。

## Constraints

- 区分 C（ukadoc の拾い残し）・版に縛らない。
- 規模の見立て: M〜L（14〜20 タスク）。要件定義は Opus。20 を超えたら `\![anim,add,…]` を切り出す。
- `\!` の命令は汎用の運び手 1 本で運び、個別の型を足さない。
- 意味は ukadoc から輸入する。

## 要件の段で決めること（議題の候補）

1. 終わらないアニメーションを待つ指令の扱い（待たずに進むか、上限の時間を置くか）。
2. 待っている間に、サーフェスの変更・`clear`・クリックでの読み飛ばしが起きたときの解き方。
3. `clear` の後に絵を残すか、始まる前の絵へ戻すか。
4. 自動で動くアニメーション（まばたきなど）を `clear` した後、次の抽選で再び動くか。
5. `\![anim,offset,…]` の座標に、利用者の表示倍率を掛けるか。

## 申し送り（`seriko-script-triggers` より・2026-12-24）

- 番号と名前から相手を選ぶときは、`seriko-script-triggers` の `AnimationPicks::pick` を使う。始めるときは、`LoopRuntime::refresh_for` に `ScriptStart` で渡す。
- `\i[ID,wait]` は、読み手の `\i` の腕の条件を 2 つの欄まで広げて受ける。
- 出どころ: `seriko-script-triggers/design.md`「文書」の申し送り。

## 申し送り（`talk-flow-tags` より・2026-12-24）

- `\__w[animation,…]` は、この spec の命令が読む。`talk-flow-tags` の腕は、1 つ目の引数が `animation` でないときだけを受け持つ。先に着地していたら、`decode_tag` の `\__w` の腕の `animation` の枝を埋める。
- 出どころ: `talk-flow-tags/design.md`「ほかの spec との合わせ方」。
