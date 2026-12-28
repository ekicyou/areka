# Brief: talk-fast-forward

> 2026-10-01 `/kiro-discovery`（シェル内バルーン）で起票。roadmap「シェル内バルーン」節。普通のバルーンにも効く。本文の file:line は起票時（main `35209987`）の実測＝着手時に引き直すこと。

## Problem

- **利用者**: 1 字ずつの表示を待たずに読み終えたいとき、クリックで先へ進める手段が無い。今あるのはダブルクリックでの中断だけ（台本を止めてバルーンを消す）。
- **作者**: クリック待ち `\x`／`\x[noclear]` が使えない（転記層で素通し）。あふれた台詞を区切る正典の手段が `\x` と `\c` なので、シェル内バルーンの小さな箱では特に要る。クリック待ちの印 `clickwaitmarker.*` も無い。
- 正典に「話している最中のクリックで進める」働きは無い（ukadoc で「早送り」「スキップ」0 件・SSP 本体の利用者設定の側と見られる）。

## Current State

- 1 字ずつの表示は台詞の時計で決まる（`crates/areka-emo-text/src/state.rs` の表示時刻・`crates/areka/src/emo2_boot/talk_clock.rs`）。全部を即時に出す口は無い。
- バルーンの左ダブルクリック＝中断（`crates/areka/src/input_events/user_break.rs`・`nouserbreakmode` で抑止）。1 回のクリックは選択肢の選択だけ（`input_events/balloon.rs`）。
- `\x` は網羅台帳で `alias`、`\x[noclear]` は `vocabulary-only`（`doc/ukadoc-coverage/ledger/sakura-script.toml`）。`clickwaitmarker.*` は `absent`（`assets.toml`）。いずれも引受先は `balloon-canon-residue` → 分割後は `balloon-lifecycle-events`（項目 9）。
- wintf に使われていない typewriter の `skip()` がある（`crates/wintf/src/ecs/widget/text/typewriter/mod.rs`）。

## Desired Outcome（2026-10-01 開発者確定）

- **進める**: 話している途中にバルーン（普通のバルーンもシェル内バルーンも）を 1 回クリックすると、**次のクリック待ち（`\x`）か台詞の終わりまで一気に進む**。文字の表示も `\w` の待ちも飛ばす。途中のサーフェスの切り替え（`\s`）などは飛ばさず順番どおり一瞬で適用する。仕組みは「台詞の時計を `\x` の地点まで早回しする」（台詞は絶対時刻の台本＝dola で動くので、早回しで壊れない）。
- **シェル内バルーンの箱のクリック**: 話している最中なら進めることだけを行い、シェルの当たり判定へのクリックのイベント（`OnMouseClick` など）は送らない。話していなければ従来どおりシェルのクリック。
- ダブルクリックでの中断は今のまま。
- **`\x`／`\x[noclear]`**: 正典どおり（`\x` はクリック後にスコープを `\0` へ戻し `\f` 系を解除・`\x[noclear]` は内容とスコープと `\f` 系を保つ）。クリック待ちの間は `clickwaitmarker.*` の印（`clickwait*.png`）を出す。
- **原則（開発者裁定）**: クリック待ちは台本に明示した `\x` だけ。areka が自動でクリックを求める仕組み（自動の改ページなど）は作らない——デスクトップマスコットは利用者の状況にお構いなしに喋るもの。

## Approach

- 進める働きは表示の側の特別扱いではなく、台詞の時計（talk clock）の早回しで実現する（文字の層・SERIKO・音などが同じ時計を見ているので一貫する）。
- `\x` は台詞の時計を止める点として台本に置き、クリックで再開する。

## Scope

- **In**: 進める（普通のバルーン・シェル内バルーン）、箱のクリックの振り分け、`\x`／`\x[noclear]`、`clickwaitmarker.*`（印の位置のキーと画像の系列の `clickwait*`）、網羅台帳の更新、決定論テスト。
- **Out**: `\_q`・`\![quicksection]`・`\![set,balloonwait]`（`sakura-time-directives` の担当のまま。進めるのは利用者の操作、`\_q` は台本の指示で別物）・`OnBalloonClose` 等のイベント（`balloon-lifecycle-events`）・あふれのフェード（`balloon-scroll-fade`）。

