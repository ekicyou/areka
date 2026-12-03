# ギャップ分析: instant-to-interrupt-ticks

> **範囲の絞り直し（要件の議論）**: この分析は、本番のコードの「今」を全部 dola の時計へ寄せる下書きの要件に対して書いた。要件の議論で、範囲を「dola の時刻とほかの時計が出会う所」だけ（刻みを起こす仕組み `tick_wake`／`decide_tick` が締め切りを dola の時刻で預かること・`balloon_visibility_phase.rs` と `frame/scale_text.rs` の `Instant` への写し替えをなくすこと・`QueryUnbiasedInterruptTime*` を呼ぶのは dola の時計の 1 か所だけ、の番人）に絞った。§2.2 の表のうち、それ以外の行（入力・所要時間・診断・IPC の `GetTickCount64`・待ちの予算など）と、§4 の案 D・§6 の 3〜8 は範囲の外になった。§6 の 9〜10 は今も効く。その後の議論で、機械の検査は置かないと決めた（§2.6・§4 の案 G も範囲の外）。刻みを起こす仕組みの口は、dola の締め切りの `TimePoint` の口と、dola と関係ない呼び手の「長さ」の口の 2 つ。

（2026-12-03・ワークツリー `claude/kiro-start-instant-to-interrupt-ticks-d9611d`・HEAD `e08664db` の実測。要件は `requirements.md`（未承認）。決めは書かず、材料と選べる形だけを並べる。）

## 1. 要約

- **付け替えの相手は本番のコードで 43 ファイル・13 の crate**（wintf 14・`areka-runtime` 6・`areka-session` 4・本体 8・`areka-input` 2・`areka-emo-present`・`areka-kanade`・`areka-sylphya`・`areka-nar`・`areka-user-data` 各 1・`areka-shiori-client` 2・`areka-shiori-host` 1・`areka-shiori-host-ipc` 1）。暦の時刻は 4 ファイル 5 か所。型の付け替えで書き直しの要るテスト・テストの支え・examples は約 100 ファイル。
- **dola の側に足りない変換がある**: `Duration` → `TimeSpan` の変換（`from_std` に当たるもの）と「今からの経過」を取る口が無い。`TimeSpan::to_std()` はあるので、ログの単位と切り捨て（`as_millis`・`as_micros`）は `to_std()` を通せば今と同じに保てる。
- **仮定 E の前提が実測と合わない**: `spine_wait.rs` は `areka-runtime` の `#[cfg(any(test, feature = "test-support"))] pub mod spine` の子で、本番のビルドには入らない。`wait_until*` を本番のコードから呼ぶ所は 0 件。要件の「本番のコード」の定義では、テストの支えにあたる。
- **番人の形は 2 案とも作れる**: clippy の `disallowed_methods` は、名前を付け替えた輸入と値として渡す形（`observe.then(Instant::now)` が本番に 4 か所ある）も、名前の解決で見つける（clippy の UI テストで確かめた）。`cfg(test)` と `test-support` も、コンパイルの条件どおりに外れる。源の走査は今ある部品（`workspace_scan`）で作れて全体テストに乗るが、`#[cfg(test)]`・`test-support` の境は字面で推すしかない。
- **最下層の crate と helper へ dola を足すと、時刻と関わらない 8〜9 の crate を新しく引き込む**（serde・serde_derive・interpolation・rand・rand_core・chacha20・getrandom・cpufeatures・cfg-if）。`Cargo.lock` に新しい外の crate は増えない。それでも要件 5 の 8 には反する。

## 2. 今の姿（実測）

### 2.1 dola の時刻の土台（`dola-interrupt-ticks` が作ったもの）

- `crates/dola/src/time/clock.rs`: `pub fn now() -> TimePoint`（`#[cfg(windows)]`・`QueryUnbiasedInterruptTimePrecise`・`u64`→`i64` は `try_from` で端へ張り付け）。
- 型: `TimePoint(i64)`・`TimeSpan(i64・0 以上)`・`TimeDelta(i64・符号つき)`。1 は 100ns。
  - `TimePoint`: `from_ticks`・`as_ticks`・`checked_add`・`span_since(earlier) -> Option<TimeSpan>`・`+ TimeSpan`／`- TimeSpan`（端で止まる）・`TimePoint - TimePoint -> TimeDelta`。
  - `TimeSpan`: `try_from_ticks`・`from_millis(u32)`（const）・`try_from_millis(u64)`・`try_from_secs_f64`・`to_std() -> Duration`（ちょうどの値）。
  - `TimeDelta`: `to_span()`・`from_millis_saturating`。
  - テストの組み立て `dola::time::testing::{at_ms, ms, delta_ms}`（機能 `test-support`）。
- **無いもの**（Missing）:
  - `Duration` → `TimeSpan` の変換。今の締め切りの長さはほとんど `Duration` の定数（`EXIT_WAIT_LIMIT`・`MAX_WAIT`・`query_timeout`・`RENAME_PATIENCE_LIMIT`・ツールチップの遅れの設定など）。
  - `TimeSpan` をミリ秒やマイクロ秒で読む口。`to_std().as_millis()` で代わりになる。
  - 「ある時刻から今までの長さ」（`Instant::elapsed` に当たるもの）。`dola::now().span_since(t)` は `Option` を返す。
  - 要件は「dola の公開の口の形を崩さずに、使う側で組む」としている。足りない変換を dola に足すのか、使う側の小さな関数で組むのかは議題にする（§6 の 5）。

### 2.2 本番のコードの「今」の読み取り（テスト・テストの支え・道具の crate を除く）

