# Design Document: system-property-values

> 実物の確認は **2026-12-23・本ブランチ**（`48173bb`）。コードは定義の名前とファイルで指し、行番号は使わない。
> 調べた経過と比べた案は `research.md`（10 節が設計の段の追記）。本書だけで決めと契約が読めるように、結論はここに書く。
> この環境は Linux で、Windows の組み立て・テスト・実測はしていない。確かめていない事には **未確認** と書き、「Windows で測ること」（M1〜M20）に仮の答えと外れたら直す所を置く。測ることは最初のタスクにする。
> 印の無い Windows の API の振る舞いは、Microsoft の文書の公開の元原稿（GitHub の `MicrosoftDocs`）で読んだもの。

## Overview

**Purpose**: ゴーストの台本・SHIORI・MCP が `system.*` の 35 項目を読むと、areka が動いている PC の実際の値が返るようにする。

**Users**: 環境に合わせた台詞を書く台本の作者と、`system.year`〜`system.second` で時計のずれを測る pasta、MCP で状態を見る開発者。

**Impact**: 今は `system.*` を読むと必ず値なしになる。読む道（sylphya・MCP・台本の命令）は変えずに、`register_pull` の口へ読み手を登録する。読み手の後ろに、OS から値を採る口と、測っておくためのスレッドを `areka-session` の新しい区画 `system_env` に作る。

### Goals

- 35 項目を、正典の名前・語・形で、どの読む道でも同じ値で返す。
- 起動の最初の SHIORI のやりとりから、簡易の起動でも、同じ決まりで答える。
- 返事をしない OS の問い合わせが 1 つ在っても、台本・窓・ほかの項目を止めない。
- 値の作り方を、偽の OS と偽の時計で全部試せる。

### Non-Goals

- OS の状態のイベント、接続・ごみ箱・壁紙を操作する命令、時刻のずらし。
- 日本のほかの国の祝日表。
- プロパティを読む道の作り直し（番人への問い合わせをなくすことを含む）。
- 「UPS を見分ける」「64 を超える論理プロセッサの負荷」「推定のリンク速度」（要件で返さないと決めた）。

## Boundary Commitments

### This Spec Owns

- `system.*` の 127 の名前の形と、項目ごとの答え方（値・取れないときの答え・古さの上限）。
- OS の値を型のある生の値で返す口 `InstantPort`・`SlowPort` と、本物の中身・偽物。
- 間隔を置いた測り・遅い問い合わせのスレッド・OS の変化の知らせを受ける見えない窓。
- 日本の祝日の計算。
- sylphya への小さな変更 2 つ: `system.network.adapter(…)` の括弧の中をいつも名前として読むこと、その名前を記録に書かないこと。
- `areka-ghost` の起動の入口に、読み口を渡す関数の欄を足すこと。
- 網羅台帳の `system.*` の 25 行と `doc/COMPAT_ARCHITECTURE.md` §8 の行（書くのは実装の段）。

### Out of Boundary

- OS の知らせからイベントを作って配ること（`os-state-events`・`desktop-change-events`）。本 spec は受ける所だけを作り、イベント用の送り口は先回りして足さない。
- `currentghost.*` の値。`currentmonitor` は、モニターを読む芯を分け合うだけで、答えを変えない。
- 鍵の表（`crates/areka-sylphya/src/keytable.rs`）・番人・読みの優先順。
- SHIORI の送受信を丸ごと書く trace の記録（`crates/areka-kanade/src/actor.rs` の `shiori_request`）。
- `areka-reactor` の明暗の当て方。

### Allowed Dependencies

- `areka-session` の中だけで完結させる。使う crate は今の依存のまま: `areka-sylphya`（`PullSource`・`PullShape`・`SylphyaReader`）・`areka-ghost`（起動の入口）・`wintf`（`executor` の窓とメッセージループ、`thread_registry`）・`dola`（`dola::now()`）・`areka-actor`（`CarriedLog`）・`windows-core`・`bevy_ecs`・`tracing`・`thiserror`。
- **外部のクレートも、ワークスペースの依存の辺も足さない**。`Cargo.toml` で変えるのは、先進坑の `[[example]]` の宣言だけ。`Cargo.lock` は変えない。
- 向きは「生の値の型 → 純粋な計算 → 置き場 → 測る仕事・読み手 → 結線」。`value/` は `os/` を引かない。`os/` は `value/` を引かない。
- 束縛の型は `os/` の外へ出さない。
- `areka-sylphya` と `areka-ghost` は `areka-session` を知らないままにする。

### Revalidation Triggers

- `PullSource` の約束、`register_pull` の当て方（形の完全一致）、`Root` の行の住み場所が変わる。
- `boot_wired`（`areka-ghost`）の、読み口を作ってから SHIORI のスレッドと kanade を起こすまでの順が変わる。
- `os-state-events`・`desktop-change-events` が先に着地する、または知らせの受け口を別の形で決める。
- `currentmonitor` の読み（`os_monitor_of_rect`）か、`areka-reactor` の `theme_from` の決まりが変わる。
- `\![execute,network,connect]` を足す（`controllable` を `1` に直す）。

## Architecture

### Existing Architecture Analysis

- **読む道**: どの道も `SylphyaReader` の `lookup` を通る。`system.*` は鍵の表の `Root` の行に当たり、番人（メモリーの住み場所）に値が無いので、登録された読み手へ進む。読み手は、聞いた側のスレッドで走る（MCP は UI スレッド、`\![get,property]` は台本のスレッド、SHIORI からの読みは受け口のスレッド）。
- **登録の時点**: 今の `currentghost.*` は `KanadeMsg::Boot` を送った後に登録する（`rewire_runtime_consumers`）。`system.*` は窓の表に頼らないので、もっと前に登録できる。
- **起動の入口は 1 つ**: 本番の実行系は、通常の結線（`boot_runtime`・`crates/areka-session/src/runtime_boot.rs`）も簡易の起動（`boot_ghost` の倒れ先・`ghost_session.rs`）も `areka_ghost::boot_with_gate` で起きる。切替・読み直し・2 体目以降も `boot_runtime` を通る。
- **見えない窓の部品**: `wintf::executor` が `WindowType::TopLevel` の窓とメッセージループを出している。`areka-session` は既に `wintf` を引く。
- **隣の spec**: 2026-12-23 の `origin/main`（`e563434`）で `os-state-events`・`desktop-change-events`・`minute-hour-events` は `brief.md` だけだった。従う設計は無い。

### Architecture Pattern & Boundary Map

**選んだ形**: OS の問い合わせを「すぐ終わるもの」と「遅れうるもの」の 2 つの trait に分ける。読み手が持つのは前者と置き場だけなので、遅れうる問い合わせを読み手から呼ぶコードは型の上で書けない。遅れうる問い合わせは、種類ごとの列（`QueryLane`）が 1 本ずつ走らせる。

```mermaid
graph TB
    Script[Script SHIORI MCP] --> Reader[SylphyaReader]
    Reader --> Source[SystemEnvSource]
    Source --> Values[value modules]
    Source --> Instant[InstantPort]
    Source --> Store[EnvStore]
    Sampler[Sampler thread] --> Instant
    Sampler --> Store
    Sampler --> Lanes[QueryLane threads]
    Notify[Notify thread] --> Desk[NoticeDesk]
    IpCallback[IP Helper callback] --> Desk
    Desk --> Store
    Desk --> Lanes
    Lanes --> Slow[SlowPort]
    Lanes --> Store
    Instant --> Windows[Windows API]
    Slow --> Windows
    Notify --> Windows
```

**Key Decisions**

| 決め | 理由と、採らなかった案 |
|---|---|
| 置き場は `areka-session` の新しい区画 `system_env` | 束縛・登録の場所・依存がそろっている。新しい crate は、使う側がまだ無いので作らない。口は値の型だけで書くので、後で区画ごと動かせる |
| 番人への問い合わせを省かない | 要件 14.1 が変更を求めていない。`currentghost.*` の読み手も同じ道で動いている。省くには鍵の表に変種を 1 つ足し、同じ表を触る `currentghost-property-others`・`property-catalog-lists` と重なる。読みの所要は M20 で測る |
| 値の持ち主はプロセスに 1 つ | どのゴーストが聞いても同じ値になり、ゴーストの数だけ測らない |
| 遅い問い合わせは種類ごとに列を分ける | 1 つが返らないとき、止まるのはその種類だけになる |
| 知らせは専用のスレッドの見えない最上位の窓で受ける | ゴーストの窓で受けると、窓が無い間は届かず、窓の数だけ重なる。message-only の窓には一斉の知らせ（`WM_SETTINGCHANGE` など）が届かない（文書で確認） |

### スレッドの構成

| スレッド（役割名は `actor:` ＋ 名前） | いつ在るか | する仕事 | 返らないとき止まるもの |
|---|---|---|---|
| `system-sampler` | ずっと | 5 秒ごとに起き、CPU とメモリを測り、各列へ測りを頼む。すぐ終わる問い合わせだけをする | 無い見込み |
| `system-notify` | ずっと | 見えない窓とメッセージループ。知らせを値に直して渡す | モニターの電源・セッション・知らせによる測り直し |
| `system-network` | ずっと | 外へ出る回線・アダプタ・通信量 | `system.network.*`・アダプタの一覧 |
| `system-ras` | ずっと | 接続プロファイルの一覧と状態 | アダプタの一覧だけ |
| `system-dnd` | ずっと | 邪魔しないモード | `system.dnd.mode` だけ |
| `system-wallpaper` | 頼まれた時だけ | 壁紙の COM | 壁紙だけ |
| `system-recyclebin` | 頼まれた時だけ | ごみ箱の数え上げ | ごみ箱だけ |
| `system-disk-<n>`（`n` は A＝0〜Z＝25） | 60 秒ごとに短く | 1 つのドライブの容量 | そのドライブだけ |

