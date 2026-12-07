# Brief: parallel-visual-script

> 2026-10-21 `/kiro-discovery` で起票。開発者「マウスホバーの方向性」の 2 つ目:「トークを止めない即時再生モードでさくらスクリプトを割り込ませる。理論上はさくらスクリプトは並走再生いくらでも出来る、が、やれれば良いというものではない気がする。→多分未起票。さくらスクリプトの冒頭に特定のタグがあるとき、これまで再生していたスクリプトを『止めず』、スクリプト再生を並走させる」。1 つ目（シェル定義だけでホバーのアニメ）は起票済みの `shell-hover-animation`。コードは「何の定義か」で指す。着手時に引き直す。

## Problem

ゴーストがマウスの動き（`OnMouseEnter`・`OnMouseMove` など）に見た目で応えたいとき、返事の台本は今のトークを置き換えてしまう（正典・完了 `input-events` の DD-IE-2）。だからゴーストはトークの最中は返事を控えるしかなく、「話しながら頭をなでられて表情だけ変える」「話している最中に × を赤くする」が書けない。ゴースト「窓際のぱすたさん」は `Status` が talking の間は `OnMouseEnter`／`OnMouseLeave` に何も返さない（返すとお別れの演出などを上書きする）。

`shell-hover-animation` はシェルの書き方だけでこれを解くが、シェルに書ける動きに限られる。SHIORI の判断（好感度・時刻・状態）で見た目を選びたいゴーストには、台本で「トークを止めずに見た目だけ替える」手段が要る。

## Current State

- **正典に並走は無い**（ukadoc を引いた・2026-10-21）。近いものは 2 つだけで、どちらも並走ではない:
  - PLUGIN/2.0 の応答ヘッダ `ScriptOption: nobreak`＝「現在喋っているトークを中断せず最後まで喋った後で指定したスクリプトを実行する」（`https://ssp.shillest.net/ukadoc/manual/spec_plugin.html`）＝待ち行列であって並走ではない。
  - `\t`（タイムクリティカルセクション）は逆向き＝区間の間マウス系の通知を止める（`sakura-time-critical`）。
  - よって本 spec は ukadoc に無い **areka 独自の書き方**。SSP は知らない `\![…]` を読み飛ばすので、同じ台本を SSP で流すと普通のトーク（置き換え）になる＝壊れはしない（要件の段で SSP の MCP で測る）。
- **置き換えの決め所**（kanade）: `schedule/events.rs` の `value_replaces_active_talk`（`OnSecondChange` 以外は置き換え）と `schedule/steady.rs` の `on_reply`（返事が来たら新しい `TalkId` を振って枠を上書きし `StartTalk` を出す・ログの語は「単一 slot 置換」）。トークの枠は `schedule/types.rs` の `Phase::Steady{talk: Option<ActiveTalk>}` の 1 つだけ。待ち行列は設計で禁じている（`steady.rs`「StartTalk・キュー・中断を一切行わず破棄」＝`OnSecondChange` の場合）。
- **再生の枠**（ghost）: `crates/areka-ghost/src/dispatcher.rs` の `DispatcherState{active: Option<ActiveTalk>}`＝「同時に 1 本だけ再生する単一 slot」。`on_start` は前のトークを `close_active_if_any` で閉じてから新しいトークの糸を立てる。刻み（`on_tick`）も終わりの知らせ（`on_done`）もこの 1 本だけに配る。
- **台本から再生まで**: `areka-sakura/src/drive.rs` の `spawn_talk` がトークごとに糸を 1 本立て、`areka_parsers::sakura::parse` → `compile::compile`（`CueSheet`）→ `dola::cue::CuePlayer` を刻む。`compile.rs` は空でない台本の頭に必ず `ClearAll`（バルーンを消す）を置く。`CuePlayer` は受け身の作りなので、いくつ同時にあってもよい。
- **見た目の受け手**: 出来事は再生中のトークの `CuePlayer` に登録した受け手（`emo2_boot/mod.rs` の sink の並び）すべてに配られ、受け手が名前で拾う。`\s[n]` は `CueCommand::Emote` を seriko が、`\![bind,…]` は `Custom("bind")` を seriko の `handle_message` が拾う。seriko の受け箱は 1 つの FIFO で、どのトークから来た出来事も同じに当てる。
- **1 本のトークを前提にしている所**: seriko の `looper.rs` の `observe_cue`（出来事の `at` からトークの時間の起点を見積もり、`ClearAll`／`Clear` で talk の流れを戻す）・`emo2_boot/talk_lifecycle.rs` の `BalloonLifecycleSink`（`begin_talk` と sink の破棄を TalkStarted／TalkEnded とみなし「前の TalkEnded の後に次の TalkStarted」を約束）・kanade の `current_talk_id`・`TalkDone` の id の突き合わせ（知らない id は `error!` で捨てる）。
- **まだ受け手の無いタグ**: `\i[n]`（`seriko-script-triggers` が作る）・`\![anim,…]`（その後の spec）・音のタグ（`\_v`・`\8`・`\![sound,…]`＝鳴らす所が無い）。今は読み手で `Raw` か受け手の無い `Custom` になり、`debug` の記録だけで捨てられる。

