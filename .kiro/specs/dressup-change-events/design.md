# Design Document: dressup-change-events

## Overview

**Purpose**: 台本の `\![bind,…]` で着せ替えが変わったことを `OnDressupChanged` で、今の着せ替えの全部を `OnNotifyDressupInfo` で、ゴーストの SHIORI へ知らせる。あわせて、連れ立って着せる着せ替え（`bindgroup*.addid`）に対応する。

**Users**: 着替えへの返事を辞書に書くゴーストの作者と、今の着せ替えを知って返事を変える SHIORI の作者。着せ替えのメニューを作る開発者は、同じ道に `user` として載せる。

**Impact**: 台本が終わって何も流れていない時に、変化があれば知らせの組が送られる。起動の並びに [NOTIFY] が 1 件増える。`addid` の無いシェルでは、着せ替えの当て方と見た目は変わらない。

この文書の `kanade/`・`seriko/`・`runtime/`・`session/` は、それぞれ `crates/areka-kanade/src/`・`crates/areka-seriko/src/`・`crates/areka-runtime/src/`・`crates/areka-session/src/` を指す。行数は 2026-12-23 の作業木の値である。この文書を書いた環境（Linux）では、ビルド・テスト・SSP の測りを行っていない。

### Goals

- 1 本の台本の変化を、最後の `\![bind]` まで取りこぼさず、1 つの知らせの組にまとめる。
- `OnDressupChanged` と、その後の一覧が、同じ時点の同じ状態を表す。
- 切り替えを取りやめたときに、待っていた変化も一覧も失わない。
- 連れの着脱が、見た目・一覧・知らせで同じ値になる。
- SSP で測った値が仮の答えと違っても、直す所が表で分かる。

### Non-Goals

- 着せ替えのメニュー、着せ替えの保存（`dressup-state-save`）、着せ替えの状態を読むプロパティ。
- 並走の再生そのもの（`parallel-visual-script`）。
- メニューからの着せ替えを台本の途中で送る決まり（`popup-menu-shell-look` が M9 を測って決める）。
- `OnNotifySelfInfo`・`OnNotifyShellInfo`。

## Boundary Commitments

### This Spec Owns

- 知らせていない変化の控え（seriko の `ToldDress`）と、変わった項目の数え方。
- 着せ替えの一覧に要る欄（サムネイル・2 つのオプション）と、ふつうのシェルでの一覧の並び。
- 2 つのイベントの Reference・順・送る時機（kanade の `schedule/dressup.rs`・`schedule/events_dressup.rs`）。
- kanade が seriko から変化と一覧を引き取る口（`DressSource`）と、UI が kanade へ伝える合図（`DressupSignal`）。
- 利用者の操作による着せ替えの受け口（要件 7）。
- `addid` の読み・保持・連れの決まり（parsers の `ScopeBinds::addid`、seriko の `state_linked.rs`）。
- 並走の流れの中の `\![bind,…]` を知らせること。流れの終わりから合図を送る 1 行を含む。

### Out of Boundary

- `\![bind,…]` の読み方と、じかに着ている組への当て方（排他・`mustselect`）。今の記録の量。
- 合成シェルで一覧に載せる範囲とまとめ方（`composite-shell` の要件 9）。
- 返事の再生・置き換え・翻訳・故障の扱い。今の kanade の決まりをそのまま使う。
- シェルの切り替えの段取り。この spec は、始まり・差し替え・終わりで合図を送る行を足すだけである。

### Allowed Dependencies

- 依存の向きは今のまま。`areka-seriko` と `areka-kanade` は互いを知らず、`areka-runtime` が両方の型を写す。`Cargo.toml` は変えない。
- kanade の純粋な関数 `step` は、時計・スレッド・`DressSource` を呼ばない。呼ぶのは殻（`actor.rs`）だけである。
- `DressSource` の中で seriko の返事を待ってよいのは kanade のスレッドだけである。UI のスレッドと seriko のスレッドから呼ばない。

### Revalidation Triggers

- seriko のスレッドが kanade か UI の返事を待つようになる変更（今は待たない。待つと、引き取りと互いに待ち合って止まる）。
- `TalkDone` を受け口が落ちる前に送る変更（`areka-sakura/src/drive.rs` の `settle_after_tick`・`on_close`）。
- 並走の流れの置き場と終わり方の変更（`parallel-visual-script`）。終わりの合図を送る所が変わる。
- `composite-shell` の `Lenders`・`ScopeDress`・`dress_list` の形の変更。`worn_binds`（じかに着ている組）を、着ている組のつもりで読む変更。
- 起動の並びか `execute_batch` の決まりの変更。

## Architecture

### 今の作りで守ること

- 着せ替えの合図は、トークごとの `SerikoSink` の複製から seriko の受信箱へ、送った順に入る。トークの列と定常の列に分かれていても、受ける順は送った順である（`areka-actor/src/retained.rs`）。
- トークが終わると、受け口を落とした後に `TalkDone` を送る（`areka-sakura/src/drive.rs` の `settle_after_tick`・`on_close`）。したがって、**kanade が `TalkDone` を受けた時には、そのトークの着せ替えの合図は全部 seriko の受信箱に入っている**。ただし seriko が処理し終えたとは限らない。
- 台本を置き換えるときは、dispatcher が前のトークの終わりを待ってから次を起こす。
- kanade は 1 通の知らせを、SHIORI の往復を含めて最後まで処理してから次を受ける。その間に別の台本は始まらない。
- 「何も流れていない」を知るのは kanade だけである（`Phase::Steady { talk: None }`）。

### 選んだ形: 切れ目で引き取る

kanade は、何も流れていない切れ目に着くと、seriko の受信箱へ「知らせていない変化を渡せ」と頼み、返事を待つ。この依頼は、終わった台本の合図より必ず後ろに並ぶので、返事には最後の `\![bind]` まで入っている。待つ間に kanade は次の台本を始めないので、受けた値はそのまま送る時点の値になる。

| 案 | 中身 | 判断 |
|---|---|---|
| **引き取る（採用）** | seriko が控え、切れ目で kanade が 1 往復で受け取る | 割れない・追い越されない・送る時点の値になる、の 3 つが受信箱の順だけで決まる |
| 台本ごとに渡す（ギャップ分析の甲） | seriko が `TalkEnded` で 1 件にし、UI のフレームを通して kanade へ渡す | 採らない。`TalkDone` が先に着くと、kanade は届いていない分が在るかを知らない。続けて流れた 2 本のうち 1 本目の分だけが届いた時点で送り、組が 2 つに割れる。待っている間の `bind-noevent` の結果も、一覧に遅れて入る |
| UI を通して引き取る | 同じことを UI のフレーム経由で行う | 採らない。返るまでに次の台本が始まりうるので、受けた分を戻す手順が要る |

代わりに、kanade のスレッドは seriko が 1 件返すまで止まる。seriko は表示の指令を待たずに送るだけで（`runtime/adapter.rs` の `PresentBridge`）、kanade も UI も待たないので、互いに待ち合うことはない。seriko が止まっていれば、送信の失敗か返信端の切断として、すぐに返る。

```mermaid
graph LR
    Talk[talk thread] -->|bind cues| Seriko[seriko ToldDress]
    Menu[menu of a later spec] -->|user dress| Seriko
    Talk -->|TalkDone| Kanade[kanade step and dressup]
    UI[areka-runtime UI phases] -->|DressupSignal| Kanade
    Kanade -->|DressSource take| Seriko
    Seriko -->|changes and list| Kanade
    Kanade -->|events| Shiori[SHIORI]
```

### 決めたこと（ギャップ分析の D1〜D9）

| 番号 | 決定 | 理由 |
|---|---|---|
| D1 道 | kanade の設定に渡す関数 `DressSource` で直に引き取る | 上の表のとおり。関数は実行系を起こすたびに作るので、SHIORI だけの読み直しでも差し替えが要らない |
| D2 起動 | 起動の一括に行動 `DressList` を 1 件足す。相は足さない | 往復の失敗はその場で一括を打ち切って状態機械へ返すので、相を足す案と同じ終わり方になる |
| D3 送る時点の値 | 切れ目で引き取った値を、入力 `DressTaken` として `step` へ渡す | `step` は純粋なままになる |
| D4 列 | 1 件ずつ往復する。残りは状態に列として持つ | 途中の期限切れで残りを送らずに済む。1 つの一括に並べると、応答しない SHIORI へ最大 98 件を順に待つ |
| D5 ゴーストの読み直し | 着せ替えを戻した直後に、UI が `SendList` の合図を送る | 戻す合図は先に seriko の受信箱へ入っているので、一覧は必ず戻した後の値になる |
| D6 許す名前の表 | `events_allowed.rs` に 2 行。先に実装するなら同じ形で移す | `key-press-event` の設計に従う |
| D7 隠れた席 | `withholds_events`（`areka-interface` の `swap_board`）を通さない | この門は、画面の操作を隠れた席へ送らないためのもの。交代モードで門が持っている台本は、kanade から見れば「流れている」ので、組はその終わりまで待つ |
| D8 `OnTranslate` の Reference3 | 特別に扱わない | 項目の区切りも欄の区切りもバイト値 1 になるが、1 項目はいつも 6 欄なので、6 つずつ数えれば戻せる。SSP の形は未確認 |
| D9 名前と置き場 | 下の File Structure Plan のとおり | — |

### 連れの決まり（`addid`）

着せ替えの組を 3 つに分けて考える。保存するのは 1 つ目だけで、ほかの 2 つは定義から計算する。

| 組 | 中身 | 読む所 |
|---|---|---|
| じかに着ている組 `worn_binds`（今のまま） | 命令・`default,1`・利用者の操作で着た ID | 当て方（排他・`mustselect`）、読み直しの持ち越し |
| 着ている組 `dressed_binds`（新しい） | じかに着ている組と、そこから `addid` をたどって着く ID の全部 | 知らせの差、一覧の `1` と `0`、トグル形の反対 |
| 見た目の組 `current_binds`（中身が増える） | じかに着ている組と hover の組の両方から `addid` をたどって着く ID の全部 | 描画・ループ・`--dump-bind` |

「元が全部脱げるまで連れは脱げない」という正典の決まりは、数を数えなくても、この計算だけで満たされる。元が 1 つでも残っていれば、たどって着けるからである。互いに指し合う連れも、じかに着ている ID から始めてたどるので、元が無くなれば消える。

| 案 | 判断 |
|---|---|
| **計算で求める（採用）** | 持つ状態が増えない。読み直しでは、じかに着ている組だけを持ち越せば、新しい定義から決め直せる |
| 連れもじかに着ている組へ書き込む | 採らない。じかに着た物か、連れて来られた物かが消えるので、脱がせてよいかを決められない。どの元が連れて来たかの表が別に要る |