| crate | ファイル（行数） | 読み方 | 種類 |
|---|---|---|---|
| wintf | `ecs/world/tick_wake.rs`（358） | 公開の `arm_deadline(Instant)`／`take(Instant)`。中で `epoch: OnceLock<Instant>` からのナノ秒へ変える | 締め切り（公開の口） |
| wintf | `ecs/world/mod.rs`（677） | 公開の `decide_tick(now: Instant)`・`Instant::now()` を 4 か所 | 締め切り・刻みの所要時間 |
| wintf | `runtime/tick_bridge.rs`（641） | `&mut Instant::now`（値として渡す）・`decide_tick(Instant::now())` | 締め切り |
| wintf | `ecs/world/tick_diag.rs`（361） | 公開の `record_skipped`／`take_window`／`maybe_close(now: Instant)` | 診断 |
| wintf | `ecs/window/transition_diag.rs`（854） | 公開の `TickStart(pub Instant)`・`begin_tick(.., Instant)`・スレッド局所の `Cell<Option<Instant>>` | 診断 |
| wintf | `ecs/window/command.rs`（**945**） | `observe.then(Instant::now)` を 3 か所 | 計測 |
| wintf | `ecs/window_proc/window_pos.rs`（528） | `observe.then(Instant::now)` | 計測 |
| wintf | `ecs/graphics/systems/render.rs`（412） | `record.then(Instant::now)`・`elapsed_us(Option<Instant>)` | 計測 |
| wintf | `ecs/drag/dispatch.rs`（332）・`drag/state/mod.rs`（486）・`drag/accumulator.rs`（221） | 公開の出来事の欄 `pub timestamp: Instant`（3 つ）・`start_time: Instant` | 入力の時刻 |
| wintf | `ecs/tooltip/mod.rs`（391）・`system.rs`（552）・`turn.rs`（440） | `Instant::now()` を 4 か所・`wake_at(deadline, now) -> Instant`・`StepInput.now`・`ArmDeadline(Instant)` | 入力の時刻・遅れ |
| areka-runtime | `balloon_visibility_phase.rs`（831）・`frame/scale_text.rs`（330） | `tick_wake::arm_deadline(Instant::now() + wait)` | 締め切り |
| areka-runtime | `frame.rs`（469）・`frame/switch.rs`（720）・`skin_switch.rs`（154）・`switch_assets.rs`（276） | 所要時間（`last_drain: Duration`・`committed_at: Instant`・`swap_ms` は `as_secs_f64()*1000.0`） | 計測とログ |
| areka-session | `exit_wait.rs`（200） | `deadline.saturating_duration_since(Instant::now())`・待ちの所要時間 | 締め切り・ログ |
| areka-session | `ghost_switch.rs`（**970**）・`ghost_session_runtime.rs`（164）・`session_end.rs`（192） | 所要時間（ms） | ログ |
| areka | `menu/trigger.rs`（580） | `PendingQuery.deadline: Instant`・`poll_step(.., now: Instant)` | 締め切り |
| areka | `main.rs`（624） | `areka_kanade::WaitBudget { started: Instant::now(), .. }` | 終わりの待ちの予算 |
| areka | `perf_thread_report.rs`（509）・`file_drop.rs`（349）・`install/worker.rs`（458）・`mcp/check_script.rs`（77）・`mcp/dump_balloon.rs`（232）・`mcp/dump_surface.rs`（488） | 所要時間（ms・µs）。`dump_surface` は `carry: Duration` を足し合わせる | 計測とログ |
| areka-input | `lib.rs`（580） | `MouseWiring::new` の既定の時計＝`Instant` からの経過 ms（`now_ms: Box<dyn FnMut() -> u64>`。使う所は 18） | 入力の時刻 |
| areka-input | `char_watch.rs`（297） | `tick_wake::arm_deadline(Instant::now() + (until_ms - now_ms))` | 締め切り |
| areka-emo-present | `presenter/timing.rs`（343） | `FrameTiming` の段ごとの `Instant::now()`（説明に「段あたり数十 ns」とある） | 計測 |
| areka-kanade | `shiori/probe.rs`（299） | 公開の `WaitBudget { pub started: Instant, pub limit: Duration }`・`started.elapsed()` | SHIORI の待ちの予算 |
| areka-sylphya | `store/backend.rs`（509） | `enum Clock { Real(Instant), Manual(..) }` の `Real` | 記憶の置き場のやり直し |
| areka-nar | `install.rs`（766） | `rename_patiently` の `Instant::now() + patience` | 書庫の名前の付け替えのやり直し |
| areka-user-data | `copy.rs`（240） | 写しの所要時間（`stats.millis`） | ログ |
| areka-shiori-client | `parent_window.rs`（463） | helper の起動の待ちの `Instant::now() + timeout` | 締め切り |
| areka-shiori-client | `host_inbox.rs`（365） | `GetTickCount64()`。`classify_inbox(.., now_tick: u64)`・`answer_query` | IPC の締め切り（親） |
| areka-shiori-host | `relay_host.rs`（156） | `frames::query_deadline(GetTickCount64(), ..)` | IPC の締め切り（helper） |
| areka-shiori-host-ipc | `frames.rs`（193） | 純粋な `query_deadline(now_tick: u64, ..)`・`remaining(now_tick, deadline)`（単位は ms） | IPC の締め切りの計算（時計は読まない） |

- **brief の一覧との違い**: brief の「wintf 16・`areka-runtime` 7」と比べて、実測は wintf 14・`areka-runtime` 6。`drag/systems.rs`・`clickthrough/monitor.rs` の `Instant` は `#[cfg(test)] mod tests` の中だけだった。`areka-actor/reply.rs`・`areka-shiori-client` の `job.rs`／`lifecycle.rs` も、テストのモジュールの中だけだった。`areka-emo-text/actor.rs`・`areka-sakura/lib.rs` は説明の文だけ。
- **今、2 つの時計が混ざっている所**: `areka-input/char_watch.rs` は、差し込まれた `now_ms`（構築のときの `Instant` からの ms）と、新しく読んだ `Instant::now()` を足し合わせて締め切りを作っている。テストで偽の時計を入れると、2 つの物差しが混ざる。
- **値として渡す形**（要件 7 の 7）が本番に実在する: `command.rs`×3・`window_pos.rs`・`render.rs` の `observe.then(Instant::now)`、`tick_bridge.rs` の `&mut Instant::now`。
- **`#[cfg(test)]` が関数の中にある本番の関数**: `areka-nar/install.rs` の `rename_patiently` は、`patience` と `ON_RENAME_REFUSED` を文の単位の `#[cfg(test)]` で切り替える。`Instant::now()` の読み取り（739・742 行）は本番の側にある。