## Desired Outcome

- 台本の冒頭に areka 独自の印のタグがあるとき、その台本は今のトークを止めずに**並走**して再生される。印の無い台本の振る舞いは 1 つも変えない（置き換えのまま）。
- 並走の台本がしてよいのは**見た目と音だけ**（2026-10-21 開発者の答え）＝面の切り替え（`\s`・`\0`/`\1`/`\p[n]` のスコープ）・`\![bind,…]`・`\i`・`\![anim,…]`・音・時間の待ち（`\w`・`\_w`）。文字・バルーン・選択肢・クリック待ち（`\x`）・`\e` 以外の終わり方など、バルーンやトークの流れに触るタグは並走の中では効かせず、**読み捨てて記録に出す**（黙って捨てない）。これで「同じバルーンを 2 本が書く」「どちらのクリック待ちか」「どちらが閉じるか」を最初から起こさない。
- 並走の本数は**縛らない**（2026-10-21 開発者の答え）。届いた分だけ並べて流す。同じ面や同じ bindgroup を複数の台本が書いたときの決まり（後から当たった方が勝つ、など）は要件の段で決める。
- 並走の台本は主のトークの枠・`Status`・`TalkDone` の突き合わせ・バルーンの生き死にに一切触らない。主のトークが終わっても、置き換わっても、並走は自分の終わりまで流れる（終了・ゴーストの切り替えのときの止め方は要件の段で決める）。
- `\i`・`\![anim,…]`・音は、それぞれの受け手を作る spec が着地していれば並走の中でも効く。本 spec は「並走で流して受け手へ届ける」所までを持ち、受け手そのものは作らない。
- 作者向けの説明と `doc/COMPAT_ARCHITECTURE.md` の「areka が決めた点」への登記。

## Approach

開発者の指示どおり「台本の冒頭の印のタグ」で並走を選ぶ。作りの骨格（要件・設計の段で確かめる）:

- **選り分け**: kanade の `on_reply`（と SSTP・`\![raise]` など `StartTalk` を出すほかの所のうち、並走を許す所）で、台本の冒頭の印を見て「並走」の出口へ分ける。枠（`Phase`）は使わない。印の読み取りは台本の読み手で 1 か所に（`StartTalk` に「並走」の旗を持たせるか、別の命令にするかは設計で）。
- **並走の再生**: dispatcher に、単一の枠とは別の「並走の組」を持たせ、各並走に自分の `CuePlayer` を刻ませる（`CuePlayer` は受け身なので並べられる）。終わったら組から外すだけで kanade へは知らせない（または並走専用の知らせ）。
- **見た目と音だけに絞る**: 台本を読んだ後・`CueSheet` に積む前に、許したタグの出来事だけを残す。並走の `CueSheet` には頭の `ClearAll` を置かず、バルーンの受け手（文字・lifecycle）には配らない（受け手の組を分ける）。
- **seriko の 1 本前提**: 並走の出来事が主のトークの時間の起点の見積もり（`observe_cue`）と `talk` の流れを乱さないようにする（出来事に「並走から」を載せて見積もりから外す、など）。

