# 設計: reactor-cycle-first-open

## Overview

**目的**: 筋書き `cycle` が、メニューの開いたことを確かめてから閉じを頼むようにする。1 回目のメニューが遅くても 20 回とも開いた記録が残り、実機の試験 `present_cycle_opens_twenty_times_near_the_point_and_stops_cleanly`（以下 `present_cycle`）が続けて緑になる。

**使う人**: 実機の試験を回す areka の開発者。

**変わること**: reactor のスレッドが、メニューの開いたことを主スレッドへ知らせる。`PendingOutcome` に「開いたか」を読む口が 1 つ増え、読むのは筋書き `cycle` だけである。利用者のメニューの開き方・閉じ方・結果は変わらない。直す前に 1 回目の時間を測り、記録を残す。

### Goals

- `cycle` の閉じを「開いたと伝わってから 200 ms 後」にする。10 秒たっても開かなければ、記録を残して閉じを頼む。
- `present_cycle` が 5 回続けて緑になる。件数の判定は緩めない。
- 1 回目の時間を直す前に測り、利用者向けの直しが要るかを数字で決める。
- 約 1MB の説明書の試験を、説明書の名前の順によらず緑にする。

### Non-Goals

- 1 回目のメニューを速くすること。
- `block` ほかの筋書きの進め方を変えること。
- 測りのための新しい道具や、記録の新しい欄を足すこと。

## Boundary Commitments

### This Spec Owns

- 開いた知らせの道: `Event::PartOpened` と `PendingOutcome::opened`。
- 筋書き `cycle` の、開くのを待つ段と 10 秒の上限、開かなかった記録 `reactor_trial_not_opened`。
- `present_cycle` の「閉じた記録が 20 件」と「開かなかった記録が 0 件」の判定。
- `spawn_readme` が約 1MB の説明書を置くときの `readme.md` の扱い。
- 測りの記録 `.kiro/specs/reactor-cycle-first-open/measurements.md`。

### Out of Boundary

- メニューを組む・出す・閉じる処理（`menu.rs` の `open`・`build`・`close`・`on_closed`）。
- 本番の呼び手 `crates/areka/src/menu/reactor_show.rs`。読まないし、変えない。
- `api.rs`・`lib.rs`・`reactor_thread/app.rs`・`reactor_thread/window/`・`Cargo.toml`・`Cargo.lock`（同じウェーブの `readme-viewer` との約束）。
- 説明書の名前の順（`readme-viewer` が `readme_names.rs` で変える）。
- 机の運用（`doc/impl-watch.md`）。

### Allowed Dependencies

- 既にある線だけを使う: `EventSender`（送ると主スレッドの刻みを起こす）・`Foundation::pump`・`TickWaker`。
- 向きは `crates/areka` → `areka-reactor`。`areka-reactor` は筋書きを知らない。
- 新しいクレートは足さない。

### Revalidation Triggers

- `Event` の送る順（開いた知らせが、同じ番号の結果より先に着くこと）が変わったとき。
- 受け口を開くたびに新しく作る作りが変わったとき（前の回の知らせが混ざらない根拠である）。
- `reactor_part_opened`・`reactor_part_closed`・`menu_shown` の名前か欄が変わったとき（試験と測りが読む）。

## Architecture

### 今の作り

1 刻みの中の順は `pump` → `TrialRun::tick` である（`trial.rs:346` の `run.after(ReactorPumped)`）。

- `pump`（`foundation.rs:227-253`）は届いた知らせを着いた順に全部処理し、結果を受け口へ置く。
- `tick`（`trial.rs:362-386`）は受け口から結果を取り、`TrialScript::advance` を呼び、返った仕事（`Open`・`Close`）を行う。仕事があった間は同じ刻みでくり返す。
- 受け口は `open` のたびに新しく作られ、番号で引かれる（`foundation.rs:159-172`）。
- `EventSender::send` は送るたびに `areka_actor::delivered()` を呼び、主スレッドの次の刻みを起こす（`mod.rs:47-58`）。
- `TickWaker::wake_after` は最も早い時刻 1 つだけを預かる。`tick` は刻みのたびに預け直すので、10 秒の上限を預けた後でも、開いた後の 200 ms で起きる。

