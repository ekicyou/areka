# ギャップ分析: link-context-copy

- 日付: 2026-12-30（main `51b6da6`・作業ブランチ `772b12a`）。Linux の上でコードと文書を読んだだけで、ビルドも実行もしていない。
- 対象: `requirements.md`（未承認）と今のコードの差。決めごとの採否は書かず、案と比べる材料を示す。
- パスは断りが無ければ `crates/` からの相対。
- **未検証**: Windows の実機でしか確かめられない点。**要調査**: 設計の段で調べる点。

## 1. 要約

- 行き先を取り出す関数、`script:` を外す関数、当たりの行、メニューを出す道は在る。無いのは、右ボタンの受け口、3 段の決め方、枠を持たないメニューの計画、主スレッドから呼べるクリップボードの口である。
- **メニューを閉じる押下は、今のコードでは普通のバルーンの選択肢を選ぶ**。バルーンの受け手は入力の門を見ていない（3 章 a）。Win32 のメニューでは、門を見るだけでは足りない疑いがある。
- 箱のリンクの右クリックを横取りすると、ゴーストへ届く知らせ、右クリックメニュー、預かった右ダブルクリックの 3 つが止まる。押下の控えに今ある `by_box` の印で、1 つ目と 3 つ目は止められる。
- クリップボードの今の関数は、Windows App Runtime の無い PC では使えない見込みである。主スレッドの COM は MTA で、WinUI3 のスレッドは終わっているためである。Win32 の関数を主スレッドから呼ぶ形なら、どちらのメニューでも同じ道になる。
- 規模は M（3〜7 日）、危うさは中。

## 2. 要件と今あるものの対応

印: **在る**／**無い**（作る）／**制約**（今の作りが要件とぶつかる）／**不明**（要調査・未検証）。

| 要件 | 使えるもの | 差 |
|---|---|---|
| 1.1 1 段目 | `link_destinations`（`areka-session/src/readme/destination.rs:234`）・`script_body`（`areka-kanade/src/schedule/choice.rs:44`） | **制約**: どちらも `pub(crate)`。`schedule` も非公開（`areka-kanade/src/lib.rs:53`） |
| 1.2 2 段目 | `strip_prefix_ci`・`classify_link`（`destination.rs:109,194`） | **無い**: `classify_link` は `file:///` を含まない |
| 1.3・1.8 題 | `ChoiceHitRow.label` | **在る**。要件 1.8 の一部は事実と違う（7 章） |
| 1.4 綴りのまま | `Destination.written` | **在る** |
| 1.5 重なり | — | **無い**（数行） |
| 1.6 名前の形を外す | `Target::NamedFolder` | **在る**: 種類で見分けられる |
| 1.7 アンカーの `script:` | `ChoiceHitRow.kind` | **在る**: 種類で分ける。`plan_anchor` も `script:` を特別に扱わない（`anchor.rs:20-37`） |
| 2.1・2.2 押して離す | `PointerState.released.right` | **無い**: リンクの控えと比べ方。右ボタンは捕捉されない（3 章 b） |
| 2.3 左を押している間 | `snapshot_drag_state().is_button_held()`（`menu/trigger.rs:276`） | **在る**。バルーンの窓も `DragConfig` を持つ（`areka-placement/src/spawn.rs:38,521`） |
| 2.4〜2.6 項目の文字 | `escape_ampersand`（`menu/plan.rs:197`）・`parse_label`（`menu/describe.rs`） | **無い**: 40 字で切ることと、改行・タブの置き換え |
| 2.7 重なり | `hit_choice_row`（`areka-input/src/balloon.rs:294`） | **在る**。ただし矢印は別（3 章 b） |
| 2.8 題が空 | — | **制約**: 箱では、押した時か離した時に候補の有無が分からないと振り分けられない |
| 2.9 リンクの無い所 | 今の道 | **在る**: 触らない |
| 2.10 再生中 | 当たりの行は種類と済みだけで作られる（`actor_present.rs:578-590`） | **在る** |
| 2.11 2 枚目を開かない | `MenuDesk.in_flight`・`InFlightGuard`（`menu/trigger.rs:112-130`） | **在る**: 同じ旗を使う |
| 2.12 見た目 | `reactor_show::begin`（`menu/reactor_show.rs:215`） | **制約**: 計画が枠（`Frame`）を前提にし、逃げた時に案内の項目が足される（3 章 e） |
| 2.13 問い合わせない | 照会は `trigger::ask` の中だけ | **在る**: `ask` を通らずに `begin` へ渡す |
| 3.1・3.2 会話を変えない | 右の押下は選択も中断もしない | **在る** |
| 3.3 開いている間の進み | 門 `hold`・Win32 のメニュー中も回る刻み | **在る**: 右クリックメニューと同じ道に乗せる |
| 3.4 閉じる押下 | `hold::note_press`・`take_swallowed_release` | **無い**（バルーン）・**不明**（Win32） |
| 3.5 箱の横取り | `PressNote.by_box`（`areka-input/src/click.rs:18-21`） | **無い**: メニューの引き金は `by_box` を見ない |
| 4.1・4.5・4.6 書き込み | `copy_to_clipboard`（`areka-reactor/src/reactor_thread/window/text.rs:257`） | **制約**: 非公開で、呼べるスレッドが限られる（3 章 e） |
| 4.2 開く時に決める | 項目の動作はクロージャ（`MenuAction`） | **在る**: 文字列を持たせる |
| 4.3 リンクが消えても残す | `MenuRequest::alive`（`menu/trigger.rs:62`） | **制約**: 今の 2 つの開き元は、窓やゴーストが終わると閉じ、動作も呼ばない |
| 5.1 決定論テスト | `FakeFoundation`・`use_spawn_win32_for_test`・箱の `BoxPoint` を渡す入口 | **無い**: クリップボードの偽の口 |
| 5.3・5.4 文書 | `doc/compat-architecture.md` §8・`book/src/usage-menu.md`・`usage.md` | 行を足す |