採らなかった形:
- **待ち行列（`nobreak` 型）**: 主のトークの後で流すので「トークの最中に見た目を替える」を解かない。
- **何でも並走（文字も）**: 開発者の答え（見た目と音だけ）。バルーンの持ち主が 2 本になり、決めることが大きく増える。
- **応答ヘッダで選ぶ（`ScriptOption` 型）**: 開発者は台本の冒頭のタグを指定した。ヘッダは SHIORI ごとに書けるかどうかが分かれる。

## Scope

- **In**: 冒頭の印のタグの読み取り（名前は要件の段で決める）／並走と置き換えの選り分け（kanade）／並走の再生の組（dispatcher・トークの糸）／見た目と音だけに絞る選り分けと、読み捨てたタグの記録／バルーンの受け手に並走を配らないこと／seriko の時間の起点の見積もりを乱さないこと／終了・切り替え・再読み込みのときの並走の止め方／決定論テスト（主のトークを止めない・並走が複数・主が先に終わる・並走が先に終わる・読み捨ての記録・印の無い台本は今どおり）／作者向けの説明と `doc/COMPAT_ARCHITECTURE.md` の登記。
- **Out**: `\i[n]` の受け手（`seriko-script-triggers`）・`\![anim,…]` の受け手（その後の spec）・音を鳴らす所（受け手の無い今は記録だけ）／シェルの書き方だけのホバー（`shell-hover-animation`）／SHIORI の `OnMouseEnter`／`OnMouseLeave`（`mouse-click-wheel-events`）／`\t` の区間（`sakura-time-critical`）／並走の台本に文字・バルーンを許すこと（開発者の答えで外した）／PLUGIN の `ScriptOption: nobreak`（待ち行列）。

## Boundary Candidates

- 印の読み取りと見た目・音だけへの選り分け（`crates/areka-parsers/src/sakura/`・`crates/areka-sakura/src/compile.rs`）。
- 並走と置き換えの選り分け（`crates/areka-kanade/src/schedule/{steady,events,types,mod}.rs`・`crates/areka-talk/src/lib.rs` の約束）。
- 並走の再生の組（`crates/areka-ghost/src/dispatcher.rs`・`crates/areka-sakura/src/drive.rs`・`crates/areka-ghost/src/sink.rs`）。
- 受け手の側の 1 本前提の手当て（`crates/areka-seriko/src/{actor,looper}.rs`・`crates/areka/src/emo2_boot/{mod,talk_lifecycle}.rs`）。

## Out of Boundary

- 受け手の新設（`\i`・`\![anim]`・音）。
- 当たり判定・マウスの出入り（入力の側）。
- dola の時刻の型（v0.2.0 の時刻の土台が持つ）。

## Upstream / Downstream

- **Upstream**: v0.2.0 の時刻の土台（✅ `dola-interrupt-ticks`＝`drive.rs`・`dispatcher.rs` のトークの時計と起点を作り替える＝その後の形に並走を足す）・`talk-thread-count-growth`（トークの糸の数＝並走で糸が増える前に片付けておく）・`mouse-click-wheel-events`（`OnMouseEnter`／`OnMouseLeave` を送る＝ホバーで使う入口）。`seriko-script-triggers`（`\i`）は無くても着手できる（着地していれば並走の中で効く）。
- **Downstream**: ホバーに見た目で応えるゴースト（ぱすたの × を SHIORI 側で書く形）・`\![anim,…]` と音の受け手を作る後の spec。