- ずっと在るのは 5 本。何も無いときに起きるのは `system-sampler` の 5 秒ごとの 1 回で、`system-network`・`system-ras`・`system-dnd` は同じ時に続けて働く（8.8）。
- 起こすのは `std::thread::Builder`＋`thread_registry::register_current_thread(role_actor(名前))`。`spawn_actor` は起こせないと panic するので、動いている途中に起こす列には使わない。記録の受け手は `areka_actor::CarriedLog` で運ぶ。
- 起こせなければ `warn!` を 1 件残し、その種類の値を「読めない」にする。

### 眠りの見分けと時計

- 値の古さは、眠りの間も進む時計（`GetTickCount64`）で測る。眠った時間ぶん古くなった値は、復帰の後に使われない。
- 眠ったかどうかは、同じ区間を `dola::now()`（眠りの間は進まない）でも測り、差が 1 秒を超えたら眠ったとみなす。`QueryInterruptTime` の系統は呼ばない（`tech.md` の時計の決まり）。
- 眠った区間の CPU の測りは捨てる。復帰を見つけた刻みで、全部の列に測り直しを頼む。
- `GetTickCount64` が眠りの間も進むかは未確認（M1）。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|---|---|---|---|
| 実行系 | Rust 2024・`std::thread`・`Condvar`・`mpsc` | 測るスレッドと列 | 非同期の実行器は使わない |
| Windows の束縛 | `windows-bindgen` 0.103.1・`windows-core` 0.101 | 新しい指示書 `areka-session.system_env.txt` | bitfield の構造体（`MIB_IF_ROW2`）を絞れないので分ける |
| CPU の命令の判定 | 標準の `is_x86_feature_detected!`・`core::arch` の CPUID | `features`・`family` など | OS が有効にしているかまで標準の側が見る |
| 新しい依存 | 無し | — | — |

## File Structure Plan

### Directory Structure

```
crates/areka-session/src/
├── system_env.rs                  # 入口: SystemEnv（World の資源）・start・stop・attach
├── bindings_system_env.rs         # 生成物（非公開）
└── system_env/
    ├── port.rs                    # InstantPort・SlowPort・生の値の型・EnvError・PrivateText
    ├── names.rs                   # 名前の形の表と Item・SystemEnvSource（読み手）
    ├── answer.rs                  # Item ごとに口と置き場から答えを作る分岐・取れないときの答えの表
    ├── failure_log.rs             # 項目ごとに最初の 1 回だけ warn!
    ├── store.rs                   # Slot と古さの判定・EnvStore
    ├── lane.rs                    # QueryLane（種類ごとの問い合わせの列）
    ├── sampler.rs                 # 5 秒の刻みの中身とスレッド
    ├── average.rs                 # 60 秒の平均・CPU の割合・眠りの判定（純粋）
    ├── traffic.rs                 # 通信量の累計と速度（純粋）
    ├── notice.rs                  # OsNotice・電源とセッションの状態・NoticeDesk（渡し先の決まり）
    ├── value.rs                   # value/ の宣言だけ
    ├── value/
    │   ├── clock.rs               # 時計・秒数・時間帯
    │   ├── machine.rs             # OS の名前・種類・ロケール・メモリの MB
    │   ├── cpu.rs                 # コアとキャッシュの解読・CPUID の値・拡張命令の名前の表
    │   ├── monitor.rs             # 矩形の文字・番号でモニターを引く
    │   ├── power.rs               # 電源の語
    │   ├── disk.rs                # ドライブの並び・種類・MB
    │   ├── network.rs             # 回線の語・Mbps・アドレスの選び方
    │   ├── adapter.rs             # プロファイルとアダプタの並び・名前で引く
    │   ├── desktop.rs             # 明暗・邪魔しない・タブレット・壁紙の語と色
    │   └── holiday.rs             # 日本の祝日
    ├── os.rs                      # OsPort（2 つの口の本物）と os/ の宣言
    ├── os/
    │   ├── clock.rs               # 時計・時間帯・経過・入力の時刻
    │   ├── machine.rs             # 版・レジストリ・互換レイヤー・ロケール・地域・メモリ・電源・明暗・画面の状態
    │   ├── cpu.rs                 # トポロジーのバイト列・CPUID・GetSystemTimes
    │   ├── monitor.rs             # カーソル・モニターの列挙・HMONITOR を 1 つ読む芯
    │   ├── disk.rs                # ドライブの並び・種類・容量
    │   ├── network.rs             # 経路・接続の水準とコスト・アダプタの表
    │   ├── ras.rs                 # 接続プロファイル
    │   ├── shell.rs               # COM の出入り・壁紙・ごみ箱・邪魔しないモード
    │   └── notify.rs              # 見えない窓・登録と解除・IP Helper の知らせ
    └── fake_test_support.rs       # 偽の OS（test-support でだけ公開）
crates/areka-session/tests/fixtures/syukujitsu.csv    # 内閣府の一覧（UTF-8 に直した写し）
crates/tool-bindings/src/areka-session.system_env.txt # 指示書
crates/areka/src/session_tests/system_env_boot_tests.rs # 通しのテスト（MCP・台本・SHIORI の道）
crates/pilot/examples/pilot-system-env-probe/          # M1〜M20 を測る先進坑
```

テストは同じフォルダの `<stem>_tests.rs` に置く（例 `average_tests.rs`）。本物の OS を読む `#[ignore]` のテストは `os_tests.rs` に集める。どのファイルも 1,000 行より短くする（いちばん長い見込みは `answer.rs` と `port.rs` の約 450 行）。

### Modified Files

| ファイル | 変えること |
|---|---|
| `crates/areka-session/src/lib.rs` | `pub mod system_env;` と `mod bindings_system_env;`（理由つきの `dead_code` の allow） |
| `crates/areka-session/src/runtime_boot.rs`（`boot_runtime`） | `boot_with_gate` を `boot_with_hooks` に替え、登録の関数を渡す |
| `crates/areka-session/src/ghost_session.rs`（`boot_ghost` の倒れ先） | 同上（763 行・増えるのは数行） |
| `crates/areka-session/src/ghost_session_scope_monitor.rs`（`os_monitor_of_rect`） | `HMONITOR` を読む芯を `system_env/os/monitor.rs` へ、型 `MonitorReading`・`ScreenRect` を `system_env/port.rs` へ移して呼び、型はこのファイルから出し直す（互いに引き合う輪を作らない）。答えは変えない |
| `crates/areka-ghost/src/runtime_gate.rs` | `BootHooks` と `boot_with_hooks` を足す。`boot_with_gate` はそれを呼ぶ派生になる |
| `crates/areka-ghost/src/runtime.rs`（`boot_wired`） | 引数 `gate` を `hooks: BootHooks` に替え、読み口を作った直後に関数を 1 回呼ぶ（891 行・増えるのは数行） |
| `crates/areka-ghost/src/lib.rs` | 公開の口に 2 つ足す |
| `crates/areka-sylphya/src/key.rs` | `system.network.adapter(…)` の括弧の中をいつも名前にする・記録用の名前 `loggable_name` |
| `crates/areka-sylphya/src/reader.rs`・`crates/areka-ghost/src/sylphya_wiring.rs`・`crates/areka/src/mcp/get_property.rs` | 値なし・読めない名前・実行系なしの記録で `loggable_name` を使う |
| `crates/areka-sylphya/src/actor.rs`（`warn_refused`）・`crates/areka-ghost/src/host_request_sink.rs`（`write_answer`・`invalid`）・`crates/areka-ghost/src/prop_write_queue.rs`（`record`）・`crates/areka-ghost/src/prop_set_script_sink.rs` | 書き込みを断った記録でも `loggable_name` を使う（名前を書く記録が残っていないことを、実装の時に grep で確かめる） |
| `crates/areka/src/main.rs` | `system_env::start` と `system_env::stop` の 2 行 |
| `crates/tool-bindings/src/main.rs`（`INSTRUCTIONS`） | 指示書の名前を 1 つ足す |
| `crates/pilot/Cargo.toml`・`crates/tool-bindings/src/pilot.dev.txt` と、その生成物 | 先進坑の `[[example]]` の宣言と、使う名前を足す |
| `doc/ukadoc-coverage/ledger/property.toml`・`doc/COMPAT_ARCHITECTURE.md` §8 | 実装の始めと終わりに直す |

## System Flows

### 起動と登録

```mermaid
sequenceDiagram
    participant Main as main
    participant Env as SystemEnv
    participant Boot as boot_wired in areka-ghost
    participant Shiori as SHIORI thread
    participant Kanade as kanade
    Main->>Env: start
    Env->>Env: start sampler and notify threads
    Main->>Boot: boot with hooks
    Boot->>Boot: create SylphyaReader
    Boot->>Env: on_reader registers 127 shapes
    Boot->>Shiori: spawn
    Boot->>Kanade: spawn and send Boot
    Shiori->>Env: first read answers
```

- `on_reader` は SHIORI のスレッドも kanade も起きる前に、同じスレッドの中で終わる。だから最初のやりとりより必ず前に登録が済む（1.9）。簡易の起動も同じ関数を通る（1.10）。
- `start` は `register_systems` の直後に置く。最初の台本までの間に、ネットワークや容量の 1 回目の測りが終わることを見込む。間に合わなければ「最初の答え」の表のとおりに答える。
- `World` に `SystemEnv` が無い構成（既存のテスト）では登録せず、今と同じく値なしになる。

### 刻みと遅い問い合わせ

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Running: request
    Running --> RunningAgain: request
    RunningAgain --> RunningAgain: request
    Running --> Idle: finished
    RunningAgain --> Running: finished
    Idle --> Closed: close
    Running --> Closed: close
    RunningAgain --> Closed: close
