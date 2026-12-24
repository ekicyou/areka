# Design Document: key-press-event

## Overview

ゴーストの窓が受けたキーの押下を、正典のイベント `OnKeyPress` として SHIORI へ GET で送る。`OnKeyPress` に返事を用意したゴーストの作者と利用者、pasta の演劇の作者が使う。

送る道はすでに在る（`KanadeMsg::RaiseEvent`）。新しく作るのは、キー名の表・押しっぱなしの 1 続きの判断・送る条件の 3 つである。`msg.rs`・`actor.rs`・`schedule/mod.rs`・`steady.rs` には触らない。

SSP で測った値（M1〜M9）は `measurements.md` にある。測った値と、SSP と違える所は「仮の答えと直す所」に書く。この文書を書いた環境（Linux）では、ビルドもテストも実行していない。

### Goals

- 最初の押下と繰り返しを、Reference0〜4 つきで受けた窓のゴーストへ送る。
- 最初の押下を送っていないキーの繰り返しを、1 つの決まりで送らない。
- 後の実機の確かめで値が違っても、表の行か条件の直しで済ませる。

### Non-Goals

- 舞台の窓のキー、キーの割り当て（`\![gamepad,keyassign]`）、キーを離した知らせ、打たれた字の読み取り。
- 入力欄・メニュー・全画面から戻るキーの実装。
- タスクバーのボタンを押した直後のキー（M9 は測って記録するだけ）。

## Boundary Commitments

### This Spec Owns

- `OnKeyPress` を送る条件・Reference0〜4 の値・押しっぱなしの 1 続きの状態（`crates/areka/src/key_press/`）。
- キー名の表（正典の「キー名一覧」の写し）。
- 許す名前の表の新しい置き場 `crates/areka-kanade/src/schedule/events_allowed.rs`（下の「許す名前の表」）。
- wintf が知らせる「押しっぱなしの続きが切れたか」の値（`KeyRun`）。
- 席が起動の途中かを引く読み口（`ghost_swap::is_booting`）。状態そのものは今の `Board` が持つ。

### Out of Boundary

- `RaiseEvent` の判断・返事の再生・台詞の置き換え（kanade の今の決まりをそのまま使う）。
- 位置初期化の近道の働き。呼ぶ順だけを変え、判定と動作は変えない。
- `KeyDown` の欄。公開の型なので変えない。
- キーを OS の既定の手続きへ渡すかどうか。送っても受け手は偽を返す。

### Allowed Dependencies

- `areka` → `wintf`・`areka-placement`（`seat_scope`）・`areka-session`（`GhostSeats`・`ghost_swap::{is_booting, withhold_event}`）・`areka-kanade`・`areka-actor`・`areka-input`（`hold`）。どれも今ある依存で、`Cargo.toml` は変えない。
- `areka-input` → `wintf`（今ある依存）。
- 新しい OS の API と束縛は使わない。

### Revalidation Triggers

- 着地済みの `popup-menu-redesign`（`hold::engage`・`is_held` は変わらない）と `parallel-visual-script`（返信端が返る時機は変わらず、`\![parallel]` で始まる台本だけ今の台詞を置き換えない）は、2026-12-24 に確かめた。
- `fullscreen-consent` が戻るキーを決めたとき（`on_ghost_key_down` の先頭に足す）。
- `inputbox-user-input` が、入力欄をゴーストの窓の中に作ると決めたとき（要件 5.1 は、別の窓であることを前提に、足すコードなしで満たす）。
- 許す名前の表を触るほかの spec の設計が、実装の前に `main` へ入ったとき。

## Architecture

### 今の作りで守ること

- `OnKeyDown` の受け手は窓 1 つに 1 つで、今は `on_ghost_key_down`（`crates/areka/src/menu/shortcut.rs:52`）が全部のゴーストの窓に付いている（同 101 行）。受け手は `&mut World` を借りた状態で呼ばれる。
- kanade は受信箱を届いた順に 1 通ずつ処理し、`reply` は処理が済んだ後に 1 回だけ返る（`crates/areka-kanade/src/actor.rs:268-275`）。
- 起動の SHIORI の往復は、`Boot` の 1 通の処理の中で続けて行われる。その間に届いた `RaiseEvent` は断られず、起動が終わってから定常の依頼として送られる。要件 5.3 は「後から送り直しもしない」なので、起動の途中は UI の側で止める必要がある。

### 流れ