## 3. コードで確かめたこと

### a. メニューを閉じる押下が、バルーンの選択肢を選ぶか

**普通のバルーン: 選ぶ（コードから言える）。箱: WinUI3 のメニューでは選ばない。Win32 のメニューでは未検証。**

- 門を見る押下の受け手は、キャラクターの窓だけである（`areka-input/src/lib.rs:601`）。`hold::note_press` を呼ぶ所はほかに無い。
- 普通のバルーンの受け手 `on_balloon_pointer_pressed` は、左押下ならそのまま選択を送る（`balloon_pressed.rs:52,133`）。選択の送り口 `dispatch_selection`（`balloon.rs:111`）も門を見ない。`send_mouse` の門（`lib.rs:335`）は、選択がここを通らないので効かない。
- 箱の受け手は、キャラクターの窓の受け手の中で門の後に呼ばれる（`lib.rs:601-607`）。門が閉じていれば届かない。
- **WinUI3**: 外の押下が下の窓へ届くことは、キャラクターの窓で実測済みである（`completed/reactor-popup-menu/measurements.md` の P2・`reached_character=true`）。バルーンの窓も同じ主スレッドの窓なので同じと見るが、実測は無い。門は、結果を読む系が片付けるまで閉じている（`menu/reactor_show.rs:262-284`）。この系はポインタの配りの後に走るので、押下が結果より先か同じ刻みに届けば捨てられる。押下が結果より 1 刻みでも後に届く場合は未検証。
- **Win32**: 門は `run_show` の終わりで開く（`menu/trigger.rs:538-541`）。Wine の `track_menu`（`dlls/win32u/menu.c`）は、メニューの外の押下をキューから取り除かずにループを終える。Windows も同じなら、押下は `TrackPopupMenuEx` が戻った後、つまり**門が開いた後**に届く。その場合は、バルーンに `note_press` を足しても捨てられず、キャラクターの窓と箱も今すでに守られていない。Microsoft の文書はこの動きを書いていない。**未検証**で、設計の前か最初のタスクで測る。
- 直し方の候補:
  1. バルーンの押下の頭で `note_press` を呼ぶ（どちらのメニューでも要る）。離しの受け手で `take_swallowed_release` も呼ぶ。
  2. Win32 で足りなければ、次のどちらかを足す。`TrackPopupMenuEx` が戻った直後にキューに残る押下を見て、釦を飲む印に足す。または、残った押下を配る次の刻みまで取っ手を落とさない。
- 門を閉じるのは全メニュー共通なので、1 と 2 は右クリックメニューを閉じる押下も直す。コピーのメニューだけに効かせる方が、分ける手間が増える（要件の Open Question 10 の材料）。
- 残る境目: 閉じる押下の直後にもう 1 度押すと、OS は 2 打目をダブルクリックとして届ける。1 打目は捨てられ、2 打目は台詞の中断になりうる（`user_break.rs` の `judge_press`）。

### b. 右クリックで今起きること

**箱のリンクの上**

1. 押下: `on_char_pointer_pressed`（`lib.rs:570`）→ 門 → `on_box_pointer_pressed`（`shell_box_handler.rs:213`）。左でないので選択は無く、`judge_box_press` は `ShellOp`、戻り値は偽（`shell_box.rs:56`・`shell_box_handler.rs:283-303`）。この時 `on_box_press` が「直前の押下は選択だった」の記憶を偽に書く（`user_break.rs:434-435`）。
2. 控え: `click::note_press` が `by_box=false` で書かれる（`lib.rs:608`）。右の 2 打目なら `PendingDoubleClick` を預ける（`lib.rs:636-642`）。
3. 離し: 本体の `on_char_release`（`areka/src/menu/mod.rs:409`）が、クリックの判定、メニューの引き金の順に呼ぶ。前者は `MouseEventKind::ButtonUp`（右）を送り（`click.rs:166-179`）、kanade が `OnMouseUp`・`OnMouseClick` の段にする（`schedule/mouse_events.rs:80`）。後者は項目名と表示可否を問い合わせ、右クリックメニューを開く（`menu/trigger.rs:262-347`）。預かりは、ゴーストが抑止したときだけ `OnMouseDoubleClick`（Ref5＝1）になる（`trigger.rs:213-219,475-481`）。

**横取りすると変わること**

| 今 | 横取りした後 |
|---|---|
| `OnMouseUp`・`OnMouseClick`（右）が届く | 届かない。押下の控えを `by_box=true` にすれば、`judge_release` が `BoxChoice` を返して止まる（`click.rs:99`・記録は `mouse_click_not_sent`） |
| 右の 2 打目を預かる | 預からない。押下の受け手が真で返れば、`lib.rs:609` で戻る |
| 右クリックメニューの照会と表示 | 出さない。`trigger::handle_release` は押下の控えを見ないので、`on_char_release` か `handle_release` に分かれ目が要る |
| 移動・滞在・ホイールの知らせ | 変わらない |
| 「直前の押下は選択」の記憶が偽になる | 変わらない（同じ道を通す場合） |