## Boundary Candidates

- 入力（クリックの振り分け）と、台詞の時計（早回し・`\x` での停止と再開）と、印の表示。

## Out of Boundary

- 中断（ダブルクリック）の規則・`nouserbreakmode`。

## Upstream / Downstream

- **Upstream**: `shell-balloon`（箱のクリックの振り分けはシェル内バルーンの当たり判定の上に乗る）。印の画像の系列の解決は `balloon-markers` と同じ仕組み（先に着地した方が作り、後の方が使う）。
- **Downstream**: なし。

## Existing Spec Touchpoints

- **Extends**: `balloon-lifecycle-events`（項目 9「`\x`／`\x[noclear]`」を本 spec が引き取る＝同 brief へ追記済み）。
- **Adjacent**: `sakura-time-directives`（`\_q`・`balloonwait`）・`balloon-lifecycle-events`（中断で終わった会話のタイムアウト起点＝項目 10 は向こうのまま）。

## Constraints

- 決定論テスト網羅は必達（時計の早回しは注入した模擬時刻で確かめる。模擬時刻は観測を追い越さない）。
- ログ無しの失敗の経路を作らない。

## 2026-10-10 `areka-P0-seriko-trigger-intervals` の完了時の申し送り

出どころは `completed/areka-P0-seriko-trigger-intervals/tasks.md` の Implementation Notes（9.2 の ②・検証の ⑷）と同 spec の設計書（Revalidation Triggers）。

- **実機で見たこと（2026-10-10）**: 台本の `\x` は、待ちもせず消しもしない（`まつ。\xあと。` は、間を置かずに続けて出た）。上の Problem・Current State に書いてあるとおりの今の姿で、新しい事実は無い。同 spec の Implementation Notes はこの件の引受先を `balloon-canon-residue` と書いたが、`\x`／`\x[noclear]` は本 spec が引き取っている（上の Existing Spec Touchpoints）。
- **口パクが、文字の現れる時刻の式を写して持つようになった**: `seriko-trigger-intervals` で、seriko は interval `talk,数値` のために「i 文字目が現れる時刻」を自分でも計算する（`crates/areka-seriko/src/talk.rs` の `TalkFeed`＝文字の層の `RevealSchedule::extend_chunk` と同じ式・`TalkEpoch`＝`TalkClock::observe_cue` と同じ式）。**共有ではなく写し**で、文字の層の式を変えても赤になるテストは無い。
- **本 spec がすること**: 進めること（残りの字を一気に出す）や `\x`（時計を止めて、クリックで再開する）で、文字が現れる時刻・起点・cue の届き方を変えるなら、`talk.rs` の写しも同じに変える。変えないと、口だけが元の時刻で動く（進めて字が全部出た後に、口が遅れて動き続ける形になりうる）。要件の段で、進めている間の口の動かし方（区切りを 1 回の刻みで何個も越えたときは、最新の 1 つだけ鳴る決まりが今ある）を 1 行確かめる。
- **見張りの持ち主**: 写しと文字の層の式の一致を見張る仕組みは、新しい spec `seriko-talk-clock-fidelity` が持つ。そちらが先に着地していれば、本 spec の変更で見張りが赤になる。本 spec が先なら、`talk.rs` を手で合わせ、同 spec の brief に合わせた所を 1 行残す。