```

- 図の `Idle --> Running` の間に、知らせからの頼みだけは下の「間」を置く。
- `request` は待たずに戻る。走っている間に何度頼まれても、次の 1 回にまとまる（19.3）。
- 知らせからの頼みは、走る前に短い間（ネットワークと RAS 0.2 秒・壁紙 0.5 秒・ごみ箱 1 秒）を置き、その間の知らせも 1 回にまとめる。刻みからの頼みは間を置かない。間を置くと、1 刻みに 2 回起きるためである（8.8）。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|---|---|---|---|---|
| 1.1 | 実際の値を返す | SystemEnvSource・OsPort | `PullSource::read` | 起動と登録 |
| 1.2 | どの道も同じ形 | SystemEnvSource | `register_pull` | 起動と登録 |
| 1.3 | ゴーストによらず同じ | SystemEnv | `attach` | 起動と登録 |
| 1.4 | 数の形 | value/ 全部 | 整数の `to_string` | — |
| 1.5 | 語の綴り | value/ 全部 | 語の表 | — |
| 1.6 | 大小を区別しない | `parse_dotted`（今のまま）・names | `PullShape` | — |
| 1.7 | 書き込みは警告のまま | 鍵の表（変えない） | `Refusal::NotSettable` | — |
| 1.8 | ほかの名前を変えない | names・key.rs の変更は 1 つの道だけ | `parse_dotted` | — |
| 1.9 | 最初のやりとりから答える | BootHooks・SystemEnv | `on_reader` | 起動と登録 |
| 1.10 | 簡易の起動も同じ | `boot_ghost` の倒れ先 | `on_reader` | 起動と登録 |
| 2.1 | 正典が決めた代わりの値 | answer | `fallback` | — |
| 2.2 | ほかは値なし | answer・Slot | `Miss` | — |
| 2.3 | 範囲外の ID | `parse_dotted`・value/monitor・disk・adapter | `Miss::NoSuch` | — |
| 2.4 | 前ゼロの番号 | `parse_dotted`（今のまま） | `Selector::ByIndex` | — |
| 2.5 | 正典に無いキー | names（登録しない） | `PullRegistry::find` | — |
| 2.6 | 値なしの形 | 読む道（変えない） | `None` | — |
| 2.7 | 最初の失敗だけ警告 | FailureLog | `report` | — |
| 3.1 | 日時の部品 | value/clock | `local_time` | — |
| 3.2 | 曜日 | value/clock | `local_time` | — |
| 3.3 | 時計・時間帯の変化 | 読むたびに OS へ聞く | `local_time` | — |
| 3.4 | 1 つの名前は 1 つの時点 | value/clock | `local_time` を 1 回だけ呼ぶ | — |
| 4.1 | カーソルの位置 | value/monitor・os/monitor | `cursor` | — |
| 4.2 | 座標の系 | os/monitor | モニタごと v2 の扱いで読む | — |
| 4.3 | 教えないとき値なし | answer | `EnvError` | — |
| 5.1 | モニターの数 | os/monitor | `monitors` | — |
| 5.2 | 矩形・作業領域 | os/monitor の芯（共有） | `MonitorReading` | — |
| 5.3 | 主の画面 | 同上 | `MonitorReading::primary` | — |
| 5.4 | 色の深さ | 同上 | `MonitorReading::bpp` | — |
| 5.5 | DPI | os/monitor | `GetDpiForMonitor` | — |
| 5.6 | 番号の順 | os/monitor・value/monitor | 読めない 1 枚も席を空けて残す | — |
| 5.7 | 構成の変化 | 読むたびに列挙 | `monitors` | — |
| 6.1 | 種類・版・ビルド | os/machine・value/machine | `os_version` | — |
| 6.2 | OS の名前 | value/machine | `OsVersion` | — |
| 6.3 | OS のアーキテクチャ | os/machine | `native_arch` | — |
| 6.4 | ロケール | value/machine | `ui_language` | — |
| 6.5 | UTC からのずれ | value/clock | `time_zone` | — |
| 6.6 | 夏時間 | value/clock | `time_zone` | — |
| 6.7 | 秒数 3 つ | value/clock | `real_ms`・`unix_time`・`idle_ms` | — |
| 6.8 | timeshift は 0 | answer（固定） | — | — |
| 6.9 | 互換レイヤーなし | value/machine | `wine` が `None` | — |
| 6.10 | Wine | os/machine | `wine` | — |
| 7.1 | 物理コア数 | value/cpu | `cpu_topology` | — |
| 7.2 | 論理プロセッサ数 | os/cpu | `cpu_topology` | — |
| 7.3 | ベンダー・名前 | os/cpu・value/cpu | `cpu_identity` | — |
| 7.4 | クロック | value/cpu | `cpu_identity` | — |
| 7.5 | キャッシュ | value/cpu | `cpu_topology` | — |
| 7.6 | CPUID の 3 つ | value/cpu | `cpu_identity` | — |
| 7.7 | ハイパーバイザ | value/cpu | `cpu_identity` | — |
| 7.8 | 実機・不明は値なし | value/cpu | ルートの区画の判定 | — |
| 7.9 | 命令の一覧 | value/cpu | `cpu_features` | — |
| 7.10 | 命令 1 つ | value/cpu・names | `cpu_features` | — |
| 7.11 | 一覧の綴りで引ける | names（表を 1 つにする） | `CPU_FEATURES` | — |
| 8.1 | 直近の負荷率 | Sampler・average | `cpu_times` | 刻み |
| 8.2 | 60 秒の平均 | average | `mean_at` | 刻み |
| 8.3 | 60 秒より前 | average | 窓に在る点だけの平均 | 刻み |
| 8.4 | 測る前は値なし | Slot | `Miss::NotYet` | 刻み |
| 8.5 | 眠りを除く | average | `slept` | 刻み |
| 8.6 | 今の使用率 | os/machine | `memory` | — |
| 8.7 | メモリの MB | value/machine | `memory` | — |
| 8.8 | 5 秒に 1 回まで | Sampler | 起きるのは 1 本だけ | 刻み |
| 8.9 | 64 超は値なし | os/cpu | `EnvError::Unsupported` | — |
| 9.1 | 供給元 | value/power | `power` | — |
| 9.2 | 残量・残り時間 | value/power | `power` | — |
| 9.3 | 状態の語の列 | value/power | `power` | — |
| 9.4 | バッテリーなし | value/power | `power` | — |
| 10.1 | ドライブの数 | value/disk | `drive_letters` | — |
| 10.2 | 並び | value/disk | ビットの低い順 | — |
| 10.3 | レター・種類 | value/disk | `drive_letters`・`drive_kind` | — |
| 10.4 | 容量 | value/disk・Slot | `disk_space` | 刻み |
| 10.5 | 応答しないドライブ | QueryLane（ドライブごと） | `request_now` | 刻み |
| 10.6 | 増減 | Sampler | 消えたレターの置き場を空にする | 刻み |
| 10.7 | 60 秒ごと・2 分 | Sampler・Slot | `MaxAge` | 刻み |
| 11.1 | online の意味 | value/network | `network` | 刻み |
| 11.2 | 種類・コスト | value/network | `network` | 刻み |
| 11.3 | 下りの速度 | value/network | `network` | 刻み |
| 11.4 | 推定は同じ値 | answer | `network` | — |
| 11.5 | アドレス | value/network | `network` | 刻み |
| 11.6 | 10 秒で映す | Sampler・NoticeDesk | `MaxAge` 10 秒 | 刻み |
| 11.7 | 累計 | traffic | `TrafficMeter::tick` | 刻み |
| 11.8 | 外へ通信しない | os/network | 手元の表への問い合わせだけ | — |
| 11.9 | 記録に書かない | PrivateText・loggable_name・EnvError | — | — |
| 11.10 | 速度 | traffic | `TrafficMeter::tick` | 刻み |
| 11.11 | 測る前 | traffic・answer | `TrafficReading` | 刻み |
| 11.12 | 数が減ったとき | traffic | `TrafficMeter::tick` | 刻み |
| 12.1 | OS の明暗 | value/desktop | `theme` | — |
| 12.2 | アプリの明暗 | value/desktop | `theme` | — |
| 12.3 | 設定の変化 | 読むたびに聞く | `theme` | — |
| 12.4 | 邪魔しない | value/desktop・QueryLane | `notification_mode` | 刻み |
| 12.5 | 取れなければ値なし | Slot・answer | `Miss` | — |
| 12.6 | areka.exe | answer（固定） | — | — |
| 13.1 | モニターの電源 | notice | `PowerState` | — |
| 13.2 | セッション | notice | `SessionState` | — |
| 13.3 | 知らせの前 | notice | 初めの値 | — |
| 13.4 | 登録の失敗 | notice | `Registration` | — |
| 13.5 | スクリーンセーバー | os/machine | `screensaver_running` | — |
| 13.6 | タブレット | value/desktop | `tablet` | — |
| 14.1 | 値を作る所で待たない | 2 つの口の分け方 | `InstantPort` | — |
| 14.2 | 遅れても止めない | QueryLane | `request` | 刻み |
| 14.3 | 古さの上限 | Slot | `Freshness` | — |
| 14.4 | 保存しない | 読み手（書く口を持たない） | — | — |
| 14.5 | 終わりを遅らせない | SystemEnv | `stop`（待たない） | 終わり方 |
| 14.6 | 記録を増やさない | FailureLog | 繰り返しは `debug!` | — |
| 15.1 | 項目ごとの決定論のテスト | FakeOs | Testing Strategy | — |
| 15.2 | 平均のテスト | average・Sampler | 偽の時計 | — |
| 15.3 | 返事をしない OS | QueryLane・FakeOs | チャネルで止める | — |
| 15.4 | 道どうしの一致 | system_env_boot_tests | — | — |
| 15.5 | 知らせのテスト | notice | `NoticeDesk::on_notice` | — |
| 15.6 | 実機テスト | os_tests | `#[ignore]` | — |
| 15.7 | 祝日の照合 | holiday_tests | `syukujitsu.csv` | — |
| 15.8 | 実機の確かめ | Testing Strategy の手順 | `get_property` | — |
| 16.1 | 台帳の持ち主 | 実装の最初の手順 | — | — |
| 16.2 | 台帳の状態 | 実装の終わりの手順 | — | — |
| 16.3 | 10 項目の申し送り | `ukadoc-catalog-refresh` の brief | — | — |
| 16.4 | §8 の登記 | 「§8 に書くこと」 | — | — |
| 17.1 | 祝日名 | value/holiday | `holiday_name` | — |
| 17.2 | 振替休日・休日 | value/holiday | `holiday_name` | — |
| 17.3 | JP | answer | `home_region` | — |
| 17.4 | ほかの国は空 | answer | `home_region` | — |
| 17.5 | 計算・2022 年から | value/holiday | `holiday_name` | — |
| 17.6 | 変化 | 読むたびに計算 | `local_time`・`home_region` | — |
| 18.1 | 壁紙 | value/desktop・os/shell | `wallpaper` | — |
| 18.2 | モニターごと | value/desktop・value/monitor | 矩形で突き合わせる | — |
| 18.3 | 単色は空 | value/desktop | `WallpaperReading` | — |
| 18.4 | 10 秒で映す | NoticeDesk・Slot | `AnswerWithin` 10 秒 | — |
| 18.5 | 読む前は値なし | Slot | `Miss::NotYet` | — |
| 18.6 | パスを記録しない | PrivateText | — | — |
| 19.1 | ごみ箱の数と大きさ | os/shell | `recycle_bin` | — |
| 19.2 | 起動の時と知らせ | Sampler・NoticeDesk | `request` | — |
| 19.3 | まとめる | QueryLane | `RunningAgain` | 刻み |
| 19.4 | 調べる前・失敗 | Slot | `Miss` | — |
| 20.1 | 件数 | value/adapter | `assemble` | — |
| 20.2 | 並び | value/adapter | `assemble` | — |
| 20.3 | 名前で引く | value/adapter・key.rs | `find_by_name` | — |
| 20.4 | 項目の値 | value/adapter | `AdapterRow` | — |
| 20.5 | controllable は 0 | value/adapter | 固定 | — |
| 20.6 | default | value/adapter | 回線の LUID と比べる | — |
| 20.7 | 載せないもの | value/adapter | `is_listed` | — |
| 20.8 | 無い名前 | value/adapter | `Miss::NoSuch` | — |
| 20.9 | 2 秒・10 秒 | NoticeDesk・Sampler | `request`・`MaxAge` 10 秒 | 刻み |
| 20.10 | 調べる前 | Slot | `Miss::NotYet` | — |

