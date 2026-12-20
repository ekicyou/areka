# Brief: balloon-append-tags

> 2026-10-31 `balloon-scroll-arrows` の完了の棚卸で起票（`/kiro-discovery`）。同 spec のタスク 8.2 の実機の走りで台本に `\C` を書いたところ、areka の `check_script` が `unknown_tag` と答えた。開発者の方針「実機で areka の未対応のためにうまくいかなかった件は、範囲外でもすべて起票」に従う。網羅台帳の同じ群「バルーンの追記と選択肢のタイムアウト抑止」の残り 1 件 `\*` も、持ち主が居ないので同じ spec に入れる。
> 起票の理由（`kiro-complete` 冒頭ステップ手順 3 の条件）: 規模が spec 1 本に相当する（バルーンを消さずに前のトークへ書き足す新しい道が要る）。

## Problem

- **ゴースト「窓際のぱすたさん」の利用者**: 話し終えた台詞が、約 0.2 秒後にバルーンごと消える。ぱすたは窓の重なりを直す台本の先頭に `\C` を書いて前の台詞を残そうとするが、areka は `\C` を捨てて全部のバルーンを空にする。SSP では残る。細部は「件 1」。
- **ゴーストの作者**: 前のトークへ書き足すつもりで `\C` を書いても、areka ではバルーンがいったん空になってから文が出る。里々・YAYA の作例にも出てくるタグで、SSP で書き足しを前提に組んだ会話が areka では途切れて見える。
- **ゴーストの作者**: 選択肢の待ち時間を止める `\*` が効かず、選択肢が待ち時間で消える。作者の意図と逆に見える。

## Current State

- 網羅台帳 `doc/ukadoc-coverage/ledger/sakura-script.toml`:
  - `\C`（`ukadoc:list_sakura_script:_5cC:1`）: `status="absent"`・`owner=""`。壊れ方は「黙って壊れる」。読み手 `decode_bare` の既定の腕から `decode_passthrough_bare` へ落ちて `Raw` になり、台本の組み立て（`areka-sakura` の `compile.rs`）の残りの腕が cue を作らずに捨てる。組み立てが台本の先頭へ前置きする `ClearAll` でバルーンが空になってから表示される。記録は `debug!` で出る。
  - `\*`（`ukadoc:list_sakura_script:_5c_2a:1`）: `status="absent"`・`owner=""`。同じく素通しになる。
- 報告 `doc/ukadoc-coverage/briefing-sakura-script.md` の群「バルーンの追記と選択肢のタイムアウト抑止（2 件）」が、成立させる最小の基盤を「バルーンを消さずに書き足す道と、選択肢の待ち時間を止める道」と書いている。
- areka の `check_script`（MCP）は `\C` を `unknown_tag` と答える（2026-10-31・`balloon-scroll-arrows` タスク 8.2 の実機の走りの記録＝同 spec の `research.md`）。

## Desired Outcome

- `\C` を含む台本は、前のトークのバルーンの中身を消さず、その後ろへ書き足して表示する（ukadoc の定義どおり。細部は要件の段で ukadoc から引き直し、ukadoc で読めない点は SSP の MCP で測る）。
- ぱすたの重ね直しの台本（字を 1 つも出さない `\C` の台本）が来ても、直前の台詞がバルーンに残る。
- `\*` を含む台本の選択肢は、待ち時間で消えない。
- ぱすたが表情を替えても、着ていない部品の `0` を「無視した」とする WARN が並ばない。
- ぱすたを起動しただけでは、正しく動いているのに出る警告（件 4 の 2 種）が `get_log` の `error` に並ばない。
- 字もバルーンのタグも無い台本が前の台詞を消すかどうかが、SSP の測りに基づいて決まっている（「件 2」）。
- 台帳の 2 行が `implemented`・持ち主＝本 spec になる。

## Approach

- 読み手（`areka-parsers` の `sakura/decode.rs`）に 2 つのタグの腕を足し、台本の組み立て（`areka-sakura` の `compile.rs`）で先頭の `ClearAll` を `\C` のときに置かない形にする。選択肢の待ち時間は、今の時間切れの判断の側で止める印を読む。直し方の細部は要件・設計の段で決める。

## Scope
- **In**: `\C` の書き足し（字の無い台本を含む）・字の無い台本の全消しの扱い（件 2）・mustselect の脱衣の WARN の量（件 3）・ぱすたの起動で出る要らない警告 2 種（件 4）・`\*` の選択肢の待ち時間の抑止・台帳の 2 行・`doc/COMPAT_ARCHITECTURE.md` §8 の登記。
- **Out**: バルーンの部分消去（`\c[char,…]`・`\c[line,…]`＝実装しない裁定・記憶 `areka-partial-clear-tags-not-implemented-bitmap-vs-glyph`）。手動の送り（`balloon-scroll-arrows` が持つ）。