## 2026-10-23 棚卸㉙の追記
- **印の画像の系列（`clickwait*`）を分け合う相手は `balloon-markers` から `balloon-scroll-arrows`（v0.1.0）に替わった**。同 spec が `balloon-markers` の前半を切り出したとき、装飾の系列の土台（emo-present の `balloon.rs` の `SeriesFamily` の装飾の行・旧名の段・「`clickwait*` も同じ仕組みで解けるようにする」）もあちらへ移った（同 brief の Approach と Downstream）。`balloon-markers` に残った後半（オンラインの印・数字・SSTP の印）は `clickwait*` に触らない。
- **`clickwaitmarker.*` の鍵と、印を出す振る舞いは今も本 spec の物**（`balloon-scroll-arrows` の Scope の Out に「`clickwaitmarker` の振る舞い（`talk-fast-forward`）」）。
- 本文の 46・75・84・93・98・123・141 行目の `balloon-markers` は `balloon-scroll-arrows` と読み替える。列の順は「`balloon-scroll-arrows` が先に系列の土台を作り、本 spec はそれを使う」見込みで、「先に着地した方が作る」の取り合いは無くなる。印を文字の面の中で描くか emo-present で重ねるか（議題 3）も、あちらの答えに合わせる。
- 並走: `balloon-scroll-arrows` とは emo-text の `actor*.rs`・`viewbox*.rs`・`input_events/shell_box.rs`・`user_break.rs`・emo-present の `balloon.rs` が重なる＝同じウェーブに置かない。

## 2026-10-31 棚卸㉛の追記（完了 `balloon-scroll-arrows` の残り物）

- **件 A（区分 B・小さい）**: 矢印の押下が中断の判定の「前の押下で選択したか」を上書きしない。`crates/areka/src/input_events/user_break.rs` の `prev_press_selected` は、バルーンの押下の道（269〜270 行目・371〜372 行目）でだけ書き替わり、矢印が押下を使い切ったときは書き替わらない。このため「選択肢をクリック → 矢印をクリック → 矢印の外をダブルクリック」で、ダブルクリックの 1 打目が前の選択の続きと読まれ、中断を取らない（完了 `balloon-scroll-arrows` の `tasks.md` の 6.2 の記録）。進める働きも同じ押下の道を触るので、この spec の要件の段で一緒に直すか、決まりとして記録して閉じるかを決める。規模は 1 タスク（直しと端の場合のテスト）。

> **2026-11-20 開発者との議論の決め**（全文は `doc/ideas/novel-decisions-2026-11-20.md`）: ⑴ 「既読スキップ基盤」を 1 つ作り、`\_q`（`sakura-time-directives`）・吹き出しのクリックで進める働き・進める命令・既読スキップモードの入切・出し直しの印を、その上の道具にする（開発者「高速再生と\_qで、基盤はおなじ」）。brief の切り方は、この向きで見直す。⑵ 置き場は dola の直し（v0.2.0）の後（開発者「dolaの直しは最優先事項」）。⑶ 進める働きは中身を見ない（開発者「早送りは早送り。再生内容に依存せず即時に次に移るべき」）。音だけ鳴らさない、という特別扱いは作らない。⑷ 絵のクリックで areka が自分で進める形は取らない。クリックは今までどおりイベントを投げ、SHIORI が「再生を進める命令」を持つ台本をパラレルの 1 本として返す。⑸ ノベルの 1 本の末尾は、`\x` ではなく「続きを示すキューコマンド」になった（`\x` の意味は変えない）。⑹ 同じ命令を複数の受け口が拾ってよい。

> **2026-11-20 作り直しの後の決め**（全文は `doc/ideas/novel-decisions-2026-11-20.md` の末尾・骨組みは `doc/ideas/novel-redesign-2026-11-20/00-architecture.md`）: ⑴ 吹き出しを押したら進める、は、正典に無い動きだが、命令なしで足す（開発者の承認）。⑵ シェルの中の箱・舞台の箱のクリックは、今のまま SHIORI へ送る。areka が自分で使うのは、選択肢とアンカーの行だけ。⑶ クリック待ちの間に、終了やゴーストの切り替えを選んだら、待ちを打ち切る。⑷ 既読スキップ基盤は、時刻の土台（✅ `dola-interrupt-ticks`）に 5 つの約束を求めた。その要件に入って着地した。