## Components and Interfaces

| Component | Layer | Intent | Req Coverage | Key Dependencies | Contracts |
|---|---|---|---|---|---|
| InstantPort・SlowPort | 口 | OS の生の値を型で返す | 1.1, 14.1 | 無し | Service |
| EnvStore・Slot | 置き場 | 測った値と古さ | 2.2, 14.3 | 無し | State |
| QueryLane | 測る仕事 | 種類ごとに 1 本ずつ走らせる | 10.5, 14.2, 19.3 | EnvStore P0 | Service |
| Sampler | 測る仕事 | 5 秒の刻み | 8, 10.7, 11.6 | InstantPort P0・QueryLane P0 | Batch |
| NoticeDesk | 測る仕事 | 知らせを値と測り直しに変える | 13, 18.4, 19.2, 20.9 | EnvStore P0・QueryLane P0 | Event |
| value/ | 純粋な計算 | 生の値を正典の文字にする | 3〜13, 17〜20 | 無し | Service |
| SystemEnvSource | 読み手 | 名前から答えを返す | 1, 2 | value P0・EnvStore P0・InstantPort P0 | Service |
| SystemEnv | 結線 | 起動・登録・停止 | 1.3, 1.9, 1.10, 14.5 | 上の全部 P0 | Service |
| BootHooks | areka-ghost | 起動の途中で読み口を渡す | 1.9, 1.10 | SylphyaReader P0 | Service |
| 名前の括弧の読み | areka-sylphya | 数字だけの名前を保つ | 20.3, 11.9 | 無し | Service |

### 口（`port.rs`）

```rust
/// OS に値を聞けなかった理由（値の中身・名前・アドレスは持てない）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnvError {
    /// OS の関数が失敗した（関数の名前と番号）。
    Os { api: &'static str, code: i32 },
    /// この PC・この版の Windows では決められない。
    Unsupported(&'static str),
    /// 測るスレッドを起こせなかった。
    NoThread,
    /// 問い合わせの途中で panic した。
    Panicked,
}

/// 記録に出してはいけない文字（アダプタ名・壁紙のパス）。`Debug` は中身を出さない。
#[derive(Clone, PartialEq, Eq)]
pub struct PrivateText(pub String);

/// 読み手のスレッドから直に呼んでよい問い合わせ（待たない・遅れない）。
pub trait InstantPort: Send + Sync {
    fn real_ms(&self) -> u64;                 // 眠りの間も進む
    fn awake_now(&self) -> dola::TimePoint;   // 眠りの間は進まない
    fn local_time(&self) -> LocalTime;
    fn unix_time(&self) -> Result<u64, EnvError>;
    fn time_zone(&self) -> Result<TimeZone, EnvError>;
    fn idle_ms(&self) -> Result<u32, EnvError>;
    fn cursor(&self) -> Result<(i32, i32), EnvError>;
    fn monitors(&self) -> Result<Vec<MonitorRow>, EnvError>;
    fn os_version(&self) -> Result<OsVersion, EnvError>;
    fn native_arch(&self) -> Result<u16, EnvError>;
    fn wine(&self) -> Result<Option<WineHost>, EnvError>;
    fn ui_language(&self) -> Result<String, EnvError>;
    fn home_region(&self) -> Result<String, EnvError>;
    fn cpu_topology(&self) -> Result<Vec<u8>, EnvError>;
    fn logical_processors(&self) -> Result<u32, EnvError>;
    fn cpu_identity(&self) -> Result<CpuIdentity, EnvError>;
    fn cpu_features(&self) -> Result<CpuFeatureSet, EnvError>;
    fn cpu_times(&self) -> Result<CpuTimes, EnvError>;
    fn memory(&self) -> Result<MemoryReading, EnvError>;
    fn power(&self) -> Result<PowerReading, EnvError>;
    fn drive_letters(&self) -> Result<Vec<char>, EnvError>;       // GetLogicalDrives の印だけ
    fn drive_kind(&self, letter: char) -> Result<DriveKind, EnvError>; // `type` を読んだ時だけ
    fn theme(&self) -> Result<ThemeReading, EnvError>;
    fn screensaver_running(&self) -> Result<bool, EnvError>;
    fn slate(&self) -> Result<SlateReading, EnvError>;
}

/// 遅れうる問い合わせ。`QueryLane` のスレッドからだけ呼ぶ。
pub trait SlowPort: Send + Sync {
    /// 列のスレッドの始めに 1 回呼ばれ、戻り値はスレッドの終わりに落ちる（本番は COM の出入り）。
    fn enter(&self, lane: LaneKind) -> Box<dyn std::any::Any>;
    fn disk_space(&self, letter: char) -> Result<DiskSpace, EnvError>;
    fn network(&self) -> Result<NetworkReading, EnvError>;
    fn ras_profiles(&self) -> Result<Vec<RasProfile>, EnvError>;
    fn notification_mode(&self) -> Result<NotificationMode, EnvError>;
    fn wallpaper(&self) -> Result<WallpaperReading, EnvError>;
    fn recycle_bin(&self) -> Result<RecycleBinReading, EnvError>;
}
```

生の値の型は、文字にする前の数と列挙で持つ。主なもの:

| 型 | 欄 |
|---|---|
| `MonitorRow` | `reading: Option<MonitorReading>`（今ある型）・`dpi: Option<u32>`。読めない 1 枚は `None` のまま列に残す |
| `PowerReading` | `ac: Option<bool>`・`flags: u8`・`percent: Option<u8>`・`lifetime: Option<u32>`・`saver: bool` |
| `DriveKind` | `Fixed`・`Removable`・`Network`・`Optical`・`Ram`・`Unknown` |
| `NetworkReading` | `internet: bool`・`cost: Option<Cost>`・`line: Option<u64>`（回線の LUID）・`rows: Vec<InterfaceRow>` |
| `InterfaceRow` | `luid`・`name: PrivateText`・`if_type: u32`・`medium: i32`・`oper_status: i32`・`addresses: PrivateAddrs`・`down_bps`・`up_bps: Option<u64>`・`rx`・`tx: u64`・`in_list: bool`・`wifi_direct: bool` |
| `RasProfile` | `name: PrivateText`・`vpn: bool`・`state: RasState`（`Connected`・`Connecting`・`Disconnected`） |
| `WallpaperReading` | `position: Fit`・`color: (u8, u8, u8)`・`per_monitor: Vec<(ScreenRect, PrivateText)>` |

- 事前条件: `SlowPort` の関数は `QueryLane` のスレッドからだけ呼ぶ。`InstantPort` はどのスレッドからも呼べる。
- 変わらない値（`os_version`・`native_arch`・`wine`・`cpu_topology`・`cpu_identity`・`cpu_features`・`logical_processors`）は、`SystemEnv` が最初に成功した答えを `OnceLock` に控える。失敗は控えない。
- ドライブの `count`・`mountpoint`・容量の番号・刻みは `drive_letters` だけを使う。`GetDriveTypeW` を呼ぶ `drive_kind` は、`system.disk.index(ID).type` を読んだ時に、そのドライブにだけ呼ぶ。切れたドライブで遅れると分かったとき（M7）に、これだけを `SlowPort` へ移せる。
- `disk_space` は `SetThreadErrorMode(SEM_FAILCRITICALERRORS)` を合わせて使い、エラーの窓を出させない。

### 置き場（`store.rs`）