## Boundary Candidates
- 読み手と組み立て（台本の構造）
- バルーンの中身を保つ側（文字の層の消去の扱い）
- 選択肢の時間切れの判断

## Out of Boundary
- 選択肢のマーカーの描画（`\![*]`＝`script-small-tags`）。
- 時刻の指令（`\_q` など＝`sakura-time-directives`）。

## Upstream / Downstream
- **Upstream**: `areka-parsers`（読み手）・`areka-sakura`（組み立て）・emo-text（文字の層の消去）。
- **Downstream**: 書き足しを前提に組んだ里々・YAYA のゴースト。

## Existing Spec Touchpoints
- **Extends**: なし
- **Adjacent**: `script-small-tags`（同じ読み手の `decode.rs` を触る・`\![*]`）・`sakura-time-directives`・`balloon-canon-residue`（バルーンの正典の残り）。

## Constraints
- 意味論は ukadoc から輸入する。ukadoc で読めない点は議題の前に SSP の MCP で測る（記憶 `no-ssp-measurement-import-semantics-from-ukadoc`）。
- 優先度の区分: B。件 1〜4 は同梱ゴーストのぱすたで起きる問題なので致命的として扱い、版は v0.4.0。`\*` だけなら C。

## 件 1: ぱすたの台詞が話し終えた直後に消える（区分 B）

- **台本**: ぱすたの `ghost/master/dic/tategaki.pasta` の 72 行目が `OnSecondChange` の返事として出す。字は 1 つも無い。
  `\C\1\s[10]\![move,--X=0,--Y=0,--time=0,--base=0,--base-offset=left.top,--move-offset=left.top,--option=ignore-sticky-window]\0\![reset,zorder]\![set,zorder,s0,b0,s1]\![set,windowstate,!stayontop]\![get,property,OnPastaShellScale,currentghost.scope(0).scaling,currentghost.scope(0).currentmonitor.dpi]\e`
- **出る条件**: 付け直しの印が付いた後にトークが流れ、話し終わって Reference3 が `1` になった最初の `OnSecondChange` で 1 回だけ。印が付くのは、SHIORI の読み込みの直後・`OnMouseDragEnd`・`OnShellScaling`・`OnBalloonChange`・`OnPastaShellScale` で窓の面が替わったとき。
- **実測**（areka v0.3.0 x64・pasta v0.7.0・2026-12-20）: 会話 3 本のうち 1 本で消えた。トークの完了 06:14:18.573 → 上の台本の再生 .723 → `raw_ignored head=\C` の WARN .725 → `ClearAll` の適用 .780（時刻は UTC）。
- **まだ確かめていないこと**: ふだんの起動（起動の挨拶が終わった直後）とドラッグの後でも、辞書の読み取りでは毎回起きるはずだが、実機では試していない。
- **短い再現の手順**（上の推測による）: ぱすたを 2 回目以降に起動し、挨拶が終わって約 1 秒待つ。届かなければ、MCP の `raise_event` で `OnTalk` を送り、話し終わって約 1 秒待つ。
- **残したいもの**: `\0` のバルーンの字がそのまま残ること。途中の `\1\s[10]` は絵の出し直しで、最後に `\0` へ戻る。
- **直した後の確かめ**: ふだんの起動の挨拶の後・ドラッグの後・倍率が変わった後の 3 つを実機で見る。辞書は「ぱすた開発」のセッションの持ち物で、直しの入った版での確かめ直しを引き受けてくれる。

## 件 2: 字もバルーンのタグも無い台本でも、前の台詞が消える

- **実測**（同じ走り）: `\![get,property,OnPastaScaleCheck,…]\e` だけの台本で `ClearAll` が適用され、バルーンが隠れた（`trigger="clear" visible=false`）。`\C` に対応しても、こちらは残る。
- **仕組み**: `crates/areka-sakura/src/compile.rs` の 472 行目は、合図が 1 つでもあれば `ClearAll` を前に置く。`\![get,…]` や `\![bind,…]` の合図も数に入る。
- **先に測ること**: SSP が、字の無い台本（`\![get,property,…]\e` だけ・`\![bind,…]` だけ・`\s[…]` だけ）で前の台詞を消すか。SSP の MCP で測り、SSP が消すなら今のまま残して `doc/COMPAT_ARCHITECTURE.md` に書く。SSP が残すなら、この spec で揃える。