### 2.3 暦の時刻（要件 6 の許す所の候補）

| ファイル | 読み方 | 使い道 |
|---|---|---|
| `areka-session/src/log_history.rs` 347・543 行 | `GetLocalTime` | ログの履歴の現地の日時（分まで・秒まで） |
| `areka/src/install/fetch_url.rs` 242 行 | `SystemTime::now()` | 取り寄せの作業の古いファイルを片付ける（ファイルの更新日時と比べる） |
| `areka-user-data/src/copy.rs` 64 行 | `SystemTime::now()` | 棚の古い作業フォルダを片付ける（更新日時と比べる） |
| `areka-nar/src/install.rs` 124 行 | `SystemTime::now()` | 作業フォルダを作り、残っている退避を保持するか決める（更新日時と比べる） |

- tracing の日時は `tracing-subscriber` の中で読まれ、ワークスペースの源には現れない。`FormatTime`／`with_timer` の自作も無い。
- `GetLocalTime` は、この調べの時点では要件 7 の 1 の番人の語の例に入っていなかった（要件の議論で入れた）。暦の時計の口（`GetLocalTime`・`GetSystemTime*`・`SystemTime::now`）を番人の語に入れて一覧で許すのか、語から外すのかは決まっていない（§6 の 7）。

### 2.4 「待ちの部品」（`spine_wait.rs`）の実際の位置

- `crates/areka-runtime/src/lib.rs` 64〜65 行: `#[cfg(any(test, feature = "test-support"))] pub mod spine;`。`spine.rs` 317 行で `#[path = "spine_wait.rs"] mod wait;`。
- `areka-runtime` の機能 `test-support` を有効にしているのは `[dev-dependencies]` だけ（`areka-input`・`areka-session`・`areka-runtime` 自身）。本番の依存の表で `test-support` を有効にする crate は無い（manifest を全部当たった）。`areka` の本体は `areka-runtime` を機能なしで引く。
- 非テストのコードから `spine_wait::wait_until*`／`wait_recv`／`run_bounded*`／`settle_bounded`／`join_*_bounded` を呼ぶ所は **0 件**。呼び手はすべてテストと `runtime_tests/spine*.rs`（本体の `#[cfg(test)]` の木）。
- よって仮定 E の「`spine_wait` は本番のコードの中にある」は、要件の「本番のコード」の定義（`test-support` の下だけで開くものは含まない）と食い違う。`tech.md` の「テストの中で相手を待つときは待ちの部品を通す」の決まりとも合わせて、議題にする（§6 の 1）。

### 2.5 プロセスをまたぐ締め切り（IPC）

- 枠の形: `encode_host_query(seq, deadline: u64, text)`。8 バイトの欄の中身は今は `GetTickCount64` の ms。`query_deadline(now_tick, timeout) = now_tick + (timeout - QUERY_GUARD).as_millis()`。`remaining` は ms の差を `Duration::from_millis` へ変える。
- 親の `host_inbox.rs` は `overdue_ms = now_tick - deadline` をログの欄に出す（要件 4 の 2 の「欄の名前と単位」が当たる）。
- `QueryUnbiasedInterruptTimePrecise` に替えれば、同じ 8 バイトのまま中身を 100ns の値に変えられる（u64 に収まる）。枠の大きさは変わらない。単位が変わるので、ms で出す `overdue_ms` は 10,000 で割る変換が要る。
- `areka-shiori-host-ipc` の締め切りの関数は時計を読まない純粋な関数。**時計を読むのは helper（`relay_host.rs`）と親（`host_inbox.rs`）の 2 か所だけ**。ipc の crate は単位を替えるだけでよく、dola を引く必要は必ずしも無い（§4 の案 D-3）。
- 一次資料（learn.microsoft.com）:
  - `QueryUnbiasedInterruptTimePrecise`: "The unbiased interrupt-time count does not include time the system spends in sleep or hibernation."（最小は Windows 10・Kernel32.dll）。
  - QPC（"Acquiring high-resolution time stamps"）: QueryPerformanceCounter "returns the total number of ticks that have occurred since the Windows operating system was started, including the time when the machine was in a sleep state such as standby, hibernate, or connected standby."
  - Rust std の `Instant` の説明（手元のツールチェーン 1.100.1 の `library/std/src/time.rs`）: Windows では QueryPerformanceCounter。「system suspends を経過として数えるかは決めていない（プラットフォームと Rust の版で変わる）」とある。
  - **結論**: 今の `Instant`（Windows では QPC）は眠りの間も進み、dola の時計は進まない。仮定 C の見込み（眠りを挟む待ちだけ、起きた後の残りが長くなる）は一次資料と合う。`GetTickCount64` が眠りの間も進むことは、この調べでは一次資料で確かめていない（Research Needed。仮定 B の振る舞いの差の説明にだけ効く）。

### 2.6 番人の土台