```rust
pub(crate) enum Freshness {
    /// 測り始めた時刻からこの長さ（ミリ秒）まで。
    MaxAge(u64),
    /// 頼んだ測り直しがこの長さで終わっていなければ使わない。
    AnswerWithin(u64),
    /// 最も新しい値をいつまでも使う。
    Latest,
}

pub(crate) enum Miss {
    /// 名前・番号・キーが無い（失敗ではない・記録しない）。
    NoSuch,
    /// 起動の後にまだ 1 回も測り終えていない（失敗ではない・記録しない）。
    NotYet,
    /// 測ったことは在るが、上限より古い値しか無い（失敗ではない・記録しない）。
    Stale,
    /// OS から取れなかった（最初の 1 回だけ警告する）。
    Unreadable(EnvError),
}

impl<T> Slot<T> {
    pub(crate) fn begin(&self, now_ms: u64) -> Started;      // 測り始めの時刻と世代
    pub(crate) fn finish(&self, started: Started, result: Result<T, EnvError>);
    pub(crate) fn clear(&self);
    pub(crate) fn read(&self, now_ms: u64, fresh: Freshness) -> Result<Arc<T>, Miss>;
}
```

- 錠を持つのは `Arc` を差し替える間と写す間だけ。測っている間は持たない。
- 値の時刻は、測り終えた時でなく**測り始めた時**にする。長く止まっていた問い合わせが後から返した答えは、古さの判定で落ちる。
- 失敗で終わったら前の値を捨てる（2.2）。
- `Slot` は世代の番号を持つ。`begin` が今の世代を返し、`finish` は同じ世代のときだけ書く。`clear` は世代を進めるので、外したドライブの走りかけの答えは書き戻されない。

| 値 | 古さの上限 | 測る前（`NotYet`） | 古いとき（`Stale`） | OS から取れないとき |
|---|---|---|---|---|
| `cpu.usage` | 10 秒 | 値なし | 値なし | 値なし |
| `cpu.load`・`memory.load` | 60 秒（窓の中の点が 0 なら古いとみなす） | 値なし | 値なし | 値なし |
| ディスクの容量 | 2 分 | `-1` | `-1` | `-1` |
| `network.status`・`.ipaddress`・`.downlink`・`.downlink.estimate` | 10 秒 | 値なし | 値なし | 値なし |
| `network.type`・`.cost` | 10 秒 | 値なし | 値なし | `unknown` |
| `network.rx`・`.tx` | 10 秒 | `0`（11.11） | 値なし | 値なし |
| `network.rx.rate`・`.tx.rate` | 10 秒 | 値なし | 値なし | 値なし |
| アダプタの一覧 | 10 秒（ネットワークと RAS の両方） | 値なし | 値なし | 値なし（取れなかった欄だけなら `-1`・`unknown`） |
| `dnd.mode` | 10 秒 | 値なし | 値なし | 値なし |
| 壁紙 | 測り直しが 10 秒で終わること | 値なし | 値なし | 値なし。画像のパスだけ取れないときは `path` が空 |
| ごみ箱 | 無し（控えた最新） | 値なし | — | 値なし |
| `monitor.power`・`session.state` | 無し | `on`・`active` | — | 値なし（登録の失敗） |

`NotYet` と `Stale` を分けるのは、`rx`・`tx` の累計が、復帰の直後や問い合わせが遅れたときに `0` へ落ちて見えないようにするため。

その場で聞く項目の「OS から取れないとき」は 2.1 の表のとおりで、書いていないものは値なし。`cpu.features` と命令名は、標準の判定を使うので失敗しない。次は失敗ではなく「無い」（`NoSuch`・警告しない）とする: 仮想マシンでない PC の `cpu.vmbrand`・x86/x64 のほかの `cpu.features`／命令名／`family`／`model`／`stepping`・設定が保存されていない `theme.os.mode`・部分の無い `locale.country`・矩形の合うものが無い壁紙。`EnvError::Unsupported`（64 を超える論理プロセッサなど）は `Unreadable` に入れて 1 回だけ警告する。

### 問い合わせの列（`lane.rs`）

```rust
pub(crate) enum Keep { Resident, WhileBusy }
/// 何の頼みで走るか。両方がまとまったときは `Tick`。
pub(crate) enum Trigger { Notice, Tick }

/// 列が外へ頼むこと。列は置き場も口も知らない。
pub(crate) struct LaneHooks {
    /// 列のスレッドの始めに 1 回呼ぶ（`SlowPort::enter` をつなぐ）。戻り値はスレッドの終わりに落とす。
    pub enter: Arc<dyn Fn() -> Box<dyn std::any::Any> + Send + Sync>,
    /// 問い合わせ 1 回の仕事。
    pub job: Arc<dyn Fn(Trigger) + Send + Sync>,
    /// 仕事が panic した、またはスレッドを起こせなかった（呼び手が `Slot` を失敗で終わらせる）。
    pub failed: Arc<dyn Fn(EnvError) + Send + Sync>,
}

impl QueryLane {
    pub(crate) fn new(kind: LaneKind, keep: Keep, settle: Duration, hooks: LaneHooks) -> Self;
    /// 知らせからの頼み。`settle` の間に来た頼みもまとめる。待たずに戻る。
    pub(crate) fn request(&self);
    /// 刻みからの頼み。間を置かずに走らせる。待たずに戻る。
    pub(crate) fn request_now(&self);
    /// 待たずに戻る。走っている問い合わせの答えは捨てる。
    pub(crate) fn close(&self);
}
```

- 同じ列の問い合わせは重ならない（知らせと刻みの頼みが混ざっても同じ）。返らない問い合わせが在っても、その列のスレッドが 1 本残るだけで、増えない。
- ドライブの列は、初めて見たレターで作り、`EnvStore` にレターごとの `Slot` を持つ。

### 刻み（`sampler.rs`・`average.rs`・`traffic.rs`）

- 1 刻みの中身は `Sampler::tick(&mut self)`。スレッドは `recv_timeout(5 秒)` で待ち、止める合図で終わるだけの薄い輪にする。テストは `tick` を偽の時計で直に呼ぶ。
- 1 刻みでする順: ⑴ 時計を 2 つ読んで眠りを判定 → ⑵ CPU とメモリ → ⑶ ドライブの並びを前と比べ、消えたレターの置き場を空にして、増えたレターを頼む → ⑷ ネットワーク・RAS・邪魔しないモードを頼む → ⑸ 12 刻みごと（初めの刻みを含む）に全ドライブを頼む。初めの刻みと復帰の刻みでは壁紙とごみ箱も頼む。
- **立て直し**: 12 刻み（60 秒）ごとに、次の 4 つを見る。⑴ 壁紙・ごみ箱の最後の問い合わせが失敗していれば頼み直す。⑵ ごみ箱の登録ができていない間は、最後の数え直しが成功していても頼み直す。⑶ 失敗した登録（電源・セッション・ごみ箱・IP Helper）をもう一度試すよう、知らせのスレッドへ合図を投げる（成功したら「登録の失敗」を消し、状態は初めの値から始める）。⑷ 知らせのスレッドか窓が無ければ、起こし直す。知らせの窓が無い間は、5 秒の刻みごとに壁紙も頼む（起床は増えない）。
- **返らない問い合わせ**: 列の仕事が 30 秒を超えて返らなければ、刻みが列の名前だけを `warn!` で 1 件残す（終わるまで繰り返さない）。
- **CPU の割合**: 前の刻みとの差で `(カーネル＋ユーザー − アイドル) ÷ (カーネル＋ユーザー)`（カーネルはアイドルを含む）。百分率にして四捨五入し、0〜100 に収める。分母が 0・値が減った・眠った区間は捨てる。プロセッサのグループが 2 つ以上なら測らず `Unsupported`（8.9）。
- **60 秒の平均**: `(測った時刻, 値)` を並べて持ち、読んだ時に 60 秒より古い点を除いて平均する。測りが遅れても窓は延びない。
- **通信量**: 1 刻みごとに全部のアダプタの数を LUID ごとに控え、次の刻みで今の回線の分だけを足す。

```rust
impl TrafficMeter {
    pub(crate) fn tick(&mut self, awake: dola::TimePoint, line: Option<u64>, counters: &BTreeMap<u64, (u64, u64)>);
    pub(crate) fn reading(&self) -> TrafficReading; // rx・tx の累計と、測れていれば速度
}
```

| 場面 | 累計に足す量 | 速度 |
|---|---|---|
| 初めの刻み | 0（基準を控えるだけ） | まだ無い |
| `online` で前の刻みにも同じ LUID が在る | 今の数 − 前の数 | 足した量 ÷ 眠りを除いた区間の秒 |
| 回線が切り替わった | 新しい回線の、前の刻みからの差（5 秒に満たない誤差は許す） | 同上 |
| 新しく現れた LUID・数が減った | 0 | 0 |
| `offline` | 0 | 0 |

ネットワークの測りは知らせでも走るが、累計を進めるのは刻みが頼んだ測りだけにする。列が仕事へ渡す `Trigger` が `Tick` のときだけ `TrafficMeter::tick` を呼ぶ。

### 知らせ（`notice.rs`・`os/notify.rs`）

```rust
pub enum OsNotice {
    DisplayPower(DisplayPower),      // On・Dimmed・Off
    Session(SessionChange),          // Locked・Unlocked・Disconnected・Connected
    Wallpaper,                       // 壁紙・色・モニターの構成が変わったかもしれない
    RecycleBin,
    Network,
    /// 知らせの窓のタッチ向けか（Windows 10 だけ・取れなければ理由）。
    InteractionMode(Result<bool, EnvError>),
}

impl NoticeDesk {
    /// 知らせの渡し先を決める 1 か所。待たない。
    pub(crate) fn on_notice(&self, notice: OsNotice);
    pub(crate) fn on_registered(&self, what: Registration, result: Result<(), EnvError>);
}
```

