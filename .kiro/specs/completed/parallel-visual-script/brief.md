# Brief: parallel-visual-script

> 2026-10-21 `/kiro-discovery` で起票。開発者「マウスホバーの方向性」の 2 つ目:「トークを止めない即時再生モードでさくらスクリプトを割り込ませる。理論上はさくらスクリプトは並走再生いくらでも出来る、が、やれれば良いというものではない気がする。→多分未起票。さくらスクリプトの冒頭に特定のタグがあるとき、これまで再生していたスクリプトを『止めず』、スクリプト再生を並走させる」。1 つ目（シェル定義だけでホバーのアニメ）は起票済みの `shell-hover-animation`。コードは「何の定義か」で指す。着手時に引き直す。

## Problem

ゴーストがマウスの動き（`OnMouseEnter`・`OnMouseMove` など）に見た目で応えたいとき、返事の台本は今のトークを置き換えてしまう（正典・完了 `input-events` の DD-IE-2）。だからゴーストはトークの最中は返事を控えるしかなく、「話しながら頭をなでられて表情だけ変える」「話している最中に × を赤くする」が書けない。ゴースト「窓際のぱすたさん」は `Status` が talking の間は `OnMouseEnter`／`OnMouseLeave` に何も返さない（返すとお別れの演出などを上書きする）。

`shell-hover-animation` はシェルの書き方だけでこれを解くが、シェルに書ける動きに限られる。SHIORI の判断（好感度・時刻・状態）で見た目を選びたいゴーストには、台本で「トークを止めずに見た目だけ替える」手段が要る。

## Current State

- **正典にパラレルは無い**（ukadoc を引いた・2026-10-21）。近いものは 2 つだけで、どちらもパラレルではない:
  - PLUGIN/2.0 の応答ヘッダ `ScriptOption: nobreak`＝「現在喋っているトークを中断せず最後まで喋った後で指定したスクリプトを実行する」（`https://ssp.shillest.net/ukadoc/manual/spec_plugin.html`）＝待ち行列であってパラレルではない。
  - `\t`（タイムクリティカルセクション）は逆向き＝区間の間マウス系の通知を止める（`sakura-time-critical`）。
  - よって本 spec は ukadoc に無い **areka 独自の書き方**。SSP は知らない `\![…]` を読み飛ばすので、同じ台本を SSP で流すと普通のトーク（置き換え）になる＝壊れはしない（要件の段で SSP の MCP で測る）。
- **置き換えの決め所**（kanade）: `schedule/events.rs` の `value_replaces_active_talk`（`OnSecondChange` 以外は置き換え）と `schedule/steady.rs` の `on_reply`（返事が来たら新しい `TalkId` を振って枠を上書きし `StartTalk` を出す・ログの語は「単一 slot 置換」）。トークの枠は `schedule/types.rs` の `Phase::Steady{talk: Option<ActiveTalk>}` の 1 つだけ。待ち行列は設計で禁じている（`steady.rs`「StartTalk・キュー・中断を一切行わず破棄」＝`OnSecondChange` の場合）。
- **再生の枠**（ghost）: `crates/areka-ghost/src/dispatcher.rs` の `DispatcherState{active: Option<ActiveTalk>}`＝「同時に 1 本だけ再生する単一 slot」。`on_start` は前のトークを `close_active_if_any` で閉じてから新しいトークの糸を立てる。刻み（`on_tick`）も終わりの知らせ（`on_done`）もこの 1 本だけに配る。
- **台本から再生まで**: `areka-sakura/src/drive.rs` の `spawn_talk` がトークごとに糸を 1 本立て、`areka_parsers::sakura::parse` → `compile::compile`（`CueSheet`）→ `dola::cue::CuePlayer` を刻む。`compile.rs` は空でない台本の頭に必ず `ClearAll`（バルーンを消す）を置く。`CuePlayer` は受け身の作りなので、いくつ同時にあってもよい。
- **見た目の受け手**: 出来事は再生中のトークの `CuePlayer` に登録した受け手（`emo2_boot/mod.rs` の sink の並び）すべてに配られ、受け手が名前で拾う。`\s[n]` は `CueCommand::Emote` を seriko が、`\![bind,…]` は `Custom("bind")` を seriko の `handle_message` が拾う。seriko の受け箱は 1 つの FIFO で、どのトークから来た出来事も同じに当てる。
- **1 本のトークを前提にしている所**: seriko の `looper.rs` の `observe_cue`（出来事の `at` からトークの時間の起点を見積もり、`ClearAll`／`Clear` で talk の流れを戻す）・`emo2_boot/talk_lifecycle.rs` の `BalloonLifecycleSink`（`begin_talk` と sink の破棄を TalkStarted／TalkEnded とみなし「前の TalkEnded の後に次の TalkStarted」を約束）・kanade の `current_talk_id`・`TalkDone` の id の突き合わせ（知らない id は `error!` で捨てる）。
- **まだ受け手の無いタグ**: `\i[n]`（`seriko-script-triggers` が作る）・`\![anim,…]`（その後の spec）・音のタグ（`\_v`・`\8`・`\![sound,…]`＝鳴らす所が無い）。今は読み手で `Raw` か受け手の無い `Custom` になり、`debug` の記録だけで捨てられる。