### Technology Stack

今ある Rust のクレートと `tracing` だけを使う。依存・束縛・版の変更はない。

## System Flows

### 台本の後の知らせの組

```mermaid
sequenceDiagram
    participant T as talk thread
    participant S as seriko
    participant K as kanade
    participant H as SHIORI
    T->>S: bind cues
    T->>K: TalkDone
    Note over K: Steady with no talk, nothing pending
    K->>S: take changes
    Note over S: all earlier cues are applied first
    S-->>K: changes and list
    loop all but the last change
        K->>H: OnDressupChanged NOTIFY
    end
    K->>H: OnDressupChanged GET
    H-->>K: script or 204
    K->>H: OnNotifyDressupInfo GET
    H-->>K: script or 204
```

変化が無ければ、引き取りの後に何も送らない。変化が 100 個以上なら、`OnNotifyDressupInfo` だけを送る。

### 届く順と割り込み

| 場面 | 結果 |
|---|---|
| `TalkDone` が、seriko の着せ替えの処理より先に着く | 引き取りの依頼が合図の後ろに並ぶので、全部入る |
| 台本が終わった同じ処理で、待ちの列の次の台本が始まる | 相に台本が居るので引き取らない。次の台本の終わりで、2 本分を 1 つの組にする |
| 切れ目に `OnBalloonClose` などの往復が在る | その返事まで済ませてから判断する。台詞が返れば、その終わりまで待つ |
| 毎秒の `OnSecondChange` が先に台詞を始める | 同じく待つ。台詞が返らなければ、返事の直後に引き取る |
| 最後の `OnDressupChanged` の返事の台本が、一覧を送る前に着せ替えを変える | その変化は次の組に入る。今の組の一覧は、組を作った時点の値のまま送る。変化は控えに残るので、必ず次の組に入る（要件 3.8） |
| 組を送っている間に、入力・`OnSecondChange`・終了の要求が来る | 組の往復は 1 通の処理の中で続けて行うので、割り込まない。終わってから処理する。1 件 50 ミリ秒の SHIORI なら、99 個の変化で約 5 秒待つ |
| 台本に `\![bind]` と `\![change,shell,…]` が在り、台本がすぐ終わる | `TalkDone` が `HoldBegan` より先に着くと、組は切り替えの前に送られる。待っている切り替えはまだ無いので、要件 3.7 に反しない |
| ゴーストの切り替えが始まり、利用者が取りやめた | 控えは残っている。定常に戻って何も流れていない時に引き取る |
| 終了が始まった | 今の kanade に、終了の握手から定常へ戻る道は無い（`schedule/close.rs`）。控えは、降ろし始める時に `DropDress` が捨てて記録する |
| 並走の流れが、台本の終わった後も続いている | 台本の組は待たずに送る。流れがその時までに変えた分も入る。残りは、流れの終わりの合図で送る |
| 並走の流れが、台本の途中で終わった | 合図で `due` が立つ。引き取るのは台本の終わり |
| 利用者が台本を中断した・別の台本に置き換わった | 終わり方を見分けない。どの台本も流れていなくなった時に引き取る |

### 着せ替えの一覧だけを送る時（[NOTIFY]）

| 場面 | きっかけ | 位置 |
|---|---|---|
| 起動・切り替え・呼び出し・ネットワーク更新の後の起動 | `boot.rs` の `on_prefetch_reply` | 既定位置の語の先読みの後、起動の根（根が無ければ `OnBoot`）の前 |
| SHIORI だけの読み直し | 同じ | 既定位置の語の後、`basewareversion` の前 |
| ゴーストの読み直し | 着せ替えを戻した直後の `SendList` | 定常に入った後。起動の一括では送らない |
| シェルの切り替え・読み直し | `finish_shell` の `SendList` | `OnShellChanged` の前 |
| 上の 2 つの `SendList` が、終了か切り替えの待ちの間に着いた | 旗 `list_due` | 切り替えを取りやめて定常に戻った時に 1 回。終了のときを含め、ゴーストが降りたら送らない |

SHIORI だけの読み直しでは、窓も seriko も残るので、起動の時点の値がそのまま今の値である。ゴーストの読み直しでは、起動の時点の値は戻す前の既定なので送らない。どちらも、送るのは 1 回だけになる。

### シェルの切り替えと SHIORI の読み直しを待つ間

シェルの切り替えは、台詞の切れ目を待つ・資産を作る・切れ目を待ち直す、の順に進む。切れ目の見張り（`State::talk_gap`）は結果が出ると消えるので、資産を作っている間は見張りが無い。見張りだけを見ると、その間に組を送ってしまう。同じすき間は、SHIORI だけの読み直し（`\![reload,shiori]`）が `OnDestroy`（Reference0＝`reload`）を送ってから `ChangeGhost` を送るまでにも在る。このため、どちらも UI が始まりと終わりを合図で伝える。

| 時 | 合図 | kanade |
|---|---|---|
| シェルの切り替え・読み直しを受理して、切れ目を頼む直前 | `HoldBegan` | 引き取りを止める |
| SHIORI の読み直しで、切れ目を頼む直前（`reload.rs` の `start_shiori`） | `HoldBegan` | 引き取りを止める |
| 新しいシェルに替わった（`finish_shell`） | `SendList` | 新しい一覧を [NOTIFY] で送る |
| シェルの切り替えの相が終わった（完了・中止・取りやめ・失敗のどれでも） | `HoldEnded` | 引き取りを再開する。何も流れていなければその場で引き取る |
| SHIORI の読み直しが、kanade を残したまま終わった（`poll_destroy` の `gap_cancelled`・`gap_left`・`gap_not_sent`、`start_switch` が受理されなかった、`on_switch_end` の `Cancelled`・`NotAccepted` と `overtaken`） | `HoldEnded` | 同じ |

- `HoldEnded` を送り忘れると、その kanade は知らせの組を二度と送らない。終わり方の全部をテストで確かめる。
- SHIORI の読み直しが受理されて kanade が降りるときは、`HoldEnded` は要らない。待っていた変化は、実際に降ろし始める時まで残り、`DropDress` が捨てて記録する。取りやめになれば、`HoldEnded` の後に送られる。
- アプリの終了の片付け（2 つのファイルの `discard_for_exit`）では送らない。送ると、強制終了の直前に組と返事の台本が始まりうる。

替わったシェルの分は、seriko が差し替えの依頼を受けた時に控えを捨てているので、再開しても古い変化は送られない。差し替えを頼む前に終わったなら、控えは残っていて、要件 3.7 のとおり送られる。

差し替えを頼んだ後に窓の置き換えが失敗した場合（`skin_switch_failed`・`stage = "attach"`）は、seriko の定義は新しいシェルに替わっている。控えは捨て、一覧は送らない（要件 3.6・5.7）。

## File Structure Plan

### 新しいファイル

```
crates/areka-parsers/src/package/
├── resolve_bind_addid.rs     # addid の値の読み（純粋）
└── resolve_bind_addid_tests.rs
crates/areka-seriko/src/
├── bind_list.rs              # 着せ替えの一覧の値（composite-shell と分け合う）
├── bind_list_tests.rs
├── state_told.rs             # 知らせていない変化の控え ToldDress（ScopeStates の子）
├── state_told_tests.rs
├── state_linked.rs           # 連れの計算 LinkTable と dressed_binds（ScopeStates の子）
├── state_linked_tests.rs
├── actor_dress.rs            # 引き取りと利用者の操作の腕、SerikoSink の口
└── actor_dress_tests.rs
crates/areka-kanade/src/
├── dress.rs                  # 境界の型: DressSource・DressReport・DressupSignal ほか
├── actor_dress.rs            # 殻: 引き取り・一覧の往復・捨てた記録
├── actor_dress_tests.rs
├── actor_talk_gap.rs         # actor.rs から移す hold_gap_reply・send_gap_reply
└── schedule/
    ├── dressup.rs            # 待つ・送る列・捨てる（純粋）
    ├── dressup_tests.rs
    ├── boot_dressup_tests.rs # 起動の並びの中の一覧
    ├── events_dressup.rs     # 2 つのイベントの Reference と綴り（純粋）
    ├── events_dressup_tests.rs
    └── events_allowed.rs     # key-press-event が先なら在る。後なら、この spec が同じ形で作る
crates/areka-runtime/src/
├── dress_source.rs           # seriko の型 → kanade の型、合図の送り口、利用者の操作の入口
└── dress_source_tests.rs
crates/areka/src/runtime_tests/
└── dressup_events_tests.rs   # 台本から SHIORI まで通すテスト
```

### 変えるファイル