| OS の知らせ | 登録 | 直す先 |
|---|---|---|
| `WM_POWERBROADCAST`（`GUID_SESSION_DISPLAY_STATUS`・消灯 0／点灯 1／減光 2） | `RegisterPowerSettingNotification` | `DisplayPower` |
| `WM_WTSSESSION_CHANGE` | `WTSRegisterSessionNotification(NOTIFY_FOR_THIS_SESSION)` | `Session` |
| `WM_SETTINGCHANGE`・`WM_SYSCOLORCHANGE`・`WM_DISPLAYCHANGE` | 要らない（最上位の窓に届く） | `Wallpaper`。`WM_SETTINGCHANGE` は `wParam` が `SPI_SETDESKWALLPAPER` か、文字が `Desktop`・`ImmersiveColorSet`・空のものだけ |
| `WM_SETTINGCHANGE` の文字が `UserInteractionMode` | 要らない | `InteractionMode`（Windows 10 だけ） |
| ごみ箱の `SHChangeNotifyRegister` | 見えない窓へ `WM_APP` の番号で届く（`SHCNRF_NewDelivery` を付ける） | `RecycleBin` |
| `NotifyIpInterfaceChange`・`NotifyUnicastIpAddressChange` | OS のスレッドで呼び戻される | `Network`（ネットワークと RAS の両方の列を頼む） |

- セッションの状態は `disconnected` と `locked` の 2 つの印で持つ。切断中なら `disconnected`、そうでなくロック中なら `locked`、どちらでもなければ `active`。
- 窓は `wintf::executor` の `WindowType::TopLevel` で作り、表示しない（`WS_EX_TOOLWINDOW`・`WS_EX_NOACTIVATE`）。窓の手続きは値に直して渡し、`SlowPort` を呼ばない。ここが止まると、ほかのアプリの一斉の知らせも待たせるためである。
- 登録に失敗したものは、刻みの「立て直し」が 60 秒ごとに試し直す。ごみ箱は、登録できない間も 60 秒ごとに調べ直す。ネットワークは、登録できなくても 5 秒の刻みが残る。
- Windows 10 のタブレットの状態は、このスレッドが窓を作った時と知らせの時に読んで控える。遅れるなら外す（M19）。
- RAS の知らせ（`RasConnectionNotificationW`）は使わない。つないだ・切ったときは IP の口も変わるので、上の 2 つで足りると見る（M12）。
- **後の spec の使い方**: `os-state-events`・`desktop-change-events` は、`os/notify.rs` の窓の手続きに腕を、`OsNotice` に変種を足し、`NoticeDesk::on_notice` から自分の送り先へ渡す。値は `InstantPort` の `power`・`monitors` と置き場の壁紙を使う。相手が先に着地していれば、本 spec がその受け口に同じ知らせを足す。

### 読み手と登録（`names.rs`・`answer.rs`・`system_env.rs`）

```rust
pub(crate) static ITEMS: &[(&str, Item)];   // "system.monitor.index(*).rect" など
// `CPU_FEATURES`（"MMX"・"SSE4.1" など features の綴りの表）は value/cpu.rs に置き、names.rs が引く

impl PullSource for SystemEnvSource {
    fn read(&self, path: &PropPath) -> Option<String>;
}

#[derive(Resource, Clone)]
pub struct SystemEnv(/* Arc */);

pub fn start(world: &mut World);
pub fn stop(world: &mut World);
/// 渡した口で持ち主を作る（テストで偽の OS を差す・`test-support` でだけ公開）。
pub fn start_with(world: &mut World, instant: Arc<dyn InstantPort>, slow: Arc<dyn SlowPort>);
impl SystemEnv {
    pub fn attach(&self, reader: &SylphyaReader);
}
pub(crate) fn reader_hook(world: &World) -> Option<areka_ghost::ReaderHook>;
```

- `ITEMS` の 103 の形と、`CPU_FEATURES` の 24 の名前を小文字にして作る形（`system.cpu.sse4.1` は 4 区切り）を、1 つずつ `register_pull` へ渡す。読み手の `Arc` は 1 つを全部の形で使い回す。
- `read` は、名前の形から `Item` を引き、`answer` を呼ぶ。`Err(Miss::Unreadable)` なら `FailureLog` へ渡し、`fallback(item)`（2.1 の代わりの値）があればそれを、無ければ `None` を返す。
- 拡張命令の名前: `MMX SSE SSE2 SSE3 SSSE3 SSE4.1 SSE4.2 SSE4A AES PCLMULQDQ SHA AVX AVX2 F16C FMA BMI1 BMI2 LZCNT POPCNT ADX RDRAND RDSEED AVX512F AVX512BW`。
- `FailureLog` はプロセスで 1 つ。最初は `warn!(event = "system_env_unreadable", item, api, code)`、2 回目からは `debug!`。`item` は名前の形（`system.network.adapter(*).name`）で、聞かれた名前そのものは書かない。

### 起動の入口（`crates/areka-ghost/src/runtime_gate.rs`）

```rust
/// 作ったばかりの読み口を受け取る関数（SHIORI と kanade を起こす前に 1 回だけ呼ばれる）。
pub type ReaderHook = Box<dyn FnOnce(&areka_sylphya::SylphyaReader)>;

#[derive(Default)]
pub struct BootHooks {
    pub gate: Option<Box<dyn TalkGate>>,
    pub on_reader: Option<ReaderHook>,
}

pub fn boot_with_hooks(
    options: GhostBootOptions,
    kanade_stop: Option<Sender<KanadeNotice>>,
    origin: BootOrigin,
    shell: BootShell<'_>,
    balloon_dir: Option<&Path>,
    persist_failures: Option<Sender<areka_sylphya::PersistFailure>>,
    hooks: BootHooks,
) -> Result<GhostRuntime, GhostBootError>;
```

- 事後条件: `Ok` で戻ったとき、`on_reader` は `ShioriMsg` も `KanadeMsg::Boot` も送られる前に 1 回呼ばれている。マウントに失敗したときは呼ばれない。
- 束にするのは、`boot_wired` の引数が既に 7 つで、もう 1 つ足すと clippy の上限を超えるため。

### 名前の括弧の読み（`crates/areka-sylphya/src/key.rs`）

- 今の `parse_seg` は、括弧の中が数字だけなら番号にする。`system.network.adapter(007)` は `7` になって元の綴りが失われ、`u32` を超える数は読めない名前になる。
- **直す**: 区切りが 3 つ目で、前の 2 つが選択子の無い `system`・`network`、名前が `adapter` のときだけ、括弧の中をいつも `Selector::ByName` にする。ほかの名前の読みは 1 つも変わらない（1.8）。正準の文字との行き来も保たれる。
- 残る限り: 閉じていない `(` を含む名前（例 `a(b`）は引けない。`index(ID)` では引ける。
- `loggable_name(&str) -> Cow<str>` は、この道の括弧の中を `*` に置き換える。値なしの `debug!`・読めない名前の `warn!` と `debug!`・実行系が無いときの `warn!`・書き込みを断った記録で使う（11.9）。

### 項目ごとの決め（`value/`）

**時計・時間帯**: `GetLocalTime` を 1 回読んで部品を作る。`timezone.offset` は `Bias` に、夏時間の間は `DaylightBias`、標準時の間は `StandardBias` を足す（日本は `-540`）。`idletime` は 32 ビットの刻みどうしを回り込みの引き算にする。

**OS**: `RtlGetVersion` の版を使う。`name` は、ワークステーションならビルド 22000 以上を `Windows 11`、それより下を `Windows 10` とし、`DisplayVersion` を続ける（無ければ付けない）。サーバーはレジストリの `ProductName` の初めの 3 語（`Windows Server 2022`）。`locale.country` は 2 文字の英字か 3 桁の数字の部分で、無ければ値なし。

**CPU**: `cores` と `cache` は `GetLogicalProcessorInformationEx` のバイト列を純粋な関数で歩いて数える。`cache` は階層と種類ごとに全部足し、KB にする。`clock` は CPUID の 0x16 の基本の値、無ければレジストリの `~MHz`。`clockboost` は 0x16 の最大の値、無ければ `clock` と同じ。`vmbrand` は CPUID の仮想化の印が立っているときの 0x40000000 の文字列。`Microsoft Hv` なら 0x40000003 の「区画を作る」権限を見て、在ればルートの区画（仮想化を有効にした実機）とみなして値なしにする。

**モニターとカーソル**: `currentmonitor` と同じ芯で読む。`EnumDisplayMonitors` の順に番号を付け、`EnumDisplayDevicesW` で擬似のミラーのドライバー（`DISPLAY_DEVICE_MIRRORING_DRIVER`）に当たるものを除く。

**電源**: `ACLineStatus` は 0＝`battery`・1＝`ac`・ほか＝`unknown`。`BatteryFlag` の印を正典の順に並べ、`SystemStatusFlag` が 1 なら `power_saving` を足す。255（不明）なら印は無いものとする。`no_battery` のとき残量と残り時間は `-1`。

**ネットワーク**:

| 値 | 源 |
|---|---|
| `online` かどうか・コスト | WinRT の `NetworkInformation::GetInternetConnectionProfile`。水準が `InternetAccess` のときだけ `online` |
| 外へ出る回線 | `GetBestInterfaceEx`（公開の IPv4 の番地、だめなら IPv6 の番地への最良の経路）。手元の経路表を引くだけで、通信しない |
| 種類・速度・アドレス・数 | `GetAdaptersAddresses` と `GetIfTable2` を LUID で突き合わせる |

- 回線を経路表で決めるのは、VPN が選ばれているときに VPN の口が返るため（11.2）。`online` なのに経路が見つからなければ、種類は `unknown`、累計は進めない。
- 種類の語: 媒体が Bluetooth（`NdisPhysicalMediumBluetooth`）なら `bluetooth`。ほかは `IfType` で、6＝`ethernet`・71＝`wifi`・243 と 244＝`cellular`・237＝`wimax`・それ以外＝`other`。アダプタの一覧では `wimax` を `other` にする（正典の語に無い）。
- 速度は 1,000,000 で割って切り捨てる。OS が不明の印（全部のビットが 1）を返したら、`system.network.downlink` は値なし、アダプタでは `-1`。
- アドレスは IPv4・IPv6 の順。ループバックと `169.254.0.0/16`・`fe80::/10` を除く。