> **pasta の取り決め（取り決めの版 1）からの依頼 01「再生の制御」**（依頼書: https://github.com/ekicyou/pasta/blob/main/doc/areka-requests/01-playback-control.md ・食い違えば pasta のマニュアルの章「ベースウェアとの取り決め」`book/src/reference/baseware-contract.md` が正・0.7.0 に要る・フェーズ 3 の前半）: この束は再生の制御の束として切り直してよい（骨組み `doc/ideas/novel-redesign-2026-11-20/00-architecture.md` の 11 章の ①〜③）。
> - 足すこと: 1 本の形（並び順・出し直しの印 `\![play,again]` は 1 本の先頭＝最初の字と待ちより前でだけ効かせ、先頭に無ければ効かせずに記録・続きの命令は末尾で受け、選択肢の在る 1 本には置かない・同じ時刻の命令を全部当ててから最初の絵を出す・`\![play,fastmode,0]` が最初の字より後ろなら前の字は一度に出る）。続きの命令 `\![play,next,ミリ秒,イベント名,r0,r1,…]`（止まって待つ・押されるかミリ秒が過ぎたらイベントを GET・r0 から Reference0 へ・ミリ秒が 0 以下か読めなければ時間では進めない・返事までバルーンを消さず字を残し talking のまま・続きが届いたら前の字を消して空の箱のまま再生・返事が無ければ話を終える）。進める命令 `\![play,fastforward]`（パラレルで届いたら今の行を替えずに進める・中身を見ない）。既読スキップモード `\![play,fastmode,1／0]`（入っている間は次々に進め選択肢で止まる・入切は当てるだけでしまわない・ゴーストを降ろす時・SHIORI だけを読み直す時・ウィンドウモードを出る時に 0・出し直しでは戻さない・遊ぶ人の中断では切らない）。進めることと既読スキップは字・待ち・絵と窓の値に効き、音は時間で進む。出し直しの 1 本は字を一度に出し `\w`・`\_w` を飛ばす。待っている 1 本は SHIORI が返した 1 本で置き換え、残る `\![raise]` と続きの命令を実行しない。箱が押されたら今のまま `OnMouseClick`（選択肢とアンカーの行を除く）。どこを押したら進めるかを areka は決めない。
> - 取りやめること: `\![play,xtimeout]`（暫定設計の仮の名前。自動で進む時間は `next` の引数）。

## 2026-12-03 `shiori4-host-requests` の要件討議からの申し送り
- `\x` で待っているトークは「まだ終わっていない」として扱う。`shiori4-host-requests` の待ちの列は、トークの終わり（`TalkDone`）で先頭を出し、`Tag` 付きの post の完了（`OnHostComplete` の `completed`）も同じ時に出すので、`\x` の待ちの間は `TalkDone` を出さないこと（受け皿は dola の `BarrierKind::WaitForInput`）。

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

## 申し送り（text-reveal-fade より）

- 進めた合図を配り終えた後、文字の相より前に `TextLayerRuntime::finish_fades` を呼ぶと、その時点までに届いた字が即座に不透明になる（呼んだ後に届いた字は普通にフェードする。置き直しで時刻が動いても不透明度は下がらない）。この口は text-reveal-fade が用意して試験済み（`finish_fades_settles_every_place_and_survives_an_origin_shift`）。呼ぶ側の結線はこの spec の持ち分。
- 根拠は `.kiro/specs/completed/text-reveal-fade/design.md` の Revalidation Triggers。