- 右ボタンの押下では `SetCapture` を呼ばない（`wintf/src/ecs/window_proc/mouse_click.rs:138-158` は左だけ）。別の窓の上で離すと、離しはその窓へ届く。箱のリンクで押してバルーンの窓で離せば、控えが残る。逆に、バルーンのリンクで押してキャラクターの絵の上で離すと、今の `handle_release` は押した所を見ないので右クリックメニューが開く。要件 2.2 は、この逆の場合を決めていない。
- 箱のリンクで押し、同じ窓の箱の外で離したときも、今はメニューが開く。要件 2.2 は出さないと決めているので、控えで止める。
- 箱の矢印と普通のバルーンの矢印は、話し終えた後の左押下ではリンクより先に当たる（`balloon_pressed.rs:88`・`shell_box_handler.rs:224-229`）。「左クリックならそのリンクが当たる所」を文字どおりに取ると、矢印の画素の上ではコピーのメニューを出さない。読み口は `marker_at_point`（`areka-emo-text/src/actor_scroll.rs:48`）。

**普通のバルーン**

- 何も起きない。押下の受け手は左でなければ戻る（`balloon_pressed.rs:52`）。離しの受け手は付いていない（`balloon.rs:404-407`）。SHIORI への知らせも無い。`OnPointerReleased` は 1 つの窓に 1 つしか付けられない部品である。

**同じリンクかの比べ方**

- 当たりの行は描き直すたびに作り直される（`actor_present.rs:568-590`）。通し番号は `\c` や次の台本で 0 から振り直される。場所（`PlaceKey`）と通し番号だけで比べると、押している間に台本が替わったとき、別のリンクを同じと見る。種類・ID・引数も比べれば防げる。題は、範囲が伸びると変わるので比べない。

### c. `link_destinations` が返すもの

規則は `classify`（`destination.rs:119-189`）の 1 つで、受け口と共有している。台本を先頭から読み、`\e` の後ろも含めて、`GenericCommand` を現れた順に返す。

| 書き方 | `written` | `target` |
|---|---|---|
| `\j[http(s)://…]` | ID のまま（前置きの大小は問わない） | `Url` |
| `\j[mailto:…]` | ID のまま | `Mail` |
| `\j[file:///X]` | `file:///X`（前置きも残る） | `Path(X)` |
| `\j[ほか]`・`\j[]`・`\j[file:///]` | 返さない（断り） | — |
| `\![open,file,X]` | `X` | `Program` |
| `\![open,browser,X]` | `X`（形は調べない） | `Url` |
| `\![open,explorer,X]` | `X` | `Folder` |
| `\![open,explorer,ghost\|balloon\|shell,名前]` | **`ghost,名前`** の形 | `NamedFolder` |
| `\![open,explorer,ほか,名前]` | 返さない（断り） | — |
| `\![open,editor,X,表示行]` | `X`（表示行は捨てる） | `Edit` |
| `\![open,mailer,X]` | `X`（`mailto:` を足さない） | `Mail` |
| X が無い・空 | 返さない | — |
| `\![open,readme]`・`\![open,help]` ほか | 返さない（対象外） | — |

- 相対パスと環境変数は書かれたまま返る（テスト `link_destinations_keeps_written_spelling_and_is_pure`）。要件 1.4 と合う。
- **引数はコンマで切れる**。`\j[https://a/?x=1,2]` の `written` は `https://a/?x=1` になる（`destination.rs:126` は第 1 引数だけを使う）。開く時の動きと同じ字なので、そろってはいる。`"` で括れば切れない。`\![open,explorer,C:\a,b]` は種類の不明な形として断られ、2 段目か 3 段目へ落ちる。
- 台本の中に入れ子で書かれた `\q[…,"script:\j[…]"]` は `Choice` 命令なので拾わない。
- `\e` は読み取りを止めない（`areka-parsers/src/sakura/decode.rs:250`）ので、実行されない `\e` の後ろの開く系のタグも行き先に入る。要件 1.1 の「その台本に…ある」には合うが、押した時に開く物とは一致しない。

### d. アンカーの ID・引数と、題

- `ChoiceHitRow`（`areka-emo-text/src/actor.rs:163-176`）は `kind`・`ordinal`・`id`・`label`・`references`・`rect` を持つ。ID は `\q`・`\_a` の ID のままで、引数は `\q` が第 3 引数以降、`\_a` が第 2 引数以降である。`]` の逃がしと `"` の括りは読み取りの時に外れている（`areka-parsers/src/sakura/decode_tests.rs:217-242`）。
- 種類は `SpanKind::Choice` と `SpanKind::Anchor` の 2 つ。
- 題は、どの行にも全文が載る。複数の行にまたがっても、スクロールで一部が隠れても切れない（`actor_present.rs:586-590`）。選択のイベントへ渡す題も同じ欄から写す（`balloon.rs:378-384`・`choice_drain.rs:53,66`）。要件 1.8 の「同じ字」は、同じ行を読めば満たせる。
- アンカーの題は、範囲の中の `Text` と `\q` の字を継いだもので、改行と目印は入らない（`state_anchor.rs:53-70`）。
- 題は**文字の合図 1 つごと**に伸びる。合図が届いた時点で、その合図の全部の字が題に入り、画面にはその後に 1 字ずつ現れる（`areka-emo-text/src/state.rs:543-555`）。`\q` の題は初めから全文である（`state.rs:615`）。
- 済んだ選択肢は写しに入らない（`actor_present.rs:585`）。左クリックに当たらないので、右クリックの対象にもならない。アンカーは残る。