```mermaid
flowchart TD
    OS[WM_KEYDOWN / WM_SYSKEYDOWN] --> B{World を借りられるか}
    B -- いいえ・最初の押下 --> L[記録 1 行と KeyRun を切る]
    B -- はい --> S{近道の最初の押下か}
    S -- はい --> P[1 続きを終えて近道を働かせ 真を返す]
    S -- いいえ --> K[key_press::on_key_down]
    K --> G{メニュー中か Alt+F4 か}
    G -- はい --> X[送らない]
    G -- いいえ --> R{繰り返しか}
    R -- いいえ --> N[1 続きを始めて Reference2=1 で送る]
    R -- はい --> T{送った 1 続きの繰り返しか}
    T -- いいえ --> X
    T -- はい・返事待ち --> X
    T -- はい・返事済み --> M[数えて送る]
```

どの枝でも、近道の最初の押下のほかは偽を返し、OS の既定の動きを変えない。

### 決めたこと

| 決めること | 決定 | 理由 |
| --- | --- | --- |
| 受け手 | `shortcut.rs` に残し、近道でない押下を `key_press::on_key_down` へ渡す | 近道とそのテストの変更が最も小さい |
| 状態の持ち方 | 1 続き（`Hold`）を全体で 1 つだけ持ち、返事の受け口もその中に置く | 繰り返しが来るのは最後に押したキーだけと見込む（未確認）。受信箱は順番どおりなので、最後の送信の返事が済んでいれば前の分も済んでいる。research.md の「返事待ちは席ごと」は要らなくなった |
| 押しっぱなしの回数 | areka が、送った回数を数える | `lParam` の下位 16 ビットは累計でない |
| 続きが切れたかの見分け | wintf の `KeyRun` を比べる | 下の「KeyRun」 |
| 許す名前の表 | `events_allowed.rs` へ丸ごと移す | 下の「許す名前の表」 |

### Technology Stack

今ある Rust のクレートと bevy_ecs・tracing だけを使う。依存・束縛・版の変更はない。

## File Structure Plan

### 新しいファイル

```
crates/areka/src/key_press/
├── mod.rs              # 入口 on_key_down・end_hold、送る条件、Reference の組み立て、送信、記録
├── run.rs              # 押しっぱなしの 1 続きの型と、繰り返しの判断（純関数）
├── run_tests.rs
├── names.rs            # キー名の表と reference0・normalize_vk（純関数）
├── names_tests.rs
└── key_press_tests.rs  # World と mpsc の受信端で、送る場面・送らない場面・値を確かめる
crates/areka-kanade/src/schedule/events_allowed.rs   # ALLOWED_EVENT_IDS だけ
crates/wintf/src/ecs/window/key_run.rs               # KeyRun（テストは同じファイルの中）
```

### 変えるファイル

| ファイル | 変えること |
| --- | --- |
| `crates/areka/src/main.rs` | `mod key_press;` の 1 行 |
| `crates/areka/src/menu/shortcut.rs` | 近道に当たれば `end_hold` を呼び、当たらなければ `on_key_down` を呼ぶ。モジュールの説明を合わせる |
| `crates/areka/src/menu/shortcut_tests.rs` | `other_keys_are_not_consumed` の期待を直し、近道の繰り返しのテストを足す |
| `crates/areka-input/src/hold.rs`・`hold_tests.rs` | `engage` で `break_key_run` を呼ぶ |
| `crates/wintf/src/ecs/window/mod.rs` | `key_run` の宣言と再公開 |
| `crates/wintf/src/runtime/wndproc_bridge.rs` | 非活性化で `KeyRun` を切る。World の借用中に失った最初の押下を記録する |
| `crates/areka-session/src/ghost_swap/mod.rs`（424 行）と兄弟のテスト | 読み口 `is_booting` と、テスト用の口 `mark_booting_for_test` を足す |
| `crates/areka-kanade/src/schedule/events.rs` | 表を移して再公開する。頭の表に `OnKeyPress` の行を足す。1,000 行から減る |
| `crates/areka-kanade/src/schedule/events_tests.rs`・`raise_event_tests.rs` | 等値の一覧に 1 語。`OnKeyPress` の返事の再生 |
| `doc/ukadoc-coverage/ledger/shiori.toml`・`doc/COMPAT_ARCHITECTURE.md` §8 | 実装のときに書く。表の置き場の記述も直す（「許す名前の表」） |
| `doc/ukadoc-coverage/roadmap-draft.md`・`briefing-shiori.md` | 持ち主の行を足す・表の置き場の記述を直す |

## Components and Interfaces