`on_opened`（`menu.rs:380-406`）は記録を残すだけで、主スレッドへは何も送らない。これが今の問題の元である。

### 決めたこと

| 決めること | 決定 | 理由 |
| --- | --- | --- |
| 開いた知らせの返し方 | `Event` に `PartOpened { ticket }` を足し、結果と同じ線で送る | 主スレッドが起き、着く順も結果と同じ線で決まる。共有の `static` に印を立てる案は、刻みを起こす仕組みが別に要り、テストどうしで値を分け合う |
| `on_opened` から送る道 | `mod.rs` の関数 `report_opened(ticket)` を直に呼ぶ | `host.rs:219`・`receiver.rs:208` が `super::notify_close_requested` を呼ぶのと同じ形である。`MenuPart::new` に 2 つ目の関数を渡す形は、`menu_tests.rs` も直すことになる。部品を落とした後は `on_opened` が `shown` を見つけられずに戻るので、送らないための仕組みは足さない |
| 筋書きが知る道 | `TrialScript` に関数 `poll(state, opened, outcome, now)` を足す。開いたことを先に、結果を後に扱い、`advance` を呼ぶ。`advance` の引数は変えない | 扱う順を画面なしで確かめられる。ほかの筋書きのテストを 1 行も直さずに済み、それが 4.2 の確かめになる |
| `tick` が受け口を読む形 | 「開いたか」と結果を 1 組で、くり返しのたびに読む | 「開いたか」だけをくり返しの外で読むと、前の回の印が次の回に効く。1 組なら、読む場所を誤ると結果の数え方も狂い、`present_cycle` が赤になる |
| 開かなかった記録 | `warn!`・`event="reactor_trial_not_opened"`・欄 `round`（1 から数えた回）と `limit_ms` | 試験は `reactor_trial_outcome` の行を数えるので、名前を分ける。待っても起きなかった異常で、筋書きは先へ進めるので `warn!` とする |

### 回の進み方

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Opening: 使えるようになったら開くよう頼む
    Opening --> Open: 開いたと伝わる
    Opening --> Closing: 10秒たつ 記録を残して閉じを頼む
    Open --> Closing: 200ミリ秒たつ 閉じを頼む
    Opening --> Idle: 結果が届く
    Open --> Idle: 結果が届く
    Closing --> Idle: 結果が届く
    Idle --> Done: 20回終えた または使えない