**アダプタの一覧**: `assemble(profiles, network)` が 1 つの並びを作る。

1. RAS の電話帳の項目（`RasEnumEntriesW`）を、OS が返す順に置く。電話帳が無い・サービスが無い PC は「0 件で成功」とみなし、一覧をアダプタだけで作る。種類は、項目の設定（`RasGetEntryPropertiesW`）が VPN なら `vpn`、ほかは `ppp`。
2. つながっているプロファイルは、名前が同じ（英字の大小を区別しない）口をアダプタの側から探し、アドレス・速度・LUID を借りる。借りた口はアダプタの側に載せない。
3. 残りのアダプタを `GetAdaptersAddresses` の順に置く。`IfType` が 24（ループバック）・131（トンネル）と、Wi-Fi Direct の仮想アダプタを除く。

`status` は、アダプタでは稼働中＝`connected`・休止（`Dormant`）＝`connecting`・停止と不在＝`disconnected`・ほか＝`unknown`。`default` は、`online` のときの回線の LUID を持つ項目だけ `1`。

**明暗・邪魔しない・タブレット**:

- `theme.os` は `SystemUsesLightTheme`（無ければ値なし）、`theme.app` は `AppsUseLightTheme`（無ければ `light`）。0 が `dark`、ほかが `light` で、`areka-reactor` の `theme_from` と同じ決まり。
- `NotificationMode` が `Unrestricted` なら `normal`、`PriorityOnly`・`AlarmsOnly` なら `quiet`、知らない数は `Unsupported`。
- タブレット: Windows 11 はタブレットモードが無くなり、文書は「変換できる PC の状態」を見るよう案内する。`GetSystemMetrics(SM_CONVERTIBLESLATEMODE)` が 0 で、かつ `GetAutoRotationState` に「センサー無し・対応していない・ドック中・ノート PC の状態」の印が 1 つも無いときだけ `tablet`。後の条件は、据え置きの PC では前の値に意味が無いため。Windows 10 は、知らせの窓に対する `UIViewSettings.UserInteractionMode` が `Touch` なら `tablet`、取れなければ値なし。

**壁紙**: `IDesktopWallpaper` でモニターごとの矩形・画像・表示スタイル・背景色を 1 回で読む。`system.monitor.index(ID).wallpaper.*` は、読んだ時の `monitors()` の ID 番目の矩形と同じ矩形の画像を返す。だから番号は `rect` と必ず同じ並びになる（18.2）。矩形が合わない（構成が変わった直後）間は値なし。`system.wallpaper.path` は主の画面の矩形で引く。

**祝日**: `holiday_name(year, month, day) -> &'static str` の 1 つの純粋な関数。

1. 日付の決まった祝日・第 n 月曜の祝日（成人の日・海の日・敬老の日・スポーツの日）・春分の日と秋分の日を並べる。春分は `floor(20.8431 + 0.242194 × (年 − 1980)) − floor((年 − 1980) ÷ 4)`、秋分は `23.2488` で同じ式（2099 年まで）。
2. 祝日が日曜なら、その後の最も近い祝日でない日を「振替休日」にする。
3. 前の日と次の日がどちらも祝日で、自分が祝日でも振替休日でもない日を「休日」にする。
4. 2021 年以前は空の文字列。

この決まりは、公開の一覧（`holiday-jp` の `holidays.yml`）の 2022〜2050 年と Python で比べ、29 年の全部で日付と祝日名が合うことを 2026-12-23 に確かめた（あちらは振替休日に元の祝日名を付けるので、その分は読み替えた）。内閣府の一覧との照合は実装の段でする。

地域は `GetUserDefaultGeoName` の `JP` で決める。取れなければ `name`・`country` は値なし。

### 終わり方

`stop` は `main` の `app.run()` の直後、`mcp::close` の隣で呼ぶ。止める印を立て、刻みのスレッドの送り口を落とし、知らせの窓へ終わりのメッセージを投げ、列を閉じる。どれも待たない（14.5）。知らせのスレッドは登録を外してから終わるが、間に合わなくてもプロセスの終わりで OS が片付ける。IP Helper の呼び戻しが使う控えは `Arc` で持たせ、外し終えるまで生かす。OS のセッションの終了（`session_end`）では何も足さない。

## Error Handling

- **待たない**: 読み手は、すぐ終わる問い合わせと、短い錠の読みだけをする。
- **取れない**: `Miss` の 3 つに分け、記録するのは `Unreadable` だけ。`unwrap`・`panic` は使わない。
- **列の中の panic**: 仕事 1 回ごとに受け、`error!` を 1 件残し、`Slot` を失敗で終わらせてから列を `Idle` へ戻す。次の頼みはふつうに走る。
- **権利に関わる文字**: アダプタ名・アドレス・壁紙のパスは `PrivateText`・`PrivateAddrs` で持ち、`Debug` でも出ない。`EnvError` は文字列を持てないので、失敗の記録にも混ざらない。
- **見える所**: スレッドの CPU は名簿の `actor:system-*` の行に出る。始まりと終わりだけ `info!` を 1 件ずつ残す。

## Testing Strategy

本物の時計・画面・電源・通信に頼らない。`FakeOs` は 2 つの口を実装し、値と失敗を項目ごとに差せる。問い合わせをチャネルで止められる。

### Unit Tests

| 対象 | 確かめること | 要件 |
|---|---|---|
| `names_tests` | 127 の形が全部読める名前・重なりが無い・`CPU_FEATURES` の全部が綴りのまま引ける・正典に無いキーに形が無い | 1.6, 2.5, 7.11 |
| `answer_tests` | 項目ごとに、値を返す場面と取れない場面。代わりの値は 2.1 の一覧の全部 | 2.1〜2.4, 3〜7, 9, 12, 15.1 |
| `failure_log_tests` | 同じ項目の 1 回目だけ警告・「無い」は警告しない・記録に差した名前とアドレスとパスの文字が無い | 2.7, 11.9, 18.6 |
| `average_tests` | 起動の直後・60 秒より前・60 秒より後・復帰の後・値が減ったとき | 8.1〜8.5, 15.2 |
| `traffic_tests` | 切り替え・`offline`・数が減る・新しい口・眠り・初めの刻み | 11.7, 11.10〜11.12 |
| `store_tests` | 古さの 3 つの決まり・測る前と古いときの区別（累計が `0` に落ちない）・外したドライブの遅い答えが書き戻されない・遅れて返った答えが使われない・失敗で前の値が消える | 14.3 |
| `lane_tests` | 走っている間の 10 回の頼みが 1 回になる・返らない列がほかの列を止めない・panic の後も次の頼みが走る・知らせと刻みの頼みの見分け・閉じるのに待たない | 10.5, 14.2, 14.5, 15.3, 19.3 |
| `sampler_tests` | 1 刻みの頼み先・問い合わせと登録の失敗から 60 秒後の立て直し・知らせの窓が無い間の壁紙・30 秒の警告・12 刻みごとの容量・ドライブの増減・復帰の測り直し・グループが 2 つの PC | 8.8, 8.9, 10.6, 10.7 |
| `notice_tests` | 起動の直後・消灯と減光・切断とロックの重なり・登録の失敗・壁紙とごみ箱とネットワークの頼み先 | 13, 15.5, 18.4, 19.2, 20.9 |
| `value/` の各テスト | 偽のバイト列のトポロジー・CPUID の値・電源の印の組・矩形・色・アダプタの並びと名前（`007`・括弧・`.` を含む名前） | 5〜7, 9, 11, 18, 20 |
| `holiday_tests` | 内閣府の一覧の 2022 年から載っている最後の年まで、全部の日を 1 日ずつ比べる | 15.7, 17 |
| `key_name_keyed_tests`（areka-sylphya） | `adapter(007)`・`adapter(99999999999)` が名前になる・ほかの名前の読みが変わらない・読みと書きの断りの記録にアダプタ名が出ない（書きの側は areka-ghost のテスト） | 1.8, 11.9, 20.3 |

- `syukujitsu.csv` は、実装の段に `https://www8.cao.go.jp/chosei/shukujitsu/syukujitsu.csv` から取り、UTF-8 に直して置く。先頭に取った日と URL、利用の条件を書く。**この環境からは届かなかった（プロキシが 403）ので、中身はまだ無い。作り物で代えない。** 一覧が振替休日も「休日」と書いている見込み（未確認）なので、比べるときは両方を「休日」に読み替え、「振替休日」と「休日」の区別は名指しの日付（例: 2026-05-06 と 2026-09-22）で別に確かめる。

### Integration Tests

| テスト | 確かめること | 要件 |
|---|---|---|
| `runtime_gate_tests`（areka-ghost） | SHIORI をつなぐ関数が走った時に、`on_reader` が済んでいる | 1.9 |
| areka-session の起動のテスト | 通常・簡易・切替・読み直し・2 体目のどれでも `system.platform` が読める | 1.3, 1.9, 1.10 |
| `system_env_boot_tests`（areka） | 同じ偽の値を、MCP・`\![get,property]`・`%property[…]`・SHIORI の読みで聞いて同じ文字になる。書き込みは値を変えない | 1.2, 1.7, 2.6, 15.4 |
| 同上 | 全部の列を止めた偽の OS で、読みが戻り、`stop` がすぐ戻る | 14.2, 14.5, 15.3 |

### 実機

- `os_tests` の `#[ignore]`: 本物の口の全部の関数を呼び、正典の形に合うことを見る。
- 手順（15.8）: 起動した areka に MCP の `get_property` で 35 項目を聞き、設定の画面とタスクマネージャーの値と見比べる。続けて、画面を消す・ロックする・壁紙を替える・ファイルを捨てる・Wi-Fi を切る・スリープする、をそれぞれ行い、書いた秒数の中で値が変わることを見る。
- 待機の CPU: `tools/perf/` の短い計測を、測るスレッドの有無で比べる。