| Component | 層 | 役割 | 要件 |
| --- | --- | --- | --- |
| `on_ghost_key_down` | areka | 近道と送る道の振り分け | 4.1, 4.2, 4.5, 4.6, 4.7 |
| `key_press`（`mod.rs`） | areka | 送る条件・値・送信・記録 | 1.1〜1.8, 2.4, 2.7〜2.9, 3.6, 4.3, 4.4, 5.2〜5.7 |
| `key_press::run` | areka・純粋 | 繰り返しの判断と回数 | 1.2, 1.6, 1.8, 2.5, 2.6, 3.4, 3.5, 4.2 |
| `key_press::names` | areka・純粋 | Reference0・左右の区別を消す | 2.1〜2.3, 5.4, 7.2 |
| `KeyRun` | wintf | 押しっぱなしの続きが切れたか | 1.6, 1.8 |
| 窓の入口の記録 | wintf | 失った押下を残す | 5.5, 5.6 |
| 起動の途中の読み口 | areka-session | 起動の途中を見分ける | 5.3 |
| 許す名前の表 | areka-kanade | `OnKeyPress` を許す | 1.1 |

### on_ghost_key_down（`menu/shortcut.rs`）

署名は変えない。`shortcut_of(key)` が `Some` なら `key_press::end_hold(world)` を呼んでから今の働きをし、真を返す。`None` なら `key_press::on_key_down(world, entity, key)` を呼び、偽を返す。

近道の繰り返しは `shortcut_of` が `None` を返すので `on_key_down` へ進むが、1 続きが無いので送られない。F12 を押したまま修飾キーを先に離しても同じである。全画面から戻るキーは、この関数の近道の判定の隣に足す。

### key_press（`mod.rs`）

```rust
/// 近道に当たらなかった押下を受ける。何も返さない（受け手は常に OS の既定の動きへ渡す）。
pub(crate) fn on_key_down(world: &mut World, window: Entity, key: KeyDown);
/// 押しっぱなしの 1 続きを終える。
pub(crate) fn end_hold(world: &mut World);

/// NonSend。`ReplyReceiver` が `Sync` でないため。最初の送信で World に置く。
struct KeyPressState(Option<Hold>);

/// Alt+F4 か。Ctrl も押されていれば、OS は窓を閉じない（areka で確かめた）。
fn is_os_close(key: KeyDown) -> bool;            // vk == 0x73 && alt && !ctrl
fn references(key: KeyDown, scope: usize, count: u32) -> Vec<String>; // 必ず 5 要素
fn modifiers(key: KeyDown) -> String;            // shift, ctrl, alt の順・無ければ空
```

`on_key_down` は次の順に見る。

1. `areka_input::hold::is_held()` か `is_os_close(key)` なら、1 続きを終えて戻る。
2. 繰り返しなら `run::repeat_step` に従う（下の表）。
3. 最初の押下なら、前の 1 続きを終え、回数 1 で送る。終える 1 続きの返信端が落ちていれば（kanade が処理せずに止まった）、`info!(key_press_not_sent, reason = "kanade_stopped")` を 1 行残す。送れたら新しい 1 続きを置く。前の返事を待っていても送る。

送信は次の順に見る。どれも、送れなければ 1 続きを残さない。

| 見ること | 満たさないとき | 記録（`key_press_not_sent` の `reason`） |
| --- | --- | --- |
| `seat_scope(world, window)` が在る | 送らない | `warn!`・`no_seat` |
| `GhostSeats::get(seat)` が在る | 送らない（切り替えの間） | `info!`・`switching` |
| `ghost_swap::is_booting(world, seat)` が偽 | 送らない | `info!`・`booting` |
| `ghost_swap::withhold_event(world, seat, "OnKeyPress")` が偽 | 送らない（交代モードで隠れ、台本が順番待ちの席。隠れた窓も前面に残ればキーを受ける） | 今ある `info!(ghost_swap_event_withheld)` が 1 行。重ねて出さない |
| `kanade()` が在る | 送らない | `warn!`・`no_kanade` |
| `Sender::send` が通る | 送らない | `warn!`・`send_failed` |

送る中身は `KanadeMsg::RaiseEvent { id: "OnKeyPress", references, method: ShioriMethod::Get, reply: Some(tx) }` である。

**Reference**

| 番号 | 値 |
| --- | --- |
| 0 | `names::reference0(vk)` |
| 1 | `normalize_vk(vk)` の 10 進 |
| 2 | 1 続きの回数の 10 進 |
| 3 | `seat_scope` のスコープの 10 進。バルーンの窓でも引ける（`crates/areka-placement/src/seat.rs:120`） |
| 4 | `modifiers(key)`。修飾キーそのものを押したときは、OS が知らせる状態のまま使う（areka では、Shift・Ctrl・Alt のどれでもそのキーを含む） |

**記録**