## Desired Outcome

- 台本の冒頭に areka 独自の印のタグがあるとき、その台本は今のトークを止めずに**パラレル**で再生される。印の無い台本の振る舞いは 1 つも変えない（置き換えのまま）。
- パラレルの台本がしてよいのは**見た目と音だけ**（2026-10-21 開発者の答え）＝面の切り替え（`\s`・`\0`/`\1`/`\p[n]` のスコープ）・`\![bind,…]`・`\i`・`\![anim,…]`・音・時間の待ち（`\w`・`\_w`）。文字・バルーン・選択肢・クリック待ち（`\x`）・`\e` 以外の終わり方など、バルーンやトークの流れに触るタグはパラレルの中では効かせず、**読み捨てて記録に出す**（黙って捨てない）。これで「同じバルーンを 2 本が書く」「どちらのクリック待ちか」「どちらが閉じるか」を最初から起こさない。
- パラレルの本数は**縛らない**（2026-10-21 開発者の答え）。届いた分だけ並べて流す。同じ面や同じ bindgroup を複数の台本が書いたときの決まり（後から当たった方が勝つ、など）は要件の段で決める。
- パラレルの台本は主のトークの枠・`Status`・`TalkDone` の突き合わせ・バルーンの生き死にに一切触らない。主のトークが終わっても、置き換わっても、パラレルの流れは自分の終わりまで流れる（終了・ゴーストの切り替えのときの止め方は要件の段で決める）。
- `\i`・`\![anim,…]`・音は、それぞれの受け手を作る spec が着地していればパラレルの中でも効く。本 spec は「パラレルで流して受け手へ届ける」所までを持ち、受け手そのものは作らない。
- 作者向けの説明と `doc/COMPAT_ARCHITECTURE.md` の「areka が決めた点」への登記。

## Approach

開発者の指示どおり「台本の冒頭の印のタグ」でパラレルを選ぶ。作りの骨格（要件・設計の段で確かめる）:

- **選り分け**: kanade の `on_reply`（と SSTP・`\![raise]` など `StartTalk` を出すほかの所のうち、パラレルを許す所）で、台本の冒頭の印を見て「パラレル」の出口へ分ける。枠（`Phase`）は使わない。印の読み取りは台本の読み手で 1 か所に（`StartTalk` に「パラレル」の旗を持たせるか、別の命令にするかは設計で）。
- **パラレルの再生**: dispatcher に、単一の枠とは別の「パラレルの組」を持たせ、各パラレルの流れに自分の `CuePlayer` を刻ませる（`CuePlayer` は受け身なので並べられる）。終わったら組から外すだけで kanade へは知らせない（またはパラレル専用の知らせ）。
- **見た目と音だけに絞る**: 台本を読んだ後・`CueSheet` に積む前に、許したタグの出来事だけを残す。パラレルの `CueSheet` には頭の `ClearAll` を置かず、バルーンの受け手（文字・lifecycle）には配らない（受け手の組を分ける）。
- **seriko の 1 本前提**: パラレルの出来事が主のトークの時間の起点の見積もり（`observe_cue`）と `talk` の流れを乱さないようにする（出来事に「パラレルから」を載せて見積もりから外す、など）。