- ワークスペースに `clippy.toml` も `[lints]` も無い。源の中に `#![deny]`／`#![forbid]` も無い。
- `tools/test-all.ps1`（122 行）に clippy の段は無い。`x64 workspace tests`（`cargo test --workspace`）・`i686 tests (host-32)`・道具の自分の検査が並ぶ。
- ワークスペースの clippy は既存の指摘で赤（spec `clippy-199-lints`・未着手。その brief は「`test-all.ps1` に clippy の段を足すか」を議題として残している）。ツールチェーンは rustc／clippy 1.100.1。
- 源の走査の番人の前例（`crates/log-capture-kit/tests/`）:
  - `workspace_scan/mod.rs`（789 行）: ファイルの列挙・コメントと文字列の除去（`strip_comments`）・左端をそろえる語の走査（`scan_tokens`）・許す所の表の照らし合わせ（`unlisted`・`stale_entries`・`allowed_paths_without`）・番人のファイル自身が語を逐語で書かない縛り（`files_that_must_not_spell_the_tokens`）。
  - `temp_path_guard_test.rs`（563 行）: 語は `concat!` で 2 片から組む。表から 1 行外すとその 1 件だけ赤になる較正・表の全行に今も当たりがある較正・空振りでないことの較正。要件 7 の 5 と 5 は、この形がそのまま当たる。
  - `sync_send_guard_test.rs`（310 行）: `is_production_source`（`crates/<x>/src/` の下で、`tests`／`examples` の下でなく、`_tests.rs`／`_test_support.rs` でない）と、`inline_test_mod_lines`（ファイル直下の `#[cfg(test)]` の次の `mod x {` から、列 0 の `}` まで。rustfmt の形に頼る）。
  - `areka-nar/src/lib_tests.rs`: crate ごとの字面の見張り（`miniz_oxide::deflate` を綴らない）の前例。
- 道具・テスト専用の crate の見分けは、各 `Cargo.toml` の `publish = false # 理由` の行に書いてある（「テストだけが使う道具」＝`crash-report-kit`・`log-capture-kit`・`real-run-kit`・`sample-ghost-kit`・`temp-path-kit`。「開発の道具」＝`areka-impl-watch`・`surface-compare`。「試験用の DLL」×4。「調査の道具」＝`ukadoc-survey`。「試し掘りの場」＝`pilot`）。出荷するのは `areka-mcp-bridge`・`areka-shiori-host` と本体の部品。

### 2.7 dola の依存（helper と最下層に足したときに増えるもの）

`cargo tree -e normal --offline` の実測。dola を本番の依存に足すと、木に新しく入る crate:

| 足す先 | 新しく入るもの |
|---|---|
| `areka-sylphya` | serde・serde_derive・interpolation・rand・rand_core・chacha20・getrandom・cpufeatures・cfg-if |
| `areka-shiori-host-ipc`（→ helper `areka-shiori-host`・x64／arm64／i686） | 同上の 9 つ |
| `areka-shiori-client` | cfg-if を除く 8 つ |
| `areka-nar` | 8 つ＋windows |
| `areka-user-data`（→ 中継 `areka-mcp-bridge` の exe にも入る） | 9 つ＋windows |

- どれも `Cargo.lock` には既にある（新しい外の crate は 0 個＝要件 1 の 5 は満たす）。
- 時刻と関わらないのは、補間・乱数・直列化の 9 つ。要件 5 の 8 にそのまま当たる。
- `areka-emo-present`・`areka-input` は wintf を通して dola を既に木に持つ（足しても増えない）。
- i686 で dola をビルドしたことは無い（今の i686 の段は host と host-ipc だけ）。dola の `windows` はターゲット限定の依存で、helper は既に `windows` 0.62 を引いている。危険は低いが、確かめてはいない（Research Needed）。

### 2.8 1,000 行の上限に近い、触るファイル

- `wintf/src/ecs/window/command.rs` 945（`observe.then(Instant::now)` が 3 か所）。
- `areka-session/src/ghost_switch.rs` 970（所要時間 1 か所。`ghost-switch-balloon-fallback` の申し送りで、段の並びは保つ）。
- 次に近いのは `transition_diag.rs` 854・`balloon_visibility_phase.rs` 831・`areka-nar/install.rs` 766・`frame/switch.rs` 720。
- 付け替えの大半は型の名前の差し替えで、行は増えない。増えうるのは、`elapsed()` の 1 行を `dola::now().span_since(t).unwrap_or_default().to_std()` のように展開する所。小さな変換の関数をどこかに 1 つ置けば、行は増えない（§6 の 5 と同じ論点）。
- 番人を `log-capture-kit/tests/` に源の走査で置くなら、新しいファイルになる（今ある番人の大きさ 300〜900 行と同じくらい）。

## 3. 要件と今ある物の対応

| 要件 | 今ある物 | ギャップ |
|---|---|---|
| 1.1〜1.4 「今」は dola だけ | `dola::now()`・型 | **Missing**: 43 ファイルの付け替え。**Constraint**: wintf の公開の口（§2.2）が `Instant` を出している |
| 1.5 外の crate を足さない | Cargo.lock に揃っている | 満たせる（新しい crate を作る案でも、外の crate は増えない） |
| 2.1〜2.2 締め切りの型・待つ API の所でだけ `Duration` へ | `TimeSpan::to_std()` | **Missing**: `Duration`→`TimeSpan` の変換 |
| 2.4 刻みの判定が同じ | `tick_wake` は ns、`decide_tick_with(now)` の口 | **Constraint**: `tick_wake` の内部の分解能が ns から 100ns に変わる（100ns 未満の差の締め切りで、判定が変わりうる）。今の epoch（`OnceLock<Instant>`）は要らなくなる |
| 2.5 眠りを数えない | QUITP の性質（一次資料で確かめた） | 無し |
| 2.6 `DwmFlush` | 触らない | 無し |
| 3.1〜3.4 入力の時刻 | wintf のドラッグ・ツールチップの `*_with(now)` の口、`areka-input` の `with_clock` | **Unknown**: `areka-input` の ms の相対の時計（使う所 18）を、`TimePoint` に替えるのか、相対の ms を dola の時計から作るのか（§6 の 6） |
| 4.1〜4.5 所要時間 | `Duration::as_millis`／`as_micros`／`as_secs_f64` | `to_std()` を通せば単位と切り捨てを保てる。**Unknown**: 所要時間の値を `Duration` のまま持つか、`TimeSpan` にするか |
| 5.1〜5.7 IPC | 純粋な `query_deadline`／`remaining` | **Missing**: 単位（ms→100ns）と、helper／親の 2 か所の時計の読み取り。`overdue_ms` の変換 |
| 5.8 時刻と関わらない依存を足さない | 無し | **Constraint**: dola は 9 つの依存を連れてくる（§2.7）。形が決まっていない（§4 の案 D） |
| 6.1〜6.4 暦の時刻と許す所 | 4 ファイル 5 か所（§2.3） | **Unknown**: `GetLocalTime` を番人の語に入れるか |
| 7.1〜7.8 番人 | `workspace_scan` の部品、前例の番人 | **Missing**: 番人そのもの。**Constraint**: clippy は全体テストに無く、ワークスペースでは赤（§4 の案 G） |
| 8.1〜8.4 テストの決定論 | `decide_tick_with`・`take(now)`・`*_with(now)`・`Clock::Manual`・`with_clock` | 型の書き換えが約 100 のテストのファイルへ及ぶ。`spine_wait` の偽の時計の口は §6 の 1 次第 |
| 9.1〜9.2 `tech.md` | 「dola クレート依存」の節（dola を引く crate の一覧） | **Missing**: 時計は 1 本の決まり・番人の置き場 |
| 9.3 1,000 行 | 番人（`file_length_guard_test.rs`） | **Constraint**: §2.8 の 2 つのファイル |
| 9.4 wintf の公開の口 | — | **Constraint**: crates.io に出す wintf の口が変わる（0.x の版の中での壊す変更）。`wintf/examples/tooltip_demo.rs` と、`tooltip/mod.rs` の `//!` の例の文も直す |