## 2026-12-12 棚卸56の再測定（main 8db2be08）
- 前提の変化: 「既読スキップ基盤」の時刻の側は、`dola-interrupt-ticks` でほとんど着地している（`crates/dola/src/cue/` の `reanchor`・`shift_origin`・`step` と、起点が動いたことを受け手へ知らせる `origin_set`。文字・seriko・表示の寿命の受け口はこの知らせをもう受けている）。`\x` の受け皿も在る（`BarrierKind::WaitForInput`・`resolve_click`）。`reanchor`・`shift_origin`・`resolve_click` の本番の呼び手はまだ無い。seriko の `talk.rs` の写しの件（10-10 の申し送り）は、起点の知らせに乗せれば追従する見込み＝要件の段で確かめる。
- `parallel-visual-script`（v0.4.0）は、この spec を待たない（あちらの棚卸56の節）。順は逆で、あちらが先＝パラレルに書いた進める命令を主の流れへ効かせるのは、この spec の仕事。あちらから引き取る 4 つ＝その道・既読スキップの間の区間の配り方・出し直しの印で流れを止めること・続きの命令の返事が印の在る 1 本だったときの終わり方。版は縛らないままでよい。
- 先に要るもの: 働きの上では `parallel-visual-script`（上の 4 つの分だけ。ほかは待たない）。列の上では先頭でない＝文字とバルーンの列で `range-choice-tag` → `link-context-copy` → `balloon-link-hover` → `balloon-font-file` → `text-typesetting` の後、台本のコンパイルの列で `range-choice-tag` の後。
- 規模: 合わせて 32〜40（見込み。設計メモ `01-playback-control.md` の 13 章の束 2・3＝26〜33 に、残る基盤と上の 4 つを足した）＝30 を超える。まだ 1 度も分割していないので、先頭に来たら切る。
- 分割の案: 前半 `talk-fast-forward`（18〜23＝クリックで進める・`\![play,fastforward]`・`\![play,fastmode]`・`\![play,again]`・パラレルからの 4 つ・件 A）＝`crates/areka-input/src/{balloon_pressed, user_break(435), shell_box(149), shell_box_handler(402)}.rs`・kanade の `msg.rs`（675）・`actor.rs`・`schedule/`・`crates/areka-talk/src/lib.rs`・`crates/areka-ghost/src/dispatcher.rs`（461）・`crates/areka-sakura/src/{drive(638), compile(589)}.rs`・dola の `cue/`・`crates/areka-runtime/src/consumer_ledger.rs`（424）。後半 `click-wait-tag`（仮・14〜17＝`\x`・`\x[noclear]`・`clickwaitmarker.*`・`\![play,next]`）＝`crates/areka-parsers/src/{sakura/{decode(490), model(185)}, balloon/{model, parse}}.rs`・`compile.rs`・`drive.rs`・`dispatcher.rs`・kanade の `schedule/`・`crates/areka-emo-present/src/balloon_marker.rs`（400）・emo-text の `state.rs`・`state_decoration.rs`・`actor.rs`・`marker_surface.rs` と新しいファイル（`lib.rs` の席）・台帳 `ledger/{sakura-script,assets}.toml`。後半は前半の後（`compile.rs`・`drive.rs`・`dispatcher.rs` を分け合う）。
- 優先度の区分: A（roadmap「シェル内バルーン」節の開発者の確定 6「進める」・pasta の依頼 01）。
- 要件定義のモデル: 前半・後半とも Opus に下げる（Fable の根拠だった「止まる点の後ろの時刻の付け替え」は dola に在り、UI からトークのスレッドへの頼みは選択肢の解決・中断と同じ 1 本の線に乗る）。Fable に戻す条件＝要件の段で、その線に乗らない新しい順の約束が要ると分かったとき。
- 議題（持ち越し）: ⑴ ダブルクリックの 1 打目が進める操作として食われる順 ⑵ 印を文字の面の中で描くか emo-present で重ねるか ⑶ 箱の上で押して動かしたとき、進めることとドラッグの開始を両方起こすか。（`\x` の後ろの時刻をどう付け替えるかは、dola の `reanchor` で答えが出た。）
- 古くなった記述: 本文の `crates/areka/src/emo2_boot/talk_clock.rs` は `crates/areka-runtime/src/talk_clock.rs`、`crates/areka/src/input_events/` と件 A の `user_break.rs` は `crates/areka-input/src/`。本文の「箱のクリックで `OnMouseClick` を送らない」は 11-20 の決め⑵（箱のクリックは今のまま SHIORI へ送る）と食い違う＝決めが正。