| ファイル（今の行数） | 変えること |
|---|---|
| `areka-parsers/src/package/model.rs`（145） | `ScopeBinds` に `addid: BTreeMap<u32, Vec<u32>>` |
| `areka-parsers/src/package/resolve_bind.rs`（328） | `.addid` の接尾辞の腕 1 つ（中身は新しいファイル） |
| `seriko/bind.rs`（594） | `DefaultBinds` に連れの表 `links` と、連れまで入れた既定の組。トグル形の反対を `dressed_binds` で決める。`ScopeNames` にサムネイル（着せ替え ID ごと）、`BindResolver` にシェルのフォルダ（`in_dir`）を足す |
| `seriko/state_hover.rs`（138） | `recompute_visible`・`recompute_all_visible`・`hover_groups` に連れを足す |
| `seriko/table_hover.rs`（99） | 連れに当たる `bind` の animation が無いときの `warn!`（`check_links`） |
| `seriko/actor_bind.rs`（123） | 当てる前後で控えを呼び、連れの着脱を `debug!` に残す。合図から指令を読む部分と、当てて記録して出す部分を分け、後者を利用者の操作と共有する |
| `seriko/actor.rs`（791） | `SerikoMsg` に 2 種類と、その腕。シェルの差し替えで控えを捨てる行。`check_hover_keys` の 2 か所の隣で `check_links` を呼ぶ。`BIND_NOEVENT_COMMAND` の説明 |
| `seriko/state.rs`（919） | 控えの欄とモジュールの宣言。`current_binds` の控えの値を、連れまで入れた既定の組にする。`retain_scopes` で控えも同じスコープだけ残す |
| `seriko/lib.rs`（93） | 宣言と再公開 |
| `kanade/msg.rs`（740） | `KanadeMsg::Dressup`、`KanadeConfig::dress`（既定 `None`） |
| `kanade/schedule/types.rs`（481） | `Input` に 2 種類、`Action` に 3 種類、`State::dressup` |
| `kanade/schedule/mod.rs`（823） | モジュールの宣言、`route` の腕 2 つ、`step_with` の `before` と `settle` の 2 行 |
| `kanade/schedule/post_settle.rs`（199） | `is_round_trip` に `DressList` を足し、兄弟へ見せる |
| `kanade/schedule/boot.rs`（364） | `on_prefetch_reply` の 3 つの一括に `dressup::boot_list` の結果を挟む |
| `kanade/actor.rs`（988） | 行動 3 つの腕、`BatchResult` の欄、`Input` への写し。切れ目の返信の 2 関数（約 35 行）を `actor_talk_gap.rs` へ移してから足す（差し引きはほぼ同じで、1,000 行を超えない） |
| `runtime/spine.rs`（362） | 偽の SHIORI の `notify`（下のテストの直し）と、指定した GET に答える前に関数を 1 つ呼ぶ口（テスト 18） |
| `kanade/schedule/events.rs`（1,000） | 表を移して再公開し、頭の Reference の表に 2 行。1,000 行から減る。組み立ての関数は足さない |
| `kanade/lib.rs`（127） | `dress` の公開、`events` の公開面に 2 つ |
| `areka-ghost/src/runtime_gate.rs`（75）・`runtime.rs`（891） | `BootShell` に欄 `dress` を足し、`boot_wired` が `KanadeConfig` へ移す |
| `session/shell_memory.rs`（60）・`runtime_boot.rs`（238） | `BootShell` の新しい欄。`boot_runtime` が `sources.surface` から `DressSource` を作って入れる |
| `session/shell_balloon_switch.rs`（483） | シェルのとき、切れ目を頼む直前に `HoldBegan` |
| `session/reload.rs`（847） | `start_shiori` で `HoldBegan`。上の表の終わり方で `HoldEnded` |
| `runtime/frame/switch.rs`（937） | `finish_shell` の `reload_skin_applied` の前に `SendList`。`run_switch_phase` の終わりの腕に、シェルのとき `HoldEnded` |
| `runtime/frame/attach.rs`（577） | `replay` の後、控えが在ったとき（ゴーストの読み直し）だけ `SendList` |
| `runtime/shell_carry.rs`（441） | `emit_binds` の命令名を `BIND_NOEVENT_COMMAND` に替え、説明を合わせる |
| `runtime/assets.rs`（702） | `BindResolver` にシェルのフォルダを渡す |
| `areka-ghost/src/parallel.rs`（`parallel-visual-script` が作る） | 流れが置き場から外れた時に、kanade へ `DressTouched` を 1 回送る |

テストの直し:

- `KanadeConfig::dress` の既定が `None` なので、kanade と `areka-ghost` だけのテストは並びが変わらない。`BootShell` を直に作る `runtime_layer_root_tests.rs` の 2 か所は欄を足す。
- 窓の側から組むテストは、起動の並びに 1 件増える。偽の SHIORI（`runtime/spine.rs` の `notify`）は、今は台本に無いイベントで panic するので、`OnNotifyDressupInfo` には `Ok(())` で答えるように直す。`shiori-capability-notify` が `capability` に足す決まりと同じ場所である。
- 期待の並びは、`session/ghost_switch_test_support.rs` の `with_boot_default_positions` が、既定位置の語の後へ 1 件を足す。直に書いている `areka/src/runtime_tests/` の `spine_boot_smoke_tests.rs`（`boot_len`）と `spine_conformance_script.rs` は手で直す。
- `ScopeBinds` を全部の欄で組む 3 か所（`resolve_bind_tests.rs` の `NO_BINDS`、`seriko/bind_tests.rs`、`areka/src/runtime_tests/shell_carry_tests.rs`）のうち、`..default()` で済まない所に `addid` を足す。
- `execute_batch` を直に呼ぶ `kanade/actor_tests.rs` と `actor_stop_notify_tests.rs` は、引数が増えた分を直す。
- `kanade/schedule/events_tests.rs` の許す名前の写しに 2 語。`runtime/shell_carry_tests.rs` に命令名の確かめ。

文書（実装のとき）:

- `doc/ukadoc-coverage/ledger/shiori.toml` の `OnDressupChanged`・`OnNotifyDressupInfo` の 2 行、`doc/ukadoc-coverage/ledger/sakura-script.toml` の `\![bind,…]`・`\![bind-noevent,…]` の 2 行、`doc/ukadoc-coverage/ledger/assets.toml` の `addid` の 3 行（`char*`・`kero`・`sakura`。4277・4728・5550 行目）。
- `doc/ukadoc-coverage/briefing.md`・`briefing-shiori.md` ほか、`assets` の章の件数と名前の並び。`ukadoc-survey` の `report`・`report-summary`・`check` で作り直し、`cargo test -p ukadoc-survey --test consistency` を通す。件数は、着地した順に数え直す。
- `doc/compat-architecture.md` §8。着せ替えの行（`bind-noevent` は「記録の `name` の欄だけが違う」と書いている 515 行目）も直す。連れの決まり（M11〜M16）と、`bindgroup*.hover` の元の連れを見せる areka 独自の決めを足す。
- 網羅台帳の `owner` の登記は、実装を始めるときに行う。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces / Flows |
|---|---|---|---|
| 1.1, 1.2, 1.3 | 1 項目 1 回・最後だけ GET・Reference0〜3 | DressWait, DressEvents | `begin`・`changed` |
| 1.4 | `script`・`local` | DressEvents, ToldDress | `EventId::Static` は常に `local` |
| 1.5, 8.8 | 100 個以上で省いて記録 | DressWait | `begin` |
| 1.6 | 3 つの形 | DressPort | `apply_bind_directive` の前後で 1 度だけ控える |
| 2.1, 2.2, 2.3 | 前後の差だけを数える | ToldDress | 控えた組と今の組を一覧で比べる |
| 2.4 | 脱いだ項目が先 | DressWait, DressList | `begin` の並べ替え |
| 2.5 | 隠れていても数える | ToldDress | `dressed_binds` は画面に出ているかに依らない |
| 2.6 | `bind-noevent` の後をもう知らせた状態とする | ToldDress | `DressCause::Silent` |
| 2.7 | 一覧に載る項目だけ | ToldDress, DressList | 引き取る時の一覧で比べる |
| 3.1, 3.2, 3.5 | 流れていない時に 1 つの組 | DressWait | 引き取る条件 |
| 3.3 | 最後の `\![bind]` を含める | DressPort | 受信箱の順 |
| 3.4 | GET の返事の後に一覧 | DressWait | 送る列 |
| 3.6 | 実際に降ろす時・替わった時に捨てる | DressWait, DressShell, DressPort | `DropDress`・差し替えの腕 |
| 3.7 | 終了・切り替えを待つ間は送らず、取りやめたら送る | DressWait, SwitchSignals | 引き取る条件・`HoldBegan`・`HoldEnded` |
| 3.8 | 組を作った後の変化は次の組 | DressWait, ToldDress | 控えは引き取りで空になり、その後の変化で始まり直す |
| 3.9, 3.10 | 並走の流れの変化 | ParallelSignal, DressWait | `DressTouched` |
| 4.1, 4.2, 4.7 | 1 項目 1 Reference・6 欄・空の一覧 | DressEvents | `info` |
| 4.3, 4.6 | 並び・名前の無い定義・同名 | DressList | `dress_list` |
| 4.4 | オプションの綴り | DressList, DressEvents | `must_select`・`multiple` |
| 4.5 | サムネイルの道 | DressList, DressBridge | `in_dir`・`skin_ref_path` |
| 4.8 | 送る時点の値 | DressPort | 切れ目で引き取る |
| 4.9 | 合成シェル | DressList | `composite-shell` の `dress_list` |
| 5.1, 5.2 | 組の最後の GET・変化が無ければ送らない | DressWait | `begin` |
| 5.3, 5.6, 5.8 | 起動で 1 回・`OnDressupChanged` は送らない・ほかの順を変えない | BootList | 一覧だけを送る時 |
| 5.4 | 読み直しで 1 回・戻した後の値 | BootList, RestoreSignal | 同上 |
| 5.5, 5.7 | シェルの成功で送り、失敗で送らない | SwitchSignals | `SendList` は `finish_shell` だけ |
| 5.9 | シェルを読めていない起動 | BootList | `config.dress` が無い |
| 5.10 | 待ちの間に着いた一覧を覚えておく | DressWait | `list_due` |
| 6.1 | `bind-noevent` は送らない | ToldDress | `Silent` |
| 6.2, 6.5 | 読み直しで戻す着せ替え | RestoreSignal | 命令名の置き換え。当て方は同じ |
| 6.3 | 既定に戻ったことを知らせない | DressPort | 差し替えで控えを捨てる |
| 6.4 | hover を含めない | ToldDress | `dressed_binds` は hover を含まない |
| 7.1, 7.2 | 利用者の操作の受け口 | DressPort, DressBridge, DressWait | `change_by_user`・`DressBy` |
| 7.3 | メニューを増やさない | — | 触らない |
| 8.1, 8.2, 8.3, 8.4, 8.5 | 返事の扱い・置き換え・204・NOTIFY・繰り返し | DressWait | 今の `steady::on_reply` を通す |
| 8.6 | エラー応答なら続け、通信の失敗は今のとおり | DressWait, DressShell | 1 件ずつの往復 |
| 8.7 | 送れなかった記録 | DressWait, DressShell | Error Handling の表 |
| 8.9, 8.10 | 送出の記録・2.x | DressEvents | 今の `round_trip_raw` と `shiori2.rs` を通す |
| 9.1, 9.2, 9.3, 9.4, 9.5 | SSP の測り | — | 仮の答えと直す所・最初のタスク |
| 10.1, 10.2, 10.3, 10.4, 10.7 | テスト | — | Testing Strategy |
| 10.5, 10.6 | 台帳と §8 | — | 文書の一覧 |
| 11.1, 11.2 | `addid` の読み | LinkParse | `read_addid` |
| 11.3, 11.4, 11.5 | 元が在る間だけ着る・じかに着た物は残る・連れの連れ | LinkTable | `dressed_binds` |
| 11.6 | 排他と `mustselect` を当てない | LinkTable | 当て方は `worn_binds` だけを変える |
| 11.7 | トグルは着ている組で決める | LinkTable | `apply_bind_directive` |
| 11.8, 11.11 | 知らせと一覧に含める・名前の無い連れは載せない | ToldDress, DressList | `dressed_binds` の差 |
| 11.9 | 既定の元の連れ | LinkTable | 連れまで入れた既定の組 |
| 11.10 | hover の元の連れ | LinkTable | `recompute_visible` |
| 11.12 | animation の無い連れ | LinkTable | `check_links` |
| 11.13 | 持ち越すのはじかの分だけ | RestoreSignal | `shell_carry` は `worn_binds` の写しを読む（今のまま） |
| 11.14, 11.15 | 記録・`addid` の無いシェルは変えない | DressPort, LinkTable | 表が空なら計算しない |