## 4. 実装の形の選択肢

### 案 A（直接の付け替え）: 今の場所で型を替える

- `Instant` → `TimePoint`・`Instant::now()` → `dola::now()`・`elapsed()` → `dola::now() - t`（`to_std()` で今の単位へ）。締め切りは `TimePoint + TimeSpan`。待つ API の直前でだけ `to_std()`。
- 公開の口（`tick_wake`・`decide_tick`・`TickStart`・`begin_tick`・`tick_diag`・ドラッグの出来事・`WaitBudget`）も同じ型へそろえる。
- ✅ 新しい部品が要らない。差分の大半は機械的に書ける。
- ❌ dola を新しく本番の依存に足す crate が 7〜8 つ（`areka-input`・`areka-emo-present`・`areka-sylphya`・`areka-nar`・`areka-user-data`・`areka-shiori-client`・`areka-shiori-host`・場合により `areka-shiori-host-ipc`）。最下層と helper では、要件 5 の 8 に当たる（下の案 D と組み合わせて決める）。

### 案 D（最下層と helper が時刻の型と時計を得る形）の小案

- **D-1 dola をそのまま引く**: 一番短い。補間・乱数・直列化の 9 つの crate が helper（3 つの arch）・`areka-sylphya`・`areka-user-data`（＝中継の exe）に入る。要件 5 の 8 を外すか書き換えないと通らない。
- **D-2 時刻の型と時計を小さい crate へ分け、dola はそれを出し直す**: 補間・乱数・直列化から切り離せる。ただし `serde_secs`／`serde_ticks`（時刻の型の直列化）を、分けた crate の任意の機能へ動かす必要がある。dola は crates.io に出すので、分けた crate も crates.io に出す（`tools/crates-io.ps1` の検査・版を上げるときの根の `Cargo.toml` の行が 1 つ増える〔`tech.md` の「3 行」の決まり〕・リリースの手順・名前は `dola-` の頭でそろえる案）。ワークスペースの依存の形が「版＋path」になる。
- **D-3 時計を読む口を使う側へ寄せ、最下層は値だけを持つ**: `areka-shiori-host-ipc` は今も純粋な関数なので、単位を 100ns の `u64`／`i64` に替えるだけで、時計も dola も要らない。`areka-sylphya` の `Clock::Real`・`areka-nar` の `rename_patiently`・`areka-user-data` の写しの所要時間は、呼び手（`areka-runtime`／本体）から「今」を読む関数を受け取る形にできる。ただし、型を `TimePoint` で持つ要件 1 の 2 と食い違う所が出る（素の 100ns の整数で持つことになる）。
- **D-4 dola の補間・乱数・直列化を機能の裏へ回す**（`default-features = false` で時刻だけ）: dola の多くのモジュールに機能の門が要る。dola の公開の形が動く（要件の Adjacent の「dola の公開の口の形を崩さずに」と緊張する）。
- helper（`areka-shiori-host`）は、どの小案でも時計を 1 か所読む。`windows` の機能 `Win32_System_WindowsProgramming` を足して `QueryUnbiasedInterruptTimePrecise` を直に呼ぶ形は、同じ時計の 2 つ目の入口になる。番人の語と許す所の一覧にどう載せるかが要る（要件 1 の 1 は「`dola::now()` からだけ」と言っている）。

### 案 G（番人の形）