採らなかった形:
- **待ち行列（`nobreak` 型）**: 主のトークの後で流すので「トークの最中に見た目を替える」を解かない。
- **何でもパラレル（文字も）**: 開発者の答え（見た目と音だけ）。バルーンの持ち主が 2 本になり、決めることが大きく増える。
- **応答ヘッダで選ぶ（`ScriptOption` 型）**: 開発者は台本の冒頭のタグを指定した。ヘッダは SHIORI ごとに書けるかどうかが分かれる。

## Scope

- **In**: 冒頭の印のタグの読み取り（名前は要件の段で決める）／パラレルと置き換えの選り分け（kanade）／パラレルの再生の組（dispatcher・トークの糸）／見た目と音だけに絞る選り分けと、読み捨てたタグの記録／バルーンの受け手にパラレルを配らないこと／seriko の時間の起点の見積もりを乱さないこと／終了・切り替え・再読み込みのときのパラレルの止め方／決定論テスト（主のトークを止めない・パラレルの流れが複数・主が先に終わる・パラレルの流れが先に終わる・読み捨ての記録・印の無い台本は今どおり）／作者向けの説明と `doc/COMPAT_ARCHITECTURE.md` の登記。
- **Out**: `\i[n]` の受け手（`seriko-script-triggers`）・`\![anim,…]` の受け手（その後の spec）・音を鳴らす所（受け手の無い今は記録だけ）／シェルの書き方だけのホバー（`shell-hover-animation`）／SHIORI の `OnMouseEnter`／`OnMouseLeave`（`mouse-click-wheel-events`）／`\t` の区間（`sakura-time-critical`）／パラレルの台本に文字・バルーンを許すこと（開発者の答えで外した）／PLUGIN の `ScriptOption: nobreak`（待ち行列）。

## Boundary Candidates

- 印の読み取りと見た目・音だけへの選り分け（`crates/areka-parsers/src/sakura/`・`crates/areka-sakura/src/compile.rs`）。
- パラレルと置き換えの選り分け（`crates/areka-kanade/src/schedule/{steady,events,types,mod}.rs`・`crates/areka-talk/src/lib.rs` の約束）。
- パラレルの再生の組（`crates/areka-ghost/src/dispatcher.rs`・`crates/areka-sakura/src/drive.rs`・`crates/areka-ghost/src/sink.rs`）。
- 受け手の側の 1 本前提の手当て（`crates/areka-seriko/src/{actor,looper}.rs`・`crates/areka/src/emo2_boot/{mod,talk_lifecycle}.rs`）。

## Out of Boundary

- 受け手の新設（`\i`・`\![anim]`・音）。
- 当たり判定・マウスの出入り（入力の側）。
- dola の時刻の型（v0.2.0 の時刻の土台が持つ）。

## Upstream / Downstream

- **Upstream**: v0.2.0 の時刻の土台（✅ `dola-interrupt-ticks`＝`drive.rs`・`dispatcher.rs` のトークの時計と起点を作り替える＝その後の形にパラレルを足す）・`talk-thread-count-growth`（トークの糸の数＝パラレルで糸が増える前に片付けておく）・`mouse-click-wheel-events`（`OnMouseEnter`／`OnMouseLeave` を送る＝ホバーで使う入口）。`seriko-script-triggers`（`\i`）は無くても着手できる（着地していればパラレルの中で効く）。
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
3. **書き合いの決まり**: 本数を縛らないので、同じスコープの面・同じ bindgroup を主のトークとパラレルの流れ、またはパラレルの流れどうしが書いたとき（後から当たった方が勝つ、を推す）。主のトークが後で面を替えたらパラレルの面は上書きされてよいか。
4. **止め方**: ゴーストの終了・切り替え・再読み込み・利用者のクリックでの中断（ユーザーブレーク）のときパラレルの流れをどうするか。主のトークが置き換わったときは止めない（推し）。
5. **どの入口で許すか**: SHIORI の返事だけか、SSTP・MCP の `sakurascript`・`\![raise]` の結果もパラレルで流せるか。`OnSecondChange` の返事（今はトーク中は捨てる）に印があればパラレルで流すか。
6. **SSP で測ること**（SSP の MCP）: 印のタグを SSP がどう扱うか（読み飛ばしてほかを生かすか）。