## Components and Interfaces

| Component | 層 | 役割 | 要件 | 主な依存 |
|---|---|---|---|---|
| LinkParse（`resolve_bind_addid.rs`） | parsers・純粋 | `addid` の値の読み | 11.1, 11.2 | なし |
| LinkTable（`state_linked.rs`・`bind.rs`） | seriko・純粋 | 連れの計算 | 11.3〜11.7, 11.9, 11.10, 11.12, 11.15 | LinkParse（P0） |
| ToldDress（`state_told.rs`） | seriko・純粋 | 知らせていない変化の控え | 2.1〜2.3, 2.5〜2.7, 3.8, 6.1, 6.4, 11.8 | LinkTable（P0） |
| DressList（`bind_list.rs`） | seriko・純粋 | 一覧の値と並び | 4.3〜4.6, 4.9 | `BindResolver`（P0） |
| DressPort（`actor_dress.rs`・`actor_bind.rs`） | seriko | 引き取りと利用者の操作の口 | 1.6, 3.3, 3.6, 4.8, 6.3, 7.1 | ToldDress・DressList（P0） |
| DressBridge（`dress_source.rs`） | runtime | 型の写しと、合図・操作の送り口 | 4.5, 7.1, 7.2 | DressPort・`areka_kanade::dress`（P0） |
| DressEvents（`events_dressup.rs`） | kanade・純粋 | Reference と綴り | 1.2〜1.4, 4.1, 4.2, 4.4, 4.7 | なし |
| DressWait（`schedule/dressup.rs`） | kanade・純粋 | 待つ・列を作る・送る・捨てる | 1.1, 1.2, 1.5, 2.4, 3.1〜3.10, 5.1, 5.2, 5.10, 7.2, 8.1〜8.8 | DressEvents（P0） |
| DressShell（`actor_dress.rs`） | kanade・殻 | 引き取りと一覧の往復 | 3.6, 5.3〜5.5, 8.6, 8.7 | `DressSource`（P0） |
| BootList（`boot.rs`） | kanade・純粋 | 起動の並びへ挟む | 5.3, 5.4, 5.6, 5.8, 5.9 | DressWait（P0） |
| SwitchSignals（`switch.rs`・`shell_balloon_switch.rs`・`reload.rs`） | runtime・session | シェルの切り替えと SHIORI の読み直しの合図 | 3.7, 5.5, 5.7 | DressBridge（P0） |
| ParallelSignal（`areka-ghost` の `parallel.rs`） | ghost | 並走の流れの終わりの合図 | 3.9, 3.10 | `parallel-visual-script`（P0） |
| RestoreSignal（`attach.rs`・`shell_carry.rs`） | runtime | 静かに戻し、終わったら合図 | 5.4, 6.2, 6.5, 11.13 | DressBridge（P0） |

### areka-parsers

#### LinkParse（`resolve_bind_addid.rs`）

```rust
/// `bindgroup<group>.addid` の値を読む。読めない欄は `warn!` を残して飛ばし、重なりは 1 つにする。
pub(super) fn read_addid(key: &str, line: usize, group: u32, value: &str) -> Vec<u32>;
```

- 綴りの 3 つは、今の `split_scope`（`sakura.`＝0・`kero.`＝1・`charN.`＝N）がそのまま分ける。`char0.`・`char1.` の扱いも、ほかの `bindgroup` のキーと同じになる。
- 欄は前後の空白を除いてから、今の `decimal_u32` で読む。空の欄・番号でない語・自分自身の番号は、`warn!(event = "bindgroup_addid_skipped", key, line, value, reason)` を欄ごとに残す。
- 同じキーが 2 行在れば、後の行が勝つ（`descript.txt` の今の決まり）。
- 読めた欄が 1 つも無い組は、表に載せない。

### seriko

#### LinkTable（`state_linked.rs`・`bind.rs`）

```rust
/// スコープ 1 つの連れの表。元の ID → たどって着く ID の全部（昇順・元の ID は含まない）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct LinkTable(BTreeMap<u32, Vec<u32>>);

impl LinkTable {
    /// 定義の `addid` から、連れの連れまでたどった表を作る。
    pub(crate) fn build(addid: &BTreeMap<u32, Vec<u32>>) -> Self;
    /// `ids` に連れを足した組。
    pub(crate) fn close(&self, ids: impl Iterator<Item = u32>) -> BindSet;
}
impl ScopeStates {
    /// `scope` の着ている組（じかに着ている組と、その連れ）。
    pub(crate) fn dressed_binds(&self, scope: &ActorKey) -> Cow<'_, BindSet>;
}
```

- 表は、シェルの定義を読んだ時（`DefaultBinds::from_groups`）に 1 回だけ作る。元ごとに訪ねた印を付けてたどるので、指し合っていても終わる。`DefaultBinds` は `default,1` の組に連れを足した組も持ち、一度も着せ替えていないスコープはそれを返す。
- `DefaultBinds::for_scope` は、連れを入れない生の既定のままにする。読み直しの持ち越し（`shell_carry::decide_binds`）が、台本で着た分との差の基準に使うからである。連れまで入れると、連れを台本で脱いだ物と取り違える。連れまで入れた組は別の関数 `dressed_for_scope` で返し、`for_scope` の説明にもこの違いを書く。
- スコープの表が空なら、`dressed_binds` は `worn_binds` をそのまま借りて返す。`addid` の無いシェルでは、計算も割り当ても増えない。
- `recompute_visible` は、じかに着ている組と hover の組を合わせて `close` に通し、じかの組（一度も着せ替えていなければ連れまで入れた既定の組）と違うときだけ `visible` に置く。乗っていないスコープでも、着せ替えるたびに通す。`recompute_all_visible` は、乗っているスコープに加えて、着せ替えたスコープも回す。
- `ScopeStates::hover_groups` は、hover の組の連れも返す。これで `looper_hover.rs` が離れた時に返す番号にも連れが入る。
- 描画・ループ・`--dump-bind` は `current_binds` を読むので、手を入れない。連れが見えた時に animation が始まる決まりも、`looper_bind.rs` が `current_binds` の前後を比べる今の形のまま効く。
- 当て方 `apply_named_bind` は変えない。排他と `mustselect` は、じかに着ている組だけを見て、それだけを変える。連れとしてだけ着ている項目へ `1` を送ると、じかに着ている物になる。姿は変わらず知らせないが、排他のカテゴリなら、じかに着ていた別のパーツは今の決まりどおり脱げる。
- `apply_bind_directive` の「今の反対」は、`dressed_binds` で決める。
- 連れの番号に当たる `bind` の animation が無いことは、`check_hover_keys` と同じ照合（`has_bind_animation`）で調べ、`warn!(event = "addid_without_bind_animation", scope, group, linked)` を 1 回残す。
- 命令 1 つの前後で、連れの着脱が変わったら `debug!(event = "bind_linked", scope, on, off)` を 1 件残す。`on`・`off` は、じかに着ている組の変化に入らない番号である。表が空のスコープでは調べない。

#### ToldDress（`state_told.rs`）

```rust
/// 着せ替えを変えたもの。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DressCause { Script, User, Silent }
/// 知らせる変化を起こしたもの（Reference4 の元）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DressBy { Script, User }

/// 知らせていない変化の控え。ScopeStates が 1 つ持つ。
#[derive(Default)]
pub(super) struct ToldDress {
    /// スコープごとの、最後に知らせた組。変化を控え始めたスコープだけが在る。
    sets: BTreeMap<ActorKey, BindSet>,
    /// 最後に利用者が変えた着せ替え ID。
    by_user: BTreeSet<(ActorKey, u32)>,
}

impl ScopeStates {
    /// 1 つの指令を当てる前と後に呼ぶ。`before` は前の呼び出しの返り値。
    pub(crate) fn dress_begins(&mut self, scope: &ActorKey, cause: DressCause) -> Option<BindSet>;
    pub(crate) fn dress_ended(&mut self, scope: &ActorKey, cause: DressCause, before: Option<BindSet>);
    /// 控えを取り出して空にし、一覧の順の変化を返す。
    pub(crate) fn take_told(&mut self, resolver: &BindResolver) -> Vec<DressChange>;
}
```

| 出来事 | 控え |
|---|---|
| `Script`・`User` で当てる前 | そのスコープの控えが無ければ、今の `dressed_binds` を写す。在れば触らない |
| `User` で当てた後 | 前後で違う ID を `by_user` に足す |
| `Script` で当てた後 | `by_user` が空でなければ、前後で違う ID を外す（同じ項目は最後に変えたものが勝つ） |
| `Silent` で当てた後 | そのスコープの控えが在れば、前後で違う ID だけを、控えの側でも当てた後の状態に合わせる |
| 引き取り | 控えの組と今の組のそれぞれで一覧を作り、着ているかが違う項目を返す。控えを空にする |

- 比べる組は、連れまで入れた着ている組である。`Silent` の「前後で違う ID」も同じ組で数えるので、静かに着せた元の連れも知らせない。ほかの元が既に連れていた物は、前後で違わないので、控えは動かない。
- 静かな元と台本の元が同じ連れを持つと、連れを先に着せた方で決まる（決め A5）。1 本の台本で、`\![bind,…]` で X を着せ、`\![bind-noevent,…]` で Y を着せ、`\![bind,…]` で X を脱がせる。X と Y がどちらも C を連れていれば、C だけが「着た」と届く。控えは「C を着ていない」のままで、Y を着せても C は前後で違わないからである。Y を先に着せれば、控えの側でも C を着た状態になり、C は届かない。避けるには、項目ごとに「どの元のために着ているか」を控える必要があるので、受け入れる。値はテスト 22 で固定する。
- 引き取りの後に着せ替えれば、控えはその時の組から始まり直す。最後の `OnDressupChanged` の返事の台本による変化は、これで次の組に必ず入る。
- 控えるのは組の写しだけなので、途中の付け外しは自然に消える（要件 2.3）。1 本の台本に `\![bind]` が何十回あっても、写すのはスコープごとに 1 回である。
- 比べるのは引き取る時の一覧の名前なので、合成シェルで借り口ごとに ID が違っても、項目は 1 つに数えられる。
- 前後が要らない場面（`Script` で `by_user` が空、`Silent` で控えが無い）は `None` を返し、写しを作らない。
- 読めなかった指令（`Malformed`）は、控えを始める前に戻る。
- `retain_scopes` は、残さないスコープの控えも捨てる。