```

図は `cycle` だけのものである。結果が届いた `Idle` は、同じ呼び出しの中で次の回を開く（今と同じ）。`Done` へ移る条件も今と同じである。ほかの筋書きは `Opening` を通らない。

### 競り合いの扱い

| 場面 | 起きること | 要件 |
| --- | --- | --- |
| 開いた知らせと結果が同じ刻みに着く | `poll` は `on_opened` の後に `advance` へ結果を渡す。`advance` は段より先に結果を見るので、閉じを頼まずに次の回へ進む | 1.4 |
| 結果だけが着き、開いた知らせが無い | 同上。`Opening` から次の回へ進む | 1.4 |
| 前の回の知らせが、次の回を開いた後に着く | 知らせは番号で前の受け口を引く。その受け口は結果が置かれた時点で表から外れているので、何も起きない | 1.7 |
| 前の受け口が「開いた」のまま次の回へ移る | `Act::Open` が受け口を新しいものへ替える。`tick` は替えた後に「開いたか」と結果を 1 組で読み直すので、新しい受け口の「まだ」を見る | 1.7 |
| 上限と開いた知らせが同じ刻みに重なる | `on_opened` が先なので `Open` へ移り、200 ms 後に閉じる。開かなかった記録は出ない | 1.1・1.3 |
| 上限で閉じを頼んだ後に開いた知らせが着く | 段は `Closing` なので `on_opened` は何もしない | 1.3 |

上限の後に閉じを頼んでも結果が来なければ、次の回へは進まない。今と同じく子の自動終了で終わり、試験は赤になる。

### Technology Stack

新しいものは無い。Rust の標準ライブラリの `mpsc`、`tracing`、既にある `log-capture-kit`（テスト）だけを使う。

## File Structure Plan

新しいソースファイルは無い。

### Modified Files

本番:

- `crates/areka-reactor/src/bridge.rs` — `Event` に `PartOpened { ticket: Ticket }` を足す。
- `crates/areka-reactor/src/reactor_thread/mod.rs` — `report_part` の隣に `report_opened(ticket)` を足す。
- `crates/areka-reactor/src/reactor_thread/menu.rs` — `on_opened` の最後（記録の後）で `super::report_opened(ticket)` を呼ぶ。
- `crates/areka-reactor/src/ledger.rs` — `on_event` の何もしない腕を `Event::Notice(_) | Event::PartOpened { .. }` にする。
- `crates/areka-reactor/src/foundation.rs` — 受け口に「開いたか」を持たせ、`pump` で立て、`PendingOutcome::opened` を足す。
- `crates/areka/src/reactor/trial.rs` — `Phase::Opening`・`CYCLE_OPEN_LIMIT`・`TrialScript::{on_opened, poll}` を足し、`TrialRun::tick` は `poll` を呼ぶ。

テスト:

- `crates/areka-reactor/src/foundation_tests.rs` — テストを 2 本足す。`text_window`（101〜122 行）の近くには置かない（`readme-viewer` が触りうる）。
- `crates/areka/src/reactor/trial_tests.rs` — 既存の 1 本と補助 1 つを直し、4 本足す（同じ刻みの確かめは `poll` を呼ぶ）。
- `crates/areka/tests/reactor_real_run.rs` — 閉じた記録と `reactor_trial_not_opened` の件数の判定と、`spawn_readme` で `readme.md` を消す処理。

文書:

- `.kiro/specs/reactor-cycle-first-open/measurements.md`（新）— 測りの記録と、直した後の実機の結果。

どのソースも 1,000 行の目安に収まる（いちばん長い `reactor_real_run.rs` が 862 行 → 約 872 行）。

### 新しい知らせを見る所

`git grep` で確かめた。

| 所 | 影響 |
| --- | --- |
| `ledger.rs` の `match event` | 網羅の腕を 1 つ足す。`Event` を網羅する `match` はここだけ |
| `foundation.rs` の `stop` | `Ended` かどうかだけを見るので、止める途中に着いた知らせは読み捨てられる。直さない |
| `menu/reactor_show.rs`（右クリックと通知領域のメニュー） | `opened` を呼ばない。開いたときに主スレッドの刻みが 1 回増え、`poll_menu_outcome` は結果が無いことを見て戻る |
| `reactor_thread_tests.rs`・`host_tests.rs`・`receiver_tests.rs`・`ledger_tests.rs` | 特定の腕だけを見るので直さない |
| `tools/`・`.claude/`・`.github/` | reactor のメニューと筋書きの記録を読むものは無い |

## Components and Interfaces

| Component | 層 | 役目 | 要件 |
| --- | --- | --- | --- |
| `Event::PartOpened`・`report_opened` | `areka-reactor` の reactor のスレッド側 | 開いたことを送る | 1.1, 4.1, 4.3 |
| `Foundation::pump`・`PendingOutcome::opened` | `areka-reactor` の主スレッド側 | 知らせを、その番号の受け口へ置く | 1.1, 1.7, 4.4 |
| `TrialScript`・`TrialRun` | `crates/areka` の筋書き | 待つ・上限で進む・閉じる | 1.1〜1.7, 3.10, 4.2 |
| `present_cycle`・`spawn_readme` | 実機の試験 | 件数の判定と検体の置き方 | 2.1〜2.5, 5.1〜5.3 |
| 測りの手順 | 記録 | 直す前の時間を残す | 3.1〜3.9 |

### 開いた知らせ（`areka-reactor`）

```rust
// bridge.rs
pub(crate) enum Event {
    // 既存の腕はそのまま
    PartOpened { ticket: Ticket },
}

// foundation.rs
/// 受け口の中身。
#[derive(Default)]
struct Received {
    opened: bool,
    outcome: Option<Outcome>,
}
type Slot = Mutex<Received>;