## 申し送り（text-reveal-dance より）

- `TextLayerRuntime::finish_fades` は、フェードに加えて字の動き（跳ねる・揺れる）も止める。呼んだ次のフレームで、届いている字は定位置に不透明で出る。呼び口と呼ぶ順は変わらない。
- `RevealMode` はフェードの長さと動きの組になった（どちらも無ければ「いきなり」）。動きの付いた文字の面は、文字の領域の外へ余白を持つことがある。余白は進めた後も外さないので、呼ぶ側が気にすることは無い。
- 根拠は `.kiro/specs/completed/text-reveal-dance/design.md` の Revalidation Triggers と `tasks.md` の Implementation Notes。

## window-timed-directives からの申し送り（2026-12-20）

- 読み手が台本を先へ進めたときは、`TimedWindows::conclude_talk(talk)`（`crates/areka-runtime/src/frame/timed_window.rs`・`pub(crate)`）を呼ぶ。そのトークが始めた時間つきの変化（`\![move]`・`\![moveasync]`・`\![set,scaling]`・`\![set,alpha]`）は、次のフレームで終わりの値へ飛び、ふつうに終わったときと同じに確定する（位置の記憶・`OnMoveComplete`・区切りの解き方も同じ）。

## 2026-12-23 棚卸60の分割（main 4a5ba9dd）

- **分けた**: 後半を新しい spec `click-wait-tag` へ切り出した（棚卸56の「分割の案」どおり）。
- **`click-wait-tag` へ移した物**: `\x`・`\x[noclear]`・`clickwaitmarker.*` と `clickwait*` の絵・続きの命令 `\![play,next,…]`・「待ちの間は `TalkDone` を出さない」（12-03 の申し送り）・クリック待ちの間の終了と切り替え。上の本文と依頼 01 のうち、これらに当たる所はあちらの brief で読む。
- **この spec に残る物**: クリックで進める働き・`\![play,fastforward]`・`\![play,fastmode]`・`\![play,again]`・`parallel-visual-script` から引き取る 4 つ・件 A・`finish_fades` と `conclude_talk` を呼ぶ結線。規模は 18〜23 タスク。
- **先に要るもの**: `parallel-visual-script` の設計が main に在ること（引き取る 4 つの形が決まる）。`click-wait-tag` とは「次の `\x` まで進める」の止まる点を分け合う＝あちらの設計を先に読む。同じファイル（`compile.rs`・`drive.rs`・`dispatcher.rs`）を触るので、同じ時に実装しない。
- **優先度の区分**: A。**要件定義のモデル**: Opus。

## 申し送り（parallel-visual-script より）

- **変わった事実**: パラレルの流れの再生機は主のトークと別に在る（`crates/areka-sakura/src/playback.rs`）。流れを全部止める口は `StopParallel`。止めた流れが預かりに残した位置の指令（`\![move]`・並べ直し）は、捨てられずに当たる。当てずに捨てるのは、SHIORI の読み直しの口（`drop_stopped_flow_moves`）だけである。
- **見直しが要る論点**: 主のトークを進める働きを、流れの再生機へ配らないこと。出し直しの印で流れを止めるとき、残った位置の指令を当てるか捨てるか。
- **参照先**: `.kiro/specs/completed/parallel-visual-script/` の `design.md` の Revalidation Triggers・MoveFlow。

## 申し送り（actor-enter より）

- `\![play,again]` の出し直しでは、`actor-enter` がしまった着せ替えを全員分捨てる（今立っている人の名札は残す）。捨てる働きは `actor-enter` が `areka-seriko` に用意してテストする。印を読んでこの働きを呼ぶ結線は、この spec の持ち分。
- `actor-enter` は `consumer_ledger.rs` に `play,again` の行を足さない。
- 根拠は `.kiro/specs/actor-enter/requirements.md` の要件 5.6（完了の後は `.kiro/specs/completed/actor-enter/`）。