## 2026-10-21 起票時の見立て

- **規模**: M（12〜16 タスク）。20 を超えるなら「受け手の側の 1 本前提の手当て」を切り出す。
- **優先度の区分**: A（開発者が起票を頼んだ）・段＝その他。
- **要件定義のモデル**: Fable（ukadoc に無い書き方をゴーストの作者へ新しく約束する＝先例の無い公開の契約・kanade と dispatcher の「単一の枠」という前提を崩す）。

> **2026-10-28 `/kiro-discovery`（ノベルゲーム基盤）の申し送り**: 音を鳴らす所は新しい `sound-canon-tags`（ノベルゲーム基盤の段の先頭・正典の `\_v`・`\_V`・`\8`・`\![sound,…]`・再生の土台は Media Foundation）が持つ。この spec の方が先（v0.4.0）なので、音は今のまま「受け手へ届けて記録するだけ」でよい。

> **2026-11-20 開発者との議論の決め**（全文は `doc/ideas/novel-decisions-2026-11-20.md`）: ⑴ areka は、SSP と同じ「さくらスクリプトの再生機」で、違いはパラレルを許す設計に在る（開発者）。パラレルは、表現力の土台である。⑵ 「並走は並走」（開発者）。areka は、パラレルの命令も、次の台本の命令も、届いた順にそのまま当てる。「後から始まった流れが表情を置いたら、前の並走はそのアクターへ書かない」という裁きは作らない。⑶ パラレルの 1 本に「進める命令」を書けて、今出ている台本（主の流れ）を進められる事が要る（絵のクリックで進める働き・既読スキップモードの入切の出し方）。⑷ 同じ命令を複数の受け口が拾ってよい。

> **2026-11-20 作り直しの後の決め**（全文は `doc/ideas/novel-decisions-2026-11-20.md` の末尾・骨組みは `doc/ideas/novel-redesign-2026-11-20/00-architecture.md`）: ⑴ 既読スキップモードが「入」の間、主の台本の中の区間も、待ちを飛ばして一度に配る（開発者の承認）。先頭にパラレルの印の在る 1 本は、速く進めない。⑵ pasta の取り決めから、「後から始まった流れが表情を置いたら、前の並走は書かない」の 1 文が外れた。⑶ 1 本まるごとの印と、区間の開く印は、別の綴りにする。areka は、先頭の文字列だけを見る。

> **2026-11-22 申し送り（window-resetwindowpos-hold より）**: 位置の指令の預かり（`crates/areka-runtime/src/frame/move_hold.rs` の `HeldCue.talk_ends`）は「その指令を運んだトークが終わったか」を、トークの終わりの通し番号（`RuntimeWiring.talk_ends`。`balloon_visibility_phase.rs` が `TalkEnded` で進める）で読む。`PositionCue` と `TalkEnded { at }` はトークの識別を持たないので、割り込みでトーク A の `TalkEnded` と次のトーク B の時刻 0 の位置の指令が同じフレームに届くと、B の指令も「運んだトークが終わった」と読み、まだ面の指令を受けていない窓を隠れたままと決めて並べ直しを早く当てる（起動の確定が直す・害はこれだけ）。トークを並べて走らせるこの spec でトークの識別を出来事に持たせるなら、見直しが要る論点: 預かりの判定を通し番号からトークの識別へ替えるか。参照: `.kiro/specs/completed/window-resetwindowpos-hold/design.md` の預かりの節と tasks.md の Implementation Notes「残る競り」。