- 送れたら `debug!(event = "key_press_sent", seat, scope, vk, count)` を出す。キーを残すのはここだけである。SHIORI の要求の全文は、今も `trace!` にだけ出る（`crates/areka-kanade/src/actor.rs:740`）。
- 送れなかった記録は 1 行ずつで、`vk` を載せない。要件 5.7 は送れた押下の決まりだが、打ったキーの列がふだんの記録に残らないよう、送れなかった側も同じにする。
- 繰り返しは 1 続きが無ければ黙って捨てる。したがって、押し続けても行は増えない。
- メニュー中と Alt+F4 は失敗ではないので、最初の押下だけを `debug!` に残す。
- kanade が断ったとき（終了・切り替えの待ち）は、kanade の `warn!(raise_event_not_steady)` が理由つきで 1 行残す（`crates/areka-kanade/src/schedule/change.rs:99`）。areka は重ねて出さない。返事の `NotSteady` を見て 1 続きを終えるので、断られる繰り返しは多くて 1 つである。ただし、断った返事が届く前に押し直した最初の押下は、そのたびに 1 行出る。

### key_press::run（純粋）

```rust
/// 同じ 1 続きかを決める 3 つの値。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct HoldKey { pub window: Entity, pub vk: u16, pub run: KeyRun }

pub(super) struct Hold {
    pub key: HoldKey,
    pub count: u32,
    pub reply: ReplyReceiver<RaiseOutcome>,
}

pub(super) enum ReplyState { Waiting, Accepted, Refused, Gone }
pub(super) enum RepeatStep { Ignore, Send(u32), End { gone: bool } }

pub(super) fn reply_state(got: Result<Option<RaiseOutcome>, ReplyError>) -> ReplyState;
/// `held` は今の 1 続きと回数。`reply` は同じ 1 続きのときだけ呼ぶ。
pub(super) fn repeat_step(
    held: Option<(HoldKey, u32)>, now: HoldKey, reply: impl FnOnce() -> ReplyState,
) -> RepeatStep;
```

`reply_state` は、`Ok(None)` を `Waiting`、`Script` と `NoReply` を `Accepted`、`NotSteady`・`NotAllowed`・`Failed` を `Refused`、`Err` を `Gone` に写す。回数の足し算は `saturating_add` で行う。

**状態の移り方**

| 今の状態 | 受けたもの | 送るか | 次の状態 |
| --- | --- | --- | --- |
| どれでも | 最初の押下・送れた | 送る（1） | 新しい 1 続き・回数 1・返事待ち |
| どれでも | 最初の押下・送れなかった | 送らない | なし |
| どれでも | 近道か Alt+F4 の最初の押下 | 送らない | なし |
| なし | 繰り返し | 送らない | なし |
| 1 続き | `HoldKey` が違う繰り返し | 送らない | 変えない |
| 1 続き・返事待ち | 同じ繰り返し | 送らない | 変えない |
| 1 続き・返事済み | 同じ繰り返し・送れた | 送る（回数＋1） | 回数＋1・返事待ち |
| 1 続き・返事済み | 同じ繰り返し・送れなかった | 送らない | なし |
| 1 続き・断られた | 同じ繰り返し | 送らない | なし |
| 1 続き・返信端が落ちた | 同じ繰り返し | 送らない。`info!(key_press_not_sent, reason = "kanade_stopped")` を 1 行 | なし |

**場面ごとの結果**

| 場面 | 結果 |
| --- | --- |
| 最初の押下が kanade に断られた | 返事が届いた後の最初の繰り返しで 1 続きが終わる。届く前の繰り返しは捨てるので、1 つも送られない |
| 最初の押下は送れ、途中で終了や切り替えの待ちに入った | 次に送った繰り返しが断られて終わる。切り替えが取りやめになっても、次の最初の押下まで送らない |
| キーを押したまま、別のゴーストの窓・別のアプリの窓から移ってきた | 窓か `KeyRun` が違うので送らない |
| 同じゴーストのキャラクターの窓とバルーンの窓の間で移った | 同じく送らない（要件 1.8） |
| キーを押したまま、マウスでメニューを開いて閉じた | 要件 1.8 のとおり、最初の押下を送っていても、`engage` で続きが切れるので、次の最初の押下まで送らない |
| 2 つのキーを交互に押す | 押すたびに最初の押下が来るので、1 から数え直す |
| 2 つのキーを押したままにする | OS が繰り返すのは最後に押したキーだけと見込む（未確認）。後のキーの 1 続きだけが残り、先のキーの繰り返しが来ても送らない |
| 229 で届くキー（日本語入力がオンの文字キー、オフの半角/全角・かななど） | `vk` が 229 の 1 続きとして同じに扱う。別の字のキーを押せば、最初の押下なので 1 から数える |
| 日本語入力がオフのときの英数 | 最初の 1 通から繰り返しの印が付いた 229 で届くので、1 続きが無ければ送らない。直前に 229 を送った 1 続きが残っていれば、その繰り返しとして送る |
| Alt+F4・Shift+Alt+F4 | OS がゴーストを閉じるので送らない |
| Ctrl+Alt+F4 | OS は閉じないので、Reference0 を `f4`、Reference4 を `ctrl,alt` として送る |
| 席が降りた・ゴーストを切り替えた・窓を作り直した | 窓の `Entity` が違うので続かない。状態は次の最初の押下で置き換わる。残っても受け口が 1 つなので、席ごとの後始末は作らない |