## 件 3: ぱすたの着せ替えで WARN が大量に出る（区分 B）

- **出どころ**: v0.1.0 の版の門の最後の確かめ（`doc/v0.1.0-gate-real-run.md` の 4 節の 1）。ぱすたを 28 分回した記録 4,805 行のうち、`seriko: mustselect カテゴリの脱衣指示を無視（正典・解除不可・bindopt 3.2）` の WARN が 1,454 行（WARN 全体の 1,456 行のほぼ全部）。ぱすたは台本のたびに、口・目などの全部の部品へ `\![bind,…,0]` を送るため。
- **正しさは今のまま**: 脱衣を無視すること自体は正典（`mustselect` は解除できない）どおり。直すのは記録の量だけ＝着せ替えの適用の決まりは変えない。
- **直す場所**: `crates/areka-seriko/src/actor_bind.rs` の `MustSelectKept` の腕の `tracing::warn!`（63 行目）か、下の `apply_named_bind`。
- **案（要件の段で決める）**: 同じ（キャラクター・カテゴリ・パーツ）の無視は、シェルを読んでから最初の 1 回だけ WARN にし、2 回目からは DEBUG に下げる。2026-08-11 の裁定（`bindoption-exclusivity` の D1＝実機の既定の水準で見える WARN で残す）の「見える」は、最初の 1 回で満たす。この裁定を一部改めるので、要件の討議で開発者に確かめる。
- **檻**: `actor_bind_loop_tests.rs` の 306〜317 行目（1 回の無視で WARN 1 行・決まった文言）はそのまま通る。足すのは「同じ組の 2 回目は WARN にならない」の 1 本。
- **規模**: +1〜2 タスク。
- **実測と、根本に近い案**（2026-12-20・areka v0.3.0 とぱすた）: 短い 1 回の走りで 550 行。ぱすたは表情を替えるたびに `\![bind,口,ノーマル,1]\![bind,口,びっくり,0]\![bind,口,笑顔,0]…` と、着せる 1 つと残り全部の `0` を送る。`crates/areka-seriko/src/bind.rs` の `apply_named_bind`（476 行目）は、その部品をいま着ているかを見ずに `MustSelectKept` を返すので、着ていない部品の `0` まで「無視した」と記録される。着ている部品の脱衣だけを `MustSelectKept` にし、着ていない部品の `0` は変化なしにすれば、この形の WARN はほぼ消え、本当に無視した指示の WARN は毎回残る。上の「2 回目から DEBUG」の案と比べて決める。`--dump-bind`（`crates/areka/src/offline_dump/bind_spec.rs`）も同じ関数を使う。

## 件 4: ぱすたの起動で要らない警告が 2 種出る（区分 B）

> 2026-12-20 の棚卸59で、「ぱすた開発」のセッションに聞き取って足した。

- **実測**（areka v0.3.0 x64・pasta v0.7.0・2026-12-20）: 次の警告が起動で出る。どちらの後もゴーストはふつうに動いた。MCP の `get_log` は WARN も `error` に並べるので、不具合に見える。起動のたびに出るかは 1 回しか見ていない。
  - **⑴ 全透明の絵**: `bake: element が全透明（α=0）でトリム後 0 寸です（ゴースト制作者ミスの可能性）`。対象は `pasta/null.png` と `balloonk0.png`。出す所は `crates/areka-emo-atlas/src/lib.rs` の 273 行目。着せ替えからだけ参照される絵は、同じ関数がすでに DEBUG に下げている。
  - **⑵ SHIORI4 の試し読み**: `[helper] v4 で読めない: unsupported SHIORI ABI version (status -2)`。出す所は `crates/areka-shiori-host/src/engine.rs` の `next`（62 行目）で、`crates/areka-shiori-client/src/process_host.rs` の 460 行目が手伝いのプロセスの行をすべて WARN で記録する。