### e. メニューの開き方とクリップボード

**キャラクターの窓の外から開く前例: 通知領域のアイコン**（`areka/src/menu/tray_open.rs`・`MenuOrigin::TrayIcon`）

- **持ち主の窓**: WinUI3 のメニューは持ち主を要らず、土台の窓を使う。Win32 のメニューは `MenuRequest::owner` が決め、アイコンからはタスクバーのボタンの窓を使う（`trigger.rs:72-81`）。バルーンの窓を持ち主にすると、メニューが開いている間にゴーストの終わりで窓が消え、OS がメニューを閉じる恐れがある（未検証）。タスクバーの窓は areka が終わるまで在るので、要件 4.3 に合う。
- **位置**: `win32::client_to_screen` がどの窓でも画面座標へ写す（`menu/win32.rs:93`・差し替え口 `MenuDesk.to_screen`）。WinUI3 は作業域の中へ収める（`reactor_show.rs:232`）。
- **前面と閉じ方**: WinUI3 は土台の窓を前面にし、閉じると開く前の窓へ戻す（`areka-reactor/src/reactor_thread/menu.rs:244-245,588-603`）。項目を選んだ時だけは、動作の後に主スレッドが戻す（`reactor_show.rs:290-292`）。Win32 は `SetForegroundWindow(owner)` の後に出す（`win32.rs:46-54`）。
- **生存の判定**: `poll_menu_outcome` は `request.alive` が偽になると WinUI3 のメニューを閉じ（`reactor_show.rs:272-275`）、`act` は動作を呼ばない（`trigger.rs:699`）。キャラクターの窓は窓ハンドルの有無、アイコンは窓の組の世代で決まる。要件 4.3 には、いつも真を返す開き元が要る。
- **計画**: `MenuPlan` の動作は `(Frame, MenuAction)` の表で、非公開の欄である（`plan.rs:39-44`）。`plan::build` は枠ごとに項目を 1 つ取る（`plan.rs:88`）。コピーの項目のために `Frame` の 17 種を増やすと、並びの表・図形・項目名・枠の数の試験へ広がる。枠を任意にするか、別の作り口が要る。`record_result` の記録の欄 `frame` も同じである。
- **案内の項目が混ざる**: Runtime が無いか古い PC で Win32 へ逃げると、`fall_back` が計画の先頭に「Windows App Runtime のご案内...」と区切り線を足す（`reactor_show.rs:345-351`・`runtime_guide.rs:111-127`）。コピーのメニューでは足さない分かれ目が無いと、要件 2.4 を満たさない。
- **起動中**: 土台が `Starting` の間に送ったメニューは、使えるようになってから出る（`reactor_show.rs:41,209-212`）。右クリックメニューと同じである。

**クリップボード**

- 今の関数は `areka-reactor/src/reactor_thread/window/text.rs:257` の非公開関数 `copy_to_clipboard`。`DataPackage` に入れて `Clipboard::SetContent`、`Flush` の順に呼ぶ。使うのは文章の窓の「写す」だけで、reactor のスレッドで動く（`text.rs:411`）。主スレッドから呼ぶ仕事（`Job`）は無い。
- Runtime が無い PC では reactor のスレッドが起動の途中で終わる（`reactor_thread/mod.rs:177-179`）ので、この道は使えない。
- API 自体は OS の `Windows.ApplicationModel.DataTransfer` で、Runtime を要らない。ただし主スレッドの COM は MTA で初期化されている（`wintf/src/runtime/mod.rs:110-121`）。Microsoft の文書は「UI スレッドで、アプリが前面のときだけ使える」と書き、`SetContent` は前面でないと失敗すると書く。主スレッドから呼んで動くかは**未検証**で、失敗する見込みが高い。
- Win32 の `OpenClipboard`・`EmptyClipboard`・`SetClipboardData`（`CF_UNICODETEXT`）を使うコードは無く、`tool-bindings/src/areka.txt` にも名前が無い。COM の部屋に頼らず、渡した後のメモリは OS の持ち物になるので、areka が終わっても残る（要件 4.5）。持ち主の窓を null にすると `EmptyClipboard` の後に `SetClipboardData` が失敗するので、窓ハンドルが要る。ほかのアプリが開いている間は失敗するため、何回か試すかを決める。

### ほかに見つけた制約

- `Destination`・`Target`・`written` は `pub` だが、置き場の `destination` が `pub(crate)`（`areka-session/src/readme.rs:348`）で、`classify`・`link_destinations`・`OpenKind` も `pub(crate)` である。
- 層の上下は areka → areka-session → areka-input → areka-runtime。`areka-input` からは `link_destinations` を呼べない。`areka-kanade` と `areka-parsers` は互いに依存していない。両方に依存する一番下の層は `areka-runtime` である。
- `balloon-link-hover` も 1・2 段目を使う。止まった時計もツールチップの口も `areka-input` に在るので、決め方の置き場が上すぎると、もう 1 度動かすことになる。
- `raise_on_talk`（話し始めに窓を手前へ出す相）は、門が閉じている間は動かない（`areka-runtime/src/frame/raise_on_talk.rs:208`）。同じ門を使えば、コピーのメニューでも同じになる。