- **G-1 clippy の `disallowed_methods` を絞って回す段を `test-all.ps1` に足す**
  - 形の例: 根に `clippy.toml`（`std::time::Instant::now`・`std::time::Instant::elapsed`・`std::time::SystemTime::now`・`windows::Win32::System::SystemInformation::GetTickCount64` ほか）を置き、`cargo clippy --workspace --exclude <道具とテスト専用の crate> -- -A clippy::all -D clippy::disallowed_methods -D unfulfilled_lint_expectations` を新しい段で回す。許す所は `#[expect(clippy::disallowed_methods, reason = "暦の時刻…")]`。
  - ✅ 名前の解決で見つける＝名前を付け替えた輸入と値として渡す形を見つける（clippy の UI テスト `tests/ui-toml/toml_disallowed_methods/conf_disallowed_methods.rs` に、`let indirect: fn(..) = Regex::new;`・`.map(Regex::new)`・`use … as renamed` の当たりがある）。`cfg(test)`・`test-support`・`#[path]` で引くモジュールも、コンパイルの条件どおりに外れる（`--all-targets` を付けず、dev の依存の機能は有効にならない）。
  - ✅ 古い許しは `#[expect]` が `unfulfilled_lint_expectations` で知らせる（要件 7 の 5）。
  - ❌ 全体テストに段が 1 つ増え、clippy のためのビルド（check の形）が丸ごと 1 回走る（所要時間は測っていない＝Research Needed）。
  - ❌ 要件 7 の 6（自己証明）は、わざと違反する小さな crate を `target\` の下に作って clippy を回し、赤になることを確かめる形になる。重い。
  - ❌ 許す所の「一覧」が、各所の `#[expect]` へ散らばる（1 か所の表にならない）。
  - ❌ `-A clippy::all` で黙らせても、ツールチェーンの版が上がって clippy の構成の読み方が変わると、段が赤になりうる（`clippy-199-lints` の brief が挙げた心配と同じ種類）。`windows-rs-migration`（windows クレートを使わず bindgen へ）の後は、`GetTickCount64` などの道（パス）を書き直す必要がある。
  - ❌ `Instant` の**型**を欄や引数に持つ所（要件 1 の 4）は、`disallowed_methods` では見つからない。`disallowed_types` を一緒に使う必要がある。
- **G-2 源の走査の番人を `log-capture-kit/tests/` に足す**（`temp_path_guard_test.rs` の型）
  - 語の候補: `Instant`（型も読み取りも 1 語で見つける。`use … as` の行・`observe.then(Instant::now)` も当たる）・`SystemTime`・`GetTickCount`・`QueryPerformanceCounter`・`QueryInterruptTime`・`QueryUnbiasedInterruptTime`（dola の `clock.rs` を一覧で許す）・`GetLocalTime`／`GetSystemTime`（暦。一覧で許す）。左端をそろえる `scan_tokens` で、`tokio::time::Instant` などのほかの crate の `Instant` も当たる。
  - ✅ `cargo test --workspace` の中で回る＝今の全体テストの段に乗り、clippy の赤と無関係（要件 7 の 9）。表から外すと赤・表の全行に当たりがある・空振りでない、の較正は前例をそのまま使える（要件 7 の 5・5）。許す所の一覧が 1 つの `const` の表になる（要件 6 の 2）。
  - ❌ 本番とテストの境を字面で推す: ファイルの名前の決まり（`_tests.rs`・`_test_support.rs`・`tests/`・`examples/`）と、`sync_send_guard_test.rs` の `inline_test_mod_lines`（rustfmt の形に頼る）が使える。ただし、名前の決まりに沿わない `test-support` のモジュール（`areka-runtime` の `spine.rs`→`spine_wait.rs`・`areka-ghost/src/test_support.rs`・`spine_hold_support.rs`）と、文の単位の `#[cfg(test)]` は字面では分からない。名指しの除外か、名前の付け替えが要る。
  - ❌ `use` の glob（`use std::time::*`）からの裸の `now()` などは見落とす（今の本番には 0 件）。
- **G-3 両方**: 源の走査を全体テストの門にし、clippy の `clippy.toml` は開発者の手元とレビューの補助に置く（段には足さない）。費用は一番大きい。

### 案 H（`spine_wait` の扱い）

- **H-1 仮定 E のとおり dola の時計へ替える**: テストの待ちの壁時計の上限（30 秒・300 秒・500 秒）が、眠りを数えない時計になる。テストの振る舞いは実質変わらない。`wait_until_with` の偽の時計の口の型が変わり、そこを使うテストを書き直す。
- **H-2 本番のコードの外（テストの支え）として番人の外に置く**: 要件の定義どおり。G-1 なら何もしなくても外れる。G-2 なら、走査の除外に名指しで書くか、ファイル名を `_test_support.rs` の決まりへ寄せる。

## 5. 手間と危険

- **手間: L（1〜2 週間）**。本番の 43 ファイルの型の付け替えは機械的だが、約 100 のテストのファイル・examples・テストの支えの型の書き換えと、IPC の単位の変更と両側の試験、番人の新設（自己証明の試験つき）、文書が重なる。brief の見込み（14〜18 タスク）と合う。
- **危険: 中**。時計と型はすでにある（前例どおり）。不確かなのは、番人の形（G-1 の段の所要時間と赤の巻き込まれ方／G-2 の本番の境の推し方）、最下層の依存の形（案 D）、ホットパスでの `QueryUnbiasedInterruptTimePrecise` の 1 回の費用（`FrameTiming` が段ごとに読む）。

## 6. 設計の段へ渡す議題（要件の議論で使う）