### key_press::names（純粋）

```rust
/// 左右を区別する仮想キー（160〜165）を 16・17・18 に写す。ほかはそのまま。
pub(super) fn normalize_vk(vk: u16) -> u16;
/// キー名一覧の名前。無ければ 10 進の数。左右を区別する名前は返さない。
pub(super) fn reference0(vk: u16) -> String;
```

窓へのメッセージの修飾キーは 16・17・18 で届くが、160〜165 が届いても要件 2.3 を満たすよう、入口で写す。`HoldKey` も写した後の値を使う。

出どころは [キー名一覧](https://ukatech.shillest.net/ukadoc-spec/list_shiori_event.html#caption_keyname)（2026-12-23 に取得）。名前を持つ仮想キーは 114 個、名前は 101 個である。

| 仮想キー | 名前 |
| --- | --- |
| 65〜90 | `a`〜`z` |
| 48〜57・96〜105 | `0`〜`9` |
| 112〜135 | `f1`〜`f24` |
| 189・109 / 190・110 / 191・111 | `-` / `.` / `/` |
| 106・107・146 | `*`・`+`・`=` |
| 186・187・188・192 | `:`・`;`・`,`・`@` |
| 219・220・221・222 | `[`・`\`・`]`・`^` |
| 8・9・12・13 | `back`・`tab`・`clear`・`return` |
| 16・17・18 | `shift`・`control`・`alt` |
| 19・20・21・25 | `pause`・`capslock`・`kana`・`kanji` |
| 27・32 | `escape`・`space` |
| 33・34・35・36 | `pageup`・`pagedown`・`end`・`home` |
| 37・38・39・40 | `left`・`up`・`right`・`down` |
| 44・45・46・47 | `printscreen`・`insert`・`delete`・`help` |
| 144・145 | `numlock`・`scrolllock` |

一覧にない例は、変換 28・無変換 29・Windows キー 91 と 92・アプリケーションキー 93・日本語配列の `\`（`_`）226・IME の処理中 229 で、数がそのまま入る。

### KeyRun（wintf `ecs/window/key_run.rs`）

```rust
/// 押しっぱなしの続きの番号。違えば、間に押下を見ていない所がある。UI スレッドごとの値。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyRun(u32);
pub fn key_run() -> KeyRun;
/// 続きを切る（次の `key_run` は違う値になる）。
pub fn break_key_run();
```

繰り返しの印（`KeyDown::repeat`）は「押されたままか」だけを表し、「最初の押下をこの窓が受けたか」を表さない。直前のキーとの一致だけで見ると、次の 2 つを取り違える。

- ゴーストの窓で A を押して離し、メモ帳で A を押したままゴーストの窓をクリックした。
- ゴーストの窓で Esc を押して離し、マウスでメニューを開いて Esc で閉じ、そのまま押し続けた。

どちらも 1.6 に反して送ってしまう。そこで、押下を見逃しうる次の 3 つで番号を進める。

| 切る所 | 理由 |
| --- | --- |
| `make_wndproc` が `WM_ACTIVATE` の `WA_INACTIVE` を受けたとき | キーの入力先が移った。World を借りる前に行うので、借用中でも漏れない |
| `make_wndproc` で World の借用中に最初の押下を失ったとき | 失った押下の繰り返しを、前の 1 続きと取り違えない |
| `areka_input::hold::engage` | Win32 のメニューはゴーストの窓を前面にしたまま開き、キーを受け手へ渡さずに使う |

値はスレッドごとに持つ（`hold.rs` の `HELD` と同じ形）。`WM_KEYUP` を受ける案は、束縛の追加が要るうえ、別の窓で離した分が分からないので採らない。

### 窓の入口の記録（`wndproc_bridge.rs`）

World の借用中に `WM_KEYDOWN` か `WM_SYSKEYDOWN` を受け、`lParam` の 30 ビット目が 0（最初の押下）なら、`warn!(event = "key_down_world_busy", entity)` を 1 行出し、`break_key_run()` を呼ぶ。繰り返しでは出さない。`vk` は載せない。戻り値と、ドラッグの扱い（`handle_message_while_world_busy`）は変えない。借用中に出す記録を並べたファイル頭の説明にも、この 1 行を足す。

今の `keyboard.rs` の `key_down_dropped` は `vk` を載せるが、入口で先に戻るので本番の道ではまず出ない。送れなかった押下の記録なので 5.7 にも反しない。変えずに残す。

### 起動の途中の読み口（`areka-session` の `ghost_swap/mod.rs`）

```rust
/// 席のゴーストが起動の途中か（台本をまだ渡していない）。交代モードの入り切りによらない。
/// 席に門が無い（SHIORI へ結べずに起きた）ときと、置き場が無いときは偽。
pub fn is_booting(world: &World, seat: GhostSeatId) -> bool;
/// テスト用。席に、起動の途中の実行系を結ぶ。
#[cfg(any(test, feature = "test-support"))]
pub fn mark_booting_for_test(world: &mut World, seat: GhostSeatId);
```

- 今ある `Board::is_booting`（`ghost_swap/board.rs:276`）を席から引くだけで、状態は足さない。`GhostSession` は変えない。
- `Board` の印は、中身のある最初の台本を渡したとき（`admit`）か、`boot_ended`（`ghost_switch_notice.rs`）で下りる。`boot_ended` を呼ぶのは、`KanadeNotice::BootTalkEnded`（台本の無い起動と読み直しでは、定常に入ると同時に届く）と、切り替えの中止（`ChangeCancelled`・断られたときを除く）である。`Steady` の知らせでは呼ばれない。読み直しでは新しい鍵になり、起動の途中へ戻る。
- 起動の挨拶が `\![parallel]` で始まる台本なら、門を通らないので `admit` では下りず、定常に入ったときの `BootTalkEnded` で下りる。キーを止める間が `basewareversion` の往復 1 回ぶん延びるだけなので、許す。
- したがって「起動の途中」は、起動の挨拶が始まるまでである。挨拶が始まってから kanade が定常に入るまでのごく短い間（`basewareversion` の往復 1 回）に押したキーは、受信箱に残り、定常に入ってから送られる。挨拶の最中のキーはもともと送る（要件 3.3）ので、許す。
- `GhostSession` に新しい印を足す案は、欄・組み立て 2 か所・`attach_runtime`・`on_notice` を直すことになり、上の短い間を止める働きしか増えないので採らない。

### 許す名前の表（`areka-kanade`）

2026-12-23 の `origin/main`（`e563434`）に、この表を触る spec の `design.md` は無い（`minute-hour-events`・`os-state-events`・`surface-restore-event` は `brief.md` だけ）。そのため、ここで決める。

- `ALLOWED_EVENT_IDS` と説明・各行の URL を `schedule/events_allowed.rs` へ丸ごと移し、末尾に `"OnKeyPress"` を足す。足す行の URL は、網羅台帳の検査が証拠として拾うカタログの形（`// ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnKeyPress:1`）で書く。今の末尾の `OnMoveComplete` の書き方では証拠にならない。
- `events.rs` に `#[path = "events_allowed.rs"] mod allowed;` と `pub use allowed::ALLOWED_EVENT_IDS;` を置く。`schedule/mod.rs` と `lib.rs` は変えない。公開の道 `areka_kanade::events::ALLOWED_EVENT_IDS` も変わらない。説明の中の `is_allowed_choice_event` へのリンクは `super::` を付ける。
- 2 つの判定（`is_allowed_event_id`・`allowed_static`）は `events.rs` に残す。
- 表の置き場を `events.rs` と書いた文書（2026-12-24 の時点で `ledger/shiori.toml` に 75・`briefing-shiori.md` に 6・`COMPAT_ARCHITECTURE.md` に 1）を、`events_allowed.rs` に直す。判定と構築関数の場所を指す記述は変えない。
- 後の spec は `events_allowed.rs` の末尾に行を足す。別の spec の設計が先に `main` へ入れば、その決めに従い、この節を直す。