#### DressList（`bind_list.rs`）

```rust
/// 着せ替えの項目 1 つ。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DressItem {
    pub category: String,
    pub part: String,
    pub policy: BindChoicePolicy,
    pub must_select: bool,
    pub multiple: bool,
    pub thumbnail: Option<PathBuf>,
    /// 着ているかの値を取った着せ替え ID。
    pub id: u32,
    pub worn: bool,
}
/// 今の着せ替えの一覧（スコープ 1 つ）。
pub fn dress_list(resolver: &BindResolver, states: &ScopeStates, scope: &ActorKey) -> Vec<DressItem>;
/// 着ている組だけを差し替えた一覧。
pub(crate) fn dress_list_with(
    resolver: &BindResolver, states: &ScopeStates, scope: &ActorKey, worn: &BindSet,
) -> Vec<DressItem>;
```

- `worn` は `dressed_binds` で決める。連れとしてだけ着ている項目も `1` になる。
- 並びは `written` の順。同じカテゴリ名とパーツ名は、最初に書かれた位置に 1 つだけ載せる。ID・サムネイルは、`BindResolver::resolve` が返す定義のものを使う（`category_parts_in_order` と同じ位置の決まり）。
- 全部のスコープを回す順は番号の小さい順で、名前表を持つスコープだけを見る。窓がまだ無いスコープも載る。
- `policy`・`dress_list` の署名・並びは `composite-shell` の設計のもの。足すのは `must_select`・`multiple`・`thumbnail`・`id` の 4 欄と `dress_list_with` である。
- サムネイルは、シェルのフォルダ（`BindResolver::in_dir`）につないだ道にする。フォルダを渡されていなければ、名前だけの相対の道になる。本番は `assets.rs` が必ず渡す。

#### DressPort（`actor_dress.rs`・`actor_bind.rs`）

```rust
pub struct DressChange { pub scope: u32, pub category: String, pub part: String, pub on: bool, pub by: DressBy }
pub enum DressAsk { Changes, List, FreshList }
pub struct TakenDress { pub changes: Vec<DressChange>, pub list: Vec<(u32, DressItem)> }

impl SerikoSink {
    /// 受信箱に先に入った合図を全部当てた後の変化と一覧を受け取る。seriko が止まっていれば `None`。
    pub fn take_dress(&self, ask: DressAsk) -> Option<TakenDress>;
    /// 利用者の操作で 1 つ着せ替える。`on` が `None` なら今の反対。受信端が無ければ `false`。
    pub fn send_user_dress(
        &self, scope: ActorKey, category: String, part: String, on: Option<bool>, at: TimePoint,
    ) -> bool;
}
```

- `take_dress` は `SerikoMsg::TakeDress` を定常の列へ積み、返事を待つ。返信端は `Debug` を持たないので、`Debug` を手で書いた 1 欄の包みに入れて載せる。

| 頼み方 | 返す物 | 控え | 使う所 |
|---|---|---|---|
| `Changes` | 変化と一覧。変化が無ければ、一覧も空のまま返す（台本が終わるたびに一覧を組まないため） | 空にする | 知らせの組・捨てる時 |
| `List` | 一覧だけ | 触らない。待っている変化は、後の組で送る | `SendList` |
| `FreshList` | 一覧と、残っていた変化 | 空にする。新しい SHIORI は、前の SHIORI に知らせていない変化を知らなくてよい | 起動の一覧 |

- `on_bind` は、命令の名前から `Script` か `Silent` を選ぶ。`send_user_dress` は `BindDirective` を直に組み、`User` で同じ当て方を通す。排他・`mustselect` の決まりと記録も同じになる。
- シェルの差し替えの腕は、先頭の `forget_unkept` より前（`bind_resolver` を入れ替える前でもある）に `take_told` を呼び、1 つ以上在れば数を記録する。

### areka-runtime

#### DressBridge（`dress_source.rs`）

```rust
/// seriko の送り手から、kanade の設定に入れる引き取りの関数を作る。
pub fn dress_source(sink: SerikoSink) -> areka_kanade::dress::DressSource;
/// 席の kanade へ合図を送る。送れなければ `warn!(dressup_signal_not_sent)`。
pub fn send_dressup_signal(world: &World, seat: GhostSeatId, signal: DressupSignal);
/// 利用者の操作で着せ替える入口。seriko へ送ってから `DressTouched` を kanade へ送る。
pub fn change_by_user(
    world: &World, seat: GhostSeatId, scope: u32, category: &str, part: &str, on: Option<bool>,
) -> bool;
```

- サムネイルは `skin_switch::skin_ref_path` で絶対の道の文字列にする（`OnShellChanged` の Reference と同じ綴り）。
- `change_by_user` は、先に seriko、後に kanade へ送る。kanade が合図を受けて引き取る時には、操作が受信箱に入っている。出来事の時刻はフレームの時刻で、時刻が無ければ `error!` を残して何も送らない。この spec に呼び手は無い。要件 7 の受け口であり、テストだけが呼ぶ。
- `dress_source` が持つ `SerikoSink` は kanade のスレッドと共に落ちる。降ろす順は「kanade を join してから seriko を join」（`session/seat_reaper.rs`）なので、seriko の停止を妨げない。

### kanade

#### 境界の型（`dress.rs`）

```rust
pub enum DressBy { Script, User }
pub struct DressChange { pub scope: u32, pub category: String, pub part: String, pub on: bool, pub by: DressBy }
pub struct DressEntry {
    pub scope: u32, pub category: String, pub part: String,
    pub must_select: bool, pub multiple: bool, pub worn: bool,
    /// 絶対の道。書かれていなければ `None`。
    pub thumbnail: Option<String>,
}
#[derive(Default)]
pub struct DressReport { pub changes: Vec<DressChange>, pub list: Vec<DressEntry> }
pub enum DressAsk { Changes, List, FreshList }
/// 殻が kanade のスレッドで同期に呼ぶ。相手が止まっていれば `None`。
pub type DressSource = Box<dyn Fn(DressAsk) -> Option<DressReport> + Send>;
/// kanade への合図。`DressTouched` は、台本のほかの物（利用者の操作・並走の流れの終わり）が着せ替えたかもしれないこと。
pub enum DressupSignal { HoldBegan, HoldEnded, SendList, DressTouched }
```

seriko の同じ形の型とは別に持つ。2 つのクレートの間に依存を足さないためである。

#### DressEvents（`schedule/events_dressup.rs`）

```rust
pub const DRESSUP_CHANGED: &str = "OnDressupChanged";
pub const DRESSUP_INFO: &str = "OnNotifyDressupInfo";
/// `OnDressupChanged` の Reference0〜4。
pub fn changed_references(change: &DressChange) -> Vec<String>;
/// `OnNotifyDressupInfo` の Reference（項目 1 つに 1 つ・無ければ空の列）。
pub fn info_references(list: &[DressEntry]) -> Vec<String>;
```

`info_references` の 1 要素は、スコープの番号・カテゴリ名・パーツ名・オプション・`1` か `0`・サムネイルの 6 つを `\u{1}` でつなぐ。オプションは `mustselect`・`multiple` をこの順にカンマでつなぐ。要求そのものは今の `events::raise` で組む。

#### DressWait（`schedule/dressup.rs`）

```rust
/// State::dressup。
#[derive(Default)]
pub(crate) struct DressupState {
    /// 引き取る理由が在る（最後の引き取りの後に、台本が流れたか `DressTouched` を受けた）。
    due: bool,
    /// シェルの切り替え・読み直しか、SHIORI の読み直しの最中。
    held: bool,
    /// 一覧だけを送る頼みが残っている。
    list_due: bool,
    /// 組の残り（イベントの名前・Reference・GET か NOTIFY か）。
    sending: VecDeque<DressCall>,
}
pub(super) fn before(state: &State) -> Before;
pub(super) fn settle(state: &mut State, before: Before, actions: &mut Vec<Action>, config: &KanadeConfig);
pub(super) fn on_signal(state: State, signal: DressupSignal, config: &KanadeConfig) -> (State, Vec<Action>);
pub(super) fn on_taken(state: State, report: Option<DressReport>) -> (State, Vec<Action>);
pub(super) fn boot_list(config: &KanadeConfig) -> Option<Action>;
```

**出口の規則 `settle`** は、`step_with` の `post_settle` の後、`translate::note_last_round_trip` の前に 1 回だけ通す。後ろに置くと、送る GET が翻訳の元のイベントに控えられない。次の順に見る。

1. 今の相に台本が在れば `due` を立てる。
2. `config.dress` が無ければ終わる。
3. この一歩で `Unloading` か `Stopped` に入ったら、`sending` と `list_due` を空にし（残っていれば記録）、`due` なら `Action::DropDress` を一括の先頭へ足して `due` を下ろす。もう入っていれば何もしない。
4. 一括に往復が在れば終わる（その返事の後にもう一度通る）。
5. `sending` に残りが在れば、先頭の 1 件を足して終わる。
6. `list_due` で、`change::drop_reason` が `None` なら、`list_due` を下ろして `Action::DressList { fresh: false }` を足して終わる。
7. `due` で、下の条件を全部満たせば、`due` を下ろして `Action::TakeDress` を足す。

終了と切り替えが始まっただけでは、何も捨てない。始まってから降りるまでの相（`ClosePending`・`ChangePending` など）では 6 と 7 の条件を満たさないので、`due` も `list_due` も残る。ゴーストの切り替えを取りやめて `Steady` へ戻った一歩（`change.rs` の `cancel_by_user_break`）で 6 と 7 をもう一度見るので、別のきっかけは要らない。終了には戻る道が無いので、残った分は 3 で必ず捨てる。終了の要求で取りやめになった切り替え（`yield_to_close`）も、終了へ進むので同じである。

引き取る条件: `Phase::Steady { talk: None }`・`pending_close` なし・`pending_change` なし・`talk_gap` なし・`held` でない。待ちの列は、`post_settle` が先に始めているので空である。

**`on_taken`** は、`None` なら `warn!` を残して終わる。変化が空なら何もしない。それ以外は `sending` を次のとおり作る。送り始めるのは、同じ `step` の出口の規則である。

1. 変化が 100 個未満なら、脱いだ項目を先にする並べ替え（同じ側の中の順は保つ）をし、最後だけ GET、ほかは NOTIFY で並べる。100 個以上なら並べずに記録する。
2. 最後に `OnNotifyDressupInfo` の GET を足す。