1. **仮定 E の前提の訂正**（要件の議論で H-2 に決着＝テストの支えとして番人の外・時計も替えない）: `spine_wait` はテストの支え（`cfg(any(test, feature = "test-support"))`）で、本番の呼び手は 0 件。替える（H-1）か、番人の外に置く（H-2）か。
2. **番人の形（議題 4）**: G-1 clippy の絞った段／G-2 源の走査（全体テストの中）／G-3 両方。要件 7 の 5・5・8 と、要件 1 の 4（型を持つ所も残さない）を、どの形が素直に満たすか。
3. **最下層と helper の依存の形（議題 3・要件 5 の 8）**: D-1〜D-4。特に D-2（時刻だけの小さな crate を分け、dola が出し直す）は crates.io への公開と版上げの手順に触れる。D-3（ipc は単位だけ・時計は使う側）は、ipc の crate に依存を足さずに済む。
4. **helper が時計を読む入口**: dola を引くか、`QueryUnbiasedInterruptTimePrecise` を直に呼んで番人の一覧で許すか（要件 1 の 1 の「`dola::now()` からだけ」との関係）。
5. **dola に足りない変換をどこで組むか**: `Duration`→`TimeSpan`、「今からの経過」、ミリ秒・マイクロ秒の読み出し。dola に足す（公開の口が増える）か、使う側に小さな関数を置く（どの crate に置けば重複しないか）か。1,000 行の上限に近い 2 つのファイルの行の増え方にも効く。
6. **`areka-input` の入力の時刻の持ち方**: 要件 3 の 1 のとおり `TimePoint` で持つ（使う所 18 と `with_clock` の口を書き換える）か、相対の ms の時計を dola の時計から作る形に留めるか。今の `char_watch.rs` の 2 つの時計の混ざり（§2.2）も一緒に解く。
7. **暦の時計の口を番人の語に入れるか**（要件の議論で「語に入れて一覧で許す」に決着＝要件 6 の 2・要件 7 の 1）: `GetLocalTime`・`GetSystemTime*`・`SystemTime::now` を語に入れて一覧で許す（一覧が 5 行になる）か、語から外すか。
8. **所要時間の値の型**: 計測の値を `std::time::Duration` のまま持ち、読み取りだけを dola にするか、`TimeSpan` へ替えるか（要件 1 の 2 は「今を読んだ値と締め切り」だけを言っている）。
9. **wintf の公開の口の変更**: crates.io に出す wintf の、刻み・ドラッグの出来事・診断の口の型が変わる（0.x の版の中での壊す変更）。examples と `//!` の例の文の直しも範囲に入れる。
10. **`tick_wake` の分解能**: 内部をナノ秒から 100ns へ替えると、epoch が要らなくなる。要件 2 の 4（同じ判定）を「100ns の物差しの上で同じ」と読んでよいか。

## 7. Research Needed（設計の段で確かめる）

- G-1 を採るなら: 絞った clippy の段（`--workspace --exclude …`）の所要時間と、今のワークスペースで緑になるか（ほかの lint を `-A clippy::all` で黙らせて）。`disallowed_types` と一緒に回すときの当たりの数。
- `QueryUnbiasedInterruptTimePrecise` の 1 回の費用を QPC と比べる（x64 と arm64。`FrameTiming` の段ごとの読み取り・`render.rs`・`transition_diag` の毎フレームの読み取り）。
- dola（または分けた時刻の crate）の i686 のビルドと、`i686 tests (host-32)` の段が通ること。
- `GetTickCount64` が眠りの間も進むかの一次資料（仮定 B で、眠りを挟んだ問い合わせの時間切れが今と比べてどう変わるかの説明に使う）。
- `tick-gate-adoption`・`background-result-tick-wake`・`multi-ghost-runtime`・`windows-rs-migration` との重なりは、brief の再測定のまま（本調査では引き直していない）。

## 8. 次の段

- 要件の議論（`kiro-requirements-discussion`）で §6 の議題を決め、仮定 A〜F を確定する。
- その後 `/kiro-design instant-to-interrupt-ticks`。

## 9. 設計の段の調べ（design）

### 要約

- **調べの種類**: 既にある仕組みの拡張（light discovery）。新しい依存・外の資料は要らない。調べは本文の読み（`tick_wake.rs`・`world/mod.rs`・`tick_bridge.rs`・2 つの dola の相・4 つの dola と関係ない呼び手・テスト）と dola の公開の口の確かめ。
- **使ったスキルと指針**: `kiro-spec-design` の `design-principles.md`・`design-discovery-light.md`・`design-synthesis.md`・`design-review-gate.md`、設計書と調べの記録のひな形（`.kiro/settings/templates/specs/`）。steering は `tech.md` の「dola クレート依存」の節。
- **主な見つけたこと**:
  - §2.1 の「`Duration` → `TimeSpan` の変換が無い」は誤り。dola の `time/convert.rs` に `impl TryFrom<Duration> for TimeSpan`（100ns より細かい端数は丸める・失敗は範囲の外だけ）が既にある。長さの口はこれを使い、dola に口を足さない。
  - `tick_wake` に締め切りを預ける所は、dola の相が 3 か所（`balloon_visibility_phase.rs` 2・`scale_text.rs` 1）、dola と関係ない本番の呼び手が 3 か所（ツールチップ `system.rs` 1・`mod.rs` 1・`char_watch.rs` 1）、examples が 4 か所（`tooltip_demo.rs`）。`take`／`decide_tick` の本番の呼び手は `tick_bridge.rs` の 1 か所。テストで型の書き換えが要るのは 9 ファイル。
  - `QueryUnbiasedInterruptTime*`／`QueryInterruptTime*` を呼ぶのは今も `crates/dola/src/time/clock.rs` だけ（要件 3.2 は既に満たされていて、守るのは決まりの文だけ）。
  - `areka/src/tick_gate_config_producers_tests.rs` は 2 つの相の `tick_wake::arm_deadline(` の綴りを見張る。dola の相は `arm_deadline` のまま呼ぶので、見張りは直さない。
  - `tooltip/mod.rs` の `//!` の例は ` ```no_run ` の文書のテストで、コンパイルされる。

### 調べの記録

#### `tick_wake` の締め切りの持ち方
- **きっかけ**: 要件 1.1・1.5・4.1。
- **見たもの**: `crates/wintf/src/ecs/world/tick_wake.rs`（358 行）・`tick_wake_tests.rs`（381 行）。
- **わかったこと**: 締め切りは `AtomicU64` に `epoch: OnceLock<Instant>` からのナノ秒で持つ。基準点より前は 0（到来）・遠い先は番兵の 1 つ手前で頭打ち。`Wake` は素の構造体で、テストは自分の実体を作る。
- **設計への効き**: `TimePoint` はプロセスをまたいで同じ物差しなので基準点が要らない。`AtomicI64` に 100ns の値をそのまま持ち、`NO_DEADLINE = i64::MAX`・預ける値は `i64::MAX - 1` で頭打ち。`fetch_min` は符号つきで比べるので、テストで作れる負の時刻も正しく並ぶ。

#### dola の相の待ちの純判断
- **きっかけ**: 要件 1.3・1.4・4.3。
- **見たもの**: `balloon_visibility_phase.rs` の `visibility_wake`・`MAX_WAIT`（`Duration` 1 時間）、`balloon_visibility_held.rs` の `head_wait`（`Option<TimeSpan>`）、`frame/scale_text.rs` の `wake_after`（`Option<Duration>`・`MAX_WAKE_WAIT` 1 時間）とそのテスト（`balloon_visibility_phase_wake_tests.rs`・`frame_text_advance_tests.rs`・`frame_receiver_wake_tests.rs`）。
- **わかったこと**: 純判断はフレームの時刻からの残りを出し、上限で切ってから `to_std()` で `Duration` にし、預ける所で `Instant::now()` に足している。
- **設計への効き**: 純判断の答えを `TimeSpan` のまま返し（上限も `TimeSpan` の 1 時間）、預ける所はフレームの時刻に足す。上限で切らないとき、足した値は dola の締め切りそのもの。テストの期待は `Duration` → `TimeSpan` の書き換えだけで保てる。

#### dola と関係ない呼び手
- **きっかけ**: 要件 2.1〜2.4。
- **見たもの**: ツールチップ `system.rs` の `apply_with`／`wake_at`（`Instant` の期限・過ぎていれば `now + RETRY`）、`mod.rs` の `wake_next_frame` と `//!` の例、`char_watch.rs`（ms の差し込みの時計と `Instant::now()` を足し合わせる）、`tooltip_demo.rs` の 4 か所。
- **設計への効き**: ツールチップは `wake_at(at, now).saturating_duration_since(now)` を長さとして渡す（`wake_at` とそのテストは変えない）。`char_watch.rs` は `until_ms - now_ms` をそのまま長さで渡し、2 つの時計の混ざりが消える。すぐ起こす所は長さ 0。