2 本目の表を足す案は、表を直に読む 3 か所のテスト（`events_tests.rs`・`schedule/resources.rs`・`tests/kanade/steady_test.rs`）が新しい名前を見落とすので採らない。

## 仮の答えと直す所

測りの手順・回数・結果は `measurements.md` にある（要件 6.1〜6.4）。値が正典と違うときは正典に従う。右の列は、後で値を変えるときに直す所である。

| 番号 | 仮の答え | 測った結果 | 値を変えるときに直す所 |
| --- | --- | --- | --- |
| M1 | キー名一覧のとおり | 111 個は一致。SSP は Ctrl だけ・Alt だけ・アプリケーションキーを送らないが、areka は正典に従って送る。日本語入力がオフの半角/全角などは 229 で届き、そのまま送る。Print Screen は未確認 | `names.rs` の表の行。Print Screen が押下として届かなければ、台帳に書くだけで直さない |
| M2 | 最初が 1、繰り返しごとに 1 増える | 数え方は一致。SSP は最初の押下を見ていない繰り返しも送り、窓ごとに数えるが、areka は送らない（要件 1.6・1.8）。SSP も 1 通を 1 回と数えるので、`KeyDown` の欄は要らない | 始まりの値は `on_key_down` の 1 か所、増え方は `repeat_step` |
| M3 | 受けた窓のスコープの番号 | 一致 | `references` の 1 要素。バルーンの窓だけ違うなら、`BalloonWindowMarker` を見る条件を 1 つ足す |
| M4 | `shift`・`ctrl`・`alt` の順。無ければ空 | 一致 | `modifiers` の綴り・順・空のときの値。修飾キーそのものを含まないなら、そこで外す |
| M5 | 繰り返しを送り、返事待ちの間だけ省く | 間引かないことは一致。SSP は返事を待つ間の分を返事の直後に 1 回送り、1 だけ数える。areka は送らず、数えない | 下の「M5 を変えるとき」 |
| M6 | areka の近道のキーは届かない | SSP では F12 は届かず、F10 と、離した後の繰り返しは届く。areka はどれも送らない | `on_ghost_key_down` で、近道を働かせた後にも `on_key_down` を呼ぶ |
| M7 | 229 が届く | 一致 | 届かないなら、`on_key_down` の 1 の段に 229 を外す条件を足す |
| M8 | Alt+F4 は届かず、Alt+Space は届く | Alt+Space は一致し、Alt+Enter の警告音は鳴らない。SSP は Alt+F4 を送って閉じないが、areka は閉じるので送らない。Ctrl+Alt+F4 では areka も閉じないので送る。Alt だけ・F10 だけの後のキーは、SSP でも areka でも届く | `is_os_close` の条件 |
| M9 | 範囲外 | 未確認（測れなかった） | 直さない。結果を記録し、起票するかを開発者に聞く |