## 4. ほかの spec との重なり

> 今の形: 押下の門は `areka_runtime::hold` に在る。`BodySystems` と `TooltipPort` は無い。`attach_release_handlers` はメニューが `LayerNotice::SeatWindowsChanged` を受けて呼び、この章の「着地後」の側だけが当てはまる。

| spec | 状態 | この spec が前提にすること |
|---|---|---|
| `crate-tangle-interface` | タスクまで承認・別の所で実装中（この作業木には `areka-interface` が無い） | 上へ呼び返す口を足さない。`hold` は `areka_runtime::hold` から引く。詳細は下 |
| `range-choice-tag` | タスクまで承認・未実装（`ChoiceBegin` が無い） | 範囲は `SpanKind::Choice` の行で届く（同 design の「ほかの spec」の表）。変える所は無い。`\__q` の中の `\q` と、`\__q` と `\_a` の重なりの当たりは同 spec の測り M4 の答えに従う。題のずれの直し（同 SnapshotSync）が要件 1.8 にも効く |
| `click-wait-tag` | タスクまで承認・未実装 | `balloon_released.rs` を新設し、普通のバルーンに `OnPointerReleased` を付ける。**同じ部品は 1 つの窓に 1 つ**なので、この spec と付け方をそろえる。同 spec は `hold::is_held` を押下と離しの頭で読むだけで、選択は止めない。`note_press` は飲む印を書くので、押下の頭で 1 回だけ呼ぶ。`PressNote` には待ちの番号の欄が増える |
| `choice-marker-styling` | タスクまで承認・未実装 | 当たりの行を変えない（同 design の境界の外）。重なり無し |
| `popup-menu-shell-look` | brief だけ | 残る範囲は着せ替えのメニューだけ。`menu/mod.rs`・`plan.rs` が重なる。枠を任意にする直しは、先に着地した方の形に合わせる |
| `tasktray-minimize` | brief だけ | 窓を隠す。開いているコピーのメニューは、バルーンが隠れても残す（要件 4.3）。`menu/` のファイルが重なる |
| `start-menu-entry` | brief だけ | `menu/mod.rs`・`captions.rs` と枠の数の試験を触る。この spec が `Frame` を増やさなければ、試験は当たらない |
| `balloon-link-hover` | brief だけ・この spec の後 | 1・2 段目の関数を使う。置き場は `areka-input` から引ける所が要る。1.6 で `NamedFolder` を外すと、ホバーでも出ない。リンクの上へ来たことを上へ知らせる形も、下の決めに従う |

**`crate-tangle-interface` の着地の後、上への知らせが取る形**

- 着地後の決まり: 下の層が上へ伝えるときは `LayerNotice` か印を使う。同じクレートと下の層への呼び出しは直接呼ぶ（同 design「知らせにしないもの」）。
- 形 1（知らせ）: `LayerNotice` に変種を 1 つ足す。areka-input の離しの受け手が `tell` し、`areka` の `menu/` が自分の受信端で受ける。形の案:

  ```rust
  /// リンクの上で右ボタンが離された。
  LinkContextRequested { seat: GhostSeatId, scope: u32, window: Entity, client: (i32, i32), candidates: Vec<String> }
  ```

  - `LayerNotice` は `Send + 'static`・`Clone`・`Debug`。`HWND` は載せず、受け手が窓から引く。
  - `areka-interface` は `areka-emo-text` に依存しないので、`SpanKind` と `ChoiceHitRow` は載せられない。候補の文字列まで決めて送るか、種類を真偽値に直して送る。
  - 離しは `Input` で起き、知らせは同じ刻みの `frame_system` の前に取り出される。表示の遅れは 1 刻みに収まる。
  - 変種の追加は、同 spec の Revalidation Triggers に当たる。
- 形 2（知らせを使わない）: 本体が離しの受け手を持ち、`areka-input` の関数を下へ呼ぶ。キャラクターの窓の `on_char_release`（`menu/mod.rs:409`）がこの形で、着地後も残る。上へ伝える物が無いので変種も要らない。普通のバルーンにも同じ形の包みを付ける。付ける所は、今は `BodySystems::after_balloon_pointer`（`areka/src/main.rs:415`）、着地後はメニューの `SeatWindowsChanged` の受け手である。受け手の順は areka-input → areka-session → areka なので、本体の包みが後から上書きする。`click-wait-tag` の離しの受け手は、包みの中から呼ぶ。
- brief が手本に挙げた `menu/trigger.rs` は、下から上への知らせではなく形 2 である。
- 先に着地するのがどちらでも、関数ポインタの口（`TooltipPort` の形）は足さない。着地後は `crate-survey gate` が落とす。

## 5. 実装の案

### 決め方と受け口の置き場

