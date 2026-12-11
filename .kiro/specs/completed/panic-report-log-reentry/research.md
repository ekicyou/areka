# ギャップ分析: panic-report-log-reentry

- 調べた基準: ワークツリーの枝 `claude/kiro-start-panic-report-log-reentry-c99c76`（`main` `c742bb6f` の上・spec の初期化のコミット `fec414aa`）
- 依存の版（`Cargo.lock`）: `tracing` 0.1.44・`tracing-core` 0.1.36・`tracing-subscriber` 0.3.23。下の振る舞いは `C:\rust\cargo\registry\src\index.crates.io-1949cf8c6b5b557f\` の各クレートのソースで読んだ。

## 1. 要約

- **受け手と層の今の形**: `crates/areka/src/panic_report.rs`（128 行・std だけ）の受け手は「ファイルを書く → `tracing::error!` → 前の受け手」の順。`main.rs` は `panic_report::install()`（117 行）→ `log_history::init()`（120 行）の順に据える。記録の層は `log_history::init()` が積む 3 つ（`fmt` の層＋`EnvFilter`・`HistoryLayer`＋`HistoryFilter`・`CaptureLayer`＋`CaptureFilter`）。「層の中」を知る手段は今どこにも無い（スレッドローカルの印も無い）。
- **入り直しの条件をソースで確かめた**: `tracing-core` の `dispatcher::get_default` は、一時の宛先（`set_default`）の数 `SCOPED_COUNT` が 0 のとき再入の見張り（`can_enter`）を通らず全体の既定の受け手へ直に配る。0 でないときは `can_enter` が同じスレッドの入れ子の配りを `Dispatch::none` に落とす。本番では `CarriedLog::enter`（`fetch_url`・`set_property`・`roots/edit` の仕事の間だけ）がこの数を一時だけ上げるので、ふだんは速い道＝入り直しが起きる。要件 1.5 の 2 つの配り方は本番で実際に入れ替わる。
- **案の当てはまり**: 案 1（「層の中」の印）は要件 1〜4 を満たせるが、`fmt` の層（外のクレートの型）を覆うには、層を包む型か受け手全体を包む型の転送（`downcast_raw`・`on_layer` を含む全部）を書く必要がある。案 2（別のスレッドへ渡す）は単独では要件 3.3（前の受け手の前に渡し終える）と相容れず、壊れた層が別のスレッドでまた panic する連鎖の道も残る。案 3（`try_lock`）は錠を持ったままの形（要件 1.2）しか解かず、錠の外の panic（要件 1.3）・`fmt` の層（要件 1.4）・ほかのスレッドとの競合での取りこぼし（要件 3.4・境界の Out of scope）で要件に届かない。
- **新しい候補（案 4）**: 起動で一時の宛先を 1 つ据えたまま返さず、`SCOPED_COUNT` を常に 1 以上にして、`tracing-core` 自身の再入の見張りを全部の層に効かせる。コードは数行で 3 つの層を全部覆い、`catch_unwind` の後も見張りが戻る（要件 3.5）。ただし `tracing-core` の速い道の条件という公開の約束でない作りに頼る。
- **試験**: 同じテストの実行ファイルを子として 1 件だけ走らせる形（`crates/log-capture-kit/tests/capture_calibration_test.rs`）が既にある。子の `TMP`／`TEMP` を `target\` の下へ向ければ `install()` を変えずに知らせのファイルの置き場を移せる。子で全体の受け手を据えるときは見張り `with_default_guard_test.rs` の走査語（`set_global_default(` ほか）を踏まない `SubscriberInitExt::init()`／`try_init()` を使う必要がある（見張りの例外表は触ってよいファイルの外）。

## 2. 今の資産

### 2.1 受け手（`crates/areka/src/panic_report.rs`）

| 部分 | 今の形 | この spec との関わり |
|---|---|---|
| `install()` | `take_hook` → `set_hook`。中で `report_from_hook` → `Backtrace::force_capture` → `record_panic(&std::env::temp_dir(), …)` → `previous(info)` | 判断を足す場所の候補（受け手の中で印を見る） |
| `record_panic(dir, report, backtrace)` | `write_report` の成否で `error!` を 2 通り（`report`／`report_error`）。試験 2 本が直に呼ぶ | 印を見る場所のもう一つの候補。引数を変えると今の試験 2 本も直す |
| `write_report` | std の `OpenOptions::create_new` と `write!` だけ。tracing を通らない | 要件 2.2（層の状態に左右されない）は今の形で満たしている |
| `report_from_hook`・`thread_label`・`message_from_payload`・`format_header` | 純粋な関数 | 変えない（要件 2.4） |

- 今の試験 `panic_report_tests.rs` は 8 本（payload・要の行の順・`<unknown>`・スレッドの名・ファイル 1 つずつ・無いフォルダ・`error!` の欄 2 本）。後ろ 2 本は `log_capture_kit::capture`（一時の宛先＝遅い道）で `record_panic` を直に呼ぶので、受け手の中の判断を `install()` 側に置けば影響を受けない。
- `std::env::temp_dir()` の言及は見張り `temp_path_guard_test.rs` の例外表に `crates/areka/src/panic_report.rs` として載っている。試験の側で同じ関数に触れると赤になる。

### 2.2 記録の層（`crates/areka-session/src/log_history.rs`・630 行）

- `init()` は `registry().with(fmt::layer().with_filter(EnvFilter)).with(HistoryLayer.with_filter(HistoryFilter)).with(CaptureLayer.with_filter(CaptureFilter)).init()`。`Layered::event` は内側から順に呼ぶ（`tracing-subscriber` `layer/layered.rs` 156〜159 行）ので、出来事は `fmt` → 履歴 → 写しの順に届く。
- 錠は `STORE`（`History`）と `WINDOW`（写しの窓）の 2 つ。どちらも `lock().unwrap_or_else(PoisonError::into_inner)` で毒を許す。錠の中で tracing のマクロを呼ばない約束が注記にある。
- 錠を持ったまま panic しうる所: `History::push` の中（`fit_text`・`Arc::new`・バイトの和の足し引き）と `capture_push` の `Vec::push`。どちらも今の作りでは panic の道を持たない（要件 5.1 のとおり本物の層には panic の道を作らない）。
- 錠の外で panic しうる所: `Fields::of` の `format!("{value:?}")`（欄の値の `Debug` が panic する場合）・`GetLocalTime` の周り。`fmt` の層も欄の書式で同じ。
- `fmt` の層の入り直し: `fmt_layer.rs` 1018〜1023 行はスレッドローカルの書き場を `try_borrow_mut` で取り、借りられていれば新しい `String` を使う＝それ自体は入り直しに耐える。ただし書き出しに失敗すると `eprintln!` へ回る道があり、標準エラーへ書けないと `eprintln!` 自体が panic する（同じ原因で 2 度目の panic になる道は `fmt` の層にも在る）。
- 層ごとのフィルタ（`Filtered`）はスレッドローカルの `FILTERING`（`Cell` の集まり）で「通したか」を持つ。入り直すと印が書き換わるが、panic はしない。
- 層の試験（`log_history_tests.rs`・`_cap_tests.rs`・`_capture_tests.rs`・`_convention_tests.rs`）は純粋な関数と `record`／`capture_push` を直に叩く形で、受け手に層を積む試験は無い。層の入口に印を足しても今の試験は形を変えずに通る見込み。

### 2.3 `tracing-core` 0.1.36 の配り方（`dispatcher.rs` で確かめた）

| 条件 | 道 | 同じスレッドの入れ子の配り |
|---|---|---|
| `SCOPED_COUNT == 0`（どのスレッドも一時の宛先を据えていない） | 383〜387 行の速い道。`get_global()` を直に呼ぶ | 見張りなし。層の中から出た `error!` は同じ層の `on_event` へもう一度入る |
| `SCOPED_COUNT > 0` | `CURRENT_STATE` の `can_enter` を `replace(false)` してから配る（`State::enter`・855 行） | `can_enter` が偽なので `Dispatch::none` に落ちる＝黙って捨てる |

- `Entered` が落ちると（`Drop`・879 行）`can_enter` が真へ戻る。panic の受け手は巻き戻しの前に走るので、受け手の中では見張りが立ったまま、巻き戻しの後は戻る。
- `SCOPED_COUNT` はプロセスに 1 つの数で、`set_default` の度に足し、`DefaultGuard` の `Drop` で引く（850・898 行）。スレッドごとではない。
- `Event::dispatch`（`event.rs` 32〜34 行）と `__is_enabled` も同じ `get_default` を通る。
- 本番で一時の宛先を据えるのは `areka_actor::CarriedLog::enter`（`set_default`）と、`spawn_actor` の捕捉の窓の引き継ぎ（本番では据えない）だけ。`CarriedLog` を使う 3 か所は仕事 1 つの間だけ据えるので、ふだんは速い道。

### 2.4 試験の足場

- 子として自分の試験の実行ファイルを走らせる形: `capture_calibration_test.rs`（`current_exe()`・`[名前, "--exact", "--ignored"]`・環境変数でモードを渡す・親は `test result: ok. 1 passed` を求めて「何も走らせずに緑」を防ぐ・子は環境変数が無ければすぐ戻る）。
- 子の終わりを時間で区切る形: `Child::try_wait()` の繰り返し（`areka-impl-watch/tests/real/mod.rs`・`areka-mcp-bridge/tests/exe_test.rs`・`real-run-kit/src/close.rs`）。std だけで書ける。
- 子の一時フォルダを `target\` の下へ向ける形: `real-run-kit` の `child_command` が子の `TEMP`／`TMP` を渡す（tech.md）。`std::env::temp_dir()` は Windows で `TMP` → `TEMP` の順に読むので、`install()` を変えずに知らせのファイルを `TempPath::under_target` の下へ書かせられる。
- 見張りとの関係:
  - `with_default_guard_test.rs` は `set_default(`・`with_default(`・`set_global_default(` とその修飾の綴りを、例外表（`crates/log-capture-kit/tests/` の中＝要件 6.2 の外）の外で赤にする。`SubscriberInitExt::init()`／`try_init()` は走査語に無い。
  - `temp_path_guard_test.rs` は一時フォルダの入口の関数の言及を例外表の外で赤にする（試験の側では触れない）。
  - `file_length_guard_test.rs`: 1 ファイル 1,000 行。`log_history.rs` は 630 行、`panic_report_tests.rs` は 132 行で余裕がある。子の試験は新しい兄弟ファイル（例 `panic_report_reentry_tests.rs`）に置ける。

## 3. 要件と資産の対応

| 要件 | 今の資産 | ギャップ |
|---|---|---|
| 1.1〜1.3 固まらない・二重の panic を起こさない | 無し（速い道で入り直す） | **Missing**: 層の中の panic を受け手が知る手段、または入り直しを止める手段 |
| 1.4 3 つの層のどれでも | `HistoryLayer`・`CaptureLayer` は自前、`fmt` の層は外の型 | **Constraint**: `fmt` の層は中身を変えられない。包むか、配りの側で止める |
| 1.5 配り方に依らない | 遅い道は `tracing-core` が既に止める | 速い道の分だけ足りない |
| 1.6 終わり方 | `previous(info)` と巻き戻しは今のまま | ギャップ無し（触らない） |
| 2.1〜2.4 ファイル | `write_report` は tracing を通らない | ギャップ無し。印で `error!` を省いても順は変わらない |
| 3.1〜3.3 ふつうの panic の記録 | 今の `record_panic` | 判断の追加で崩さないこと（**Constraint**） |
| 3.4 ほかのスレッドの層 | — | 印はスレッドごとでなければならない（プロセス共有の印・`try_lock` は不可） |
| 3.5 `catch_unwind` の後 | — | 印の後始末は巻き戻しでも走る形（`Drop`）が要る |
| 4.1〜4.2 入り直させない・黙って捨てない | — | **Missing**。手がかりはファイルと前の受け手の文で足りる（要件 4.2 の定め） |
| 5.1〜5.9 決定論の試験 | 子の実行ファイルの形・`TempPath`・`try_wait` | **Missing**: 試験だけの panic する層、子の場面、時間の区切り。直しの前に赤の証（5.6） |
| 6.1〜6.4 範囲 | — | 見張りの例外表を触らずに済む書き方を選ぶ（**Constraint**） |

## 4. 直し方の案

### 案 1: 「層の中」の印（brief の推奨）

受け手がスレッドローカルの印を見て、立っていれば `error!` を省く（ファイルと前の受け手は今のまま）。印は `Drop` で下ろす形にして、受け手の中（巻き戻しの前）では立ったまま、`catch_unwind` の後は下りている（要件 3.5）。印は areka-session の `log_history` に置き（`init()` を持つ側）、受け手は `areka_session::log_history` の公開の関数で読む（`areka` は `areka-session` に既に依存している）。

印を立てる場所で 3 つに分かれる:

| 下位の案 | 形 | 長所 | 短所 |
|---|---|---|---|
| 1a 層ごとに包む | 層を包む型を作り、3 つの層をそれぞれ包む。`on_event`（と `on_new_span`・`on_record` など panic しうる呼び戻し）の間だけ印を立てる | 覆う範囲が層の単位で明らか | `Layer` の全部の呼び戻しの転送が要る。`Filtered` は `on_layer`（フィルタの番号の登録）と `downcast_raw`（層ごとのフィルタの有無の判定）に頼るので、転送を 1 つ落とすと関心の計算が黙って壊れる。`downcast_raw` は `unsafe fn` で `// SAFETY:` が要る。60〜80 行 |
| 1b 受け手全体を包む | `registry().with(...)` の積みを `Subscriber` を実装する型で包み、`event`（と `new_span`・`record`・`enabled` など）の間だけ印を立てて内へ渡す | 包むのは 1 か所で、後で層が増えても覆う | `Subscriber` の全部のメソッドの転送（`clone_span`・`try_close`・`current_span`・`downcast_raw`・`on_register_dispatch` を落とすと区間の数えや `Registry` の引き当てが壊れる）。`SubscriberInitExt::init()` はそのまま使える |
| 1c 自前の層だけ印を立てる | `HistoryLayer`・`CaptureLayer` の `on_event` の中で印を立てる | 最小 | `fmt` の層が覆えず要件 1.4 に届かない（`eprintln!` の道） |

- 要件との当てはまり: 1a・1b は要件 1〜4 を満たせる。1c は 1.4 に届かない。
- 試験: 子は同じ包みの型で試験だけの層を包んで積む必要がある＝包みの型か「層を 1 つ足して据える」関数を `test-support` の機能の下で公開する（areka のテストは `areka-session` を `test-support` 付きで既に取っている）。
- 案 1 と一緒に、遅い道（一時の宛先あり）では `tracing-core` が既に入れ子を捨てるので、印は速い道の分を埋める役になる（どちらの道でも `error!` を省く判断は同じ結果）。

### 案 2: 記録の用事を別のスレッドへ渡す

- 受け手は `error!` を出さず、欄を別のスレッドへ渡して待たない。
- 要件 3.3（ふつうの panic の記録を前の受け手の前に渡し終える）と相容れない。主スレッドの panic でプロセスが終わると渡した記録が出ない。ふつうの panic は今のまま同期で出し、層の中の panic だけ渡すなら、結局「層の中か」を知る印（案 1）が要る。
- 渡した先のスレッドで同じ壊れた層がまた panic すると、そのスレッドの受け手がまた渡す、の連鎖が起きうる。錠を持ったままの形では、渡した先が巻き戻しで錠が毒になるまで待つ（固まりはしない）。
- 単独では要件に届かない。案 1 と組む場合の上乗せ（層の中の panic も記録へ残す）としてだけ意味がある＝要件 4（層の中の panic を記録へ残すかは議題）の答え次第。

### 案 3: 錠を `try_lock` にし、取れなければ捨てる

- 錠を持ったまま panic した形（要件 1.2）の固まりは解ける。
- 錠の外の panic で入り直した層がまた panic する形（要件 1.3）は解けない。`fmt` の層の錠は触れない（要件 1.4）。
- ほかのスレッドが錠を持っているだけの競合でも記録を捨てる＝要件 3.4 と、境界の Out of scope（記録の層の働きを変えない）に反する。持ち主のスレッドを覚えて「同じスレッドの再入」だけ捨てる形にすれば競合は避けられるが、それは錠の位置に置いた案 1 の印と同じになる。
- `windows-rs-boundary-prep` の COM の受け手の形（D-6）は「同期で競合が起きないので `try_lock` の失敗は不具合のときだけ」が前提で、ここは前提が違う（多くのスレッドが同時に記録する）。
- 単独では要件に届かない。

### 案 4（新しい候補）: 一時の宛先を 1 つ据えたままにして、`tracing-core` の再入の見張りを常に効かせる

- `log_history::init()` の中で、全体の既定の受け手の写しを一時の宛先として 1 度だけ据え、戻りの `DefaultGuard` を返さない（`std::mem::forget` 相当）。`SCOPED_COUNT` が常に 1 以上になり、全部のスレッドの配りが遅い道を通る。
- 層の中の panic: 受け手の `error!` は `can_enter` が偽なので `Dispatch::none` に落ちる＝3 つの層のどれでも入り直さない（要件 1.1〜1.4・4.1）。受け手のコードは今のまま（ファイル→`error!`→前の受け手）でよく、`error!` は黙って落ちる。手がかりはファイルと前の受け手の文（要件 4.2 の定め）。
- `catch_unwind` の後は `Entered` の `Drop` で見張りが戻る（要件 3.5）。見張りはスレッドごと（要件 3.4）。ふつうの panic は今のとおり同期で全部の層へ届く（要件 3.1〜3.3）。
- 長所: 包む型も転送も要らず、数行で 3 つの層と後から足す層を全部覆う。本番は既に `CarriedLog` の使用中はこの道を通っているので、新しい種類の振る舞いではない（「ときどき」を「いつも」にする）。
- 短所・確かめる所:
  - 速い道の条件（`SCOPED_COUNT == 0`）は `tracing-core` の公開の約束ではなく作りの細部。`get_default` の文書は「入れ子の呼び出しには `Dispatch::none` を渡す」と書いており、遅い道はそれに沿うが、版が上がって速い道の条件が変わると黙って効かなくなる＝試験で固定する必要がある（要件 5 の試験がそのまま檻になる）。
  - 層の中から出した記録（入れ子）も全部の時間で落ちる。今の層は中で tracing のマクロを呼ばない約束なので失うものは無い見込みだが、外のクレート（`tracing-log` の橋渡し・`EnvFilter` の中）の入れ子の記録の有無は確かめが要る。
  - スレッドの終わりで `CURRENT_STATE` のスレッドローカルが壊れた後の記録は `try_with` が失敗して `Dispatch::none` に落ちる（速い道なら届いていた）。スレッドローカルの `Drop` の中から記録を出す所が本番に在るかの確かめが要る。
  - 一時の宛先を据える綴り（`set_default(`）は見張り `with_default_guard_test.rs` の例外表の外では赤になる。`areka_actor::CarriedLog::here().enter()` を通せば綴りを踏まないが、見張りの趣旨（共有の機構を迂回しない）を名前で避ける形になる。例外表に足すなら `crates/log-capture-kit/tests/` を触る＝要件 6.2 の外。
  - 全部の出来事でスレッドローカルを 1 回引く費用が増える（小さいが、性能の台帳の測りに触れうる）。
  - 「層の中」の判断が受け手のコードに現れない＝受け手が層の中の panic を区別して扱いたくなったとき（例: 層の中の panic だけ別の道で残す）に使えない。

### 案の比較

| | 案 1a | 案 1b | 案 2 単独 | 案 3 単独 | 案 4 |
|---|---|---|---|---|---|
| 要件 1.2（錠を持ったまま） | ○ | ○ | △（待たない） | ○ | ○ |
| 要件 1.3（錠の外・二重） | ○ | ○ | ×（連鎖） | × | ○ |
| 要件 1.4（3 つの層） | ○ | ○ | — | ×（`fmt`） | ○ |
| 要件 3.3・3.4 | ○ | ○ | ×（3.3） | ×（3.4） | ○ |
| 要件 3.5 | ○（`Drop`） | ○（`Drop`） | — | ○ | ○（`Entered`） |
| 触る所 | 受け手＋`log_history.rs` | 受け手＋`log_history.rs` | 受け手 | `log_history.rs` | `log_history.rs`（受け手は変えなくてよい） |
| 外のクレートの作りへの頼り | `Layer` の転送の完全さ | `Subscriber` の転送の完全さ | — | — | 速い道の条件（公開の約束でない） |
| 見張りとの関係 | 無し | 無し | 無し | 無し | `set_default(` の綴り（`CarriedLog` を通すか例外表） |

## 5. 決定論の試験の形（案に共通）

- **子の場面**: 親の試験が自分の実行ファイルを `--exact --ignored`（必要なら `--nocapture`）で子として走らせ、子は環境変数が無ければすぐ戻る。子の中は 1 件だけなので一時の宛先が無い＝速い道（要件 5.2）を確定で作れる。同じプロセスで並べて走るほかの試験の `capture`（一時の宛先）や panic の受け手（プロセスに 1 つ）に左右されない（要件 5.8）。
- **子の手順**: 試験だけの panic する層を積んで全体の受け手を `init()`／`try_init()` で据え、`panic_report::install()` を呼び、`catch_unwind` の中で記録を 1 件出して層の中で panic させる。形は 2 つ（錠を持ったまま／錠の外）。巻き戻しの後に目印の行を出して終わる。
- **親の確かめ**: 時間の区切り（`try_wait` の繰り返し・固まりは決定的に続くので区切りは長めでよい）を過ぎたら子を止めて赤。子の終わりが成功で、`1 passed`・前の受け手の文（`panicked at`）・目印の行が出て、`TempPath::under_target` の下に知らせのファイルが 1 つ在ること（要件 5.4・5.5・5.9）。二重の panic は子のプロセスが止まる（Windows では異常終了の番号）ので親が赤にできる。
- **直しの前の赤（要件 5.6）**: 錠を持ったままの形は固まり（親の区切りで赤）、錠の外の形は二重の panic で子が止まる（赤）。実装のときに 1 度示す。
- **ふつうの panic（要件 5.7）**: 層の外の panic で `event="panic"` の記録が試験の層へ届くことも子の場面で 1 本固定できる（今の 8 本は残す）。
- **置き場**: 子の `TMP`／`TEMP` を `TempPath::under_target` の道に差し替え、`install()` の `std::env::temp_dir()` をそのまま使う（試験の側で一時フォルダの入口に触れない）。

## 6. 規模と危険

- **規模: S（1〜3 日）** — 受け手の判断と層の入口の小さな直しに、既に形のある子の試験を 1 本足す。案 1a・1b の転送の型を選ぶと S の上の方。
- **危険: 中** — 直しの行は少ないが、どの案も `tracing`／`tracing-subscriber` の作り（転送の完全さ、または速い道の条件）に頼る。子の試験で固定できるので高くはない。

## 7. 設計の段へ持ち越す調べ（Research Needed）

1. 案 1a・1b を採る場合: `tracing-subscriber` 0.3.23 の `Layer`／`Subscriber` の全メソッドの転送の一覧と、`Filtered` が頼る `on_layer`・`downcast_raw`（`MagicPlfDowncastMarker`・`FilterId`）が包みの型を通っても働くことの確かめ。
2. 案 4 を採る場合: 本番の層・`tracing-log` の橋渡し・`EnvFilter` が層の中で入れ子の記録を出さないこと、スレッドの終わりのスレッドローカルの `Drop` の中で記録を出す所が無いこと、`with_default_guard_test.rs` との折り合い（`CarriedLog` を通すか）。
3. 層の `register_callsite`／`Filter::callsite_enabled` の中の panic（呼び出し口の登録の途中）は `get_default` の外で起きうる（`callsite.rs` の `Rebuilder::Read` は全体の `RwLock` の読みを持つ）。今の層のフィルタは純粋な関数なので起きない見込みだが、要件の「出来事を受けている最中」に含めるかの線引き。
4. 子の試験の実行ファイルが二重の panic で止まったとき、Windows のエラー報告の窓が出ないこと（全体テストを固めないこと）の確かめ。
5. 子の中で前の受け手（標準の受け手）の文が libtest の出力の写しに入るか、標準エラーへ出るか（`--nocapture` の要否）。

## 8. 設計・要件の議題へ渡す決めごと

> 要件の話し合いで決まったこと: 1 は案 1（「層の中」の印。1a／1b は設計で選ぶ）・2 は残さない・3 は購読者から呼ばれている間すべて（`register_callsite` を除く）。4〜7 は設計の段で決める。

1. **直し方の案**: 1a（層ごとに包む）・1b（受け手全体を包む）・4（一時の宛先を据えたままにして `tracing-core` の見張りを使う）のどれか。案 2・3 は単独では要件に届かない（案 2 は要件 4 の上乗せとしてだけ残る）。
2. **層の中の panic を記録の層へ残すか**（要件 4・Boundary Context の仮定）: 残さない（ファイルと前の受け手の文だけ）か、案 2 を上乗せして別のスレッドから残すか。
3. **印を立てる範囲**（案 1 の場合）: `on_event` だけか、`on_new_span`・`on_record`・`enabled`／`event_enabled` も含めるか（`fmt` の層は区間の欄も書式にするので panic しうる）。
4. **受け手の判断を置く場所**: `install()` の中（`record_panic` は今のまま・試験 2 本も今のまま）か、`record_panic` に判断を渡す形か。
5. **子の試験に試験だけの層を積む道**: `log_history` に `test-support` の下で「包みの型」か「層を 1 つ足して据える関数」を公開するか、子が自分で積みを組むか（案 4 なら一時の宛先を据える関数を同じく開ける）。
6. **見張り `with_default_guard_test.rs` との折り合い**（案 4 の場合）: `CarriedLog` を通して綴りを避けるか、見張りの例外表に 1 行足す（要件 6.2 の範囲を広げる）か。
7. **試験の時間の区切りの長さ**と、二重の panic の子の終わりの判定（終了の番号で見るか、目印の行の有無で見るか）。

## 9. 設計の段の調べ

- **調べの種類**: 軽い調べ（既存の受け手と記録の出口の拡張）。下請けは使わず、`tracing-core` 0.1.36・`tracing-subscriber` 0.3.23 のソース（`C:\rust\cargo\registry\src\index.crates.io-1949cf8c6b5b557f\`）とリポジトリの試験の形を直に読んだ。
- **使ったスキル・決まり**: `kiro-spec-design` の決まり（`design-discovery-light.md`・`design-synthesis.md`・`design-review-gate.md`）と設計の雛形。steering は `structure.md`（兄弟の試験・1,000 行）・`tech.md`・`logging.md`。

### 9.1 `Subscriber` の全メソッド（7 の 1 への答え）

- `tracing-core` `subscriber.rs` の `Subscriber` は 16 個: `on_register_dispatch`・`register_callsite`・`enabled`・`max_level_hint`・`new_span`・`record`・`record_follows_from`・`event_enabled`・`event`・`enter`・`exit`・`clone_span`・`drop_span`（非推奨）・`try_close`・`current_span`・`downcast_raw`（`unsafe fn`）。
- 同じファイルの `impl Subscriber for Box<S>`（712〜791 行）が転送の手本。`downcast_raw` は「自分の型なら自分、ほかは内側」。`Box<S>` は `on_register_dispatch` を転送しない（既定の空）が、`Layered` は層へ転送するので、包みは転送する。
- `impl dyn Subscriber` に `is`・`downcast_ref`（501 行〜）があり、`Dispatch` を作らずに転送を試せる。

### 9.2 層ごとに包む形（1a）の危うさ（7 の 1 への答え）

- `Layer` は 15 個（`on_register_dispatch`・`on_layer`・`register_callsite`・`enabled`・`on_new_span`・`max_level_hint`・`on_record`・`on_follows_from`・`event_enabled`・`on_event`・`on_enter`・`on_exit`・`on_close`・`on_id_change`・`downcast_raw`）。
- `Filtered::on_layer`（`filter/layer_filters/mod.rs` 728 行）が `subscriber.register_filter()` でフィルタの番号を受け取り、`MagicPlfDowncastMarker` に入れる。`Layered::new` は `downcast_raw(TypeId::of::<MagicPlfDowncastMarker>())` で層ごとのフィルタの有無を問う（878 行）。層を包む型がこの 2 つを転送し損ねると、番号が「無効」のまま・関心の組み合わせが違うまま、黙って動く。`MagicPlfDowncastMarker` は `#[doc(hidden)]` の内側の型で、公開の約束でない。
- 購読者全体を包む形（1b）は積みを組み終えた外側に被さるので、この仕組みに触れない。`Layered` の `Subscriber` の `downcast_raw` の注記（`layered.rs` 214 行〜）も、リストの形の積みでは印の問いが要らないと書いている。

### 9.3 巻き戻しの後の層ごとのフィルタの状態

- `Filtered::enabled` は断った印をスレッドローカル `FILTERING` に書き（`set`）、`on_event` の `did_enable` が消す。層の中の panic で外側の層の `on_event` が走らないと、断った印が残る。
- tracing のマクロは呼び出し口の関心が `always` なら `enabled` を呼ばない（`__is_enabled`）。その次の出来事では残った印が上書きされず、その層が 1 件飛ばす。`FilterState::clear_enabled` は `pub(crate)` で外から呼べない。
- 直しの前も後も同じ（この spec は変えない）。試験は引き金を全部のフィルタが通す error の水準にして、残る印を作らない（error は履歴の層の振り分けで必ず `Kind::Error`・写しの層は warn 以上・標準出力は `info`）。

### 9.4 試験の足場（7 の 4・5 への答え）

- libtest は標準の panic の受け手の文を写し（`set_output_capture`）へ吸う。子が成功で終わると写しは捨てられるので、子は `--nocapture` で起こす。標準出力の層は `io::stdout()` へ直に書くので写しの外。
- 二重の panic は std が中止（Windows では `__fastfail`）する。エラー報告の窓が出ても、親の時間の区切りで子を止めるので全体の走りは固まらない。この形は赤のときだけ起きる。
- 管の詰まりを避けるため、子の標準出力と標準エラーは一時の根の下のファイルへ向ける（`Stdio::from(File)`）。
- 見張り: `temp_path_guard_test.rs` は一時フォルダの入口と `process::id(` を走査する。試験は `TMP`／`TEMP` を子の `Command` に渡すだけで、どちらにも触れない。`with_default_guard_test.rs` の走査語は `SubscriberInitExt::init()` に当たらない。
- `const` で初期化した後始末を持たない `thread_local!` は、スレッドの終わりでも `with` が失敗しない。

### 9.5 まとめ（合成）

- **一般化**: 「層の中か」を層ごとでなく購読者の呼び出しの単位で持つ。層を足しても覆う。
- **作るか採るか**: tracing に「購読者の呼び出しを囲む」口は無い。包みを自前で書く（`Box<S>` の転送と同じ形）。案 4（tracing-core の見張りに頼る）は公開の約束でない作りに頼るので採らない（要件 4.3）。
- **削ったもの**: 層ごとの包み（1a）・別のスレッドへの流し直し（案 2）・`try_lock`（案 3）・試験のための本番の層の panic の道・子が自分で積みを組む形（本番の積みと離れ、`get_log` の確かめができない）。

### 9.6 設計の決め

| 決め | 選んだもの | 退けたもの | 理由 |
|---|---|---|---|
| 包み方 | 1b 購読者全体を `Marked<S>` で包む | 1a 層ごと | 公開の `Subscriber` だけに頼る・`Filtered` の内側の仕組みに触れない・1 か所 |
| 印を立てる呼び出し | 層を呼ぶ 10 個（`enabled`・`event_enabled`・`event`・`new_span`・`record`・`record_follows_from`・`enter`・`exit`・`clone_span`・`try_close`） | `register_callsite`・`max_level_hint`・`on_register_dispatch`・`current_span`・`downcast_raw` | 要件の話し合いの「購読者から呼ばれている間すべて（`register_callsite` を除く）」。`max_level_hint` は登録の最中の仲間 |
| 印の戻し方 | 立てる前の値へ戻す `Drop` | 偽へ戻す | 入れ子で外の印を早く下ろさない・巻き戻しでも走る |
| 判断の置き場 | `record_panic` の先頭 | `install()` | 記録を出す関数の中で決める・`install()` と今の試験 2 本は変わらない |
| 試験の積み方 | `init_with_layer`（`test-support`）で本番と同じ `layers_on` に試験の層を一番内側に足す | 子が自分で積む・試験の層を外側に足す | 本番の積みと同じ道で `get_log` と標準出力まで確かめられる。外側は積みの型を名指す必要がある |
| 時間の区切り | 60 秒・`try_wait` の繰り返し | 短い区切り | 固まりは決定的に続く。全体の走りの重さで子の起動が遅れても誤って赤にしない |
| 二重の panic の判定 | 成功で終わらないこと＋目印の行の欠け | 終了の番号の一致 | 中止の番号は std と OS の作りに依る |

### 9.7 危険と手当て

- `tracing-core` の `Subscriber` に既定の実装つきのメソッドが増えると、包みが転送せず黙って既定の振る舞いになる → 版上げのときに一覧を突き合わせ直す（design.md の Revalidation Triggers）。
- 層の中の panic の後、層ごとのフィルタの残った印で次の 1 件が飛ぶことがある → 直しの前と同じ・外のクレートの作り。試験は引き金の水準で避ける（9.3）。
- 欄の値の `Debug` が層の書式の最中に panic した場合も層の中の panic として記録を省く → 要件の「層の中」の定めどおり。手がかりはファイルと前の受け手の文。

## 10. 設計の話し合いで決まったこと

- 購読者全体を 1 つの包みで包む（1b）。包みは組み立て `layers_on` の 1 か所で被せ、本番の `init()` と試験の `init_with_layer` が同じ道を通る。
- 印を立てるのは層を呼ぶ 10 個のメソッド（区間に入る・出る・閉じるを含む）。`register_callsite`・`max_level_hint`・`on_register_dispatch`・`current_span`・`downcast_raw` では立てない。要件の「層の中」の定めもこれに合わせて広げた。
- 受け手の判断は `record_panic` の先頭。
- 子の試験は `test-support` の `init_with_layer` で試験だけの層を一番内側に積む。
- 子の時間の区切りは 120 秒。成功の終わりと目印の行で見分け、終了の番号は見ない。子 1 回の所要は実装のときに 1 度測る。
- 層の中の panic の後に層ごとのフィルタの印が残る件は、直しの前と同じ外のクレートの作りとして受け入れる。