> **pasta の取り決め（取り決めの版 1）からの依頼 02「パラレル」**（依頼書: https://github.com/ekicyou/pasta/blob/main/doc/areka-requests/02-parallel.md ・食い違えば pasta の `book/src/reference/baseware-contract.md` が正・pasta のどの版に要るかは未定＝areka の着地待ち・フェーズ 3 の前半）:
> - 足すこと: 1 本まるごとの印は引数なしの `\![parallel]` で、1 本の最初の文字から書く（前に `\0` も空白も置かない）。区間は `\![parallel,1]`〜`\![parallel,0]`（閉じる印が無ければ 1 本の終わりまで・入れ子は効かせずに記録・閉じる印でスコープを開く前の値へ戻す）。パラレルに書ける物＝見た目（サーフェス・着せ替え・アニメーション・`\i[ID]`）・位置・重ね順・大きさ・透明度・切り抜き・音・待ち・進める命令・既読スキップモードの入切。読み捨てて記録する物＝字・選択肢・`\x`・`\_q`・`\__v`・`\![set,choicetimeout]`・`\![set,balloontimeout]`・`nouserbreakmode`・続きの命令・目印・出し直しの印・話者の名前・ウィンドウモードの命令・並び・字を受ける印・転換（どの種類も）。届いた順にそのまま当てる（勝ち負けなし）。パラレルの流れは自分の末尾まで走り、クリックで進める働きは効かない。出し直しの頭とウィンドウモードを出る時に止める。続きの命令の返事がパラレルの 1 本なら話はそこで終わる。選ばれるのを待つ間も走る。既読スキップの間は主の 1 本の中の区間も待ちを飛ばして一度に配り、先頭に印の在る 1 本は速く進めない。
> - 取りやめること: 前の暫定設計（`provisional-design.md` の 5 章の 1）の「引数なしの `\![parallel]` を効かせない」前提。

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

## 申し送り（`seriko-animation-options` より・2026-12-20 の実装の検証）

- 面を離れる口 `on_surface_changed`（`crates/areka-seriko/src/looper_stage.rs`）に時刻 `at` の引数が足された。呼ぶときは直後の作り直し（`refresh`）に渡す時刻をそのまま渡す。`\s` の切り替え（`StopCause::SurfaceChanged`）のときだけ shared-index の控えを取り、直後の作り直しで使い切る。
- animation の `exclusive` の門が入った。台本から animation を始める道を足すときは、始める前に `holder_at` を当て、排他のアニメーションを始めたら `settle` で相手を止める（`doc/COMPAT_ARCHITECTURE.md` §8 の節「animation の option」）。

## window-timed-directives からの申し送り（2026-12-20）

- `PositionCue` の腕が変わった。`Move` は `CueStamp { fire_time, talk }`（合図の発火時刻とトークの番号）・`MotionSpec`（長さと速さの形）・`MoveMode`（同期か非同期か）を持ち、`--event=` つきの同期の `\![move]` には区切りを解く札 `ReleaseToken` が付く。`MoveCancel`・`SetScaling`・`SetAlpha` の腕も足された（`crates/areka-runtime/src/move_cue.rs`）。
- `--event=` つきの同期の `\![move]` は、dola の `BarrierKind::WaitForRelease` の区切りへ compile される。台本の続きは、`OnMoveComplete` の往復の後に区切りが解けるまで再生しない（`crates/areka-sakura/src/compile.rs`）。並べて再生する道を足すときは、この区切りの待ちを壊さない。

## 申し送り（end-task-helper-tree より）

- kanade の内部の止まり方に `TermCause::HelperExitedWhileClosing` が増えた（`schedule/types.rs`）。公開の語（`KanadeStopCause`）は増えていない。
- 故障へ進む共通の終端 `to_unloading_fault`（`schedule/mod.rs`）は設定を受け取り、`schedule/helper_exit.rs` の `verdict` で「保つ・閉鎖・故障」を決める。故障の入口を足すなら、この終端を通す。
- 閉じる途中かどうかは、相と控え（`pending_close`）で見る。相を足すなら `helper_exit::is_closing` に入るかを決める。
- 参照: `.kiro/specs/completed/end-task-helper-tree/design.md` の「HelperExitVerdict」。