impl PendingOutcome {
    /// 部品が画面に開いたことが伝わったか（結果を取った後も残る）。
    pub fn opened(&self) -> bool;
    // take の型と振る舞いは変えない
}
```

- `pump` は `Event::Notice` と同じように、帳簿へ渡す前に `PartOpened` を受ける。番号で受け口を引き、在れば `opened` を立てる。受け口が無い・落とされているときは何もしない。
- `opened` を立てても結果には触れない。`take` は今と同じく、結果をちょうど 1 回返す。
- 開く前に答えが決まる道（使えない・止まった）では、`opened` は `false` のままである。
- `on_opened` は `reactor_part_opened` を残した**後**に送る。開いた記録が必ず閉じの頼みより前に残る。記録の欄は変えない。

### 筋書き（`trial.rs`）

```rust
const CYCLE_OPEN_LIMIT: Duration = Duration::from_secs(10);

enum Phase {
    // 既存の段はそのまま
    /// 開いた知らせを待つ。`give_up_at` を過ぎたら、開かなかったと記録して閉じる。
    Opening { give_up_at: Instant },
}

impl TrialScript {
    /// 部品が開いたことを受ける。開くのを待つ段でなければ何もしない。
    fn on_opened(&mut self, now: Instant);

    /// 受け口から 1 組で読んだ「開いたか」と結果を受け、今行う仕事を返す。
    fn poll(
        &mut self,
        state: &FoundationState,
        opened: bool,
        outcome: Option<&Outcome>,
        now: Instant,
    ) -> Step;
}
```

- `advance` の `Phase::Idle` の腕から `Cycle` を分ける。`Cycle` は `Opening { give_up_at: now + CYCLE_OPEN_LIMIT }` へ移り、`Act::Open` と `wake_at = give_up_at` を返す。ほかの筋書きの腕は変えない。
- `Phase::Opening` は、`give_up_at` より前なら仕事を出さずに `wake_at = give_up_at` を返す。過ぎたら `reactor_trial_not_opened` を残し、`Closing` へ移って `Act::Close` を返す。
- `on_opened` は `Opening` のときだけ `Open { close_at: now + self.close_after() }` へ移る。その後は今の `Phase::Open` の腕がそのまま 200 ms 後に閉じる。
- `poll` は、`opened` が `true` なら `on_opened(now)` を呼び、その後に `advance(state, outcome, now)` を呼んで返す。`opened` は刻みのたびに `true` で渡るが、効くのは 1 回だけである。
- `TrialRun::tick` は、くり返しの頭で `self.pending` から `opened()` と `take()` を 1 組で読み、`advance` の代わりに `poll` へ渡す。片方だけをくり返しの外へ出さない。

### 実機の試験（`reactor_real_run.rs`）

- `present_cycle`: 閉じた記録が `CYCLE_ROUNDS` 件であることを確かめる（今は欄の有無だけを見ている）。`reactor_trial_not_opened` が 0 件であることも確かめる（開いた記録は残ったのに知らせが届かなかった回は、件数だけでは見つからない）。開いた記録と結果の 20 件、座標・前面・`WM_CLOSE`・止まりの上限・失敗の記録・終了コードの判定と、1 回目と 20 回目の開いた記録の出力は今のままである。
- `spawn_readme(true)`: `before_spawn` の中で `readme.txt` を書いた後に、同じフォルダの `readme.md` を消す。`readme.md` が無ければそのまま進む（`emo2.nar` は `/release` で公開版に差し替わり、無い版もありうる）。ほかの理由で消せなければ、隣の書き込みと同じように場所と理由で panic する。`ghost_folder()` は検体の写しを指すので、元の `emo2.nar` は変わらない。`spawn_readme(false)` は何もしない。

今の検体 `emo2.nar` は、ルートに `readme.txt` と `readme.md` の両方を持ち、descript に `readme` キーが無い（zip の中身で確かめた）。`readme.md` を消せば候補は `readme.txt` だけになるので、`readme-viewer` がどちらの順で先に着地しても、この試験は約 1MB の `readme.txt` を開く。

## 測りの手順（要件 3）

新しい道具は作らない。今ある試験が、要る行をそのまま出力する。

### 順番

1. **測り**: ソースを変える前に測り、`measurements.md` をコミットする。
2. **直し**: 決定論テストとともに直しをコミットする。
3. **確かめ**: 直した後の実機の走りを `measurements.md` に足す。

1 が済むまで、本番のコードも `reactor_real_run.rs` も変えない。測ったコミットの SHA を記録に書く。

### 走らせるもの

ビルドは机を取る前に済ませる（`cargo test -p areka --test reactor_real_run --test reactor_menu_real_run --no-run` と `cargo build -p areka-shiori-host --target i686-pc-windows-msvc`）。ロックされていない画面が要る。

| 要件 | 走り | 回数 | 読む行 |
| --- | --- | --- | --- |
| 3.1 | `--test reactor_real_run present_pick` | 3 | `[pick]` の `reactor_part_opened` の `open_ms`（1 本の子で開くのは 1 回だけ） |
| 3.2 | `--test reactor_menu_real_run winui3_menu_opens_on_right_click` | 3 | `[pick] shown`（`menu_shown`）と `[pick] opened`（`reactor_part_opened`）の行頭の時刻の差。`open_ms` も控える |
| 3.3 | `--test reactor_real_run present_cycle` | 3 | 緑か赤か。赤なら、落ちたときに出る子の全記録で、`reactor_part_opened` に無い `ticket`（0 が 1 回目） |

```bash
EXE="$AREKA_IMPL_WATCH_HOME/areka-impl-watch.exe"
"$EXE" request --id <識別> --repo areka --desk test --purpose "reactor-cycle-first-open 直す前の測り 約10分" --wait   # バックグラウンド
# granted test が出てから
LOG=target/reactor-cycle-first-open; mkdir -p "$LOG"
for i in 1 2 3; do
  AREKA_REACTOR_REAL_RUN=1 cargo test -p areka --test reactor_real_run present_pick -- --test-threads=1 --nocapture > "$LOG/before-pick-$i.log" 2>&1
  echo "pick $i exit=$?"