`Status` は、列に入れた時ではなく、1 件を送る時の `state.snapshot()` から作る。最後の `OnDressupChanged` の返事で台本が始まっていれば、一覧の要求には `talking` が載る。

**`on_signal`**: `HoldBegan` と `HoldEnded` は旗を替える。`DressTouched` は `due` を立てる。`SendList` は `list_due` を立てるだけで、送るのは同じ `step` の出口の規則である。ふだんは、その合図の処理の中で送られる。`Unloading` か `Stopped` に着いた合図と、`config.dress` が無いときの `SendList` は、記録して捨てる。

**`boot_list`**: `config.dress` が無ければ、理由を記録して `None`（要件 5.9）。由来が `Reloaded { Ghost }` なら `None`。それ以外は `Action::DressList { fresh: true }`。

#### DressShell（`kanade/actor_dress.rs` と `execute_batch` の腕）

| 行動 | 殻がすること | 状態機械へ戻すもの |
|---|---|---|
| `TakeDress` | `DressSource(Changes)` を呼ぶ | `Input::DressTaken` |
| `DressList { fresh }` | `DressSource` を `fresh` なら `FreshList`、でなければ `List` で呼び、`OnNotifyDressupInfo` の NOTIFY を 1 往復する。`None` なら送らずに記録。`FreshList` に変化が残っていれば数を記録して捨てる | その往復の結果 |
| `DropDress { reason }` | `DressSource(Changes)` を呼び、変化が 1 つ以上在れば数と理由を記録する | なし |

- `DressList` の往復が `Failed` なら、一括の残りを実行せずに戻す。起動の途中なら、状態機械は今の起動の失敗と同じに `Unloading{Fault}` へ進む。エラー応答は `round_trip_folding` が `Notified` に直すので、起動は続く。
- `DressList` は `is_round_trip` に足す。`TakeDress` と同じ一括に並ばないので、結果が 2 つになることはない。
- `TakeDress` は往復に数えない。`RaiseEvent` などの返信の材料（最初の往復の結果）には影響しない。
- 引き取りは送出の順を変えない。`DropDress` は降ろす往復より前に済む。

### areka-ghost

#### ParallelSignal（並走の流れの終わり）

`parallel-visual-script` の設計は `doc/ideas/novel-redesign-2026-11-20/02-parallel.md` に在り、まだ `main` にコードが無い。そこでは、流れ（`ParallelFlow`）は置き場 `ParallelSet`（`areka-ghost/src/parallel.rs`）が持ち、トークのスレッドか dispatcher が進める。kanade は流れの終わりを知らない。seriko の受け口には「並走から」の印の付いた複製が渡るが、合図は同じ受信箱へ入るので、控え（`ToldDress`）は並走の `\![bind]` もそのまま拾う。足りないのは、kanade が引き取るきっかけだけである。

- 流れが置き場から外れた時（配り終えた・止められた）に、その流れの受け口を落とした後で、kanade へ `DressupSignal::DressTouched` を 1 回送る。何本かが同時に外れたら 1 回でよい。
- kanade は `due` を立てる。何も流れていなければその処理の中で引き取り、流れていれば台本の終わりで引き取る。
- 並走の流れが続いていることは、引き取る条件に入れない。終わりの無い流れが在ると、台本の組がいつまでも送られないからである。1 本の流れの変化が 2 つの組に分かれることは受け入れる（要件 3.10）。
- 流れを外したのがトークのスレッドなら、`Done` と同じ dispatcher の受信箱へ 1 通を入れ、dispatcher が kanade へ渡す。トークのスレッドは kanade の送り口を持たないからである。dispatcher が外したなら、直に送る。
- dispatcher の `Close` で置き場を空にする時は、kanade はもう止まっている（`areka-ghost/src/runtime.rs` は kanade を join してから `Close` を送る）。送れなくても `debug!` を残すだけにする。`TalkDone` の転送と同じ扱いである。
- 流れの中に `\![bind]` が在ったかは調べない。無ければ、引き取りの往復が 1 回増えるだけで、何も送らない。
- 向こうの決まり「並走の流れは、SHIORI へ始まりも終わりも知らせない」とは重ならない。ここで送るのは kanade への合図で、SHIORI へ届くのは着せ替えが変わったことだけである。

**実装を始めるとき**: `main` に入った形で、流れが外れる所が 1 か所か、そこから kanade の送り口（dispatcher は既に持つ）へ届くかを確かめ、上の行を置く所を決める。直しの一覧 `93-corrections.md`（同じフォルダ）は、「配り終えた」の知らせを並走の流れにも出すとしている。その知らせが止められた流れにも出るなら、合図はそこに乗せる。出ないなら、流れを外す所に置く。`parallel-visual-script` がまだ入っていなければ、この節の作業を外し、どちらが受け持つかを開発者に報告して決める。

## Data Models

ファイルに保存する値は無い。連れの表は `DefaultBinds` の一部で、シェルの定義と一緒に入れ替わる。控え（`ToldDress`）は seriko のスレッドだけが、送る列（`DressupState`）は kanade のスレッドだけが持つ。

**`OnDressupChanged` の Reference**: 0＝スコープの番号、1＝パーツ名、2＝`1`／`0`、3＝カテゴリ名、4＝`script`／`user`。

**`OnNotifyDressupInfo` の Reference**（`␁` はバイト値 1）:

```
0␁ボール␁男の子␁mustselect␁1␁C:\…\shell\master\ball.png
0␁ボール␁妹␁mustselect␁0␁
```

## 同じウェーブの設計との合わせ方

どれも設計とタスクが `main` に入っている。実装の順は決まっていないので、両方の場合を決めておく。

| spec | 向こうが先に着地 | この spec が先に着地 |
|---|---|---|
| `composite-shell` | `bind_list.rs` の `DressItem` に 4 欄を足し、`dress_list` の中身を、着ている組を引数に取る `dress_list_with` へ移す。`LenderFacts` に貸し手のシェルのフォルダを足し、借りた項目のサムネイルをそこへつなぐ。合成シェルの復元 `send_dress_restore` は、控えに触らない（`Silent` と同じ側）。貸し手の表 `LenderFacts::binds` は `ScopeBinds` なので `addid` も入る。`with_lenders` で、貸し手の連れの番号を `gate_of` で写してから `LinkTable` に入れる。自分の `addid` は自分の番号だけに効く。上書きを重ねる `overlay_binds` にも `addid` を足す。借り口が在るときの当て方（`bind_lent.rs`）の「今の着脱の反対」も、見つけた番号が `dressed_binds` に在るかで決める。ここを直さないと、合成シェルだけ案 A4 と違う動きになる。テスト 25 を足す | `bind_list.rs` をここの形で作る。向こうは並びと範囲を `dress_list_with` の中で広げ、上の `LenderFacts` の欄・連れの番号の写し・`overlay_binds` の `addid` を足し、`bind_lent.rs` の反対を `dressed_binds` で決め、テスト 25 を足し、`send_dress_restore` を控えの外に置く |
| `key-press-event` | `events_allowed.rs` の末尾に 2 行を足す | 表・説明・各行の URL を `events_allowed.rs` へ丸ごと移し、`events.rs` で再公開する（向こうの設計の形）。末尾に 2 行を足す。向こうは移す作業を省く |
| `shiori-capability-notify` | 起動の並びは `OnInitialize` → `capability` → `username` → 既定位置の語 → `OnNotifyDressupInfo` → 根。期待の並びは増えた後の値から数え直す | 同じ並び。向こうは `BootInit` の次に相を挟むだけなので、ここで足した行は動かない |
| `ondestroy-on-exit` | 降ろす行動を作る所が `unloading::enter` に集まっている。`DropDress` は出口の規則が足すので、`enter` には触らない。`actor.rs` の足す行は `note_failure` の行と別の腕である | 同じ |
| `sakura-time-critical` | 出口の並びは `post_settle` → `dressup::settle` → `note_last_round_trip` → `choice_carry::settle` → `note_start`。互いの行は隣り合わない | 同じ |
| `minute-hour-events` | 出口の並びは `translate::after` → `time_events::settle` → `post_settle` → `dressup::settle`。`is_round_trip` は向こうが兄弟へ見せているので、`DressList` を足すだけでよい。`schedule/mod.rs` と `events.rs` の行数を数え直す | 同じ並び。`is_round_trip` はこちらが見せる |
| `os-state-events` | 起動の並びに `BootBattery` の相が入る。`OnInitialize` → `capability` → `OnBatteryNotify` → `username` → 既定位置の語 → `OnNotifyDressupInfo` → 根 | 同じ並び。期待の並びは後の側が数え直す |
| `property-catalog-lists` | `boot_with_gate` の `gate` が `BootHooks` に替わっている。`dress` は `BootShell` でなく `BootHooks` の欄にする | `BootShell` の欄のまま。向こうは `gate` だけを `BootHooks` へ移す |
| `timer-raise-directives`・`mcp-shiori-query` | `kanade/actor.rs` が 993 行か 972 行になっている。足す前に数え直し、1,000 行に収める | 向こうが数え直す |
| `ukadoc-catalog-refresh` | 台帳のキーと `// ukadoc:` の URL を新しい綴り（`https://ukatech.shillest.net/ukadoc-spec/…#…`）で書く。向こうの対応表 `id-map.tsv` で引く | 今の綴りで書く。向こうが一括で直す。向こうが書き換えている間は着地させない |
| `actor-enter`（brief だけ） | `ScopeDress` に入るのは、じかに着ている組。戻した後に `recompute_visible` を通せば連れが付く | 向こうの設計がこれに従う |

許す名前の 2 行は、網羅台帳の検査が拾う形で書く: `// ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnDressupChanged:1` と、`OnNotifyDressupInfo` の同じ形。

## 仮の答えと直す所

**M9 を除く M1〜M17 を SSP で測ることが、実装の最初のタスクである。** SSP の版・手順・結果をこのフォルダに記録する。測った値が正典か「決めたこと」の表と違えば、値を決める前に開発者へ報告する（要件 9.3）。測れない項目は「未確認」と書く。M11〜M16 には、検体のシェルの写しに `addid` の行を足した物を使う（検体に `addid` を書いたシェルは無い）。