| | 案 A: 今ある所を広げる | 案 B: 下の層に新しい部品 | 案 C: 組み合わせ |
|---|---|---|---|
| 決め方 | `areka-session` の `readme/` に足し、`pub` にする | `destination.rs` の規則を `areka-runtime` へ下ろし、隣に 3 段の決め方の新しいファイルを置く | B と同じ |
| 押下 | 控えだけを `areka-input` に足す | `areka-input` が押した時に候補の有無まで決め、`by_box=true` を書く | B と同じ |
| 離し | 本体が候補を決め、クリックの判定・メニューの引き金を飛ばす | `areka-input` が決め、知らせ（形 1）を送る | 本体の包みが下へ聞く（形 2） |
| 良い点 | 動かすファイルが少ない。`crate-tangle-interface` とぶつかりにくい | 決め方を `balloon-link-hover` がそのまま使える。横取りが `by_box` に収まる | B の利点に加え、知らせの変種が要らない。今の `on_char_release` と同じ流儀 |
| 悪い点 | 横取りで 3 か所（控えの取り出し・クリック・預かり）を別々に止める。ホバーの spec で置き場を動かす | 知らせの変種を足す。`crate-tangle-interface` の着地を待つ | 規則のファイルの引っ越しが要る。`click-wait-tag` と離しの受け手を取り合う |

- 1 段目の `script:` の読みは、どの案でも `areka-kanade` の `script_body` を公開して使う。綴りを 2 か所に書かない（brief）。
- 設計で比べる時の推しは **案 C**。ただし `click-wait-tag` と `crate-tangle-interface` の着地の順で、付ける所の書き方が変わる。

### メニュー

- 案 M1: `MenuOrigin` に変種 `Link` を足し、`MenuPlan` の枠を任意にして、`ReadyMenu` を組んで `reactor_show::begin` へ渡す。旗・門・WinUI3 と Win32 の分かれ道・記録・偽の土台がそのまま使える。直す所は `alive`・`owner`・`origin_field`・`visible_resource` の `match`、`fall_back` の案内の条件、`record_result` の記録。
- 案 M2: コピー専用の出し方を新しく書く。今のメニューに触らないが、門・旗・逃げ道を 2 重に持つ。M1 より大きい。

### クリップボード

| 案 | 中身 | 良い点 | 悪い点 |
|---|---|---|---|
| K1 | Win32 の関数を `menu/` の新しいファイルに置き、主スレッドの項目の動作から呼ぶ | 2 つのメニューで同じ道。失敗をその場で記録できる。偽の関数へ差し替えやすい | `unsafe` と束縛の名前が増える。書く道が 2 つになる |
| K2 | `copy_to_clipboard` を reactor の仕事にし、Win32 の時だけ K1 | 今の関数を使う | 道が 2 つ。結果が後から届く |
| K3 | `copy_to_clipboard` を公開し、主スレッドから呼ぶ | 一番小さい | MTA と前面の条件で失敗する見込み（未検証） |

推しは K1。`tool-bindings/src/areka.txt` に名前を足して束縛を作り直す。

### 触るファイルの見込み（案 C・M1・K1）

- `areka-input`: `balloon_pressed.rs`（193 行）・`balloon.rs`・`shell_box_handler.rs`（406）・`click.rs`（197）・`lib.rs`（677）と、リンクの控えの新しいファイル。
- `areka-runtime`: `destination.rs` の移し先と、決め方の新しいファイル。`areka-session`: `readme.rs`・`readme/`。`areka-kanade`: `lib.rs`・`schedule/choice.rs`。
- `areka`: `menu/{mod,trigger,reactor_show,plan}.rs` と、コピーのメニューとクリップボードの新しいファイル。`main.rs`（または着地後の受け手）。
- 文書: `doc/compat-architecture.md` §8・`book/src/usage-menu.md`・`usage.md`。
- `link_destinations` の `allow(dead_code)`（`destination.rs:233`）を外す。1,000 行を超えるファイルは無い。

## 6. 規模と危うさ

- **規模: M（3〜7 日）**。新しい仕組みは少ないが、入力・メニュー・クリップボードの 3 つの境目にテストが要る。brief の見込みは 8〜11 タスク。
- **危うさ: 中**。流れの手本は在る。残る危うさは、Win32 のメニューの外の押下、先に着地する 3 本（`range-choice-tag`・`click-wait-tag`・`crate-tangle-interface`）との書き合わせ、実機でしか見えない前面の動きである。

## 7. requirements.md の事実の誤りと足りない所

1. **1.8（と Open Questions 6 の前提）「範囲のまだ現れていない字は入らない」は、今のコードと違う**。題は文字の合図ごとに伸び、合図の中の字は、画面に現れる前から題に入る（3 章 d）。同じ項の「選択のイベントで渡す題と同じ字」とは両立しない。「まだ届いていない合図の字は入らない」なら正しい。
2. **2.4 と 2.12 は、今の道のままでは両立しない**。Runtime の無い PC では案内の項目が足される（3 章 e）。足さないと決めるか、2.4 に例外を書くかが要る。
3. **3.4 の前提の「門」は、Win32 のメニューの外の押下を守っていない疑いがある**（未検証・3 章 a）。「現状」の節は、門がキャラクターの窓だけにあることを挙げているが、この点には触れていない。
4. **2.2 に抜けがある**。普通のバルーンのリンクで押してキャラクターの上で離すと、今は右クリックメニューが開く（3 章 b）。この場合の扱いが書かれていない。

ほかの「現状」の記述は、コードと合っていた。

## 8. 設計で決めること