- **先に調べること**: ⑵ は、pasta.dll が SHIORI4 の口を持つのに areka が版の違いで断った、と読める。版の食い違いが意図どおりか（古い口へ落ちて動くのが正しいか）を、`vendors/pasta` と `ekicyou/shiori4` の版で確かめる。意図と違えば、記録でなく版の判定を直す。
- **案（要件の段で決める）**: ⑴ 作者が意図して置いた空の絵を、参照のされ方で見分けて DEBUG に下げる（見分けられなければ、警告の水準を下げる）。⑵ 次の読み方で読めたときは DEBUG にし、どの読み方でも読めなかったときだけ今の警告を出す。
- **触るファイル**: `crates/areka-emo-atlas/src/lib.rs` と試験（`test_support.rs` の `CLEAR_WARN`・`crates/areka-runtime/src/placement_tests/measure_bake_log_tests.rs`）・`crates/areka-shiori-host/src/engine.rs` と試験。v0.4.0 のほかの 3 本とは重ならない。全透明の警告は `element-keyframe-image` も扱う予定なので、この件で決めた形に合わせてもらう。
- **規模**: +2〜3 タスク。

## 実機の確かめのついでに測ること

ぱすたを実機で走らせるとき、MCP の `get_status`（kanade を待たない）と `sakurascript`（kanade と SHIORI の返事を待つ）を 10 回ずつ送り、返事までの時間を比べて記録する。`present-emit-tail-latency` の件 1（2026-10-23 に返事が 4.5 秒と 10 秒超かかった）が今も起きるかを確かめるため。数分で済み、静かな机は要らない。遅れが出たら、v0.4.0 の不具合として起票する。

## 頭の `ClearAll` に乗っている働き（要件・設計で 1 つずつ決める）

`\C` のとき `ClearAll` を置かないだけでは、次の働きも一緒に止まる。前のトークから引き継ぐ物と、新しいトークとして戻す物を分ける。

- **字の装飾・字の行き先・字の現れ方**: `crates/areka-emo-text/src/state.rs` の `ClearAll` の腕が `reset_for_new_talk`・`reset_routes`・`reset_reveal` で戻す。
- **スコープ**: ukadoc の `\C` は、本文に「スコープは0番(\0)に戻る」、記述例に「スコープも前回の最後の状態が反映される」とあり、食い違って読める。SSP の MCP で測る。
- **選択肢・手動の送り・箱を隠す印**: `crates/areka-emo-text/src/actor.rs` の `ClearAll` の腕が消す。前のトークの選択肢が残ったときに押せるかも決める。
- **文字の先読み**: `crates/areka-emo-text/src/lookahead.rs` は全消しの回数で区間を数え、前のトークの区間を番号 0 へ持ち越す。`ClearAll` の無いトークで、持ち越した区間と書き足した字の配置が合うかを試験で固定する。
- **口パクの起点**: `crates/areka-seriko/src/looper_trigger.rs` の `ClearAll` の腕が、スコープごとの字の列を引き直す。
- **控えの順番**: `compile_strict` は先頭の全消しを順番 0 に数えて、控えを 1 つずつずらす。置かないときはずらさない。
- **バルーンの時間切れ**: 新しいトークが始まると前の計測を捨てる（`crates/areka-runtime/src/balloon_visibility.rs`）。字の無い `\C` の台本の後も、残った台詞が時間切れで消えることを試験で固定する。
- **`\C` が先頭に無いとき**: ukadoc は「先頭に記述すると」としか書かない。途中の `\C` の扱いを SSP の MCP で測る。

## 同じウェーブに置かない相手

- `parallel-visual-script`（`compile.rs` の頭の `ClearAll` を両方が触る）。この spec を先に着地させると、「頭の `ClearAll` を置かない」形をパラレルの台本がそのまま使える。
- `emo-text-color-glyph-reuse`（どちらも `areka-emo-text`。触る見込みのファイルは分かれるが、メモリの測りの土台が動く）。

## 2026-12-20 棚卸59の再測定（main 7cbe977fa）