| 番号 | 仮の答えを持つ所 | 外れたら直す所 |
|---|---|---|
| M1 | `on_taken` の「変化が空なら何もしない」 | 一覧だけを送るなら、「`\![bind]` が在った」の真偽を `DressReport` に 1 つ足し、この条件を替える。`OnDressupChanged` も送るなら、下の「M3 が外れたとき」の列に変わらない指令も積む |
| M2 | `on_taken` の並べ替え 1 行 | 順だけなら、この行。排他で脱げた項目を送らないなら、`on_bind` が指令に書かれた項目を控え、`take_told` で絞る |
| M3 | `ToldDress` | 下の「M3 が外れたとき」 |
| M4 | `settle` の引き取る条件 | 下の「M4 が外れたとき」 |
| M5 | `on_taken` が足す一覧の GET／`events::value_replaces_active_talk` | NOTIFY なら 1 語。先の返事が残るなら、述語に `OnNotifyDressupInfo` を足し、`steady::on_reply` の捨てる腕に加える。`steady.rs` は `sakura-time-critical` の後で 941 行 |
| M6 | `dressup.rs` の定数 100 と、その比べ方 | 定数か `>=` |
| M7 | `info_references`、並びと同名は `dress_list_with`、道は `dress_source.rs` | 該当する 1 関数。空の一覧を送らないなら、`DressList` の腕に条件を 1 つ |
| M8 | `on_prefetch_reply` に挟む位置、`boot_list` の由来の条件、`finish_shell` の行 | 位置は行の移動。シェルの切り替えだけ GET なら、`SendList` と `DressList` に送り方の欄を足す |
| M10 | なし（止めない） | SSP が止めるなら、返事の台本から始まった変化かを区別する仕組みが要る。直す前に開発者へ報告する |
| M11 | `dressed_binds` を計算で求めること | 元を脱ぐと一緒に脱げるなら、`actor_bind` で元が脱げた時に、連れをじかに着ている組からも外す。連れの表は変わらない |
| M12 | `LinkTable::build` | 1 段だけなら、たどるのをやめる |
| M13 | `apply_named_bind` が `worn_binds` だけを見ること | 連れが別のパーツを脱がせるなら、元を着た時に、連れのカテゴリを `apply_bind_exclusive` に通す。元を着ていても `0` で脱げるなら、脱がせた連れを控える組がスコープごとに要る。この 2 つ目は持つ状態が増えるので、直す前に開発者へ報告する |
| M14 | `apply_bind_directive` の反対 | `worn_binds` に戻す |
| M15 | `ToldDress` と `dress_list` が比べる組 | `worn_binds` に替える。一覧だけ・知らせだけのどちらにもできる |
| M16 | `DefaultBinds` の連れまで入れた既定の組 | 既定の組だけを返す |
| M17 | なし（特別に扱わない） | `events_dressup.rs` に `OnTranslate` 用の綴りを足し、翻訳の要求を組む所で使う |

### M3 が外れたとき

骨組みのうち、引き取りの往復・送る列・一覧は残る。変わるのは控えの形である。

- **途中の付け外しも 1 つずつ届く**: `ToldDress` の「最後に知らせた組」を、変わった順の列に替える。`dress_ended` が前後の差を列へ足し、`take_told` は列をそのまま返す。kanade の並べ替えはやめる。要件 2.3・2.4・2.6・10.3 と決め Q1 が変わり、ぱすたのようなゴーストへ届く回数が大きく増えるので、直す前に開発者へ報告する。
- **指令ごとに別の組で届く**: `DressReport` を組の列にし、`on_taken` が組の数だけ `sending` に並べる。引き取る時機は変わらない。
- **`bind-noevent` の分も差に入る**: `Silent` の腕を無くす。

### M4 が外れたとき

- **選択肢を出して待つ間に届く**: 引き取る条件に「選択肢の区切りに着いた」を足す。返事の台本が選択肢を消すかも、合わせて測る。
- **置き換えの時点ですぐ届く**: 骨組みが変わる。次の台本がもう流れているので、引き取った控えに 2 本分が混ざる。seriko が `SerikoMsg::TalkEnded` を受けるたびに控えを区切り、`DressReport` を区切りの列にし、kanade は台本の番号が替わった時にも引き取る。返事が、始まったばかりの台本を消すことになるので、決め Q3 の決め直しが要る。
- **台本の途中、`\![bind]` の直後に届く**: 骨組みが変わる。kanade は変化が在ったことを知らないので、seriko から kanade へ「変わった」を伝える道を足し、引き取る条件から「台本が無い」を外す。伝える道は `DressupSignal::DressTouched` と同じ合図でよいが、seriko のスレッドから送るには、今の kanade の送り手を引ける置き場が要る（SHIORI だけの読み直しで入れ替わるため）。

置き換えと途中のどちらかになったら、実装を止めて開発者に報告する。

## Error Handling

新しいエラーの種類は無い。メッセージボックスは出さない。

| 場面 | 扱い | 記録（target `kanade`、seriko の行は seriko の既定） |
|---|---|---|
| 途中の `OnDressupChanged` がエラー応答 | 返事なしとして残りを送る | 今の `warn!(shiori_error_response)` |
| 途中で期限切れ・通信の断 | 今の決まりで降ろす。残りは送らない | 今の `error!(shiori_failed)` と、`warn!(dressup_not_sent, count, next, reason)`（`next` は残りの先頭のイベントの名前。残りには必ず `OnNotifyDressupInfo` も在る） |
| 終了・切り替え・読み直しで、SHIORI を実際に降ろし始めた時 | 控えを捨てる | `info!(dressup_changes_dropped, id = "OnDressupChanged", count, reason)`。0 個なら出さない |
| シェルが替わった | seriko が控えを捨てる | `info!(event = "dressup_changes_dropped", id = "OnDressupChanged", count, reason = "shell_replaced")` |
| 100 個以上 | `OnDressupChanged` を省く | `info!(dressup_changed_skipped, id = "OnDressupChanged", count)` |
| 起動でシェルを読めていない | 一覧を送らない | `info!(dressup_info_not_sent, id, reason = "no_dress_source")` |
| `SendList` が、終了か切り替えの待ちの間に届いた | 覚えておき、定常に戻ったら送る | `debug!(dressup_info_deferred, id, reason)`。理由は `drop_reason` の語 |
| 覚えていた一覧を送る前に降りた・降りる途中に `SendList` が届いた | 送らない | `info!(dressup_info_not_sent, id, reason = "unloading")` |
| 引き取りの相手が止まっている | 送らない | `warn!(dressup_source_gone, id)`。`DropDress` のときは降ろす途中なので `debug!` |
| 起動の一覧を送る時に、知らせていない変化が残っていた | 数を記録して捨てる。一覧がその結果を含む | `info!(dressup_changes_dropped, id = "OnDressupChanged", count, reason = "list_sent")` |

- `reason = "list_sent"` が起きるのは、SHIORI だけの読み直しで、降ろす途中の台本か並走の流れが着せ替えたときである。
- `addid` の読めない欄・animation の無い連れ・連れの着脱の記録は、Components の LinkParse と LinkTable に書いた。
- 送出は、今の `trace!(shiori_request)` が 1 件ずつ残す（要件 8.9）。

## Testing Strategy

kanade の純粋な関数は `step` に入力を直に渡し、引き取りの結果は `Input::DressTaken` で渡す。seriko は `handle_message` に合図を直に渡す。画面・実物の SHIORI・実際の時刻は使わない。

### Unit Tests（seriko）

1. `state_told_tests.rs`: 排他で脱げた項目と着た項目の両方・変わらない指令・`mustselect` の脱衣・見つからない名前・壊れた指令・隠れたスコープ・一度も出ていないスコープ（2.1、2.2、2.5）。
2. 同: 全部を脱いで同じパーツを着せ直すと 0 個（2.3、10.3）。`bind` の後の `bind-noevent`、その逆、`bind-noevent` だけ、違う項目への `bind-noevent`（2.6、6.1）。
3. 同: 3 つの形（1.6）。スコープ 0・1・2 をまたいだ順（3.5、10.2）。hover だけの変化は 0 個（6.4）。利用者と台本が同じ項目を変えたとき、後の方になる（7.1、7.2）。
4. `bind_list_tests.rs`: 書かれた順・同名の 1 つ・2 つのオプション・サムネイルの有り無し・名前の無いシェル（4.3〜4.7）。サムネイル付きの検体は無いので、作り物の `descript.txt` を使う。
5. `actor_dress_tests.rs`: 本物の seriko のスレッドで、合図・受け口の drop・`take_dress` の順に送ると、最後の合図まで入る（3.3、4.8）。シェルの差し替えで控えが消え、数が記録される（3.6、6.3）。

### Unit Tests（kanade）

6. `events_dressup_tests.rs`: 2 つのイベントの Reference の全部の欄、空の欄の区切り、空の一覧（1.3、1.4、4.1、4.2、4.4、4.7）。
7. `dressup_tests.rs` の組: 変化が 1・2・99・100 個のときの件数・順・GET と NOTIFY（1.1、1.2、1.5、2.4、3.4、5.1、8.8、10.2）。変化 0 個で何も送らない（5.2）。
8. 同・待ち: 台本の間、待ちの列の台本、選択肢の待ち、切れ目の見張り、シェルの切り替えの間は引き取らない。最後まで・置き換え・中断のどの終わり方でも、次に何も流れていない時に 1 回だけ引き取る（3.1、3.2、3.5、3.7）。切り替えが中止になったら、その合図の処理の中で引き取る（3.7）。ゴーストの切り替えを取りやめたら、戻った一歩で引き取る（3.7）。終了が始まったら引き取らず、降ろすまで 1 度も送らない（3.6、3.7）。待ちの間の `SendList` は、取りやめた後に 1 回だけ送り、降りたら送らない（5.10）。`DressTouched` は、何も流れていなければその場で、流れていれば終わりで引き取る（3.9、3.10）。`\![reload,shiori]` の切れ目の結果が出た後、`ChangeGhost` の前に `Tick` が来ても引き取らない（3.6）。
9. 同・返事: 2 つとも台本を返すと後の台本が残る。204 で何も変わらない。返事の台本の後に次の引き取りが 1 回起きる。翻訳を挟んでも一覧が後に出る（3.4、8.1〜8.5）。最後の `OnDressupChanged` の返事の台本が始まっていても、一覧は組を作った時の中身のままで、その台本の後の引き取りの変化が次の組になる（3.8、10.7）。
10. 同・失敗: 途中のエラー応答で残りが出る。途中の期限切れで残りが出ず、降りる（8.6、8.7）。終了・切り替え・強制終了で、降ろし始める時に `DropDress` が 1 つだけ、降ろす往復より前に出る。始まっただけでは出ない（3.6）。
11. `boot_dressup_tests.rs`: 由来の全部で、一覧の有無と位置、ほかの並びが変わらないこと（5.3、5.4、5.6、5.8、5.9）。
12. `actor_dress_tests.rs`: 偽の `DressSource` と偽の SHIORI の受信端で、一覧の NOTIFY の中身、往復の失敗で起動の根を送らずに降りること、エラー応答で続くこと、相手が止まっているときの記録（5.3、8.4、8.6、8.7、8.9）。