#### 共有の旗を読むテストの錠
- **きっかけ**: 要件 4.4（偽の時刻で写し替えの遅れが無いことを示す）。
- **わかったこと**: `areka-runtime` のテストで `tick_wake::take` を呼ぶのは `frame_receiver_wake_tests.rs` だけで、ファイルの中の `static WAKE` で直列にしている。付け替えの後は旗を掃く `take(dola::now())` が偽の小さな時刻の締め切りも倒すので、同じプロセスで共有の旗を読むテストが増えるなら同じ錠を取る必要がある。
- **設計への効き**: 錠を `crate::frame::test_support`（`frame_test_support.rs`）へ移し、文字の層の相（I-1）と吹き出しの表示の相（I-2）のテストが同じ錠を取る。

## 10. 設計の決め（design）

### 決め: 締め切りは `AtomicI64` の 100ns の値・基準点なし
- **選べた形**: (1) 今の `AtomicU64`＋`OnceLock` の基準点を `TimePoint` で持ち直す (2) `TimePoint::as_ticks()` をそのまま持つ。
- **選んだ形**: (2)。基準点の確定・ナノ秒への割り算・基準点より前の丸めが消え、振る舞い（過去は到来・最も早い 1 つ・番兵の手前で頭打ち）は同じ。

### 決め: 長さの口 `arm_after(Duration)` と、長さを締め切りへ直す 1 か所
- **選べた形**: (1) 呼び手が `dola::now() + 長さ` を組む (2) `tick_wake` が長さを受け取り中で直す。
- **選んだ形**: (2)（要件の議論の決め）。直しは非公開の純関数 `deadline_after(now, wait)` の 1 か所で、`TimeSpan::try_from` が失敗する長さは `TimeSpan::MAX` に張り付ける。`areka-input` の本番のコードは dola を引かずに済む。名前は `arm_deadline` と頭をそろえた（設計の議論で確かめる）。

### 決め: dola の相の純判断は残りの長さ（`TimeSpan`）を返す
- **選べた形**: (1) 純判断が絶対の時刻（`TimePoint`）を返す (2) 純判断は残りの長さを `TimeSpan` で返し、預ける所でフレームの時刻に足す。
- **選んだ形**: (2)。テストの期待が型の書き換えだけで保てる（要件 4.3）。預ける値は (1) と同じ。設計の議論で確かめる。

### 決め: `decide_tick` は「今」を引数で受け取る形を保つ
- **選んだ形**: `decide_tick(now: TimePoint)`。本番の呼び手 `tick_one_frame` が `dola::now()` を渡す。判定の口と差し込み口（`decide_tick_with`）の分け方は今のまま。

### 決め: 機械の検査は置かず、完了の確かめで grep の結果を記録する
- 要件の議論の決めのとおり。`tech.md` の決まりの文で守る。

### まとめ直し（synthesis）
- **一般化**: 締め切りの入口を「dola の時刻」と「今からの長さ」の 2 つに分けると、10 か所の呼び手（examples を含む）が全部どちらかに当たる。dola と関係ない呼び手が自分の時計を持ったまま預けられるのは、長さが時計に依らないから。
- **作るか使うか**: 時刻の型・時計・`Duration` からの変換は dola の既にある口を使う。新しい crate・新しい口は作らない。
- **削ったもの**: dola への口の追加（`TryFrom<Duration>` が既にある）・`tick_wake` の基準点・呼び手ごとの変換の小関数・番人のテスト。

### 危険と手当て
- 分解能がナノ秒から 100ns へ変わる — 呼び手の締め切りは 100ns の倍数かミリ秒の長さで、要件 1.5 は 100ns の上での同じ判定を求める。100ns の境のテスト（U-3）で固定する。
- 長さの口で預けた締め切りも眠りの間を数えなくなる — 要件 1.6 のとおり。ツールチップと文字入力の見張りの待ちは短く、眠りを挟むことが実質無い。
- 共有の旗の上のテストが互いの締め切りを倒し合う — 錠を 1 つにまとめ、共有の旗の上では「含まれる」側だけを主張する。
- `tick-gate-adoption`・`background-result-tick-wake`・`windows-rs-boundary-prep` と `tick_wake.rs` が重なる — 同じウェーブに置かない（roadmap の並びのとおり）。