1. Win32 のメニューを閉じる押下の守り方と、右クリックメニューも一緒に直すか（3 章 a・Open Question 10）。
2. 1・2 段目の決め方の置き場（5 章の案 A・B・C）。`balloon-link-hover` が引けること。
3. 離しの受け手を誰が持ち、`click-wait-tag` とどう分け合うか。上への伝え方は知らせか、本体の包みか（4 章）。
4. 箱の横取りの所（押した時に `by_box` を書くか、離した時に止めるか）と、候補の有無を決める時点。押した時に候補が在り、離した時に無くなった場合の扱い。
5. 同じリンクかを比べる欄（場所・種類・通し番号・ID・引数）。
6. 矢印とリンクが重なる画素で、コピーのメニューを出すか。
7. 普通のバルーンのリンクで押してキャラクターの上で離したとき、右クリックメニューを開くか。
8. Win32 のメニューの持ち主の窓（タスクバーの窓か、バルーンの窓か）。
9. `MenuPlan` と記録で、枠の無い項目をどう表すか。
10. 逃げた時の案内の項目を、コピーのメニューで足さないか。
11. クリップボードの道（K1〜K3）と、ほかのアプリが開いていた時に試す回数。
12. 40 字の数え方（`char` か書記素クラスタか）。切るのは、改行の置き換えの後で `&` の逃がしの前にする。
13. 要件 1.8 の題の書き方の直し。
14. 着地の順。`range-choice-tag` の後は brief のとおり。`crate-tangle-interface`・`click-wait-tag` の前か後か。

## 9. 設計へ持ち越す調べ（どれも Windows の実機・未検証）

- Win32 のメニューの外を左で押したとき、`TrackPopupMenuEx` が戻った後に押下が下の窓へ届くか。キャラクターの窓・バルーン・箱の 3 つで見る。
- WinUI3 のメニューの外の押下が、バルーンの窓へ、結果より先か同じ刻みに届くか。
- バルーンの上で開いたコピーのメニューの重なりの順・前面の戻り・画面の端での位置。
- 選んだ直後の書き込みと、areka を終えた後に貼り付けられること。
- `book/` に載せる画面。