## Existing Spec Touchpoints

- **Extends**: なし（新しい spec）。
- **Adjacent**: `shell-hover-animation`（同じ困りごとのシェルの側）・`sakura-time-critical`（マウス系の通知を止める側・`steady.rs` を触る）・`talk-fast-forward`（`drive.rs`・`dispatcher.rs`）・`seriko-talk-clock-fidelity`（seriko の時間の起点の見積もり）・`seriko-script-triggers`（`\i`）・`script-security-level`・`script-impact-tiers`（台本の出どころ・`StartTalk` の約束）・`multi-ghost-runtime`（dispatcher はゴーストごと）・`audit-kanade`・`audit-seriko`（v0.1.0 の後の隙間の見直し・同じファイル）。

## Constraints

- 時期: v0.4.0（2026-10-21 開発者の答え・`shell-hover-animation` と同じ版）。v0.2.0 の時刻の土台の後。
- ukadoc に無い areka 独自の書き方＝作者に向けた公開の約束。印の名前は正典の `\![…]` と衝突しないこと・SSP が読み飛ばすこと（ukadoc で引き直し、SSP の MCP で測る）。
- 失敗を黙って捨てない（読み捨てたタグ・効かない印の位置は記録に出す）。
- 1 フレーム遅らせる解は取らない（開発者の方針）。
- 印の無い台本の振る舞いと、正典の置き換え（DD-IE-1／DD-IE-2）は変えない。
- 1 ファイル 1,000 行の上限（`steady.rs`・`dispatcher.rs`・`looper.rs` は足す前に行数を確かめる）。

## 要件の段で決めること（議題の候補）

1. **印の名前と形**: 例 `\![enter,parallelmode]`（`nouserbreakmode` の語の型）・`\![set,parallel]`・`\![parallel]` など。冒頭以外に書かれたときの扱い（効かせない＋記録、を推す）。
2. **見た目と音の範囲の線**: 許すタグの一覧（`\s`・スコープ切り替え・`\![bind]`・`\i`・`\![anim]`・音・`\w`/`\_w`）。`\![move]`・`\![set,zorder]` など窓に触る指令、`\![raise]`・`\![embed]` などほかの台本を呼ぶ指令をどちらに入れるか。
3. **書き合いの決まり**: 本数を縛らないので、同じスコープの面・同じ bindgroup を主のトークと並走、または並走どうしが書いたとき（後から当たった方が勝つ、を推す）。主のトークが後で面を替えたら並走の面は上書きされてよいか。
4. **止め方**: ゴーストの終了・切り替え・再読み込み・利用者のクリックでの中断（ユーザーブレーク）のとき並走をどうするか。主のトークが置き換わったときは止めない（推し）。
5. **どの入口で許すか**: SHIORI の返事だけか、SSTP・MCP の `sakurascript`・`\![raise]` の結果も並走できるか。`OnSecondChange` の返事（今はトーク中は捨てる）に印があれば並走させるか。
6. **SSP で測ること**（SSP の MCP）: 印のタグを SSP がどう扱うか（読み飛ばしてほかを生かすか）。

## 2026-10-21 起票時の見立て

- **規模**: M（12〜16 タスク）。20 を超えるなら「受け手の側の 1 本前提の手当て」を切り出す。
- **優先度の区分**: A（開発者が起票を頼んだ）・段＝その他。
- **要件定義のモデル**: Fable（ukadoc に無い書き方をゴーストの作者へ新しく約束する＝先例の無い公開の契約・kanade と dispatcher の「単一の枠」という前提を崩す）。

> **2026-10-28 `/kiro-discovery`（ノベルゲーム基盤）の申し送り**: 音を鳴らす所は新しい `sound-canon-tags`（ノベルゲーム基盤の段の先頭・正典の `\_v`・`\_V`・`\8`・`\![sound,…]`・再生の土台は Media Foundation）が持つ。この spec の方が先（v0.4.0）なので、音は今のまま「受け手へ届けて記録するだけ」でよい。