**M5 を変えるとき**: どの場合も、直しは `key_press/` の中（最後の 1 つだけ系の登録を足す）で済み、kanade・wintf・表は変わらない。

| 変えた後の動き | 直し |
| --- | --- |
| 返事を待たずに全部送る | `repeat_step` の `Waiting` を `Send` にする。受信箱にたまった繰り返しが後から続けて送られるので、要件 3.4・3.5 も直す |
| 時間で間引く | `Hold` に最後に送った時刻を足し、`repeat_step` に条件を足す |
| 繰り返しを送らない | `repeat_step` を `Ignore` だけにする |
| 修飾キーだけは繰り返さない | `repeat_step` の前に、`vk` が 16〜18 の繰り返しを外す条件を足す |
| 返事が済んだ後に、省いた分を 1 回送る | `Hold` に「送り残し」の印を足し、毎フレームの系を 1 つ足す（`reset_pos_frame.rs` の `poll_reset_raise` と同じ形・`main.rs` の `BODY_SYSTEMS` へ登録） |

## Requirements Traceability

| 要件 | 実現する所 |
| --- | --- |
| 1.1, 1.3, 1.4 | `on_key_down` の最初の押下。修飾キーと Alt+Enter を選り分けず、窓の形に触らない |
| 1.2, 1.6, 1.8 | `repeat_step`・`HoldKey`・`KeyRun` |
| 1.5, 1.7 | `seat_scope` で引いた席だけに送る。窓へのメッセージだけを使う |
| 2.1, 2.2, 2.3, 2.4 | `names::reference0`・`normalize_vk`・`references` |
| 2.5, 2.6 | `Hold::count` と状態の移り方 |
| 2.7, 2.8, 2.9 | `seat_scope`・`modifiers` |
| 3.1, 3.2, 3.3 | `RaiseEvent` の今の動き（`steady.rs:808-839`・`events.rs:333`）。変えず、`OnKeyPress` の名前でテストを足す。`\![parallel]` で始まる台本を並べて再生する動きは、今の `steady_parallel_tests.rs` が確かめているので、テストを足さない |
| 3.4, 3.5 | `Waiting` のとき `Ignore`。回数は `Send` のときだけ 1 増える |
| 3.6 | 最初の押下は返事を待たずに送り、受信箱の順で処理される |
| 4.1, 4.2 | `shortcut_of`（変えない）と `end_hold` |
| 4.3, 4.4 | `on_key_down` の 1 の段の条件だけで外す・`is_os_close` |
| 4.5 | wintf がドラッグを取り消した後で受け手を呼ぶ（`keyboard.rs:34-46`・変えない） |
| 4.6 | `on_ghost_key_down` が偽を返す |
| 4.7 | 今は当たるキーがない。`on_ghost_key_down` の近道の判定の隣に足す |
| 5.1 | 入力欄は別の窓なので、受け手にキーが来ない |
| 5.2 | `hold::is_held` と、`engage` での `break_key_run` |
| 5.3 | `ghost_swap::is_booting`（起動）・セッションの有無（切り替えの間）・kanade の `drop_reason`（終了と切り替えの待ち） |
| 5.4 | 229 は名前の無いキーとして数で入る |
| 5.5, 5.6 | `key_press_not_sent`・`key_down_world_busy`・kanade の `warn!`。失敗で 1 続きを終え、次の最初の押下はふだんどおり |
| 5.7 | `key_press_sent` は `debug!` |
| 6.1, 6.2, 6.3, 6.4 | 「仮の答えと直す所」・最初のタスク |
| 7.1, 7.2, 7.3 | Testing Strategy |
| 7.4, 7.5 | 台帳の `OnKeyPress` の行と §8 の行。実装のときに書く |