- 前提の変化: 10-31 の測りから読み手・組み立ての行が動いた。`\C` と `\*` は今も素通し（`crates/areka-parsers/src/sakura/decode.rs` の 247 行目 `decode_bare` → 474 行目 `decode_passthrough_bare`）。`ClearAll` を置く所は `crates/areka-sakura/src/compile.rs` の 472 行目の 1 か所のまま。`window-timed-directives` が同じファイルに「区切りを解くまで待つ」合図（`barriers`）を足したが、頭の全消しの決まりは変えていない。
- `\*` は今ある形で済む: 「選択肢より後ろに書いても有効」「そのスクリプト中のみ」（ukadoc・12-20 に引き直した）は、`compile.rs` の最後の `choicetimeout` を覚える仕組み（140 行目）と、0 以下＝期限なしの決まりと同じ意味。読み手で `\![set,choicetimeout,0]` と同じ命令へ写せば（先例は `\+`）、kanade の `schedule/choice.rs` も受け手の表も触らない。決めるのは、`\*` と `\![set,choicetimeout,5000]` を両方書いたときの勝ち負けだけ。
- 触るファイル（確か）: `sakura/decode.rs`(490)・`model.rs`(185・`\C` の命令を 1 つ足す。`lexer.rs` は触らない)・`compile.rs`(606)・`crates/areka/src/mcp/check_script_judge.rs`(153・命令を全部並べた腕に 1 行。`unknown_tag` は読み手に腕ができれば消える)・`crates/areka-seriko/src/bind.rs`(594・件 3)・`crates/areka-emo-atlas/src/lib.rs` と `crates/areka-shiori-host/src/engine.rs`（件 4）・それぞれの試験・台帳の 2 行（547・3893 行目）・`doc/COMPAT_ARCHITECTURE.md` §8。
- 触るファイル（測りと決めしだい）: `crates/areka-emo-text/src/{state.rs(755), actor.rs(893), lookahead.rs(355)}`・`crates/areka-seriko/src/{actor_bind.rs(123), looper_trigger.rs(376)}`。`crates/areka-runtime/src/balloon_visibility_decision.rs`(295) は直しが要らない見込み（時間切れは `TalkStarted`・`TalkEnded` で動き、`ClearAll` を見ない）＝試験だけ。依存のクレートも emo-text の本体のファイルも増えない（emo-text に試験のファイルを足すなら `lib.rs` の一覧に載せる）。
- 規模: 14〜19 タスク（件 1 が 7〜9・件 2 が 2〜3・件 3 が 1〜2・件 4 が 2〜3・`\*` と台帳と実機の確かめが 2）。前の 6〜9 は件 1〜3 と「頭の `ClearAll` に乗っている働き」を足す前の数。分割の案: なし。畳む候補: なし。
- 先に少しだけ出すなら: ⑴ 件 3（`bind.rs` の判定 1 か所・1〜2 タスク）、⑵ 字の無い `\C` の台本（`decode.rs`・`model.rs`・`compile.rs`・4〜5 タスク。字を足さないので装飾・先読み・選択肢の決めが要らない）の順。ただし `\![get,property,…]` だけの台本でも消える件 2 が残るので、ぱすたの台詞が残ると言えるのは件 2 の測りと直しまで済んでから。1 本で通す方を推す。
- 先に要るもの: 働きの上では無し（先頭）。SSP の MCP の測り（件 2・途中の `\C`・`\C` の後のスコープ・消えたバルーンへの `\C`）は短い。
- v0.4.0 の 3 本との重なり: `window-snap-other-windows` とは 0（あちらは `parsers` の `shell/`・placement・wintf・runtime の `frame/`）。`parallel-visual-script` とは `compile.rs` の同じ行＝この spec を先に。`emo-text-color-glyph-reuse` とは、あちらが件 2（`author_dpi`）を消すときの `actor.rs` だけ。版の外: `talk-fast-forward`・`balloon-break-position`・`range-choice-tag`・`seriko-script-triggers`・`sound-canon-tags`・`backlog-canon-store`・`sakura-time-directives`・`sakura-time-critical`・`keyframe-script-control`（読み手か組み立て）・`dressup-change-events`・`actor-enter`（`actor_bind.rs`）。
- 検体: `\C` を書くのはぱすた（1 か所）と YAYA の雛形の系統（`emily4`・`claudia`・`konnoyayame`）。`\*` を書く検体は無い。
- 優先度の区分: B（ぱすたで起きる問題＝今の版の最優先）。要件定義のモデル: Opus（今ある読み手と組み立てに腕を足す形）。
- 見つけた穴: ⑴ 時間切れや利用者の中断でバルーンが隠れた後も字は状態に残る。そこへ字のある `\C` が来ると、隠れていた古い台詞ごと出直す。SSP の動きを測って決める。⑵ 件 3 の「着ていない部品の `0` は変化なし」の案では、`MustSelectKept` を期待する今の試験が 2 か所変わる（`bind_forms_tests.rs` の測り 5 の `ジト`・`bind_spec_tests.rs` の `head,__ALL__,0`）。⑶ 件 2 は「全消しを置くかの判断に数える合図」を決めること。`cues.is_empty()` は `drive.rs` の即時の完了にも使うので、空かどうかの判断とは分ける。
- 古くなった記述: Current State と台帳の 2 行の「記録は `debug!`」は、今は WARN の `raw_ignored`。件 3 の檻の場所「306〜317 行目」は、今は `actor_bind_loop_tests.rs` の 207〜262 行目（着ている部品を脱がす形なので、どちらの案でもそのまま通る）。
