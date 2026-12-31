# Design Document: link-context-copy

## Overview

**Purpose**: バルーンのリンクを右クリックすると小さなメニューが出て、行き先（無ければ表示されている文字）をクリップボードへコピーできるようにする。

**Users**: リンクを開かずに URL やパスを控えたい利用者と、人に送りたい利用者が使う。

**Impact**: 普通のバルーンの窓が右ボタンの押下と離しを受けるようになる。箱のリンクの上で始まった右クリックは、ゴーストへ届かなくなり、右クリックメニューも開かなくなる。ほかの右クリックは変えない。

パスは断りが無ければ `crates/` からの相対で、2026-12-31 のコード（main `69fb9a8e7`）と照合してある。実装は `range-choice-tag` の着地を待たない。範囲の選択肢（`\__q`）は、同 spec が着地すると `\q` と同じ種類の行で届く。層の間のやり取りは、今のコードの形（`.kiro/steering/structure.md` の層の間のやり取りの決まり）で書く。**パスと名前は、実装の最初に今の `main` で確かめ直す**（「[着地の順と確かめ直し](#着地の順と確かめ直し)」）。この文書の作成ではコードを読んだだけで、ビルドも実行もしていない。

### Goals

- コピーする文字列を 3 段で決める。1・2 段目は `balloon-link-hover` もそのまま呼べる所に置く。
- コピーのメニューを、右クリックメニューと同じ道（WinUI3 か Win32）で出す。
- 右クリックで会話を変えない。メニューを閉じる左押下も、下の選択肢やキャラクターに効かせない。

### Non-Goals

- 右クリックメニューの中身と、リンクの無い所の右クリックの動きの変更。
- 本文の選択、「開く」などの項目、右クリックをゴーストへ知らせるイベント、ホバーでの行き先の表示。
- 説明書の窓の「写す」が使うクリップボードの道（`areka-reactor` の `copy_to_clipboard`）との統合。

## Boundary Commitments

### This Spec Owns

- コピーする文字列の決め方（`areka-runtime` の `link_text.rs`）。
- リンクの上で始まった右ボタンの押下の控えと、離した所の判定（`areka-input` の `link_press.rs`）。
- コピーのメニューの計画・表示名・動作（`areka` の `menu/link_menu.rs`）と、クリップボードへの書き込み（`menu/clipboard.rs`）。
- 普通のバルーンの窓の `OnPointerReleased` に付ける本体の包み。
- 普通のバルーンの押下が入力の門（`hold`）を見ること。
- 行き先の規則のファイル `destination.rs` を `areka-runtime` へ移すこと。規則の中身は変えない。

### Out of Boundary

- 開く系のタグの読み方（完了 spec `areka-P0-open-external-tags`）と、開く処理（`areka-session` の `readme/opener.rs`）。
- 当たりの行 `ChoiceHitRow` の作り方と題の作り方（`areka-emo-text`・`range-choice-tag`）。
- 普通のバルーンの左の離しで待ちを解くこと（`click-wait-tag`）。
- 右クリックメニューの枠・項目名・照会。
- 網羅台帳の「実装」の印。この働きは ukadoc に無いので、足す行は無い。

### Allowed Dependencies

- 向きは areka → areka-session → areka-input → areka-runtime → areka-kanade・areka-parsers・areka-emo-text のまま変えない。下の層から上の層を呼び返す口（関数ポインタ）は足さない。
- `areka` は `areka-sakura` の `cluster`（字の数え）を使う。依存の行はもう在る。
- 新しいクレートも、`Cargo.toml` の依存の行も足さない。
- `script:` の綴りは `areka-kanade` の `script_body` だけが持つ。

### Revalidation Triggers

- `link_targets` の引数・戻り値・順の変更（`balloon-link-hover` が使う）。
- 普通のバルーンの `OnPointerReleased` を持つ関数か、その中で呼ぶ順の変更（`click-wait-tag`）。
- `ChoiceHitRow` の欄か、`hit_choice_row` の重なりの順の変更。
- 入力の門 `hold` を閉じる・開く時機の変更。
- `MenuPlan` の動作の表の形の変更（`popup-menu-shell-look`・`tasktray-minimize`・`start-menu-entry` が `menu/` を触る）。

## Architecture

### Existing Architecture Analysis

- **当たりの行**: `ChoiceHitRow`（`areka-emo-text/src/actor.rs:163`）が種類・通し番号・ID・題・引数・矩形を持つ。矩形は窓の物理ピクセルで、押下の点とそのまま比べられる。左クリックは `hit_choice_row`（`areka-input/src/balloon.rs:294`）で 1 行に決まり、選択のイベントの題もこの行から写す。
- **行き先**: `link_destinations`（`areka-session/src/readme/destination.rs:234`）は、台本の開く系の行き先を現れた順に、書かれた綴りで返す。呼ぶのはテストだけである。`areka-input` から見て上の層に在るので、今の置き場では `areka-input` から呼べない。
- **箱**: 箱はキャラクターの窓の中に在る。押下は `on_char_pointer_pressed`（`areka-input/src/lib.rs:570`）が門・箱の前段・控えの順に扱う。箱の前段が真を返すと、控えに `by_box` が付き、右ダブルクリックを預からず、離しの時に `judge_release` が `BoxChoice` としてクリックを送らない。
- **キャラクターの離し**: 本体の包み `on_char_release`（`areka/src/menu/mod.rs:480`）が、飲んだ離しの取り出し・`areka-input` のクリックの判定・メニューの引き金の順に、下の層を直接呼ぶ。
- **普通のバルーン**: 押下は左だけを受け、門を見ない（`balloon_pressed.rs:52`）。離しの受け手は無い。
- **メニュー**: `reactor_show::begin`（`menu/reactor_show.rs:215`）に `ReadyMenu` を渡せば、WinUI3 と Win32 の分かれ道・入力の門・表示 1 枚の旗・記録が付いてくる。SHIORI への照会は、その手前の `trigger::ask` だけに在る。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    subgraph areka
        Wrap[on_char_release and on_balloon_release]
        LinkMenu[link_menu]
        Clipboard[clipboard]
        Show[reactor_show begin]
    end
    subgraph areka_input
        BalloonPress[balloon_pressed]
        BoxPress[shell_box_handler]
        LinkPress[link_press]
    end
    subgraph areka_runtime
        LinkText[link_text]
        LinkDestination[link_destination]
        Hold[hold]
    end
    ScriptBody[kanade script_body]
    BalloonPress --> LinkPress
    BoxPress --> LinkPress
    BalloonPress --> Hold
    Wrap --> LinkPress
    Wrap --> LinkMenu
    LinkMenu --> Show
    LinkMenu --> Clipboard
    LinkPress --> LinkText
    LinkText --> LinkDestination
    LinkText --> ScriptBody
```

**Architecture Integration**:

- 選んだ形: 決め方は一番下の層に置き、押下の控えは `areka-input`、メニューは本体が持つ。本体の離しの包みが下の層の関数を直接呼ぶ。層の間のやり取りの決まりの「下の層への呼び出しは直接呼ぶ」に当たるので、知らせ `LayerNotice` の変種は足さない。
- 保つ形: 箱の横取りは今の `by_box` に乗せる。メニューは今の `begin` に乗せる。
- 新しい部品は `link_text`・`link_press`・`link_menu`・`clipboard` の 4 ファイルだけで、どれも要件に直に対応する。

### 設計の決定

| # | 決定 | 理由 |
|---|---|---|
| D1 | `destination.rs` を `areka-runtime/src/link_destination.rs` へ移し、隣の `link_text.rs` に決め方を置く | `areka-kanade`（`script_body`）と `areka-parsers`（台本の読み）の両方に依存する一番下の層が `areka-runtime` である。箱の横取りを押した時に決めるのも、`balloon-link-hover` が呼ぶのも `areka-input` なので、`areka-session` では届かない |
| D2 | 押した時に候補まで決め、候補の無いリンクは「リンクの無い所」として扱う | 箱では、押した時に `by_box` を書かないとゴーストへの知らせを止められない。候補が無いときは今の道へそのまま流れる（2.8・2.9） |
| D3 | 離した時に候補を決め直し、その値でメニューを作る | 4.2 の「メニューを開く時」に合わせる。題は押している間に伸びうる |
| D4 | 同じリンクかは、席・場所・種類・通し番号・ID・引数で比べ、題は比べない | 通し番号だけでは、押している間に台本が替わると別のリンクを同じと見る。題は再生中に伸びる |
| D5 | 控えはプロセスに 1 つ（World の `Resource`）で持つ | マウスは 1 つで、別のゴーストの窓の上で離すこともある（2.2） |
| D6 | 話し終えた後の矢印の画素は、リンクとして扱わない | その画素の左クリックは矢印になり、リンクに当たらない（用語「リンクの上」） |
| D7 | クリップボードは Win32 の関数で、主スレッドから書く | WinUI3 と Win32 のどちらのメニューでも同じ道になる。今の `copy_to_clipboard` は、Runtime の無い PC では動くスレッドが無い |
| D8 | Win32 のメニューの持ち主とクリップボードの持ち主は、タスクバーのボタンの窓にする | areka が終わるまで在るので、バルーンが閉じてもメニューが残る（4.3）。通知領域のアイコンのメニューが同じ窓を使っている |
| D9 | メニューの外の左押下は、バルーンの押下で門を見て捨てる（測りに関わらず足す）。右クリックメニューのコードは、測って起きたときだけ直す | 「[閉じる押下](#閉じる押下)」 |
| D10 | 40 字は、台詞の字の単位（書記素クラスタ・`areka_sakura::cluster`）で数える | 絵文字や結合文字を途中で切らない。areka の字の数え方がこの 1 か所に決まっている |

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| UI | WinUI3（`areka-reactor`）・Win32 のメニュー（今のまま） | コピーのメニュー | 新しい部品は無い |
| OS | Win32 のクリップボード（`OpenClipboard`・`EmptyClipboard`・`SetClipboardData`・`CloseClipboard`・`CF_UNICODETEXT`） | 書き込み | `tool-bindings/src/areka.txt` に名前を足し、`cargo run -p tool-bindings -- areka` で束縛を作り直す |

## File Structure Plan

### 新しいファイルと移すファイル

```
crates/areka-runtime/src/
├── link_destination.rs         # areka-session の readme/destination.rs を移す（規則は変えない）
├── link_destination_tests.rs   # 同じく destination_tests.rs を移す
├── link_text.rs                # コピーする文字列の決め方（link_targets・copy_candidates）
└── link_text_tests.rs
crates/areka-input/src/
├── link_press.rs               # 右の押下の控え・同じリンクかの判定・離しの取り出し
├── link_press_tests.rs         # 純粋な判定と控え
├── link_press_box_tests.rs     # 箱: 横取りと、リンクの無い所が今と同じこと
└── link_press_balloon_tests.rs # 普通のバルーン: 押下・門・離し（GPU の足場）
crates/areka/src/menu/
├── link_menu.rs                # コピーのメニューを開く・表示名・選んだ時の動作
├── link_menu_tests.rs          # 計画・道・書き込み（偽の土台と偽のクリップボード）
├── link_menu_wiring_tests.rs   # 本体の包みの振り分け
└── clipboard.rs                # Win32 のクリップボードへの書き込み（unsafe はここだけ）
```

### Modified Files

かっこは今の行数である。どのファイルも 1,000 行以下に収まる見込みである。

**areka-kanade**
- `src/schedule/choice.rs` — `script_body` を `pub` にする。
- `src/lib.rs` — `script_body` を公開する。`schedule` は非公開のままにする。

**areka-runtime**
- `src/lib.rs` — `link_destination`・`link_text` を `pub mod` で宣言する。

**areka-session**
- `src/readme.rs`・`src/readme/{opener,readme_cue}.rs` と、そのテスト（`readme_tests.rs`・`readme_seat_pair_tests.rs`・`readme/{readme_cue_tests,opener_tests,opener_impact_tests,opener_test_support}.rs`） — `areka_runtime::link_destination` から引く。`mod destination` の宣言を消し、再公開はしない。

**areka-input**
- `src/lib.rs`（677） — `link_press` を宣言する。`on_char_pointer_pressed` の門の前で、右の押下なら前の控えを消す。
- `src/balloon_pressed.rs`（193） — 左だけを受ける判定の前に、控えの消去・門・右の押下の控えを足す。
- `src/shell_box_handler.rs`（406） — `press_with_point` が右の押下を控え、候補があれば真を返す。離した点の下のリンクを引く関数を足す。
- `src/shell_box_handler_tests.rs`（794） — `right_press_on_box_anchor_is_not_a_selection` の戻り値の期待を真に改める。選択が 0 件であることは変えない。
- `BoxPoint` を組み立てる今のテスト（`src/shell_box_handler_tests.rs`・`src/seat_route_pair_tests.rs`） — 欄 `on_marker` を足す。期待は変えない。

**areka**
- `src/menu/mod.rs`（588） — `on_char_release` に分かれ目を足す。`on_balloon_release` を足し、`attach_release_handlers` が普通のバルーンの窓にも付ける。`MenuDesk` にクリップボードの差し替え口を足す。
- `src/menu/trigger.rs`（748） — `MenuOrigin::Link` と 5 つの `match` の腕、`record_result` の欄 `frame`、タスクバーの窓を引く関数の切り出し、開き元ごとの Win32 の表示関数の選択。
- `src/menu/plan.rs`（203） — 動作の表の枠を `Option<Frame>` にし、枠の無い計画の作り口を足す。
- `src/menu/reactor_show.rs`（361） — `fall_back` は、開き元が `Link` なら案内の項目を足さない。
- `src/menu/win32.rs`（186） — **測りの答えが「Win32 で、`TrackPopupMenuEx` が戻った後に届く」のときだけ**、閉じた押下を取り除く処理を足す（[閉じる押下](#閉じる押下)）。加えて、頭の説明「メニューの `unsafe` はこのファイルとテストだけ」を、`clipboard.rs` もあると分かるように直す。この説明の直しは測りの結果に関わらず行う。W3 で前面が戻らなかったので、閉じた後に前面を戻す `show_and_return_foreground` も足す。使うのは開き元が `Link` のときだけである。
- `src/menu/{mod,trigger,reactor_show}.rs` — **測りの答えが「門が開いた後に届く・配られる」のときだけ**、門の取っ手を机に残して後で放す（MenuHoldRelease）。
- `plan.action` の戻り値を見るテスト（`plan_tests.rs`・`layout_tests.rs`・`runtime_guide_tests.rs`・`trigger_wired_tests.rs`） — 枠の期待を `Some(…)` に書き直す。
- `src/bindings.rs` — 束縛の作り直し。閉じる押下の直しをするときだけ、`PeekMessageW`・`PostQuitMessage`・`GetQueueStatus` と要る定数のうち、使う物も足す。前面を戻す直しには `GetForegroundWindow` を足す。

**ほか**
- `tool-bindings/src/areka.txt`
- 文書は「[文書](#文書)」の表。

## System Flows

### 右クリックからコピーまで

```mermaid
sequenceDiagram
    participant User as 利用者
    participant Input as areka-input
    participant Wrap as 本体の離しの包み
    participant Menu as link_menu
    participant Show as reactor_show
    participant Clip as clipboard
    User->>Input: リンクの上で右ボタンを押す
    Input->>Input: 候補を決めて控える
    User->>Wrap: 右ボタンを離す
    Wrap->>Input: take_link_release
    Input-->>Wrap: 同じリンクと候補
    Wrap->>Menu: open
    Menu->>Show: begin
    User->>Show: 項目を選ぶ
    Show->>Clip: 項目の全文を書く
```

### 離した時の振り分け

キャラクターの窓と普通のバルーンの窓の包みは、上から順に見る。

1. 門が飲んだ押下の離しなら捨てる（`take_swallowed_release`）。
2. 窓の種類ごとの今の処理を呼ぶ。キャラクターの窓では `click::on_char_pointer_released`、普通のバルーンでは `click-wait-tag` の離しの受け手（着地していれば）である。
3. `take_link_release` の答えで分ける。

| 答え | 意味 | キャラクターの窓 | 普通のバルーンの窓 |
|---|---|---|---|
| `NoLink` | 右の離しでないか、リンクの上で始まっていない | 今の引き金 `trigger::on_char_pointer_released` を呼ぶ | 何もしない |
| `Left` | 押したリンクの外で離した。押している間にリンクが消えたか替わったときも含む | どのメニューも出さない | 同じ |
| `Same` | 押したリンクの上で離した | コピーのメニューを開く | 同じ |

- 箱のリンクの押下は `by_box` の控えになるので、2 の中で `OnMouseUp`・`OnMouseClick` が送られない（3.5）。右ダブルクリックは、押下の受け手が真を返すので預からない。
- 普通のバルーンのリンクで押してキャラクターの上で離したときは、`Left` になり右クリックメニューも開かない（2.2）。

### 閉じる押下

メニューの外の左押下が下の選択肢を選ぶ恐れ（3.4）は、測ってから直す。**測るのは最初のタスクで、コードを変える前の `main` で行う。** 右クリックメニューを開き、普通のバルーンの選択肢・箱の選択肢・キャラクターの絵の 3 か所を、それぞれ 20 回以上押す。押下と「閉じた」の知らせは別のスレッドから来て順が揺れるので、1 回でも効けば「起きる」とする。WinUI3 と、`AREKA_REACTOR_RUNTIME=absent` の Win32 の両方で行う。見る物は、押下の受け手に届いたかと、その時の門の開閉と、押下と門が開いた時の時刻と、選択（`choice_selected`）・マウスの知らせの有無である。門の開閉は、測る間だけ一時の記録の行を押下の受け手 2 つに足して読む。行は測り終えたら消す。

**普通のバルーンの押下が門を見る処理は、測りの結果に関わらず足す。** `on_balloon_pointer_pressed` の頭で `hold::note_press` を呼び、真なら捨てる。バルーンが門を見ていないことはコードで分かっていて、これは右クリックメニューのコードの変更ではない。測りで決めるのは、次の表の残りである。

| 測った答え | すること |
|---|---|
| WinUI3 か Win32 で、門が閉じている間にバルーンへ届く（WinUI3 の**仮の答え**） | 上の門で足りる。右クリックメニューのコードは変えない |
| WinUI3 で、門が開いた後に届く | `poll_menu_outcome` が結果を受けた後、門の取っ手を机に残す。放すのは、押下の配りが 1 回済み、`GetQueueStatus(QS_MOUSEBUTTON)` でマウスのボタンの入力がキューに残っていないと確かめた後にする。残っている間に次のメニューを開くときは、先に落とす（門は重ねて閉じられない）。この放し方は Windows で試していないので、直した後に同じ回数を押して確かめ、外れたらここで決め直す |
| Win32 で、`TrackPopupMenuEx` が戻った後に届く（**仮の答え**） | `win32::show` が、何も選ばれずに戻った直後に、キューに残る左押下を取り除く（下） |
| Win32 で、メニューが開いている間に届くが、配られるのは門が開いた後 | 取り除く代わりに、WinUI3 の「門が開いた後に届く」の行と同じ形で門の取っ手を残す |
| 両方のメニューとも、外の押下が選択肢・キャラクターに効かない | **右クリックメニューのコードに手を入れない**（3.7） |

片方のメニューだけで起きるときは、その行だけを行う。Win32 で起きなければ、閉じる押下のために `win32.rs` は触らない。

**測った結果（`measurements.md`）**: どちらも仮の答えのとおりだった。WinUI3 は門だけで足り、Win32 は下の取り除きを足した。`MenuHoldRelease` は作っていない。

**仮の答えのときの `win32::show`**: `TrackPopupMenuEx` の戻りが「何も選ばれなかった」のとき、`PeekMessageW(null, WM_LBUTTONDOWN, WM_LBUTTONDBLCLK, PM_REMOVE)` を、取れなくなるまで呼ぶ。この範囲は左の押下・離し・ダブルクリックの 3 つである。`PeekMessageW` は範囲に関わらず `WM_QUIT` を取り出すので、`WM_QUIT` なら `PostQuitMessage` で積み直して抜ける。取り除いた押下は wintf に届かないので、キャラクターの窓・箱・バルーンのどれにも効かない。後から届く離しは、控えが無いのでクリックにならない（`OtherWindow`）。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|---|---|---|---|---|
| 1.1 | `script:` の中の行き先を全部 | LinkText, LinkDestination | `link_targets` | — |
| 1.2 | ID と引数の URL を全部 | LinkText | `link_targets` | — |
| 1.3 | 題 | LinkText | `copy_candidates` | — |
| 1.4 | 書かれた綴りのまま | LinkText, LinkDestination | `Destination::written` | — |
| 1.5 | 同じ綴りは 1 つ | LinkText | `link_targets` | — |
| 1.6 | 名前でフォルダを開く 3 形を除く | LinkText | `Target::NamedFolder` を除く | — |
| 1.7 | アンカーの `script:` を読まない | LinkText | 引数 `kind` | — |
| 1.8 | 題は選択のイベントと同じ字 | LinkText, LinkPress | `ChoiceHitRow::label` | — |
| 2.1 | 同じリンクで離したら出す | LinkPress, ReleaseWrap, LinkMenu | `take_link_release`・`open` | 右クリックからコピーまで |
| 2.2 | 外で離したらどのメニューも出さない | LinkPress, ReleaseWrap | `LinkRelease::Left` | 離した時の振り分け |
| 2.3 | 左を押している間は出さない | LinkMenu | `snapshot_drag_state().is_button_held()` | — |
| 2.4 | 候補ごとに 1 項目 | LinkMenu, MenuPlan | `MenuPlan::from_items` | — |
| 2.5 | 40 字で切る | LinkMenu | `item_label` | — |
| 2.6 | `&`・改行・タブ | LinkMenu | `item_label`・`escape_ampersand` | — |
| 2.7 | 重なりは左クリックと同じ | LinkPress | `hit_choice_row` | — |
| 2.8 | 題が空なら出さない | LinkText, LinkPress | `copy_candidates` が空・`link_at` が `None` | — |
| 2.9 | リンクの無い所は今と同じ | ReleaseWrap, LinkPress | `LinkRelease::NoLink` | 離した時の振り分け |
| 2.10 | 再生中・待ち・終了後も同じ | LinkPress | 話している最中かを見るのは矢印だけ | — |
| 2.11 | 2 枚目を開かない | LinkMenu | `MenuDesk::in_flight`・`hold` | — |
| 2.12 | 見た目・案内の項目なし | LinkMenu, MenuOrigin | `reactor_show::begin`・`fall_back` | — |
| 2.13 | ゴーストへ問い合わせない | LinkMenu | `trigger::ask` を通らない | — |
| 3.1 | 選ばない・送らない・開かない | LinkPress | 右の押下は選択の送り口を呼ばない | — |
| 3.2 | 時間切れと台詞を変えない | LinkPress | 同上・中断の送り口を呼ばない | — |
| 3.3 | 開いている間の進み | LinkMenu | `begin`（右クリックメニューと同じ門） | — |
| 3.4 | 閉じる押下を効かせない | BalloonGate, Win32Close, MenuHoldRelease | `hold::note_press`・`win32::show` | 閉じる押下 |
| 3.5 | 箱のリンクの右クリックを止める | BoxLink | `by_box` | 離した時の振り分け |
| 3.6 | 止めるのは候補のある箱のリンクだけ | BoxLink, ReleaseWrap | `link_at` が `None` なら今の道 | 離した時の振り分け |
| 3.7 | 起きなければ今の動きのまま | Win32Close, MenuHoldRelease | 測りの表の最後の行 | 閉じる押下 |
| 4.1 | 全文を Unicode で書く | LinkMenu, Clipboard | `write_clipboard` | 右クリックからコピーまで |
| 4.2 | 開く時に決める | LinkPress, LinkMenu | 動作が文字列を持つ | — |
| 4.3 | リンクが消えても残す | MenuOrigin | `Link` の `alive` は真 | — |
| 4.4 | 選ばなければ変えない | LinkMenu | 書くのは項目の動作だけ | — |
| 4.5 | 終わった後も残す | Clipboard | `SetClipboardData` へ実体を渡す | — |
| 4.6 | 失敗を記録して続ける | LinkMenu | `link_copy_failed` | — |
| 5.1 | 決定論テスト | 全部 | 偽の土台・偽のクリップボード | — |
| 5.2 | 実機の確かめ | — | 「実機で確かめること」 | — |
| 5.3 | 互換の記録 | 文書 | §8 の行 | — |
| 5.4 | マニュアル | 文書 | `book/src/usage-menu.md` | — |

## Components and Interfaces

| Component | Layer / File | Intent | Requirements | Key Dependencies | Contracts |
|---|---|---|---|---|---|
| LinkDestination | areka-runtime `link_destination.rs` | 開く系のタグの規則（移すだけ） | 1.1, 1.4 | areka-parsers (P0) | Service |
| LinkText | areka-runtime `link_text.rs` | 3 段の決め方 | 1.1–1.8, 2.8 | LinkDestination・`script_body` (P0) | Service |
| LinkPress | areka-input `link_press.rs` | 右の押下の控えと離しの判定 | 1.8, 2.1, 2.2, 2.7–2.10, 3.1, 3.2, 4.2 | LinkText・`hit_choice_row` (P0) | Service, State |
| BalloonGate | areka-input `balloon_pressed.rs` | 門と、バルーンのリンクの控え | 2.1, 3.4 | `areka_runtime::hold` (P0) | — |
| BoxLink | areka-input `shell_box_handler.rs` | 箱のリンクの控えと横取り | 3.5, 3.6 | LinkPress (P0) | — |
| ReleaseWrap | areka `menu/mod.rs` | 2 種の窓の離しの受け手 | 2.1, 2.2, 2.9, 3.6 | LinkPress・LinkMenu (P0) | Event |
| LinkMenu | areka `menu/link_menu.rs` | 計画を作り、開き、選ばれたら書く | 2.1, 2.3–2.6, 2.11–2.13, 3.3, 4.1, 4.2, 4.4, 4.6 | `reactor_show::begin`・Clipboard (P0) | Service |
| MenuOrigin・MenuPlan | areka `menu/trigger.rs`・`plan.rs`・`reactor_show.rs` | 開き元 `Link` と、枠の無い項目 | 2.4, 2.12, 4.3 | — | State |
| Clipboard | areka `menu/clipboard.rs` | Win32 で書く | 4.1, 4.5 | Win32 (P0) | Service |
| Win32Close | areka `menu/win32.rs` | 閉じた押下を取り除く（測りしだい）。リンクのメニューでは、閉じた後に前面を戻す | 3.4, 3.7 | Win32 (P0) | — |
| MenuHoldRelease | areka `menu/{mod,trigger,reactor_show}.rs` | 門の取っ手を残し、押下が配られてから放す（測りしだい） | 3.4, 3.7 | `areka_runtime::hold` (P0) | State |

### areka-runtime

#### LinkDestination

`destination.rs` の中身をそのまま移す。`areka-session` と `link_text.rs` が使う物（`Destination`・`Target`・`Store`・`OpenKind`・`Rejection`・`Rejected`・`classify`・`classify_link`・`link_destinations`）と、そのメソッド `OpenKind::as_str`・`Target::kind` を `pub` にする。前置きの比べ `strip_prefix_ci` は `pub(crate)` にして `link_text.rs` と共有する。`link_destinations` に付いた `#[cfg_attr(not(test), allow(dead_code))]` と、その上の「本番の呼び手はまだ無い」のコメントを消す。

#### LinkText

```rust
/// リンクの行き先（1・2 段目）。書かれた綴りのまま、重なりを除いて順に返す。無ければ空。
pub fn link_targets(kind: SpanKind, id: &str, references: &[String]) -> Vec<String>;

/// コピーの候補（3 段）。行き先が無ければ題。題も空か空白だけなら空。
pub fn copy_candidates(row: &ChoiceHitRow) -> Vec<String>;
```

- 1 段目は、`kind` が `Choice` で `script_body(id)` が在るときだけ、`link_destinations` の結果から `Target::NamedFolder` を除いて `written` を並べる。断られたタグは `link_destinations` が返さない。
- 1 段目が空なら、ID・引数の順に、`http://`・`https://`・`file:///`・`mailto:` で始まる値を並べる。
- 題は `row.label` をそのまま使う。前後の空白も削らない。
- 副作用と記録は無く、どの入力でも panic しない。
- `balloon-link-hover` は `link_targets` だけを呼ぶ。複数の行き先の見せ方は、その spec が決める。

### areka-input

#### LinkPress

```rust
/// 押したリンクの身元。題は再生中に伸びるので持たない。
#[derive(Resource, Debug, Clone, PartialEq, Eq)]
pub(crate) struct PressedLink {
    seat: GhostSeatId,
    place: PlaceKey,
    kind: SpanKind,
    ordinal: usize,
    id: String,
    references: Vec<String>,
}

/// 点の下の、候補のあるリンク。
pub(crate) struct LinkAt { pub key: PressedLink, pub candidates: Vec<String> }

/// 当たりの行から引く。押せる範囲が無い・当たらない・候補が無いときは `None`。
pub(crate) fn link_at(
    seat: GhostSeatId, place: PlaceKey, active: bool, rows: &[ChoiceHitRow], x: f32, y: f32,
) -> Option<LinkAt>;

/// 右の押下なら前の控えを消す。門を見るより前に呼ぶ。
pub(crate) fn forget_on_right_press(world: &mut World, state: &PointerState);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkRelease {
    NoLink,
    Left,
    Same { seat: GhostSeatId, scope: u32, candidates: Vec<String> },
}

/// 右の離し 1 回。控えを取り出し、離した点の下のリンクと比べる。
pub fn take_link_release(world: &mut World, window: Entity, state: &PointerState) -> LinkRelease;
```

##### State Management

- 控えは World に高々 1 つの `Resource` で、在ることが「リンクの上で右が押された」を表す。書くのは 2 つの押下の受け手、消すのは次の右の押下と `take_link_release` だけである。
- `take_link_release` は、`released.right` が偽なら控えに触れず `NoLink` を返す。控えが無いときも `NoLink` を返す。
- 離した点の下のリンクは、窓の種類で引く。普通のバルーンの窓なら `PlaceKey::balloon` の行、キャラクターの窓なら点の下の箱の行である。どちらも引けないとき（別の窓・文字の層を借りられない）は `Left` にする。
- 話し終えた後は、点が矢印の画素（`marker_at_point`）に当たればリンクとして扱わない。話しているかは今の `finished_talking` で見る。
- 箱の当たりの行は描画（GPU）でしか埋まらない。箱の側は、今の `press_with_point` と同じく `BoxPoint` を引数に取る関数に分け、テストが行を渡せるようにする。
- 箱の矢印に当たるか（D6）は、文字の層を借りている `on_box_pointer_pressed` と離しの側の引き手で求め、`BoxPoint` の欄 `on_marker` で渡す。`press_with_point` は文字の層を引数に取らないままにする。

#### BalloonGate・BoxLink

- `on_balloon_pointer_pressed` は、`forget_on_right_press` → `hold::note_press`（真なら捨てて真を返す）→ 右の押下なら `link_at` を控える → 左でなければ戻る（控えたかを返す）→ 今の左の処理、の順にする。`note_press` は飲む印を書くので、1 回の押下で 1 度だけ呼ぶ。
- `on_char_pointer_pressed` は、`forget_on_right_press` を今の `hold::note_press` の直前に足すだけである。
- `press_with_point` は、今の判断（`on_box_press` を含む）を変えずに済ませた後、右の押下で `link_at` が在れば控えて真を返す。真の結果は今の道で `by_box` の控えになる。

### areka

#### ReleaseWrap

```rust
fn on_char_release(world: &mut World, sender: Entity, entity: Entity, ev: &Phase<PointerState>) -> bool;
fn on_balloon_release(world: &mut World, sender: Entity, entity: Entity, ev: &Phase<PointerState>) -> bool;
```

- 順は「離した時の振り分け」のとおりにする。どちらも `Bubble` だけを見る。
- 3 の振り分けは、`LinkRelease` を引数に取る関数 `route_link_release` に分ける。離した点の当たりの行は描画（GPU）でしか埋まらず、本体のテストは `Same` を作れないので、この関数へ直接渡す。
- `attach_release_handlers` は、`BalloonWindowMarker` の窓へ `OnPointerReleased(on_balloon_release)` を付ける。記録 `menu_release_handlers_attached` の数と 0 枚の警告は、今と同じくキャラクターの窓だけで数える。

#### LinkMenu

```rust
/// コピーのメニューを開く。開いたら真。
pub(super) fn open(
    world: &mut World, window: Entity, state: &PointerState,
    seat: GhostSeatId, scope: u32, candidates: Vec<String>,
) -> bool;

/// 項目の表示名（`コピー: ` ＋ 1 行に直して 40 字で切った文字列・`&` は `&&`）。
fn item_label(text: &str) -> String;
```

- `open` は、左を押している（2.3）・表示中か問い合わせ中（`in_flight`）・画面座標へ写せない、のどれかなら `link_menu_ignored` を記録して偽を返す。
- 開くときは、`MenuPlan::from_items` で計画を作り、`InFlightGuard::engage` で旗を立て、`ReadyMenu` を `reactor_show::begin` へ渡す。
- `item_label` は、改行（`\r\n` は 1 つと数える）とタブを空白 1 つに替え、40 字を超えたら先頭の 40 字と「…」にし、最後に `escape_ampersand` を通す。切る前に `&&` へ直すと字数がずれるため、この順にする。
- 項目の動作は、元の文字列を持つクロージャである。`MenuDesk::write_clipboard` を呼び、失敗なら `error!` を残す。席とスコープは使わないので、ゴーストが終わった後でも書ける。

#### MenuOrigin・MenuPlan

| 項目 | `MenuOrigin::Link` の値 |
|---|---|
| `alive` | いつも真（4.3） |
| `owner` | タスクバーのボタンの窓（`TrayIcon` と同じ関数で引く） |
| `window_entity`・`visible_resource` | `None` |
| `origin_field` | `Some("link")` |

- `MenuPlan` の動作の表を `(Option<Frame>, MenuAction)` にする。`build` と `with_leading_item` は `Some` を入れるので、並びも識別子も変わらない。`Frame` の 17 種は増やさない。
- `MenuPlan::from_items(items: Vec<(String, MenuAction)>) -> MenuPlan` は、渡された順に識別子を 1 から振り、枠を `None` にする。
- `record_result` の欄 `frame` は、枠が在るときだけ今と同じ値で出す。`frame=Some(Close)` のような字に変えない。
- `fall_back` は、開き元が `Link` のとき案内の項目を足さない（2.12）。Runtime が無いときと、WinUI3 で開けなかったときの両方に効く。

#### Clipboard

```rust
/// `MenuDesk::write_clipboard` の型。テストは書いた文字列を控える関数を差し込む。
pub(crate) type WriteClipboard = fn(&mut World, &str) -> windows_core::Result<()>;

/// 本番の書き込み。持ち主はタスクバーのボタンの窓。
pub(crate) fn write(world: &mut World, text: &str) -> windows_core::Result<()>;
```

- 順は、`GlobalAlloc(GMEM_MOVEABLE)` に終端 0 付きの UTF-16 を書く → `OpenClipboard(持ち主)` → `EmptyClipboard` → `SetClipboardData(CF_UNICODETEXT)` → `CloseClipboard` にする。メモリを先に用意するので、足りないときに前の中身を消さない。
- `SetClipboardData` が成功したら、メモリは OS の持ち物になり、areka は放さない。遅延の書き込みは使わないので、areka が終わった後も残る（4.5）。どの失敗でも、開いたクリップボードを閉じ、渡せなかったメモリを放す。
- 持ち主の窓を null にすると `EmptyClipboard` の後の `SetClipboardData` が失敗する（Microsoft の文書）。タスクバーの窓が無いときは、クリップボードを開かずに失敗を返す。
- ほかのアプリが開いていると `OpenClipboard` が失敗する。10 ms 空けて最大 5 回試す。主スレッドが止まるのは最長 40 ms である。
- `MenuDesk` は `NonSend` で、`to_screen`・`spawn_win32` と同じ形の差し替え口である。本体の中だけで使い、上の層を呼び返さない。

## Error Handling

| 起きること | 扱い | 記録 |
|---|---|---|
| クリップボードへ書けない | 何もせず動き続ける。告知は出さない（4.6） | `error!` `link_copy_failed`（`error`・`hresult`） |
| 左を押している・表示中・座標を写せない | メニューを出さない | `trace!` `link_menu_ignored`（`reason`） |
| 押したリンクの外で離した | 何も出さない | `trace!` `link_menu_ignored`（`reason = "released_elsewhere"`） |
| Win32 のメニューを閉じた後、前面を元の窓へ戻せない | そのまま続ける | `debug!` `menu_foreground_not_returned` |
| 文字の層を借りられない | リンクが無いとして今の道へ流す（押した時）・何も出さない（離した時） | 今の `balloon_runtime_borrow_failed` |
| WinUI3 で開けない | 今の `fall_back` で Win32 へ移る | 今の `menu_fallback` |
| Win32 でも開けない・持ち主の窓が無い | メニューを出さない | 今の `menu_display_failed` |

コピーできたら `info!` `link_copied`（字数だけ）を残す。開いた・閉じた・選んだ行は、今の `menu_shown`・`menu_dismissed`・`menu_selected` に `origin="link"` が付く。コピーする文字列そのものは記録に出さない。

## Testing Strategy

決定論テストは、実際のクリップボードとメニューの画面を使わない（5.1）。差し替え口は次の 3 つである。

- **偽のメニュー**: 今の `FakeFoundation`（WinUI3 の道。開いた記述を控え、結果を渡す）と `use_spawn_win32_for_test`（Win32 の道）。
- **偽のクリップボード**: 新しい `use_write_clipboard_for_test`（`MenuDesk::write_clipboard` を替える）。成功と失敗の 2 つの関数を渡す。
- **当たりの行**: 箱は `BoxPoint` を引数に取る関数へ渡す。普通のバルーンは今の GPU の足場 `gpu_balloon_world` で本物の行を作る。

本体のテストは、`route_link_release` に `LinkRelease` の 3 つの値を渡して振り分けを確かめる。包みの全体を通す `Left` の確かめのために、控えを書く関数を `areka-input` の `test-support` の下に 1 つ置く。

### 単体テスト

- `link_text_tests.rs`: 要件の例の 4 行（1.1〜1.3）。大小の混ざった前置き（1.2）。相対パス・環境変数・`mailto:` の無い宛先が書かれたまま（1.4）。1 段目と 2 段目の重なり（1.5）。3 つの形だけが除かれ、`\![open,explorer,C:\x]` は残ること、除いた後に 2 段目・3 段目へ落ちること（1.6）。アンカーの `script:`（1.7）。空の題と空白だけの題（2.8）。`\__q` は `Choice` の行として `\q` と同じ結果になること。
- `link_destination_tests.rs`: 移す前のテストの入力と期待を変えずに移し、そのまま通ること（規則が変わっていない確かめ）。
- `link_press_tests.rs`: `link_at` の重なり（選択肢がアンカーに勝つ・後の定義が勝つ）（2.7）と候補なし（2.8）。複数の行にまたがるリンクは、違う行の上で離しても `Same`。別のリンク・別の場所・別の席・ID だけが違うものは `Left`（2.2）。題だけが伸びたときは `Same` で、候補は離した時の題（1.8・4.2）。控えが無い・右の離しでないときは `NoLink`。次の右の押下で控えが消えること。
- `link_menu_tests.rs` の `item_label`: 40 字ちょうどと 41 字、絵文字を途中で切らないこと（2.5）、`&`・`\r\n`・`\n`・`\t`（2.6）。

### 結合テスト

- `link_press_box_tests.rs`: 選択肢・アンカーの両方で、右の押下が控えられ、`by_box` が付き、離しても `OnMouseUp`・`OnMouseClick` の元の知らせが 0 件（3.5）。右ダブルクリックを預からない（3.5）。選択と中断の送り口が 0 件（3.1・3.2）。**箱の中のリンクの無い所・箱の外・題が空のリンクでは、右クリックと右ダブルクリックの知らせと預かりが今と同じ**（2.8・2.9・3.6）。
- `link_press_balloon_tests.rs`: 選択肢・アンカーの上の右の押下で控えられ、選択・中断が 0 件で、選択肢が済みにならない（2.1・3.1・3.2）。話している最中と話し終えた後の両方（2.10）。話し終えた後の矢印の画素は控えない（箱の側も `link_press_box_tests.rs` で `on_marker` を渡して確かめる）。リンクの無い所は何も起きない（2.9）。門が閉じている間の左押下が選択・中断にならず、門が開いた後の押下は選択になる（3.4）。メニューを 1 度も開いていないときの選択肢・アンカーの左クリックと、リンクの無い所の左押下（台詞の中断）が、門を足す前と同じであること。
- `link_menu_wiring_tests.rs`: 普通のバルーンの窓に受け手が付くこと。`route_link_release` に `Same`・`Left`・`NoLink` を渡し、2 種の窓のそれぞれで、開いたコピーのメニューの数と照会の数を確かめる（`Same` はコピーのメニュー 1 枚と照会 0 件・`Left` はどちらも 0・`NoLink` はキャラクターの窓だけ照会 1 件）（2.1・2.2・3.5）。リンクで押してキャラクターの上で離すと、照会もメニューも 0 件（2.2）。控えが無い右クリックは、クリックの知らせ → 照会の順が今と同じ（3.6）。飲んだ離しは何もしない。
- `link_menu_tests.rs`: 候補 2 つが 2 項目で順のとおり（2.4）。離した点の画面座標で開く（2.1）。照会を送らない（2.13）。左を押している間（2.3）と表示中（2.11）は開かない。Runtime が無いときと開けなかったときに、同じ計画で Win32 へ移り、案内の項目が無い（2.12）。選ぶと全文が 1 回書かれる（4.1）。閉じただけなら 0 回（4.4）。開いた後にバルーンの窓と席を消しても閉じられず、選べば書かれる（4.3）。書けないときは `link_copy_failed` が 1 行で、旗と門が元に戻る（4.6）。開いている間は門が閉じている（3.3）。
- 今のテスト（`mod_wiring_tests.rs`・`tray_open_tests.rs`・`trigger_*_tests.rs`・`char_pointer_menu_tests.rs`）は、`plan.action` の戻り値の形のほかは期待を変えない。右クリックメニューが今と同じことの確かめになる（3.6）。

範囲の選択肢（`\__q`）は `SpanKind::Choice` の行で届き、`\q` と同じ道を通る。箱と普通のバルーンで範囲の選択肢を右クリックするテストは、後に着地する `range-choice-tag` のタスク 6.1 が 1 つずつ足す。

### 実機で確かめること

結果は `.kiro/specs/completed/link-context-copy/measurements.md` に書く（5.2）。マウスを使う走りは `tools/real-run.ps1` で包み、手順は `doc/testing.md` に従う。

| # | 時期 | 確かめること | 仮の答え | 違ったときに変える所 | 骨組みが変わるか |
|---|---|---|---|---|---|
| W1 | **最初のタスク** | 右クリックメニューを閉じる押下が、バルーン・箱・キャラクターに効くか（WinUI3・Win32） | 「閉じる押下」の表の仮の答え 2 つ | 同じ表の、答えに当たる行 | 変わらない。直す所は `win32.rs`・`reactor_show.rs`・`trigger.rs`・`mod.rs`（`MenuDesk`）と束縛の中に収まる。`balloon_pressed.rs` の門は答えに関わらず足す |
| W2 | 最初のタスク（小さい試しの関数） | 主スレッド（MTA）から Win32 の関数で書け、メモ帳へ貼れ、areka を終えた後も貼れるか | できる | `clipboard.rs` の中で、書き込みを専用の短命のスレッド（COM は STA）へ移す。前例は `runtime_guide.rs` の `open_guide`。失敗の記録はそのスレッドが残す | 変わらない。`write_clipboard` の口は残り、失敗の記録の場所だけが動く |
| W3 | メニューがつながった後 | バルーンの上で開いた位置・画面の端での収まり・バルーンより手前に出るか・閉じた後の前面の戻り（WinUI3・Win32） | 右クリックメニューと同じ | 位置と手前は `areka-reactor` の `menu.rs`。Win32 で前面が戻らないときは、開く前の前面の窓を控えて閉じた後に戻す | 変わらない。タスクバーの窓を持ち主にできないときだけ、メニュー専用の見えない窓を 1 枚足す |
| W4 | 仕上げ | 要件 5.2 の 3 つを、WinUI3 と Win32 で 1 回ずつ | 満たす | 見つけた所 | — |

**どの答えでも、層の分け方と部品の構成は変わらない。** W2 は、D7 の「主スレッドから書く」だけが変わる。

## 着地の順と確かめ直し

今のコードで使う形は次のとおり。押下の門は `areka_runtime::hold` に在る。`attach_release_handlers` は、メニューが知らせ `SeatWindowsChanged` を受けて呼ぶ。受け手の順は areka-input → areka-session → areka なので、本体の包みが後から上書きする。

| 相手 | 前提 | 違ったときの扱い |
|---|---|---|
| `range-choice-tag`（この spec の後に着地する） | 範囲は `SpanKind::Choice` の行で届く。同 spec の測り M4 の答えで `hit_choice_row` の順が変わっても、この spec は同じ関数を呼ぶので従う | 変える所は無い |
| `click-wait-tag`（どちらが先でもよい） | `OnPointerReleased` は 1 つの窓に 1 つなので、付けるのは本体の `on_balloon_release` だけにする | 下の 2 行 |
| 　同（相手が先） | `areka-input` の離しの受け手が在る | その受け手を `pub` にし、`on_balloon_release` の 2 番目で呼ぶ。相手の装着の行はそのままでも、後から付ける包みが上書きする。押下では、相手の `is_held` の判定を `note_press` の結果に替え、閉じていれば相手の控えを消してから戻る |
| 　同（この spec が先） | `on_balloon_release` が在る | 相手が、自分の受け手の呼び出しを包みに 1 行足す。押下では `note_press` の結果を使い、`is_held` を重ねて見ない |

`click-wait-tag` の受け手は左の離しだけ、この spec は右の離しだけを見るので、同じ離しを 2 つが使うことは無い。

実装の最初に確かめ直す物は次のとおり。

- `hold.rs`・`on_char_release`・`attach_release_handlers`・`MenuDesk` の場所と形。
- `on_balloon_pointer_pressed` と `press_with_point` の引数と順。
- `destination.rs` と、それを引くファイルの一覧（`areka-session/src/readme*`）。
- `ChoiceHitRow` の欄と `hit_choice_row` の順。
- この spec が `balloon-link-hover` より先に着地するという roadmap の並び。

## 文書

| 文書 | 直すこと |
|---|---|
| `doc/compat-architecture.md` §8 | 1 行足す（5.3）。areka 独自の拡張で ukadoc に無いこと、3 段の決め方、候補のある箱のリンクの上で始まった右クリックではマウスのイベントを送らず右クリックメニューも開かないこと、ほかの右クリックは変わらないこと（3.6）、既知の限り（リンクの上で右を押したまま areka の窓の外で離した後、別のアプリの上で押した右ボタンをキャラクターの上で離すと、右クリックメニューが 1 回出ない）。`destination.rs` を挙げる今の行のパスも直す |
| `book/src/usage-menu.md` | リンクの右クリックでコピーできること。「バルーンを右クリックしても、メニューは出ません」の文を直す（5.4）。版の印は `book/AUTHORING.md` 7 節のとおり、着地の時点の次の版で付ける |
| `.kiro/steering/structure.md` | `readme/` の説明から `destination.rs` を外し、`areka-runtime` の 2 ファイルを足す |
| `doc/ukadoc-coverage/ledger/sakura-script.toml` | 「根拠の場所」のパス 6 か所だけを直す。印と引受先は変えない |

これらは実装の時に直す。この設計の段では、`.kiro/specs/completed/link-context-copy/` の外を変えない。

## 実装の順

1. W1 と W2 を測り、`measurements.md` に書く。「閉じる押下」の表で、する行を決める。
2. `script_body` を公開し、`destination.rs` を移す。
3. `link_text.rs` と単体テスト。
4. `link_press.rs` と単体テスト。
5. 普通のバルーンの押下と、箱の押下（それぞれ別のファイルなので並べられる）。
6. `MenuPlan`・`MenuOrigin`・`fall_back` と、`clipboard.rs`（5 と並べられる）。
7. `link_menu.rs` と、本体の 2 つの包み。
8. 右クリックメニューの側の、閉じる押下の直し（1 の答えに従う。起きなければ行わない）。
9. 文書。
10. W3 と W4。

タスク分解の結果は、6 つのまとまりに 15 の小タスクである。

## Risks

| # | 危うい所 | 扱い |
|---|---|---|
| 1 | 右ボタンは捕捉されないので、リンクで押して areka の窓の外で離すと、離しが届かず控えが残る | 次の右の押下で消える。残っている間に、別のアプリの上で押した右ボタンをキャラクターの上で離したときだけ、右クリックメニューが 1 回出ない。捕捉を足すと wintf の入力の形が変わるので、直さない。互換の記録に書く |
| 2 | 閉じる押下の直後にもう 1 度押すと、OS は 2 打目をダブルクリックとして届ける。台詞の中断になりうる | 3.4 は「その押下」だけを決めている。2 打目は利用者の新しい操作として、今の規則に任せる |
| 3 | 箱のリンクの上で、右と中など 2 つのボタンが同じ刻みに押されると、`by_box` が両方の控えに付く | 今の左の選択でも同じ作りである。1 刻みに 2 つ押すことはまれなので、直さない |
| 4 | `PeekMessageW` が、メニューを閉じた押下でない左押下を取り除く | 呼ぶのは何も選ばれずに戻った直後の 1 か所だけで、その時にキューに在る分しか取らない |
| 5 | 台本の `\j[https://a/?x=1,2]` は、開く時と同じく最初のコンマで切れた綴りになる | 開く動きとそろっている。規則は `areka-P0-open-external-tags` の持ち物なので変えない |

## 討議で決めたこと（2026-12-30）

開発者が親セッションへ任せた承認により、7 件とも推奨案で決めた。

1. 閉じる押下: 場所とメニューの種類ごとに 20 回以上測る。バルーンの門は必ず足し、右クリックメニューのコードは起きたときだけ直す（D9・「閉じる押下」）。
2. 行き先の規則のファイルを `areka-runtime` へ移す。規則は変えない（D1）。
3. 40 字は書記素クラスタで数える（D10）。
4. 話し終えた後の矢印とリンクが重なる画素は、リンクとして扱わない（D6）。
5. Win32 のメニューとクリップボードの持ち主は、タスクバーのボタンの窓にする（D8）。
6. クリップボードを開けないときは、10 ms おきに最大 5 回試す。
7. コピーした文字列は記録に出さず、字数だけを残す。

`balloon-link-hover` への申し送り: 行き先は `areka_runtime::link_text::link_targets(kind, id, references)` を呼んで得る（1・2 段目・重なりを除いた順の一覧・無ければ空）。`destination.rs` は `areka-runtime/src/link_destination.rs` へ移っていて、`link_destinations` の `dead_code` の印も外れている。