## Error Handling

送れない理由と記録は `key_press` の表のとおりで、どの場合もメッセージボックスを出さず、送り直さない。SHIORI のエラー応答と、往復の失敗で終了へ進む決まりは、kanade の今の扱いのままである。

## Testing Strategy

実物の窓もキーボードも使わない。返事待ちは、受け取った `reply` を返すか持ったままにして作るので、時計と待ちが要らない。

- **`names_tests.rs`**: 名前を持つ 114 個の仮想キーと名前の対を、正典から写した一覧と等値で比べる。28・29・91・92・93・226・229 は数になる。0〜255 のどれも、左右を区別する 6 つの名前を返さない。160〜165 は `shift`・`control`・`alt` になる。
- **`run_tests.rs`**: 状態の移り方の表の、繰り返しの行を 1 行ずつ確かめる。`HoldKey` の 3 つの値が 1 つずつ違う場合と、`reply_state` の全部の写しも確かめる。
- **`key_press_tests.rs`**（`on_ghost_key_down` を直接呼び、届いた `RaiseEvent` を見る）:
  - A・Alt+Enter・Ctrl だけの押下で、名前・GET・Reference の 5 要素がそろい、受け手は偽を返す（1.1, 1.3, 1.4, 2.x, 4.6）。
  - 返事を持ったまま繰り返しを 2 回渡しても送らず、返した後の繰り返しの Reference2 が `2` になる（3.4, 3.5）。返事待ちの間の別のキーの最初の押下は、順に送られる（3.6）。
  - `NotSteady` を返した後の繰り返し・返信端を落とした後の繰り返しは送らず、次の最初の押下は送る（1.6, 5.6）。
  - 2 つの席の窓で、受けた席の受信端にだけ届く。押したまま移った先には届かない（1.5, 1.6）。バルーンの窓の Reference3（2.7）。
  - `break_key_run` の後の繰り返しは送らない。`engage` して離した後の Esc の繰り返しも送らない（1.6, 5.2）。
  - 門が閉じている間・起動の途中・台本が順番待ちの隠れた席・セッションが無い間・Alt+F4・Shift+Alt+F4 は送らない。送れない理由の記録が 1 行だけで、`vk` を持たない（4.4, 5.2, 5.3, 5.5）。
  - Ctrl+Alt+F4 は、Reference0 が `f4`、Reference4 が `ctrl,alt` で送る（4.4）。
  - 229 で Reference0 と 1 が `229`（5.4）。1 続きが無いときに繰り返しの印が付いた 229 は送らない（1.6）。送れた記録は `DEBUG`（5.7）。
- **`shortcut_tests.rs`**: 今のテストは `other_keys_are_not_consumed` のほか変えずに通る（7.3）。近道の繰り返しと、修飾キーを先に離した F12・F10 の繰り返しで、何も送らない（4.2）。先に F12 だけを押して送った後の近道でも同じ。
- **wintf**: 借用中の最初の押下で `key_down_world_busy` が 1 行出て、番号が進む。繰り返しでは出ない。非活性化で番号が進み、活性化では進まない（借用中も同じ）。今の `keyboard_tests.rs` は変えない。
- **areka-session**: `is_booting` が、門を結んだ直後は真、最初の台本か起動の終わりの後は偽、門の無い席では偽、起こし直した後は真になる。
- **areka-kanade**: 許す名前の等値の一覧。`OnKeyPress` の返事が今の台詞を置き換え、204 では置き換えない（3.1, 3.2）。今のマウスのテストは変えずに通る（7.3）。
- **実機**: M1〜M9 の測りの後、「紺野ややめ」で `f1` の台詞が出ること・押し続けたとき・メニューを Esc で閉じたときを見る。

## Security Considerations

打ったキーの列がふだんの記録に残らないようにする（`key_press` の「記録」）。ゴーストの窓に届いたメッセージだけを使い、キーボード全体の状態の監視・フック・`RegisterHotKey` は使わない。