外部の資料: [Clipboard クラス](https://learn.microsoft.com/uwp/api/windows.applicationmodel.datatransfer.clipboard)・[Clipboard.SetContent](https://learn.microsoft.com/uwp/api/windows.applicationmodel.datatransfer.clipboard.setcontent)・[TrackPopupMenuEx](https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-trackpopupmenuex)・[Wine の menu.c](https://github.com/wine-mirror/wine/blob/master/dlls/win32u/menu.c)（Windows の実装ではない）。

## 10. 文書の状態と次の段

- `kiro-validate-gap` の手順と `rules/gap-analysis.md` の枠組みで書いた。要件は未承認だが、分析は先に進めた。
- 次は要件の討議（`/kiro-requirements-discussion link-context-copy`）で 7 章と、8 章の 1・4・6・7・10 を決め、その後 `/kiro-design link-context-copy` へ進む。

---

# 設計の段の調べ（2026-12-30）

Linux の上でコードと文書を読んだだけで、ビルドも実行もしていない。上のギャップ分析は要件の承認の前に書いたもので、7 章の 4 件は、その後の `requirements.md` に反映されている。

## Summary

- **Feature**: `link-context-copy`
- **Discovery Scope**: Extension（light discovery）
- **Key Findings**:
  - 箱の横取りは、押下の受け手が真を返すだけで足りる。`by_box` の控え・右ダブルクリックを預からないこと・クリックを送らないことが、今の道でそろう。
  - コピーのメニューは、`ReadyMenu` を `reactor_show::begin` へ渡せば、照会を通らずに今の門・旗・WinUI3 と Win32 の分かれ道に乗る。
  - 1・2 段目を `areka-input` から呼ぶには、行き先の規則を `areka-runtime` へ下ろす必要がある。`script_body` と台本の読みの両方に依存する一番下の層である。

**使ったスキルと手引き**: `kiro-spec-design`（`design-principles`・`design-discovery-light`・`design-synthesis`・`design-review-gate`）と `japanese-writing`。Win32 の関数の決まりは Microsoft Learn の検索で確かめた。

## Research Log

### `PeekMessageW` で閉じた押下を取り除けるか

- **Context**: 3 章 a の「押下が `TrackPopupMenuEx` の戻った後に届く」が当たっていたときの直し方。
- **Sources Consulted**: Microsoft Learn の `PeekMessageW`、`areka/src/menu/{trigger,win32}.rs`、`wintf/src/ecs/window_proc/mouse_click.rs`、`wintf-winmsg-executor/src/lib.rs`。
- **Findings**:
  - 範囲を絞って呼べば、先に積まれた通知より前に入力のメッセージを取れる。`hWnd` が null なら、呼んだスレッドの全部の窓が対象になる。
  - `WM_QUIT` は範囲に関わらず取れる。areka の見張りとメッセージループは `WM_QUIT` を使うので、取れたら積み直す必要がある。
  - 普通のメッセージループでは、積まれた通知が入力より先に配られる。刻みが先に走りうるので、「門を 1 刻み残す」だけでは、残った押下を確実には捨てられない。
- **Implications**: 仮の答えでは、門を延ばすより、押下を取り除く方を選ぶ。`hold` の決まりは変えずに済む。

### クリップボードの持ち主とメモリ

- **Sources Consulted**: Microsoft Learn の `OpenClipboard`・`EmptyClipboard`・`SetClipboardData`・Clipboard Operations。
- **Findings**: 持ち主が null だと `EmptyClipboard` の後の `SetClipboardData` が失敗する。渡すメモリは `GMEM_MOVEABLE` で取り、成功した後は OS の持ち物になる。別の窓が開いている間は `OpenClipboard` が失敗する。
- **Implications**: タスクバーのボタンの窓を持ち主にする。開くことだけを何回か試す。COM の部屋の決まりは、この 4 つの文書に書かれていない。主スレッドから動くことは Windows で測る（design の W2）。

### 離しの受け手を付ける順

- **Sources Consulted**: `completed/crate-tangle-interface/design.md`（「知らせにしないもの」「受け手の系と登録」）、`click-wait-tag/design.md`（BalloonRelease）、`areka-session/src/ghost_session.rs:333-335`。
- **Findings**: 着地の後は、メニューが `SeatWindowsChanged` を受けて `attach_release_handlers` を呼び、areka-input の受け手より後に走る。今のコードでは、`after_char_pointer` が普通のバルーンの差し込みより前に呼ばれる。
- **Implications**: 本体の包み 1 つだけを付け、`click-wait-tag` の受け手は包みの中から呼ぶ。

### 移すファイルを引く所

- **Findings**: `destination.rs`（246 行）とテスト（460 行）を引くのは、`areka-session` の `readme.rs`・`readme/{opener,readme_cue}.rs` と、そのテスト 6 本だけである。パスを挙げる文書は `doc/compat-architecture.md`（2 行）・網羅台帳 `sakura-script.toml`（6 か所）・`structure.md`（1 か所）である。

## Architecture Pattern Evaluation

5 章の案 A・B・C と M1・M2 と K1〜K3 を比べ、**C・M1・K1** を選んだ。知らせ（4 章の形 1）は、`LayerNotice` の変種を足すことになり、本体の包みが下へ聞けば要らないので使わない。

## Design Synthesis

- **Generalization**: 「離した時にコピーする」と「止まった時に見せる」は、どちらもリンクの行き先を引く。引数を種類・ID・引数の 3 つに絞った `link_targets` を共有し、題を足す分だけを `copy_candidates` に分けた。
- **Build vs. Adopt**: メニュー・当たり・行き先の規則・字の数えは今ある物を使う。新しく書くのは、控え、決め方、クリップボードの口だけである。`areka-reactor` の `copy_to_clipboard` は、Runtime の無い PC で動くスレッドが無いので使わない。
- **Simplification**: 専用のメニューの出し方・新しい枠・知らせの変種・クリップボードのトレイトを作らない。差し替え口は `MenuDesk` の関数 1 つにした。

## Design Decisions

### Decision: 行き先の規則を `areka-runtime` へ移す
- **Alternatives Considered**: `areka-session` に残し、離した時に本体が全部を決める／`areka-input` へ移す（依存の行が増える）。
- **Selected Approach**: `areka-runtime` へ移す。
- **Rationale**: 箱では、題が空のリンクの右クリックを今の道へ流すかを、押した時に決める必要がある。残す案では、クリック・預かり・メニューの 3 か所を離した時に別々に止めることになり、`balloon-link-hover` でもう 1 度移すことになる。
- **Trade-offs**: 中身を変えない移動が約 700 行増える。

### Decision: 控えはプロセスに 1 つ
- **Alternatives Considered**: `MouseWiring`（席ごと）に持つ。
- **Rationale**: 別の席の窓の上で離したときも、右クリックメニューを出さない（要件 2.2）。
- **Follow-up**: areka の外で離すと控えが残る。design の Risks 1 に書いた。

### Decision: 閉じる押下は測ってから直す
- **Rationale**: 要件 3.7。仮の答えと、違ったときに変える所を design の「閉じる押下」の表に書いた。どの答えでも部品の構成は変わらない。

### Decision: `range-choice-tag` の着地を待たずに実装する（2026-12-31）
- **Context**: 文書は同 spec の後に実装する前提だったが、`roadmap.md` の C56 の実装の順では、同 spec がこの spec を待つ。
- **Decision**: `\q` と `\_a` をこの spec でテストし、`\__q` のテスト 2 つ（普通のバルーンと箱）を同 spec のタスク 6.1 に足した。
- **Rationale**: 範囲の選択肢は `\q` と同じ `SpanKind::Choice` の行で届くので、この spec のコードは変わらない。後に着地する側なら、本物の `\__q` で確かめられる。

## Design Review Gate

- 機械の確かめ: 要件の番号 38 個が全部、追跡の表に在る。境界の 4 つの節とファイルの表は埋まっている。部品は全部ファイルの表に在る。
- 直し 1 回: 門の取っ手を残す場合に次のメニューと重なる点、文書の表のあいまいな行、テストの行数。
- 結果: 通過。要件の抜けと矛盾は見つからなかった。

## References

- [PeekMessageW](https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-peekmessagew)
- [OpenClipboard](https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-openclipboard)・[EmptyClipboard](https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-emptyclipboard)・[SetClipboardData](https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-setclipboarddata)
- [Clipboard Operations](https://learn.microsoft.com/windows/win32/dataxchg/clipboard-operations)