> **2026-11-20 開発者との議論の決め**（全文は `doc/ideas/novel-decisions-2026-11-20.md`）: ⑴ areka は、SSP と同じ「さくらスクリプトの再生機」で、違いは並走を許す設計に在る（開発者）。並走は、表現力の土台である。⑵ 「並走は並走」（開発者）。areka は、並走の命令も、次の台本の命令も、届いた順にそのまま当てる。「後から始まった流れが表情を置いたら、前の並走はそのアクターへ書かない」という裁きは作らない。⑶ 並走の 1 本に「再生を早送りする命令」を書けて、今出ている台本（主の流れ）を早送りできる事が要る（絵のクリックの早送り・高速再生の入切の出し方）。⑷ 同じ命令を複数の受け口が拾ってよい。

> **2026-11-20 作り直しの後の決め**（全文は `doc/ideas/novel-decisions-2026-11-20.md` の末尾・骨組みは `doc/ideas/novel-redesign-2026-11-20/00-architecture.md`）: ⑴ 高速再生が「入」の間、主の台本の中の区間も、待ちを飛ばして一度に配る（開発者の承認）。先頭に並走の印の在る 1 本は、速く進めない。⑵ pasta の取り決めから、「後から始まった流れが表情を置いたら、前の並走は書かない」の 1 文が外れた。⑶ 1 本まるごとの印と、区間の開く印は、別の綴りにする。areka は、先頭の文字列だけを見る。

> **2026-11-22 申し送り（window-resetwindowpos-hold より）**: 位置の指令の預かり（`crates/areka-runtime/src/frame/move_hold.rs` の `HeldCue.talk_ends`）は「その指令を運んだトークが終わったか」を、トークの終わりの通し番号（`RuntimeWiring.talk_ends`。`balloon_visibility_phase.rs` が `TalkEnded` で進める）で読む。`PositionCue` と `TalkEnded { at }` はトークの識別を持たないので、割り込みでトーク A の `TalkEnded` と次のトーク B の時刻 0 の位置の指令が同じフレームに届くと、B の指令も「運んだトークが終わった」と読み、まだ面の指令を受けていない窓を隠れたままと決めて並べ直しを早く当てる（起動の確定が直す・害はこれだけ）。トークを並べて走らせるこの spec でトークの識別を出来事に持たせるなら、見直しが要る論点: 預かりの判定を通し番号からトークの識別へ替えるか。参照: `.kiro/specs/completed/window-resetwindowpos-hold/design.md` の預かりの節と tasks.md の Implementation Notes「残る競り」。

> **pasta の取り決め（取り決めの版 1）からの依頼 02「並走」**（依頼書: https://github.com/ekicyou/pasta/blob/main/doc/areka-requests/02-parallel.md ・食い違えば pasta の `book/src/reference/baseware-contract.md` が正・0.7.0 に要る・フェーズ 3 の前半）:
> - 足すこと: 1 本まるごとの印は引数なしの `\![parallel]` で、1 本の最初の文字から書く（前に `\0` も空白も置かない）。区間は `\![parallel,1]`〜`\![parallel,0]`（閉じる印が無ければ 1 本の終わりまで・入れ子は効かせずに記録・閉じる印でスコープを開く前の値へ戻す）。並走に書ける物＝見た目（サーフェス・着せ替え・アニメーション・`\i[ID]`）・位置・重ね順・大きさ・透明度・切り抜き・音・待ち・早送り・高速再生の入切。読み捨てて記録する物＝字・選択肢・`\x`・`\_q`・`\__v`・`\![set,choicetimeout]`・`\![set,balloontimeout]`・`nouserbreakmode`・続きの命令・目印・出し直しの印・話者の名前・ウィンドウモードの命令・並び・字を受ける印・転換（どの種類も）。届いた順にそのまま当てる（勝ち負けなし）。並走は自分の末尾まで走り、クリックの早送りは効かない。出し直しの頭とウィンドウモードを出る時に止める。続きの命令の返事が並走の 1 本なら話はそこで終わる。選ばれるのを待つ間も走る。高速再生の間は主の 1 本の中の区間も待ちを飛ばして一度に配り、先頭に印の在る 1 本は速く進めない。
> - 取りやめること: 前の暫定設計（`provisional-design.md` の 5 章の 1）の「引数なしの `\![parallel]` を効かせない」前提。