## 2026-12-20 棚卸59の再測定（main 7cbe977fa）

- 前提の変化（`window-timed-directives`）: 時間つきの窓の指令が合図にトークの番号（`CueStamp.talk`・`crates/areka-runtime/src/move_cue.rs`）を持つようになった。区切りを解く指示は、`crates/areka-ghost/src/dispatcher.rs` の `on_release_wait` が「今の 1 本」にだけ渡す。知らせの側（kanade の `schedule/move_complete.rs`）も、同期の移動は今のトークの番号のときだけ送る。**このままでは、パラレルの流れに書いた `--event=` つきの同期の `\![move]` は知らせも解きも来ず、その流れが終わらない**＝流れの置き場が番号で解く指示を引き当てる形を、要件と設計に入れる。
- 前提の変化（ほかの 2 本）: `seriko-animation-options` で seriko の `looper.rs` は 933 行に減り、排他の門（`looper_exclusive.rs`）が入った。`end-task-helper-tree` の増やした止まり方は上の申し送りのとおり。`mouse-hover-event` で kanade の `schedule/events.rs` は 1,000 行ちょうど＝1 行も足せない。
- `balloon-append-tags`（v0.4.0・先に着地）が「頭の `ClearAll` を置かない」形を `crates/areka-sakura/src/compile.rs` の 472 行目に作る。この spec はそれを使う。2 本を同じウェーブに置く約束は立たない（どちらも同じ行の条件を変える。組み立ての外で後から `ClearAll` を抜く形にすれば避けられるが、区間の印では時刻と控えの順番も組み立ての中で決まるので、回避のための作りになる）。新しい議題: パラレルの 1 本に書いた `\C` は読み捨てて記録する側か。
- 引き継ぐ議題: パラレルの 1 本には「喋った中身の封」（`schedule/talk_spoken.rs`）をしない・話し始めと話し終わりを送らない・`raiseother`／`notifyother` を読み捨ての側に置くか・交代モードで画面に出ていないゴーストのパラレルの 1 本を門（`crates/areka-ghost/src/{talk_gate.rs, dispatcher_hold.rs}`）で通すか持つか捨てるか。旗と入口の先例は `StartKind`。`next_due` と `pending_payloads` の公開はこの spec が足す。
- 境: この spec＝1 本まるごとの印 `\![parallel]`・区間の印・配る順・流れの置き場と「全部止める」口・終了と切り替えでの止め方。`talk-fast-forward`＝進める命令と既読スキップの入切を主の流れへ効かせる道・既読スキップの間の区間の配り方・出し直しの印で止めること・続きの命令の返事が印の在る 1 本のときの終わり方。`\_V` の待ちは `sound-canon-tags`。
- 触るファイル（必ず）: `crates/areka-talk/src/lib.rs`(201)・kanade の `actor.rs`(984)・`schedule/{steady(932), mod(807), types(470), start_kind, sstp(335), steady_choice_script, wait_queue, boot, close, change, translate(357), talk_origin, talk_meta, script_log, talk_spoken(72), move_complete(85)}.rs`＋新しい `schedule/parallel.rs`・`crates/areka-sakura/src/{compile(606), drive(696)}.rs`＋新しいファイル・dola の `cue/{schedule(253), runtime(405)}.rs`・`crates/areka-ghost/src/{dispatcher(574), dispatcher_hold(118), sink(288)}.rs`＋新しいファイル・seriko の `{actor(791), actor_sink(212)}.rs`・`crates/areka-runtime/src/{talk_lifecycle(355), consumer_ledger(461), user_break_cue(225)}.rs`・`doc/COMPAT_ARCHITECTURE.md` §8。kanade の `actor.rs`（残り 16 行）と `steady.rs`（残り 68 行）は、足す分を新しいファイルへ。
- 触るファイル（決めしだい）: seriko の `looper.rs`(933)・`crates/areka-runtime/src/{frame/move_hold.rs(544), other_ghost_cue.rs(179), move_cue.rs}`・kanade の `schedule/other_ghost.rs`(119)・`crates/areka-session/src/runtime_boot.rs`(237)・`crates/areka-emo-text/src/sink.rs`(545)・`crates/areka-session/src/ghost_swap/{board(613), director(249)}.rs`。依存のクレートは変わらない。emo-text にファイルを足さない。
- 規模: 21〜28 タスク（区切りを解く指示の引き当てで +1）。分割の案: なし（30 の内）。
- 先に要るもの: `balloon-append-tags`（`compile.rs` の頭の `ClearAll`）。`window-snap-other-windows`・`emo-text-color-glyph-reuse` とは 0。版の外では `talk-fast-forward`（この spec を先に）・`sakura-time-critical`・`seriko-script-triggers`。
- 優先度の区分: A（10-21 開発者の依頼）。要件定義のモデル: Fable（主のトークのスレッドと dispatcher のスレッドが、流れを進める役を受け渡しながら全部の流れを時刻の順に配る並行の約束を新しく作る＝`02-parallel.md` の 6.5。何本も並べて流す約束の先例は無い）。
- 本文の古い所: 「待ち行列は設計で禁じている」（`schedule/wait_queue.rs` からもトークが始まる）。seriko の `observe_cue` は起点の見積もりをしない（`actor_sink.rs` の `origin_set`）。`emo2_boot/{mod,talk_lifecycle}.rs` は `crates/areka-session/src/runtime_boot.rs` と `crates/areka-runtime/src/talk_lifecycle.rs`。2026-11-22 の申し送りの「`PositionCue` はトークの識別を持たない」は、時間つきの指令では古い（預かりの判定 `move_hold.rs` は今も通し番号で、論点は残る）。骨組みは `doc/ideas/novel-redesign-2026-11-20/02-parallel.md`（コードの行は当時の物）。