## Windows で測ること

最初のタスクで先進坑 `pilot-system-env-probe` を書き、まとめて測る。結果は `research.md` に書いてから先へ進む。

| # | 測ること | 仮の答え | 外れたら直す所 |
|---|---|---|---|
| M1 | `GetTickCount64`・`GetSystemTimes` が眠りの間に進むか | `GetTickCount64` は進む | `os/clock.rs` の `real_ms` を壁時計の差に替える（時計が戻ったら区間を捨てる） |
| M2 | ロック中の `GetCursorPos` | 失敗する | 成功して古い位置を返すなら、`session.state` が `active` でない間を値なしにする（`answer.rs`） |
| M3 | 擬似モニターの除き方・`SM_CMONITORS` との一致 | ミラーのドライバーの印で除ける | `os/monitor.rs` の条件 |
| M4 | `ProductName`・`DisplayVersion` の実物（10・11・Server） | 上の「OS」のとおり | `value/machine.rs` |
| M5 | `~MHz`・CPUID 0x16 とタスクマネージャーの「基本速度」（Intel・AMD・arm64） | 0x16、無ければ `~MHz` | `value/cpu.rs` の順 |
| M6 | 仮想化を有効にした実機と、仮想マシンの中の CPUID | 「区画を作る」権限で見分けられる | 見分けられなければ `Microsoft Hv` をいつも値なしにする |
| M7 | 切れたネットワークドライブの `GetDriveTypeW`・`GetDiskFreeSpaceExW` の所要と、後者が止まっている間に areka を終わらせたときの所要（14.5） | 前者はすぐ戻る・後者は遅れる | 前者も遅れるなら、`drive_kind` だけを `SlowPort` へ移してドライブの列で測り、測る前の種類は値なしにする（`port.rs`・`os/disk.rs`・`answer.rs`・`lane.rs` の呼び手と偽の OS。要件 10.3 に「測る前」の決めが要る） |
| M8 | 眠っているハードディスクを 60 秒ごとの測りが起こすか | 起こさない | 固定ドライブの測りを 10 分ごとにし、要件 10.7 の数を直す |
| M9 | パッケージ外での `GetInternetConnectionProfile` の動作と所要・VPN 中の答え | 動く・1 秒より短い | `INetworkListManager`・`INetworkCostManager` に替える（`os/network.rs` だけ。名前は在る） |
| M10 | VPN 中の `GetBestInterfaceEx` | VPN の口を返す | `GetIpForwardTable2` で既定の経路を自分で選ぶ |
| M11 | 接続中のプロファイルと口の名前が同じか | 同じ | `RasGetProjectionInfoW` のアドレスで突き合わせる（構造体 `tagRASPPPIPW` は束縛に在る） |
| M12 | VPN をつなぐ・切る・ケーブルを抜くときに IP Helper の知らせが 2 秒以内に来るか | 来る | `RasConnectionNotificationW` の合図を待つ仕事を足す |
| M13 | `RasEnumEntriesW` を 5 秒ごとに呼ぶ負担・サービスを起こすか・電話帳の無い PC の戻り値 | 小さい | プロファイルの一覧を 10 秒ごとにする。要件 20.9 の中に収まる |
| M14 | Wi-Fi Direct の仮想アダプタの見分け | 説明の文字の初めが `Microsoft Wi-Fi Direct Virtual Adapter` | `os/network.rs` の条件 |
| M15 | パッケージ外での `NotificationMode` の値・所要・使える版 | 読める | 読めなければ値なし。`system-dnd` の列を消し、台帳を `vocabulary-only` にする |
| M16 | `IDesktopWallpaper` の矩形が `monitors()` と同じ画素か・スライドショーで知らせが来るか | 同じ・来る | 矩形が違えば、機器のパス（`EnumDisplayDevicesW` の `EDD_GET_DEVICE_INTERFACE_NAME`）で突き合わせる。知らせが来なければ、5 秒の刻みで壁紙も頼む |
| M17 | ごみ箱へ入れる・空にするときに `SHChangeNotifyRegister` の知らせが来るか・項目の多いときの所要 | 来る | デスクトップ全体を再帰で登録し、ごみ箱に関わる知らせだけを拾う |
| M18 | 見えない最上位の窓に、電源・セッション・一斉の知らせが来るか・減光と消灯の値 | 来る | 来ない種類だけ、`PowerSettingRegisterNotification` の呼び戻しか、刻みでの問い合わせに替える |
| M19 | タブレット: Windows 11 の変換できる PC・据え置きの PC、Windows 10 の `UserInteractionMode` が見えない窓で読めるかと所要 | 上の決めのとおり | 決められない側を値なしにする |
| M20 | 測るスレッドを足した後の待機の CPU と、`system.*` の読み 1 回の所要 | 差は 0.1 ポイントより小さい・1 ミリ秒より短い | CPU: 5 秒の刻みで RAS と邪魔しないモードを 2 回に 1 回にする。読み: 鍵の表に `system` の行を足して番人を通さない |

**骨組みが変わりうるもの**: 無い見込み。どれも 1〜2 ファイル（M7 は 5 か所）の中の直しで済む。要件の文に戻るのは M7・M8 の 2 つで、外れたらそこで止めて開発者に報告する。

## API の名前の確かめ

`windows-bindgen` 0.103.1・`windows-default` 0.102.1 を手元で動かし、使う名前がメタデータに在ることを 1 つずつ確かめた（2026-12-23・262 個）。注意が要るもの:

- RAS の構造体は `RASCONNW` などの別名ではなく、`tagRASENTRYNAMEW`・`tagRASENTRYW`・`tagRASCONNW`・`tagRASCONNSTATUSW`・`tagRASPPPIPW` の名前で在る。詰め方（4 バイト）も生成物に出る。
- 無いのは `ERROR_BUFFER_TOO_SMALL`（603）と、`ntdll` の `wine_get_version`・`wine_get_host_version`。定数と関数の型を手で書く。
- `tagRASCONNW` の `luid` はログオンのセッションの番号で、アダプタの LUID ではない（知識・未確認）。突き合わせに使わない。

## Security Considerations

- 外のサーバーへ通信しない。`GetBestInterfaceEx` に渡す番地は、経路表を引くための鍵としてだけ使う。
- IP アドレス・アダプタ名・壁紙のパスを、本 spec のコードは記録しない。台本がこれらの値を SHIORI のイベントに載せると、既定では出ない trace の記録（`shiori_request`）には残る。この記録は全イベント共通なので変えない。

## Performance & Scalability

- 待機: 足す起床は 5 秒に 1 回の 1 組と、60 秒に 1 回のドライブの数だけの短いスレッド。`idle-cpu-load` の判定（定常の平均 3.0% 未満）を超えないことを M20 で見る。
- 読み: その場で聞く項目は OS への問い合わせ 1〜数回。一覧の組み立ては数十件まで。

## 実装の段の手順とタスクの見込み

1. 実装を始めるとき: 台帳の 25 行の持ち主を直す（16.1）。`git show origin/main:.kiro/specs/os-state-events/design.md` を見て、先に決まっていれば知らせの受け口をそれに合わせる。
2. 終わるとき: 台帳の状態（16.2）・`ukadoc-catalog-refresh` への申し送り（16.3）・§8（16.4）。

**§8 に書くこと**: 時計の形と曜日の数・モニターとドライブの並び・MB の割り方・`cache` は全コアの合計・拡張命令の綴り・`ups` を返さない・`downlink.estimate` は `downlink` と同じ・64 を超える論理プロセッサでは負荷が値なし・祝日は日本だけ・`controllable` はいつも `0`・`platform` は `areka.exe`・つながっているプロファイルの口をアダプタの側に載せない・閉じていない括弧を含むアダプタ名は番号で引く。

| まとまり | タスクの数 |
|---|---|
| 先進坑で M1〜M20 を測り、設計を直す | 2 |
| 口・生の値の型・偽の OS・指示書 | 3 |
| 置き場・列・失敗の記録 | 3 |
| 名前の表・読み手・sylphya の括弧・起動の入口 | 4 |
| 時計・OS・カーソルとモニター | 4 |
| CPU の諸元 | 2 |
| 刻み・平均・メモリ | 2 |
| 電源・ディスク | 2 |
| ネットワーク・通信量・RAS・アダプタ | 4 |
| 知らせの窓・電源とセッションの状態 | 2 |
| 明暗・邪魔しない・タブレット・スクリーンセーバー | 2 |
| 壁紙・ごみ箱 | 2 |
| 祝日 | 1 |
| 通しのテスト・実機の確かめ・台帳と §8 | 3 |
| **合計** | **36** |

上は設計の時の見込み。タスク分解の結果は 38（`tasks.md`）。

分ける目安の 20 と、`roadmap.md` の上限「1 spec 30 タスク」を超える。上限を伝えたうえで開発者が例外を認めた（2026-12-23）ので 1 本のまま進め、まとまりごとに組み立てが通る順に並べる。

## 設計の話し合いの決め（2026-12-23）

開発者が推奨案で一括承認した。

| # | 決め |
|---|---|
| 1 | 祝日は日本の分だけを計算で持つ。ほかの国は空 |
| 2 | つながっているプロファイル（VPN など）の口は、アダプタの側に載せない |
| 3 | Windows 10 のタブレットモードも持つ。決められない PC では値なし |
| 4 | 復帰の直後（測り直すまで）の `cpu.usage`・`network.*` は値なし。眠る前の値を返さない |
| 5 | 既定では出ない trace の `shiori_request` に、台本が載せた IP アドレスが残ることは変えない |
| 6 | 約 36 タスクを 1 本で進める。`roadmap.md` の上限「1 spec 30 タスク」の例外（開発者の決め） |
| 7 | 要件の「決めの記録」の前提 17〜25 と、`theme.app` の設定が無いときの `light` は、書いたとおりで確定 |