2.x の書き方（8.10）は、2 つのイベントに専用の分岐を足さず、今の `shiori2.rs` の GET・NOTIFY の道を通ることで満たす。

### Integration Tests

13. `dress_source_tests.rs`: 型の写しと、`change_by_user` の後の引き取りで `user` になる（7.1、7.2）。
14. `shell_carry_tests.rs`・`areka/src/runtime_tests/frame_attach_carry_tests.rs`: 復元の命令名が `bind-noevent` で、戻した後の組が前と同じ。戻した後に `SendList` が 1 回だけ出る（5.4、6.2、6.5、10.4）。
15. `session/` の `shell_balloon_switch_session_lap_tests.rs`・`shell_balloon_switch_session_abort_tests.rs`・`reload_skin_tests.rs`: 一覧が `OnShellChanged` の前に 1 回、読み直しでも 1 回、中止と失敗では 0 回（5.5、5.7）。どの終わり方でも `HoldEnded` が出る（3.7）。SHIORI の読み直しも、kanade が残る終わり方の全部で `HoldEnded` が出る（3.6）。
16. `dressup_events_tests.rs`: Introduction の例（妹 → 男の子）を台本から流し、偽の SHIORI に 3 件が順に届く。起動の `OnNotifyDressupInfo` が `OnBoot` の前に届く（1.1〜1.4、3.3、5.3）。
17. `session/ghost_session_runtime_tests.rs`: SHIORI だけの読み直しで、今の着せ替えの一覧が 1 回届く（5.4）。
18. `dressup_events_tests.rs`（組を作った後の変化）: 本物の seriko と偽の SHIORI で、次の 2 つを別のテストにする。どちらも実際の時刻に頼らない。
    - **一覧を送る前に変わる**（3.8、4.8、10.7）: 偽の SHIORI は、最後の `OnDressupChanged` の GET を受けた所で、答える前に関数を 1 つ呼ぶ。関数は、別のパーツを脱がせる `\![bind]` の合図を seriko へ送り、`SerikoSink::worn_binds` の写しが変わるのを待つ。それから台本 `\e` を返す。kanade は返事を待っているので、変化は必ず一覧を送る前に当たる。今の組の一覧ではそのパーツが `1` のまま、`\e` の後の組では `OnDressupChanged` の Reference2 も一覧の値も `0` になる。一覧を送る直前に読み直す誤った実装は、1 つ目の確かめで落ちる。
    - **返事の台本が変える**（3.8、8.5、10.7）: 最後の `OnDressupChanged` の返事に、別のパーツを脱がせる `\![bind,…]` を書いた台本を返す。今の組の一覧では `1` のまま、台本の後の組に `0` で入る。
    - `spine_hold_support` の止め具は使わない。放した後に `RequestError::Timeout` を返す物で、kanade が降りてしまう。`worn_binds` の待ちには、ほかの足場と同じ上限を付け、超えたら失敗にする。関数が使う `SerikoSink` は、起こした後に置き場へ入れる。
    - 返事の台本が始まってから一覧を送るという順そのものは、時刻に頼らないテスト 9 が `step` で確かめる。
19. 並走の流れ（`parallel-visual-script` の着地した形に合わせて置く）: 台本の無い間に流れが終わると、組が 1 回送られる。止められた流れでも同じ。台本の途中で終わった流れの分は、台本の後の組に入る（3.9、3.10）。

### 連れのテスト

20. `resolve_bind_addid_tests.rs`: 3 つの綴り・`char2`・カンマ区切り・空白・空の欄・番号でない語・自分自身・重なり・後の行が勝つこと（11.1、11.2）。
21. `state_linked_tests.rs`: 2 つの元で 1 つの連れ、元を 1 つずつ脱ぐ（11.3）。じかに着た連れが残る（11.4）。連れの連れ・2 つの指し合い・3 つの輪（11.5）。連れの居る排他のカテゴリで別のパーツを着る、`mustselect` のカテゴリの連れ、元を着ている間の `0`（11.6）。トグル形とカテゴリ単位の形（11.7）。`default,1` の元（11.9）。hover の元と、離れた後（11.10）。シェルの差し替えの後に新しい表で決まる（11.9）。表の無いシェルで `current_binds` が今と同じ（11.15）。
22. `state_told_tests.rs`・`bind_list_tests.rs`: 元を着ると元と連れが数えられ、`bind-noevent` の元では 0 個。別の元が既に連れていた物は数えない。名前の無い項目と連れは、変わっても出ない（2.7、11.11）。一覧の値が `1` になる（11.8）。`bind` で X・`bind-noevent` で Y・`bind` で X の脱衣の順に当て、どちらも C を連れるとき、C の「着た」が `script` で 1 個だけ出る。Y・X・X の脱衣の順なら 0 個になる（11.8 の案 A5）。
23. `table_hover_tests.rs`・`actor_dress_tests.rs`: animation の無い連れの記録が 1 回、連れの着脱の記録が 1 件（11.12、11.14）。
24. `frame_attach_carry_tests.rs`: 元だけを着て読み直すと、持ち越すのは元だけで、連れは付いてくる。読み直しで `addid` の行を消すと、連れは付いてこない（11.13）。連れの居る既定のスコープで、連れを脱いだ物として持ち越さない（`for_scope` が生の既定のまま）。
25. 合成シェルの一覧（`composite-shell` とこの spec の後に着地する側が足す）: 借りた項目を含む一覧の範囲・まとめ方・並びが、向こうの要件 9 のとおりになる（4.9）。借りた項目を連れとしてだけ着ているとき、トグル形が「脱ぐ」になる（11.7）。

### 実機の確かめ（Windows・実装の後）

- emo2 とぱすたで、ふだんの台詞の後に余計なイベントが出ないこと、シェルの切り替えと 3 種類の読み直しで一覧が 1 回ずつ届くことを記録で見る。
- `addid` を足したシェルの写しで、連れが見え、元を脱ぐと消えることを姿で見る。
- 台本の割り当ての数を見るテスト（`areka/src/runtime_tests/alloc_talk_*_tests.rs`）が通ること。

## Performance

- 台本が終わるたびに、kanade と seriko の間の往復が 1 回増える。seriko の受信箱に残っている分だけ待つ。ふだんは 1 刻み（16 ミリ秒）に満たない見込みだが、測っていない。
- 一覧を組むのは、変化が在ったときと、起動・読み直し・シェルの切り替えのときだけである。
- 着せ替えが数百個あるシェルで、一覧の 1 回の要求にかかる時間は未確認である。最初のタスクの測りの中で、数の多いシェルを 1 つ試す。`OnDressupChanged` 1 件の所要もそこで測り、100 件近くを続けて送る時間を見積もる（要件 9.5）。
- 連れの計算は、`addid` の在るスコープで着せ替えるたびに 1 回である。表が空なら増えない。

## タスクの順

1. 測りと下調べ: M9 を除く M1〜M17 と 1 件の所要を SSP で測り、記録し、外れた値を要件とこの設計に直す。網羅台帳の `owner` の登記（`addid` の 3 行を含む）と、`parallel-visual-script` の着地した形の確かめもここで行う。
2. `addid`: parsers の読み → 連れの表と `dressed_binds` → `current_binds` とトグル形への反映 → 記録と照合。イベントが無くても、これだけで動く。
3. seriko: `bind_list.rs`・サムネイル・`ToldDress`・引き取りと利用者の口。
4. kanade の下ごしらえ: `actor_talk_gap.rs` への移動、`events_allowed.rs`（無ければ移す）。動きは変えない。
5. kanade: 境界の型・`events_dressup.rs`・`dressup.rs`・殻の腕・起動の一覧。`config.dress` が `None` なので、ここまでは本番の動きが変わらない。
6. つなぎ: `dress_source.rs`・`BootShell`・合図の各所・復元の命令名と、起動の並びのテスト。復元を `bind-noevent` に替えることと、`DressSource` を入れることは、同じタスクで行う。分けると、読み直しのたびに `OnDressupChanged` が届く版ができる。
7. 並走の流れの合図（`parallel.rs` の 1 か所とテスト）。
8. 台帳・§8・生成物・実機の確かめ。

2 と 4 は同時に進められる。3 は 2 の後、7 は 6 の後に行う。

## 決めたことと未決

設計の話し合いで、開発者が次を承認した（要件の Q12〜Q17）。

- **送る時点**（Q12・要件 3.8、4.8）: 知らせの組を作る時点とする。2 つのイベントの中身が揃う。その後の変化は、必ず次の組に入る。
- **捨てる時**（Q13・要件 3.6、3.7、5.10）: SHIORI を実際に降ろす時と、シェルが実際に替わった時だけにする。取りやめたら、変化も一覧も送る。今の kanade で取りやめて戻れるのは、ゴーストの切り替えだけである。終了は始まると取りやめられない。条件は相を見て決めるので、終了を取りやめる道が後でできても、直す所は無い。
- **続けて送る**（Q14・要件 9.5）: 最大 100 往復の間、ほかの知らせを割り込ませない。
- **`OnTranslate` の Reference3**（Q15・M17）: そのまま渡す。
- **並走の流れ**（Q16・要件 3.9、3.10）: この spec が受け持つ。
- **`addid`**（Q17・要件 11）: この spec に入れる。

- **連れの細部**（要件の A1〜A6・要件 11.4〜11.8、11.10）: 表のとおり。A5 の例外（静かに着せた元の連れが「着た」と届くことがある）は受け入れる。受け入れる理由は 3 つある。同じ連れを静かな元と台本の元が分け合い、1 本の台本の中で元が入れ替わったときだけに起きる。C を着ていることは事実で、一覧の値とも合う。避けるには、連れごとに「どの元のせいで着ているか」を覚える必要があり、着せ替えの組を 1 つだけ覚える作りが崩れる。

この設計で決めたこと:

- 要件 3.7 の「まだ実際に替えていない」は、資産を作っている間を含め、切り替えの相が終わるまでとする。
- 起動の途中の一覧が期限切れになったら、起動のほかのイベントと同じに降ろす（要件 8.6）。

未決:

- M1〜M8・M10〜M17 は、どれも測っていない。

申し送り: `popup-menu-shell-look` は `change_by_user` を使う。台本の途中で送るなら、`settle` の引き取る条件を替える。次の棚卸（`/kiro-next`）で向こうの brief に書く。着せ替えの保存は、切り出した `dressup-state-save` が受け持つ。向こうは、じかに着せた組と「誰が変えたか」の区別を使う。