## pasta との着地の順

- 今の pasta には、区間の印を閉じない不具合が在る（pasta の spec `parallel-mark-close`）。閉じない区間は台本の終わりまで続き、後ろの台詞と `\-` が読み捨てられる。
- areka のパラレルが入る版を出す前に、`parallel-mark-close` を入れた pasta を出し、同梱のゴーストの `pasta.dll` も更新する。
- タスクの生成は、`balloon-append-tags` の着地と main の取り込みの後に行う（設計の「前提と申し送り」の引き直し 4 つの後）。

## 申し送り（balloon-append-tags より・2026-12-23）

- 頭の `ClearAll` を置くかどうかは、`crates/areka-sakura/src/compile.rs` の条件 `!append && !cues.is_empty()` の 1 か所で決まる。`\C` で始まる台本は、`ClearAll` の代わりに追記の合図を置く。字が無くても合図が 1 つでもあれば `ClearAll` を置く決まりは変えていない（SSP の測りで、`\C` の無い台本は前の台詞を消す）。
- 追記の台本は、前の台本の選択肢の待ちを引き継ぐ。kanade は `schedule/choice_carry.rs` で帳簿を、再生の側は `crates/areka-ghost/src/dispatcher.rs` で前のトークを、次のトークの始まりまで持つ。パラレルの 1 本を始めたときに、主の流れの待ちを引き継いだり捨てたりしない形が要る。
- トークの始まり・追記・終わりの知らせを、文字の層・seriko・`areka-runtime` の `talk_lifecycle.rs` がそれぞれ受ける。パラレルの 1 本がこの知らせを出すと、主の台詞のバルーンの時間切れが数え直しになる。
- 論点: パラレルの 1 本の先頭に書いた `\C` と、`\*` をどう扱うか。
- 参照: `.kiro/specs/completed/balloon-append-tags/design.md` の「SakuraDecode・ScriptCompile」「ChoiceCarry」「TalkDriver」。