done
# 3.2 と 3.3 も同じ形で回す
"$EXE" return --id <識別>
```

見張り（`watch`）は先に立てておく（`doc/impl-watch.md` の 4 節）。1 本ずつ回し、測っている間はほかのビルドや試験を走らせない。生の記録は `target\reactor-cycle-first-open\` に置き、読んだ行だけを `measurements.md` へ写す。

### 時刻の差が表すもの

3.2 の差は、要件の「頼んでから開くまで」を測れる。根拠は次のとおり。

- `menu_shown` は、`open_part` が開く仕事を送った**直後**に主スレッドが残す（`reactor_show.rs` の `open_winui`）。送りと記録の間には、ほかの仕事が無い。
- `reactor_part_opened` は、開いたという WinUI の知らせを受けた後、窓を列挙して前へ出してから残る。差にはその分（数 ms の見込み）も入る。
- 2 つの行は同じプロセスが同じ時計で付けるので、引き算できる。
- `open_ms` は reactor のスレッドが仕事を受けてから数えるので、送ってから受けるまでの待ちが入らない。差は入る。
- 試験は土台が使えるようになり、起動の台詞が済んでから右クリックするので、起動の混み合いは入らない。

差に入らないのは、右クリックから `menu_shown` までの時間である。この間に areka は項目名を SHIORI へ問い合わせる（上限 1 秒）。長さはゴーストしだいで、メニューの部品の遅さではないので、3.2 の値に足さない。`measurements.md` にこの断りを書く。

### 線と次の手

3 回のうち最大の値を線と比べる。1 回でも越えたら「越えた」とみなす。337 ms も過去の最大なので、同じ物差しになる。3.3 が 3 回とも緑なら、「再現しなかった」と書く。

| 結果 | すること | 要件 |
| --- | --- | --- |
| 3.1 が 337 ms 以内 | 1 回目の時間は `version-info-menu` より前からあった幅の内だ、という結論を書く | 3.6 |
| 3.2 が 1 秒以内 | 利用者向けの直しは要らない、という結論を書く | 3.8 |
| どちらかが線を越えた | 排他テストの机を取り、取れた後にほかのセッションへ、ビルドと試験を待つようメッセージで頼む。重いビルドの切れ目を 30 分まで待ち、越えたほうを 3 回測り直す。CPU の様子も控える。以下はその値で判断する | 3.4 |
| まだ越えている | 同じ持ち時間の中で、今の main・`deea66d73`・`f4274d0dd` を交互に、3.1 と同じ `present_pick` で 3 回ずつ測り、どの着地で遅くなったか（分からなければ「特定できない」）の結論を書く | 3.5 |
| 3.2 がまだ 1 秒を越えている | `build`・`ShowAt`・`ShowAt` の戻りから開いたという知らせまで、の 3 つに一時の記録を足し、同じ持ち時間の中で内訳を測る。この記録はコミットしない。速くするかどうかを開発者の決めとして挙げる | 3.7 |
| 3.1 が 700 ms を越えている | `block` も同じ理由で赤になりうることを書き、扱いを開発者の決めとして挙げる | 3.9 |

排他テストの机だけの測りで線を越えたら、机を申し込む前に、古い 2 つと、内訳の記録を足した今の main（3.2 が越えたときだけ）をビルドしておく。測り直しでもひとり占めの机は取らない。3 つの版を交互に測るので、続いている負荷はどの版にも同じようにかかる。1 本だけに当たった負荷は見分けられないので、差が揺れに埋もれたら「特定できない」と書く。古いコミットは、 `git worktree add --detach target/wt-<SHA> <SHA>` で作り、それぞれの `target` へ試験と 32bit の仲介をビルドする。今の枝は切り替えない。済んだら `git worktree remove` で消す。検体 `emo2.nar`・依存・`real-run-kit` は `deea66d73` から今まで変わっておらず、`present_pick` と `open_ms` はどちらのコミットにもある。

どの結果でも、`cycle` の直し（要件 1）は同じである（3.10）。

### `measurements.md` に書くもの

走りの条件（日時・SHA・ビルドの種類・机・Windows App Runtime の版）、3.1〜3.3 の値の表と元の行、線との比べと結論、開発者の決めが要るもの（無ければ「無し」と書く）、直した後の実機の結果（2.1・4.6・4.7）。

## Requirements Traceability

| 要件 | 満たすもの |
| --- | --- |
| 1.1, 1.2 | `Event::PartOpened` → `PendingOutcome::opened` → `TrialScript::on_opened` → `Phase::Open` |
| 1.3 | `Phase::Opening` の `give_up_at`・`reactor_trial_not_opened` |
| 1.4 | `advance` が結果を段より先に見る順 |
| 1.5, 1.6 | `advance` の終わりの決まり（変えない） |
| 1.7 | 受け口ごとの `opened`。`Act::Open` が受け口を替える |
| 2.1 | 直した後に `present_cycle` を 5 回続けて走らせる |
| 2.2, 2.3 | `present_cycle` の 3 つの件数の判定。回し直しや 1 回目の除外は入れない |
| 2.4, 2.5 | `present_cycle` の今の判定と出力（変えない） |
| 3.1〜3.9 | 「測りの手順」と `measurements.md` |
| 3.10 | 筋書きの進み方は測りの結果を見ない |
| 4.1, 4.4 | `reactor_show.rs`・`menu.rs` の開く処理と閉じる処理・`PendingOutcome::take` を変えない。`foundation_tests.rs` |
| 4.2 | `advance` のほかの筋書きの腕を変えない。今のテストを直さずに緑のまま通す |
| 4.3 | `reactor_part_opened`・`reactor_part_closed` の行を変えない。`present_cycle` が欄を確かめる |
| 4.5 | 「Testing Strategy」の決定論テスト |
| 4.6, 4.7 | 「Testing Strategy」の実機の確かめ |
| 5.1, 5.2, 5.3 | `spawn_readme` |

## Error Handling

- **開かない**: 10 秒で `warn!` を残し、閉じを頼む。試験は開いた記録が 20 件に足りず、赤になる。
- **開けなかった（`Failed`）・使えない・止まった**: 結果が届くので、今と同じ道で次の回へ進むか終わる。
- **知らせを送れない**: 主スレッドが `Foundation` を落とした後だけ起きる。`EventSender::send` の今の扱い（読み捨て）に従う。

## Testing Strategy

### 決定論テスト

`trial_tests.rs` は状態機械に時刻を渡すので、時間を待たない。

| テスト | 扱い | 確かめること | 要件 |
| --- | --- | --- | --- |
| `cycle_closes_two_hundred_milliseconds_after_opening` | 直す | 頼んで 200 ms・9,999 ms たっても閉じない。`on_opened` の 199 ms 後は閉じず、200 ms 後に閉じる | 1.1, 1.2 |
| `drive_until_finished`（補助）と `cycle_opens_closes_and_receives_twenty_times_then_ends` | 補助だけ直す（開いた後に `on_opened` を呼ぶ） | 20 回の開く・閉じるで終わる | 1.5 |
| `cycle_records_and_closes_when_the_menu_never_opens` | 足す | 10 秒ちょうどで閉じを出し、`WARN` の `reactor_trial_not_opened` を 1 件残す（`round=1`）。`reactor_trial_outcome` は出ない。その後の `on_opened` では何も起きず、結果が届くと次の回を開く | 1.3 |
| `an_outcome_before_the_opening_moves_on_without_closing` | 足す | 待つ段で結果だけが届いても、`poll` に「開いた」と結果を同時に渡しても、出る仕事は次の `Open` だけ。同時に渡した後の次の回は、`opened` が `false` のまま 200 ms たっても閉じない | 1.4 |
| `a_new_round_waits_for_its_own_opening` | 足す | 2 回目を開いた後、`on_opened` を呼ばないまま 200 ms たっても閉じない | 1.7 |
| `an_opening_does_not_change_the_other_scenarios` | 足す | `Pick`・`Probe`・`Block` は、`on_opened` を呼んでも起きる時刻と仕事が変わらない | 4.2 |
| `unavailable_ends_every_scenario_after_one_open` | そのまま | 使えないときは 1 回で終わる | 1.6 |

`foundation_tests.rs` は、偽の本体が知らせの送り口をテストへ渡し、テストが `PartOpened` を送ってから `pump` を 1 回呼ぶ。画面は使わない。使えるようになるのを待つ所は今ある補助 `usable` に任せ、結果を時間に頼らせない。

| テスト | 確かめること | 要件 |
| --- | --- | --- |
| `an_opening_is_seen_only_by_its_own_receiver` | 2 つ開いて 1 つ目の知らせだけを送ると、1 つ目だけが `opened`。どちらも結果はまだ無い | 1.1, 1.7 |
| `an_opening_leaves_the_single_outcome_as_it_was` | 開いた知らせと結果を続けて送り、`opened` を読まずに `take` すると、結果がちょうど 1 回返る。結果の後に着いた知らせは何も変えない | 1.4, 4.4 |

`ledger.rs` の腕は、`pump` が先に受けるので本番では通らない。専用のテストは足さない。

`TrialRun::tick` が受け口を 1 組で読んで `poll` へ渡す所は、`Foundation` を画面なしで起こす口が `crates/areka` から見えないので、実機の `present_cycle` で確かめる。配線が抜けると毎回 10 秒待つので赤になり、1 組をくり返しの外で読むと同じ結果を 2 度数えるので赤になる。くり返し全体を切り出して偽の受け口で試す形は、テストのためだけの差し込み口が増えるので取らない。

回し方: `cargo test -p areka-reactor`・`cargo test -p areka`（机は要らない）。

### 実機の確かめ（直した後）

排他テストの机を取り、1 本ずつ回す。どれもバックグラウンドで走らせ、出力を `target\reactor-cycle-first-open\` に残す。

1. `present_cycle` を続けて 5 回。5 回とも緑であること（2.1）。1 回目と 20 回目の開いた記録を `measurements.md` へ写す（2.5）。
2. `reactor_real_run` の全部を 1 回（4.6）。約 1MB の説明書の試験もここに入る（5.1）。記録の `readme_window_loaded` の `bytes` が 1 MiB 以上であることを試験が確かめる。
3. `reactor_menu_real_run` の全部を 1 回（4.6）。右クリックのメニューが今までどおり開いて閉じることを見る（4.1）。

2 と 3 で関係の無い試験が赤になったら、その試験だけをもう 1 回走らせる。それでも赤なら `measurements.md` の申し送りに残す（4.7）。`present_cycle` の赤は関係の無い赤に数えない。