## 2026-12-07 棚卸51の再測定（main 92e740f6）
- 前提の変化: 起票の後で初めての測り直し。上流の `dola-interrupt-ticks`・`talk-thread-count-growth`・`mouse-click-wheel-events` は着地した。作り直し（`doc/ideas/novel-redesign-2026-11-20/02-parallel.md`）の作る順は「dola の直し → 再生の制御の基盤（区切りの後の付け替え・`next_due`）→ 並走」。基盤（roadmap の「高速再生基盤と道具」・`talk-fast-forward`／`sakura-time-directives` の切り直し待ち）は手つかず＝今は先頭でない。dola に `next_due` は無く、`pending_payloads` は `pub(crate)`（`crates/dola/src/cue/schedule.rs:212`）。
- 本文の古い所: `value_replaces_active_talk`（`crates/areka-kanade/src/schedule/events.rs:323`）は `OnSecondChange` のほか `OnShellScaling`・`OnBalloonScaling` の返事も捨てる。`emo2_boot/{mod,talk_lifecycle}.rs` は今 `crates/areka-runtime/src/talk_lifecycle.rs`（355）と `crates/areka-session/src/runtime_boot.rs`（受け口の並び）。
- 触るファイル: kanade の `schedule/{events(986),steady(910),types(425),mod(751)}.rs`・`crates/areka-talk/src/lib.rs`・`crates/areka-ghost/src/{dispatcher(446),sink(282)}.rs`・`crates/areka-sakura/src/{drive(620),compile(623)}.rs`・dola の `cue/{schedule,runtime}.rs`・seriko の `looper.rs`（997）・`actor.rs`（991）・`crates/areka-runtime/src/{talk_lifecycle,consumer_ledger,frame/move_hold}.rs`・`crates/areka-session/src/runtime_boot.rs`・`doc/COMPAT_ARCHITECTURE.md` §8。`events.rs` と seriko の 2 本は 1,000 行の手前＝足す分は新しいファイルへ（areka-runtime に足すと `windows` を使う `lib.rs` に触る）。
- 規模: 18〜24 タスク（02 の 11 章・起票の 12〜16 から増えた）。
- 先に要るもの: 再生の制御の基盤（上）。v0.4.0 の spec が版に縛らない列の物を待つ形なので、基盤をどの spec が持ち、どの版に入れるかを棚卸で決める。
- 優先度の区分: A（10-21 開発者の依頼）。
- 要件定義のモデル: Fable（並走の流れを 1 本のスレッドで時刻の順に配る、という順の約束を新しく決める＝並行と順の保証の新設・`02-parallel.md` の 6.5）。
- 分割の案: なし（30 の内）。
- 同じウェーブに置かない相手: `window-timed-directives`（`compile.rs`）・`talk-fast-forward`（`dispatcher.rs`・`drive.rs`・`steady.rs`）・`sakura-time-critical`（`steady.rs`）・`seriko-script-triggers`（seriko の `actor.rs`・`looper.rs`）・`seriko-legacy-pattern-format`（ウェイトの範囲を `looper.rs`・`actor.rs` で選ぶ場合）。
- v0.2.0 の間の割り込み: 不可（先頭でない）。今の見立てでは `windows` を使うファイルには触らない。
