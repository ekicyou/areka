# Design Document: reactor-foundation

## Overview

**Purpose**: この設計は、WinUI3（`windows-reactor`）で描く部品の土台を新しいクレート `areka-reactor` に置き、areka の起動と終了の正規の道につなぐ。windows-reactor の列の spec（`reactor-popup-menu`・`reactor-settings-window`・`tasktray-icon` ほか）は、この土台の橋・XAML の土台の窓・境界の形の上で始まる。

**Users**: 直接の使い手は areka の開発者（後に続く部品の spec）である。利用者に見える変化は、Windows App Runtime の在る機械で通知領域に areka のアイコンが 1 つ出ることと、対応する OS が Windows 11 以降になることの 2 つである。

**Impact**: 依存の木に `windows-reactor` 0.101.0 とその先の 5 クレートが入る。プロセスに 2 本目の UI スレッド（reactor のスレッド・STA）が加わる。終了の後始末の 2 本の道（`finish_after_run` と OS のセッションの終了）に、reactor のスレッドを止める位置が 1 つずつ加わる。右クリックメニューは今の Win32 の出し方のまま変えない。

この文書の「確認済み」は一次情報（crates.io の公開ソース・上流リポジトリの該当コミット・この作業木のコード・`target\design-probe\` の試し）で確かめたもの、「未確認」は実機でしか確かめられず実装の段へ送るものを指す。

### Goals
- `areka-reactor` が「記述を受けて描き、結果を返す」だけの境界を持ち、公開の口に `windows-reactor` の型も束縛の型も出さない。
- reactor のスレッドの起動・在否の確かめ・絵の用意が主スレッドを待たせない。
- 終了の 2 本の道で、席を降ろす順に対して同じ位置で reactor のスレッドを止め、待ちに上限を置く。
- 橋の判断の分岐（状態の移り変わり・預かり・ちょうど 1 回・異常な終わり・待ちの打ち切り）を、WinUI3 も Windows App Runtime も使わない純粋な部品に置き、決定論テストで固定する。
- Windows App Runtime の無い機械で、窓を 1 つも出さずに今までどおり起動する。

### Non-Goals
- 右クリックメニューの移し替えと、メニューの記述の語彙（`reactor-popup-menu`）。
- 通知領域のアイコンの働き（文言の差し替え・右クリックのメニュー・クリックの受け口）（`tasktray-icon`）。
- 使えないことをゴーストの台詞で伝えること（`reactor-popup-menu` が決める）。
- フライアウトの形の部品・キーボードの操作・外を押して閉じる作法・重なりの順（最初にそれを要る spec）。
- Windows 10 で areka を起動できるように保つ手当て。
- XAML の土台を自前で立てる形・`windows-reactor` のフォーク（見積もりの記録だけ）。

## Boundary Commitments

### This Spec Owns
- クレート `crates/areka-reactor/` の全部: 公開の型（記述・結果・土台の状態・使えない理由）・橋の帳簿・主スレッドの側の取っ手 `Foundation`・在否の確かめ・reactor のスレッドの本体・XAML の土台の窓・メニューの形の部品（項目 1 つ分の記述）・WinUI3 の束縛。
- 束縛の入力: 指示書 `crates/tool-bindings/src/areka-reactor.txt` と、上流から写した WinUI の winmd（`crates/tool-bindings/winmd/`）と出どころの記録。
- 本体のつなぎ `crates/areka/src/reactor/`: 窓口（起こす・汲む・止める）・環境変数の読み・最小の消費者。
- 終了の 2 本の道に置く「reactor のスレッドを止める位置」と、その上限。
- 通知領域のアイコン 1 つ（絵と固定の文言「areka」・何もしない）。
- 対応する OS の文（Windows 11 以降）と、利用者向けの説明書のその分の書き換え。
- 重さの測り・上流に頼る所の一覧・上流へ返す事実の、spec の記録。

### Out of Boundary
- メニューに何を並べるか（`crates/areka/src/menu/plan.rs`）・押した後の動き（`menu/*_frame.rs`）・今の Win32 の出し方（`menu/win32.rs`）。どれも触らない。
- SHIORI・イベント・台本・設定の値（sylphya）。
- ゴーストに話させる口（今は MCP の中の `ask_kanade` だけ）。この spec は作らない。
- 配布 zip の中身（増やさない）・インストーラー版・Windows App Runtime の同梱。
- `tools/bindings_api_guard.py` の判定の広げ（`windows-reactor` の型の見張りは `areka-reactor` の中の検査で持つ）。
- 全体テストの段の追加（取り寄せの段・ハッシュの照合の段は足さない）。

### Allowed Dependencies
- `areka-reactor` → `areka-actor`（スレッドを起こす口と配送の知らせ）・`windows-reactor`（`=0.101.0`）・`windows-core`・`windows-collections`（束縛が使う `IVector`）・`tracing`・`thiserror`。dev は `log-capture-kit`・`temp-path-kit`。
- `areka-reactor` は `wintf`・`bevy_ecs`・`dola`・`areka-session`・`areka-runtime`・`areka-input`・`areka-ghost`・`areka-kanade`・`areka-sylphya`・`areka-sakura`・`areka-seriko`・`areka-shiori-*`・`areka-user-data`・`areka`（本体）に依存しない。
- `areka`（本体）→ `areka-reactor`。`areka-reactor` を依存に書く `Cargo.toml` は本体の 1 つだけ、`windows-reactor` を依存に書く `Cargo.toml` は `areka-reactor` の 1 つだけ（根の `[workspace.dependencies]` には足さない）。
- `areka-session` は `areka-reactor` を知らない。終了のときは `BodySystems` の関数の口を通して本体を呼ぶ。
- `windows-reactor` の名前（`windows_reactor::…`）を綴るのは `crates/areka-reactor/src/reactor_thread/app.rs` の 1 ファイルだけ。WinUI3 の束縛の型を使うのは `areka-reactor` の `reactor_thread/` の下と `foundation.rs`（`DispatcherQueue` の控え）だけ。

### Revalidation Triggers
- 公開の型（`Outcome`・`UnavailableReason`・`PartDescription`・`FoundationState`）の形が変わる → `reactor-popup-menu` ほか後に続く spec が受け直す。
- `windows-reactor` の版を上げる → winmd の写し直し・束縛の作り直し・「上流に頼る所の一覧」の全部の確かめ・実機の確かめ。
- reactor のスレッドを止める位置か上限が変わる → 終了の順を使う spec（`areka-session` の `session_end`）の予算の見直し。
- 結果を主スレッドへ届ける道（刻みで汲む形）が変わる → 結果を読む系の並びの見直し。
- 通知領域のアイコンの宣言（鍵・絵の渡し方）が変わる → `tasktray-icon`。

## Architecture

### Existing Architecture Analysis
- **スレッドの型**: 外部のランタイムを 1 本のスレッドに閉じて公開の口に外部の型を出さない前例が `areka-mcp`（tokio を `spawn_actor("mcp", …)` に閉じる）に在る。`spawn_actor` を通ったスレッドは `crates/areka/src/thread_roles.rs` のフックで wintf のスレッド名簿に `actor:<名>` として載る（確認済み）。
- **主スレッドへ届ける道**: 背景のスレッドが線へ届けて `areka_actor::delivered()` を呼ぶと、起床の旗（`tick_wake::APP`）が立ち、次の画面更新の刻みで系が汲む（kanade・sylphya・MCP が今この形）。旗の立たない画面更新では刻みを省く（tick の門）。
- **終了の道は 2 本**: ⑴ `app.run()` が戻った後の `finish_after_run` の後始末。⑵ OS のセッションの終了で、窓の手続きの中の `areka_session::session_end::end_session_from` が同期に降ろす（戻った直後にプロセスが終わらされうる）。どちらも「席を降ろす → 起動中の印の始末 → 背景の書き込みの待ち」の順を持ち、⑵ は入った時点から 3 秒の予算 1 つで数える。本体の物を `areka-session` から呼ぶ口は `BodySystems`（関数の口の束・World の資源）。
- **束縛の道具**: 指示書は `windows-bindgen` の引数ファイルそのもので、`--in` を書けば道具を変えずに別の winmd を読める。公開の口の見張りは「lib の指示書が `crates/<package>/src/bindings.rs` へ書く crate」を自動で拾う（確認済み）。
- **主スレッドの COM と DPI**: 主スレッドは MTA の側。プロセスの DPI は `WinApp` の初期化が `SetProcessDpiAwarenessContext(PER_MONITOR_AWARE_V2)` で決める（`crates/wintf/src/runtime/mod.rs`・確認済み）。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    subgraph MainThread[主スレッド]
        Consumer[結果を読む系と最小の消費者]
        Desk[本体の窓口 reactor desk]
        Foundation[Foundation と橋の帳簿]
    end
    subgraph ReactorThread[reactor のスレッド]
        Prep[準備 在否の確かめと絵の用意]
        App[ReactorApp 入口]
        Host[XAML の土台の窓]
        Menu[メニューの形の部品]
        Icon[通知領域のアイコン]
    end
    Session[areka session の終了の道]
    Upstream[windows reactor]
    Consumer --> Desk
    Desk --> Foundation
    Foundation -->|仕事の線と起こし| App
    App -->|知らせの線と配送の知らせ| Foundation
    Prep --> App
    App --> Host
    Host --> Menu
    App --> Icon
    App --> Upstream
    Session -->|BodySystems の口| Desk
```

**Architecture Integration**:
- **選んだ型**: 「外部のランタイムを 1 本のスレッドに閉じ、主スレッドには値の線だけを見せる」（`areka-mcp` と同じ）。判断の分岐は主スレッドの側の純粋な帳簿に集め、reactor のスレッドは「仕事を順に実行して知らせを送る」だけにする。
- **境界の分け方**: `areka-reactor` は描くことだけ。起こす時機・止める位置・環境変数・最小の消費者は本体（`crates/areka/src/reactor/`）。終了の順は `areka-session` が持ち、本体の口を呼ぶ。
- **保つ型**: tokio を入れない・スレッドは `spawn_actor`・束縛は crate ごとに非公開・生成物はコミット・失敗は `error!` と結果で返す・メッセージボックスを出さない。
- **新しい部品の理由**: 帳簿（ちょうど 1 回と状態を決定論で固定するため）・在否の確かめ（上流が自分で窓を出す前に断るため）・絵の用意（上流がファイルの道しか受けず、読めないと panic するため）。
- **steering との整合**: `tech.md`「Windows の API の束縛」に、WinUI の winmd を入力に足す 1 点だけの例外を書く。

**依存の向き**（左が下の層。左から右へだけ依存する）:

`areka-actor` → `areka-reactor` → `areka`（本体の `reactor/`）
`areka-session` →（`BodySystems` の関数の口）→ `areka`（本体の `reactor/`）

`areka-reactor` の中の向き: `api` → `bridge`（線を渡る型）→ `ledger` → `runtime_check` → `reactor_thread`（`notify_icon`・`host`・`menu`・`app`）→ `foundation`。`foundation` だけが全部を知り、`reactor_thread::run` をスレッドの本体として起こす。`api`・`bridge`・`ledger`・`runtime_check` の読み分けの関数は、束縛にも `windows-reactor` にも触れない。

### 主な決め

| 件 | 決め | 根拠 |
| --- | --- | --- |
| 在否の確かめ | 上流と同じ 2 つの呼び出し（`TryCreatePackageDependency` → `AddPackageDependency`・同じ引数）を門にし、門が「解決できない」と答えたときだけ `GetPackagesByPackageFamily` で「無い／版が足りない」を見分ける。reactor のスレッドの上で、上流の入口を呼ぶ前に行う | 上流は「解決できない」のとき `MessageBoxW` を出し、止める口が無い（確認済み）。同じ呼び出しを先に通せば上流と同じ答えになる。主スレッドは待たない |
| 結果を主スレッドへ届ける道 | reactor のスレッドが `mpsc` へ送って `areka_actor::delivered()` を呼び、起きた刻みの系が汲む | 結果を受ける呼び手は World を要る。World を安全に持てるのは刻みの中で、OS のメニューやドラッグの中で World が借りられているあいだは刻みが見送られ、空いた最初の刻みで出た順に届く（要件 4.7 の形そのもの）。`spawn_ui` は World を持たず、借りられないときの預かりと起こし直しを別に組むことになる |
| 止める位置 | 2 本の道とも「席を降ろす → 起動中の印の始末 → 背景の書き込みの待ち」の後・告知の前の 1 か所 | 印の始末と利用者のデータの書き込みは reactor より先に済ませる。reactor が止まらなくても印と終了コードが変わらない位置になる |
| 絵の渡し方 | 本体が `crates/areka/icon/tray.ico` をバイトで持ち（`include_bytes!`）、reactor のスレッドが OS の一時フォルダへ書き出して、上流と同じ `LoadImageW` で読めることを確かめてから宣言する。配布 zip にファイルを足さない | 上流はファイルの道だけを受け、読めないと呼び戻しの中で panic する（確認済み）。`tray.ico` と `icons.res` は同じ道具が同じ PNG から作る |
| `windows-reactor` の型の見張り | `windows_reactor` の綴りを 1 ファイルに限り、crate の常設の字面の検査で固定する | 公開の口に出るには公開の署名で名指す必要がある。綴る場所が非公開の 1 ファイルなら漏れる道が無い。見張りの道具は広げない |
| winmd | 上流の `crates/tools/reactor-metadata/winmd` の 27 ファイルをそのまま写す | フォルダごとの差し替えで版を上げられ、git の木のハッシュが上流と同じになる |
| 束縛の版 | 本線と同じ `windows-bindgen` 0.103 | 0.103.1 が WinUI の winmd を読み、`--full`・`--modules` なしで要る型を作り、`windows-core` 0.101 の下で x64 と arm64 の `cargo check` が通る（確認済み） |

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
| --- | --- | --- | --- |
| UI の土台 | `windows-reactor` `=0.101.0` | XAML の `Application`・メッセージループ・通知領域のアイコン | プレビュー。`=` で固定。フォークも `[patch]` も無し |
| 推移の依存 | `windows-window`・`windows-future`・`windows-reference`・`windows-threading`・`windows-time` 0.101.0 | `windows-reactor` が引く | どれも `MIT OR Apache-2.0`（確認済み: 公開の `Cargo.toml`） |
| COM の土台 | `windows-core` 0.101・`windows-collections` 0.101 | 束縛の共通の型（`IVector` ほか） | `windows-core` は 0.101.0 の 1 つに解決（試しの `cargo tree` で確認済み） |
| WinUI3 の束縛 | `windows-bindgen` 0.103＋上流の winmd（Windows App SDK 2.6.4） | `DispatcherQueue`・`DesktopWindowXamlSource`・`MenuFlyout` ほか | 生成物はコミット。作るのは `tool-bindings` だけ |
| スレッド | `areka-actor`（`spawn_actor`・`delivered`） | reactor のスレッド・主スレッドの起こし | 役割名は `actor:reactor` |
| 主スレッドの刻み | `wintf` の `TickWaker`・`bevy_ecs` の系（本体の側だけ） | 知らせを汲む・起動の上限の刻み | `areka-reactor` は `wintf` を知らない |
| 実行時の前提 | Windows 11 以降・Windows App Runtime 2.6.4 以上（機械に入っている物） | WinUI3 の DLL | 無ければ土台は「使えない」で areka は動く |

## File Structure Plan

### Directory Structure
```
crates/areka-reactor/
├── Cargo.toml                    # publish = false # 理由 ／ windows-reactor = "=0.101.0"
└── src/
    ├── lib.rs                    # //! 頭書き・モジュールの宣言・公開の口の出し直し（中身を持たない）
    ├── api.rs                    # 公開の型: 記述・結果・土台の状態・使えない理由・起こすときの指定
    ├── bridge.rs                 # 線を渡る型: Ticket・Job・Event・PartEnd・EndCause（スレッドをまたぐ値はここと api.rs だけ）
    ├── ledger.rs                 # 橋の帳簿（純粋）: 状態・預かり・ちょうど 1 回・起動の上限・停止
    ├── ledger_tests.rs
    ├── foundation.rs             # 主スレッドの側の取っ手 Foundation: 起こす・送る・汲む・止める
    ├── foundation_tests.rs       # 偽の本体のスレッドで起動・異常な終わり・待ちの打ち切りを回す
    ├── runtime_check.rs          # 在否の確かめ: OS の呼び出しと、答えの読み分け（純粋）
    ├── runtime_check_tests.rs
    ├── reactor_thread/
    │   ├── mod.rs                # スレッドの本体: 準備 → 入口 → 終わりの知らせ
    │   ├── app.rs                # windows_reactor を綴る唯一のファイル: Application の実装
    │   ├── notify_icon.rs        # 絵の書き出し・読めることの確かめ・通知領域の在りかの確かめ
    │   ├── notify_icon_tests.rs
    │   ├── host.rs               # XAML の土台の窓（Win32 の窓＋DesktopWindowXamlSource）
    │   └── menu.rs               # メニューの形の部品: 開く・閉じる・結果
    ├── bindings.rs               # 生成物（指示書 areka-reactor.txt）
    └── lib_tests.rs              # 常設の字面の検査（綴りの在りか・依存の在りか・上流の定数）

crates/tool-bindings/
├── src/areka-reactor.txt         # 指示書（--in winmd の置き場 ＋ --in default）
└── winmd/
    ├── README.md                 # 出どころ・コミット・元の Windows App SDK の版・ライセンス・写し直しの手順
    ├── .gitattributes            # *.winmd -text
    └── winui/                    # 上流の crates/tools/reactor-metadata/winmd の 27 ファイルをそのまま

crates/areka/src/reactor/
├── mod.rs                        # 子の宣言と、main.rs・BODY_SYSTEMS から呼ぶ口（install・register・stop）
├── desk.rs                       # 主スレッドの側の窓口 ReactorDesk: Foundation を持つ・汲む系・止める
├── desk_tests.rs
├── env.rs                        # AREKA_REACTOR_RUNTIME・AREKA_REACTOR_TRIAL の読み（純粋）
├── env_tests.rs
├── trial.rs                      # 最小の消費者（確かめの走りだけ）: 筋書きの進め方（純粋）と系
└── trial_tests.rs

crates/areka/tests/reactor_real_run.rs    # 実機の確かめ（AREKA_REACTOR_REAL_RUN が無ければ飛ばす）

.kiro/specs/reactor-foundation/
├── measurements.md               # 重さの測りの手順と数値・実機の確かめの記録（実装の段で書く）
└── upstream.md                   # 上流に頼る所の一覧の確かめの結果・自前とフォークの見積もり・上流へ返す事実
```

### Modified Files
- `Cargo.lock` — `windows-reactor` ほか 6 クレートが入る。
- `crates/areka/Cargo.toml` — `areka-reactor` を 1 行足す。
- `crates/areka/src/main.rs` — `mod reactor;`・`app.run()` の直前で起こす・後始末の閉包の中で止める・`BODY_SYSTEMS` に `stop_reactor`・`register_body_after_input` に汲む系の登録・頭書きの終了の並び。
- `crates/areka-session/src/body_systems.rs` — `BodySystems` に `stop_reactor: fn(&mut World, WaitBudget)` を足す（`NO_BODY` は何もしない）。
- `crates/areka-session/src/session_end.rs` — 背景の書き込みの待ちの後で `stop_reactor` を呼ぶ・頭書きと「join と同期の送信」の節に reactor のスレッドの段を足す。
- `crates/tool-bindings/src/main.rs` — `INSTRUCTIONS` に `"areka-reactor"`。
- `crates/areka/src/thread_roles_tests.rs` — `reactor` が `actor:reactor` になることの 1 件。
- `crates/real-run-kit/src/launch.rs` — 子の既定の環境に `AREKA_REACTOR_RUNTIME=absent` と、回の置き場へ向けた `TEMP`／`TMP` を足す。既定を外す口を 1 つ持つ。
- `crates/areka/tests/` のうち `areka.exe` を子として起こすテスト（`smoke_boot_loop_exit.rs`・`embedded_icon_test.rs` と `*_real_run.rs`）— `real-run-kit` を通さずに起こしている所に同じ既定を渡す。
- `.kiro/steering/tech.md` — `windows-reactor` の項（版・用途・版を上げるときの確かめ）・`windows-future`／`windows-collections` の文の直し・「Windows の API の束縛」の `areka-reactor` の例外・束縛を作る版の関係・対応する OS・環境変数 2 つ。
- `.kiro/steering/structure.md` — `areka-reactor` の節（置き場・目的・依存・使う側・境界・終了の位置と上限）・本体の `reactor/`・`tool-bindings` の `winmd/`。
- `README.md`・`dist/README.txt` — 対応する OS（Windows 11 以降）と通知領域のアイコンの文。
- `doc/testing.md` — 実機の確かめ（`AREKA_REACTOR_REAL_RUN`）の回し方。
- `THIRD-PARTY-NOTICES.md` — `cargo about generate` で作り直す。
- `deny.toml`・`about.toml`・`tools/package.ps1`・`tools/test-all.ps1`・`tools/bindings_api_guard.py` — **変えない**（許可の一覧に無いライセンスが出たときだけ、開発者の承認の後に `deny.toml`／`about.toml` を直す）。

## System Flows

### 起動（reactor のスレッドの中）

```mermaid
sequenceDiagram
    participant M as 主スレッド
    participant R as reactor のスレッド
    participant U as windows reactor
    M->>R: spawn_actor reactor
    Note over M: 待たずに app run へ進む
    R->>R: 在否の確かめ
    alt 無い または 版が足りない または 確かめの失敗
        R-->>M: Ended 準備の失敗
    else 在る
        R->>R: 通知領域の在りかと絵の確かめ
        alt 絵を用意できない
            R-->>M: Ended 準備の失敗
        else 用意できた
            R->>U: run_application
            U->>R: create
            R->>R: 土台の窓を作る
            R-->>M: Ready
            Note over R: 預かった仕事を順に実行
        end
    end
    M->>M: 起きた刻みで帳簿に通す
```

- 「reactor のスレッドを起こす」は、上流の入口 `App::run_application` を呼ぶことを指す。準備（在否の確かめ・絵の用意）が通らなければ入口を呼ばずにスレッドを終える（要件 2.13・8.2）。
- 主スレッドが `Ready` を受ける前に起動の上限（10 秒）が来たら、帳簿が「使えない（起こせなかった）」にする。上限の時刻で刻みが回るように、起こすときに `TickWaker::wake_after` を預け、「起動中」のあいだ `pump` が預け直す。

### 部品を開いて結果を受ける

```mermaid
sequenceDiagram
    participant C as 呼び手の系
    participant F as Foundation
    participant R as reactor のスレッド
    C->>F: open 座標と記述
    F->>F: 帳簿に受け口を登記
    F->>R: 仕事 Open を線へ
    F->>R: TryEnqueue で起こす
    R->>R: 土台の窓を座標へ動かし ShowAt
    Note over R: 開いているあいだ主スレッドに依らない
    R->>R: 項目が選ばれる または 閉じる
    R-->>F: 知らせ PartOutcome
    R-->>F: delivered で刻みを起こす
    F->>F: 汲む系が帳簿に通し受け口へ置く
    C->>F: 同じ刻みで受け口から受け取る
```

- 結果を読む系は汲む系（`reactor::desk::pump`）の後に並べ、起きた刻みの中で受け取る（次の刻みへ持ち越さない）。
- 土台の状態が「使えない」「止まった」のときの `open` は、線へ送らずにその場で受け口へ結果を置く。

### 停止

```mermaid
sequenceDiagram
    participant M as 主スレッド
    participant F as Foundation
    participant R as reactor のスレッド
    participant U as windows reactor
    M->>F: stop 待ちの上限
    F->>F: 残りの受け口の全部に 止まった を置く
    F->>R: 止める旗と仕事 Stop と起こし
    R->>R: 開いている部品と土台の窓を畳む
    R->>U: context exit
    U->>R: run_application が戻る
    Note over U: 通知領域のアイコンが消える
    R-->>F: Ended
    F->>F: 上限まで Ended を待つ
    alt 上限の内
        F-->>M: 止まった
    else 上限を越えた
        F-->>M: 打ち切り 記録 error
    end
```

### 土台の状態

```mermaid
stateDiagram-v2
    [*] --> Starting
    Starting --> Usable: Ready
    Starting --> Unavailable: 準備の失敗 入口の失敗 起動の上限
    Usable --> Unavailable: 終了の指示なしに終わった
    Starting --> Stopped: stop
    Usable --> Stopped: stop
    Unavailable --> Stopped: stop
    Stopped --> [*]
```

- `Starting`＝起動中・`Usable`＝使える・`Unavailable`＝使えない・`Stopped`＝止まった。
- 「使えない」から「使える」へは戻らない。「止まった」から起こし直さない（プロセスに 1 回）。

### 終了の順（2 本の道で同じ）

| 順 | `finish_after_run`（通常） | OS のセッションの終了 |
| --- | --- | --- |
| 1 | 全部の席を降ろす | 全部の席を降ろす（予算 3 秒） |
| 2 | 起動中の印の始末 | 起動中の印の始末 |
| 3 | 背景の書き込みを待つ（`exit_budget`） | 背景の書き込みを待つ（同じ予算の残り） |
| **4** | **reactor のスレッドを止める（止める呼び出しから 3 秒）** | **reactor のスレッドを止める（同じ予算の残り）** |
| 5 | 告知 → 降ろした結果 → CPU 報告の最後の 1 枚 | 終わりの記録 |

- OS のセッションの終了の道で止めた後は、`fn main` の後始末の「止める」は何もしない（状態が「止まった」）。
- 起動の失敗で `app.run()` より前に戻る道（窓を開けない・起動中の印を書けない）は、reactor のスレッドを起こす前に在る。起こした後の出口は上の 2 本だけになる。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
| --- | --- | --- | --- | --- |
| 1.1 | 新しいクレート | `areka-reactor` の全体 | `lib.rs` | — |
| 1.2 | 公開版のまま使う | `Cargo.toml`・`lib_tests`（依存の在りか） | — | — |
| 1.3 | 足すクレートを限り `tech.md` に書く | 文書と登記 | — | — |
| 1.4 | `=` で固定・版を上げるときの確かめ | `Cargo.toml`・文書と登記 | — | — |
| 1.5 | `windows-core` を 1 つの版に | `Cargo.toml`（`cargo tree -d` で確かめる） | — | — |
| 1.6 | `publish = false` と理由 | `Cargo.toml` | — | — |
| 1.7 | 補助 exe・中継の木に入れない | `lib_tests`（依存の在りか） | — | — |
| 1.8 | 依存の監査と告知の作り直し | 文書と登記（`tools/test-all.ps1 -License`） | — | — |
| 1.9 | 許可の一覧を黙って広げない | 文書と登記 | — | — |
| 1.10 | `structure.md` の節 | 文書と登記 | — | — |
| 2.1 | 別のスレッドとして起こす | `reactor::desk`・`Foundation` | `Foundation::start` | 起動 |
| 2.2 | 主スレッドで待たない | `Foundation`・`reactor_thread` | `Foundation::start` | 起動 |
| 2.3 | 「使える」と起動の時間の記録 | `reactor_thread`・`Ledger` | `Event::Ready` | 起動 |
| 2.4 | 起動の失敗・上限 | `Ledger`・`reactor_thread` | `Ledger::on_time`・`Event::Ended` | 起動・状態 |
| 2.5 | 状態を 4 つで示す | `api`・`Ledger` | `Foundation::state` | 状態 |
| 2.6 | プロセスに 1 本 | `Foundation`・`reactor::desk` | `Foundation::start` | — |
| 2.7 | スレッド名簿の役割名 | `Foundation`（`spawn_actor("reactor")`） | — | — |
| 2.8 | アイコンのほかに見える物を出さない | `XamlHost` | — | — |
| 2.9 | 窓を作らない走りで起こさない | `main.rs` の並び | — | — |
| 2.10 | アイコンを出し続ける | `ReactorApp` | `Application::view` | — |
| 2.11 | 同じ絵・固定の文言・何もしない | `reactor::desk`・`ReactorApp` | `NotifyIconSource` | — |
| 2.12 | 止まるときアイコンを消す | `ReactorApp`（上流の `Drop`） | — | 停止 |
| 2.13 | 絵を用意できないとき起こさない | `notify_icon` | `prepare` | 起動 |
| 2.14 | 通知領域が登録を受け付けないとき起こさない | `notify_icon` | `prepare` | 起動 |
| 3.1 | 決まった 1 つの位置で止める | 終了の口・`reactor::desk` | `reactor::stop` | 終了の順 |
| 3.2 | 2 本の道で同じ位置 | 終了の口 | `BodySystems::stop_reactor` | 終了の順 |
| 3.3 | 閉じる・「止まった」を返す・状態 | `Ledger`・`reactor_thread` | `Ledger::request_stop` | 停止 |
| 3.4 | 待ちの上限・予算の分け合い | `Foundation`・終了の口 | `Foundation::stop` | 停止・終了の順 |
| 3.5 | 打ち切っても終了コードと印を変えない | 終了の口 | `StopReport` | 終了の順 |
| 3.6 | 止める相手が無ければ待たない | `Foundation` | `StopReport::NothingToStop` | 停止 |
| 3.7 | 異常な終わりの検知 | `reactor_thread`（`Drop` の守り）・`Ledger` | `Event::Ended` | 状態 |
| 3.8 | 位置と上限を文書に書く | 文書と登記 | — | — |
| 4.1 | 送られた順に実行 | `Foundation`・`reactor_thread` | `Job` の線 | 開いて結果 |
| 4.2 | 結果を主スレッドの上で渡す | `Foundation`・`reactor::desk` | `PendingOutcome::take` | 開いて結果 |
| 4.3 | 起こして最初の機会に届ける | `reactor_thread`・`reactor::desk` | `delivered`・`pump` | 開いて結果 |
| 4.4 | ちょうど 1 回 | `Ledger` | `Ledger::on_event` | — |
| 4.5 | 主スレッドは同期に待たない | `Foundation` | `open`・`pump` | — |
| 4.6 | reactor のスレッドは主スレッドを待たない | `reactor_thread` | `Event` の線 | — |
| 4.7 | 主スレッドが塞がっているあいだ | `reactor_thread`・`reactor::desk` | `pump` | 開いて結果 |
| 4.8 | 「起動中」の預かり | `Ledger`・`reactor_thread` | `Ledger::open`・`Event::Ended` | 状態 |
| 4.9 | 「使えない」「止まった」のときその場で返す | `Ledger` | `Admission::Answered` | — |
| 4.10 | 仕事の失敗は「失敗」・状態は保つ | `MenuPart`・`Ledger` | `PartEnd::Failed` | — |
| 4.11 | 受け取りをやめた結果を捨てて記録 | `Foundation` | `PendingOutcome` | — |
| 4.12 | スレッドをまたぐ値の限り | `api`・`bridge`・`Foundation`（線に載る型は `Send` の所有の値だけ＝型で守る。主スレッドが握る WinUI3 の物は起こしの口 `DispatcherQueue` だけ） | `Job`・`Event` | — |
| 5.1 | 土台の窓を 1 つ | `XamlHost` | — | — |
| 5.2 | 見えない・入力を受けない | `XamlHost` | — | — |
| 5.3 | 前面の窓を変えない | `XamlHost`・`MenuPart` | — | — |
| 5.4 | 座標を基準に出し矩形を記録 | `MenuPart` | `Job::Open` | 開いて結果 |
| 5.5 | 選ばれた項目の id | `MenuPart` | `PartEnd::Selected` | 開いて結果 |
| 5.6 | 何も選ばれなかった | `MenuPart` | `PartEnd::Dismissed` | 開いて結果 |
| 5.7 | 閉じる仕事 | `MenuPart` | `Job::Close` | — |
| 5.8 | 作り直さずに繰り返し開く | `XamlHost` | — | — |
| 6.1 | 記述を受けて結果だけ返す | `api` | `Foundation::open` | — |
| 6.2 | id をそのまま返す | `api`・`MenuPart` | `ItemId` | — |
| 6.3 | 上の層を知らない | `Cargo.toml`・`lib_tests` | — | — |
| 6.4 | 公開の口に束縛と上流の型を出さない | `api`・`lib_tests`（綴りの在りか） | — | — |
| 6.5 | 見張りの対象に含める | WinUI3 の束縛（指示書の出力先） | — | — |
| 6.6 | WinUI3 を呼ぶコードは `areka-reactor` だけ | `lib_tests`（依存と指示書の在りか） | — | — |
| 6.7 | 失敗は結果で返す・告知しない | `api`・`reactor_thread` | `Outcome` | — |
| 6.8 | 記述は最小の消費者の分だけ | `api` | `PartDescription` | — |
| 7.1 | 自分だけの非公開の束縛 | WinUI3 の束縛 | `mod bindings` | — |
| 7.2 | 1 つの手順で作り直す・コミット | WinUI3 の束縛・`tool-bindings` | — | — |
| 7.3 | 段 `bindings drift check` | `tool-bindings` の `INSTRUCTIONS` | — | — |
| 7.4 | winmd を写して置き出どころを記録 | `winmd/winui/`・`winmd/README.md` | — | — |
| 7.5 | 例外は入力の 1 点・`tech.md` に書く | 指示書・文書と登記 | — | — |
| 7.6 | 束縛を作る版の関係 | 文書と登記 | — | — |
| 7.7 | x64 と arm64 で組める | WinUI3 の束縛 | — | — |
| 7.8 | winmd は道具だけが読む・通信なし・zip に入れない | `tool-bindings`・`tools/package.ps1`（今の許可表） | — | — |
| 7.9 | 版を上げるとき写し直す | `winmd/README.md`・文書と登記 | — | — |
| 8.1 | 起こす前に在否を確かめる | `runtime_check`・`reactor_thread` | `check` | 起動 |
| 8.2 | 無い・足りないとき起こさない | `reactor_thread` | `Event::Ended` | 起動 |
| 8.3 | 窓を 1 つも出さない | `runtime_check`・`reactor_thread` | — | 起動 |
| 8.4 | 結果を 1 件の記録に | `reactor_thread` | `reactor_runtime_check` | — |
| 8.5 | 今の機能は今までどおり | 境界（reactor の外を触らない） | — | — |
| 8.6 | 「使えない」に理由 | `api` | `UnavailableReason` | — |
| 8.7 | 記録だけ・台詞もメッセージボックスも無し | `reactor::desk` | — | — |
| 8.8 | 同じ CPU の種別 | `runtime_check` | `process_arch` | — |
| 8.9 | ランタイムを同梱しない | 境界 | — | — |
| 8.10 | zip のファイルを増やさない | `notify_icon`（一時フォルダへ書く） | — | — |
| 8.11 | 足すなら承認と検査 | 境界（足さない） | — | — |
| 8.12 | Windows 11 以降 | 文書と登記 | — | — |
| 8.13 | 説明書の文 | 文書と登記 | — | — |
| 9.1 | 最小の消費者 1 つ | `reactor::trial` | `TrialScript` | 開いて結果 |
| 9.2 | 本番の areka.exe の中で動く | `reactor::trial`（刻みの系） | — | — |
| 9.3 | 確かめの走りでだけ起きる | `reactor::env` | `AREKA_REACTOR_TRIAL` | — |
| 9.4 | 選ばれた id の記録 | `reactor::trial` | `reactor_trial_outcome` | — |
| 9.5 | 「何も選ばれなかった」の記録 | `reactor::trial` | `reactor_trial_outcome` | — |
| 9.6 | 「使えない」と理由の記録 | `reactor::trial` | `reactor_trial_outcome` | — |
| 9.7 | 右クリックメニューは今のまま | 境界（`menu/` を触らない） | — | — |
| 10.1 | 重さを測って数値で残す | spec の記録 `measurements.md` | 記録の名 | — |
| 10.2 | 測りの手順を残す | spec の記録 `measurements.md` | — | — |
| 10.3 | 上流に頼る所の一覧と確かめ | 「上流に頼る所の一覧」・`lib_tests`・実機の確かめ | — | — |
| 10.4 | 自前とフォークの見積もり | spec の記録 `upstream.md` | — | — |
| 10.5 | 上流へ返す事実 | spec の記録 `upstream.md` | — | — |
| 11.1 | 判断の分岐を決定論テストで | `ledger_tests`・`foundation_tests`・`runtime_check_tests` | — | — |
| 11.2 | ランタイムの無い机でも緑・窓を出さない | テストの作り（本物の入口を呼ばない・子の areka は土台を「使えない」で走らせる）・`real-run-kit` | `AREKA_REACTOR_RUNTIME=absent` | — |
| 11.3 | 環境変数で入口を開ける | 実機の確かめ | `AREKA_REACTOR_REAL_RUN` | — |
| 11.4 | 排他テストの机・`target\` の下 | 実機の確かめ | — | — |
| 11.5 | 在る机での確かめ | 実機の確かめ・`reactor::trial` | 筋書き `cycle`・`pick` | — |
| 11.6 | 主スレッドを塞いだ確かめ | 実機の確かめ・`reactor::trial` | 筋書き `block` | — |
| 11.7 | 無い道の再現 | `reactor::env`・`runtime_check` | `AREKA_REACTOR_RUNTIME=absent` | — |
| 11.8 | arm64 が組める | 実機の確かめの記録（`tools/package.ps1 -Arch arm64`） | — | — |
| 11.9 | 今までの全体テストを緑に保つ | `tools/test-all.ps1`（段は変えない） | — | — |

## Components and Interfaces

| Component | Domain/Layer | Intent | Req Coverage | Key Dependencies | Contracts |
| --- | --- | --- | --- | --- | --- |
| `api` | areka-reactor・公開 | 境界を渡る値の型 | 2.5, 4.12, 6.1, 6.2, 6.7, 6.8, 8.6 | — | State |
| `bridge` | areka-reactor・純粋 | 2 本の線を渡る値の型 | 4.1, 4.6, 4.12 | `api` (P0) | Event |
| `Ledger` | areka-reactor・純粋 | 状態と受け口の帳簿 | 2.3〜2.5, 3.3, 4.4, 4.8〜4.10, 11.1 | `api` (P0) | State |
| `Foundation` | areka-reactor・主スレッド | 起こす・送る・汲む・止める | 2.1, 2.2, 2.6, 2.7, 3.4〜3.6, 4.1〜4.5, 4.11 | `Ledger` (P0)・`areka-actor` (P0) | Service |
| `runtime_check` | areka-reactor | 在否の確かめ | 8.1〜8.4, 8.8, 11.7 | 束縛 (P0) | Service |
| `reactor_thread` | areka-reactor・reactor のスレッド | 準備 → 入口 → 終わりの知らせ | 2.2〜2.4, 3.3, 3.7, 4.1, 4.3, 4.6, 4.7, 8.2, 8.4 | `runtime_check`・`notify_icon`・`ReactorApp` (P0) | Event |
| `ReactorApp` | areka-reactor・reactor のスレッド | `windows-reactor` の入口の実装 | 2.10〜2.12 | `windows-reactor` (P0) | — |
| `notify_icon` | areka-reactor | 絵の書き出しと先の確かめ | 2.13, 2.14, 8.10 | 束縛 (P0) | Service |
| `XamlHost` | areka-reactor・reactor のスレッド | XAML の土台の窓 | 2.8, 5.1〜5.3, 5.8 | 束縛 (P0) | — |
| `MenuPart` | areka-reactor・reactor のスレッド | メニューの形の部品 | 4.10, 5.3〜5.7, 6.2 | `XamlHost` (P0) | — |
| WinUI3 の束縛 | areka-reactor・tool-bindings | 指示書・winmd・生成物 | 6.5, 7.1〜7.9 | `windows-bindgen` (P0) | — |
| `lib_tests` | areka-reactor・検査 | 常設の字面の検査 | 1.2, 1.7, 6.3, 6.4, 6.6, 10.3 | — | — |
| `reactor::desk` | 本体 | 窓口（起こす・汲む・止める） | 2.1, 2.6, 2.9, 2.11, 3.1, 4.2, 4.3, 8.7 | `Foundation` (P0)・`wintf` (P1) | Service |
| `reactor::env` | 本体 | 環境変数の読み | 9.3, 11.7 | — | — |
| `reactor::trial` | 本体 | 最小の消費者 | 9.1〜9.6, 11.5, 11.6 | `reactor::desk` (P0) | — |
| 終了の口 | 本体・areka-session | 2 本の道の止める位置 | 3.1, 3.2, 3.4, 3.5, 3.8 | `BodySystems` (P0) | Service |
| 文書と登記 | steering・説明書 | 決まりと説明の書き換え | 1.3, 1.4, 1.8〜1.10, 3.8, 7.5, 7.6, 8.12, 8.13 | — | — |
| 実機の確かめ | 本体の `tests/` | 確かめの走りを起こして記録を読む | 11.3〜11.7 | `real-run-kit` (P0) | — |
| spec の記録 | spec のフォルダ | 測りと上流の記録 | 10.1〜10.5, 11.8 | — | — |

### areka-reactor: 公開の口

#### `api`（公開の型）

| Field | Detail |
| --- | --- |
| Intent | 呼び手と `areka-reactor` のあいだを渡る値。どれも `Send + 'static` な所有の値で、WinUI3 の物も World の物も含まない |
| Requirements | 2.5, 4.12, 6.1, 6.2, 6.7, 6.8, 8.6 |

```rust
/// 土台の状態。
pub enum FoundationState { Starting, Usable, Unavailable(UnavailableReason), Stopped }

/// 「使えない」の理由。
pub enum UnavailableReason {
    RuntimeMissing,                               // Windows App Runtime が無い
    RuntimeTooOld { found: RuntimeVersion },      // 版が足りない（要る版は REQUIRED_RUNTIME）
    StartFailed(StartFailure),                    // reactor のスレッドを起こせなかった
    EndedWhileRunning,                            // 走っている途中で終わった
}
pub enum StartFailure {
    RuntimeCheckFailed,        // 在否の確かめそのものの失敗
    NotificationAreaMissing,   // 通知領域が無い・登録を受け付けない
    NotifyIconUnavailable,     // 絵を用意できない
    EntryFailed,               // 上流の入口が失敗を返した・「使える」になる前に戻った
    TimedOut,                  // 起動の上限
    AlreadyStarted,            // プロセスで 2 回目の start
}
pub struct RuntimeVersion(pub [u16; 4]);          // 表示は "2.6.4.0"
pub const REQUIRED_RUNTIME: RuntimeVersion = RuntimeVersion([2, 6, 4, 0]);

/// 画面の座標（物理ピクセル）。
pub struct ScreenPoint { pub x: i32, pub y: i32 }
/// 呼び手が決める項目の id。土台は意味を解釈しない。
pub struct ItemId(pub u32);

/// 記述（最小の消費者に要る分だけ）。
pub enum PartDescription { Menu(MenuDescription) }
pub struct MenuDescription { pub items: Vec<MenuItemDescription> }
pub struct MenuItemDescription { pub id: ItemId, pub label: String }

/// 結果。
pub enum Outcome {
    Selected(ItemId),
    Dismissed,                         // 何も選ばれなかった
    Failed { detail: String },
    Unavailable(UnavailableReason),
    Stopped,
}

/// 起こすときの指定。
pub struct FoundationConfig {
    pub notify_icon: NotifyIconSource,
    pub runtime_check: RuntimeCheck,
    pub start_limit: std::time::Duration,
}
pub struct NotifyIconSource {
    pub ico_bytes: &'static [u8],          // .ico のファイルの中身
    pub ico_path: std::path::PathBuf,      // 書き出す先（呼び手が決める）
    pub tooltip: String,                   // 固定の文言
}
pub enum RuntimeCheck { Os, PretendAbsent }   // PretendAbsent は確かめの走りだけ
```

- `ItemId` を `u32` にするのは、今のメニューの id（`menu/plan.rs`）と同じ型で受け渡せるため。
- 記述の語彙（サブメニュー・区切り線・チェック・使えない印・アクセスキー）は足さない。足すのは `reactor-popup-menu`。

#### `Foundation`（主スレッドの側の取っ手）

| Field | Detail |
| --- | --- |
| Intent | reactor のスレッドを起こし、仕事を送り、知らせを汲んで受け口へ結果を置き、上限つきで止める |
| Requirements | 2.1, 2.2, 2.6, 2.7, 3.4, 3.5, 3.6, 4.1, 4.2, 4.3, 4.4, 4.5, 4.11 |

**Responsibilities & Constraints**
- 主スレッドだけが持つ（`!Send`）。どの口も主スレッドを待たせない（例外は `stop` の上限つきの待ちだけ）。
- スレッドは `areka_actor::spawn_actor("reactor", …)` で起こす（役割名 `actor:reactor`）。本番の `start` はプロセスで 1 回だけ通り、2 回目は `Unavailable(StartFailed(AlreadyStarted))` の取っ手を返して `error!` を残す。
- 仕事の線は `spawn_actor` の受け口（`mpsc`・送った順）。「使える」になった後の送りは、控えた `DispatcherQueue` の `TryEnqueue` で reactor のスレッドを起こす（控えは `Arc<OnceLock<…>>`・束縛の型は非公開の欄）。`DispatcherQueue` はどのスレッドから `TryEnqueue` を呼んでもよい物で（生成した束縛の型が `Send + Sync`・確認済み）、主スレッドが握る WinUI3 の物はこの起こしの口だけ。表示の物（窓・部品・`XamlRoot`）は reactor のスレッドの外へ出さない。
- 知らせの線は `mpsc`。汲むのは `pump` だけ。

**Dependencies**
- Outbound: `Ledger` — 判断の全部 (P0)
- Outbound: `reactor_thread::run` — スレッドの本体 (P0)
- External: `areka-actor` — `spawn_actor`・`ActorHandle` (P0)

**Contracts**: Service [x] / State [x]

```rust
impl Foundation {
    /// reactor のスレッドを起こす。戻りを待たない。
    pub fn start(config: FoundationConfig) -> Foundation;
    pub fn state(&self) -> FoundationState;
    /// 部品を開く仕事を送り、結果の受け口を返す。
    pub fn open(&mut self, at: ScreenPoint, part: PartDescription) -> PendingOutcome;
    /// 開いている部品を閉じる仕事を送る（済んだ受け口には何もしない）。
    pub fn close(&mut self, part: &PendingOutcome);
    /// 届いた知らせを帳簿に通し、結果を受け口へ置く。起動の上限も `now` で見る。
    pub fn pump(&mut self, now: std::time::Instant);
    /// 止める。`wait_limit` まで reactor のスレッドの終わりを待つ。何度呼んでもよい。
    pub fn stop(&mut self, wait_limit: std::time::Duration) -> StopReport;
}

/// 結果の受け口。落とすと「受け取りをやめた」になる。
pub struct PendingOutcome { /* 非公開 */ }
impl PendingOutcome {
    /// 結果が届いていれば 1 回だけ返す。
    pub fn take(&mut self) -> Option<Outcome>;
}

pub enum StopReport {
    NothingToStop,                                  // スレッドは既に終わっている
    Stopped { waited: std::time::Duration },
    TimedOut { waited: std::time::Duration, limit: std::time::Duration },   // 上限までに終わらなかった（limit が 0 なら待つ予算が残っていなかった）
}
```
- Preconditions: どの口も `start` を呼んだスレッド（主スレッド）から呼ぶ。
- Postconditions: `open` が返した受け口には、結果がちょうど 1 回置かれる（落とされた受け口の分は捨てて `info!` を 1 件）。`stop` の後の `state()` は `Stopped`。
- Invariants: `pump` と `open`／`close` は線の空読みと送りだけで、塞がらない。

**Implementation Notes**
- Integration: 試験は crate の中の口 `start_with(body)`（偽のスレッドの本体を渡す）で、WinUI3 を使わずに「使える」「起こせなかった」「異常な終わり」「止まらない」を回す。
- Validation: `stop` の待ちは知らせの線の `recv_timeout`（残りの上限）。`Ended` を受けたら終わったスレッドだけを `join` する（`is_finished` が真のとき）。上限を越えたら `join` せずに取っ手を手放す。
- Risks: スレッドを起こせない（OS の資源の枯渇）ときは `spawn_actor` の決まりどおり panic する（`areka-actor` の既存の扱い）。

#### `Ledger`（橋の帳簿・純粋）

| Field | Detail |
| --- | --- |
| Intent | 土台の状態と、まだ結果を返していない受け口の表を 1 か所で持ち、入力（呼び手の求め・知らせ・時刻）から「送る仕事」と「置く結果」を決める |
| Requirements | 2.3, 2.4, 2.5, 3.3, 3.7, 4.4, 4.8, 4.9, 4.10, 11.1 |

**Responsibilities & Constraints**
- スレッド・線・時計・束縛に触れない。時刻は引数で受ける。
- 受け口は番号（`Ticket`）で引く。結果を置いた番号は表から消す（ちょうど 1 回）。表に無い番号の知らせは捨てる。

**Contracts**: State [x]

```rust
// Ticket は bridge.rs の番号の型（u64）。
pub(crate) enum Admission { Send(Ticket), Answered(Ticket, Outcome) }
pub(crate) struct Resolved { pub ticket: Ticket, pub outcome: Outcome }

impl Ledger {
    pub(crate) fn new(start_deadline: Instant) -> Ledger;                 // 状態は Starting
    pub(crate) fn state(&self) -> FoundationState;
    pub(crate) fn open(&mut self) -> Admission;
    pub(crate) fn on_event(&mut self, event: Event) -> Vec<Resolved>;
    pub(crate) fn on_time(&mut self, now: Instant) -> Vec<Resolved>;      // 起動の上限
    pub(crate) fn request_stop(&mut self) -> Vec<Resolved>;               // 残りの全部に Stopped
}
```

##### State Management

| 入力 | 状態 | 帳簿の答え |
| --- | --- | --- |
| `open` | Starting・Usable | `Send`（番号を表に足す） |
| `open` | Unavailable(r) | `Answered(Unavailable(r))` |
| `open` | Stopped | `Answered(Stopped)` |
| `Event::Ready` | Starting | Usable |
| `Event::Ready` | Starting 以外 | 捨てる |
| `Event::PartOutcome` | 表に在る番号 | その結果を 1 件（Failed でも状態は変えない） |
| `Event::PartOutcome` | 表に無い番号 | 捨てる |
| `Event::Ended(準備の失敗 r)` | Starting | Unavailable(r)・表の全部に `Unavailable(r)` |
| `Event::Ended(それ以外)` | Starting | Unavailable(StartFailed(EntryFailed))・表の全部に同じ理由 |
| `Event::Ended(_)` | Usable | Unavailable(EndedWhileRunning)・表の全部に `Failed` |
| `Event::Ended(_)` | Stopped・Unavailable | 何もしない |
| `on_time(now ≥ 上限)` | Starting | Unavailable(StartFailed(TimedOut))・表の全部に同じ理由。`Foundation` はこの答えを見て、止める旗を立てて仕事 `Stop` を送る（遅れて仕事を受けられるようになった reactor のスレッドと通知領域のアイコンを残さない） |
| `request_stop` | どれでも | Stopped・表の全部に `Stopped` |

- 記録は帳簿を包む `Foundation` が、帳簿の答えを見て出す（帳簿は記録を出さない）。

### areka-reactor: reactor のスレッド

#### `reactor_thread`（スレッドの本体）

| Field | Detail |
| --- | --- |
| Intent | 準備を通し、上流の入口を走らせ、戻ったら終わりを 1 回だけ知らせる |
| Requirements | 2.2, 2.3, 2.4, 3.3, 3.7, 4.1, 4.3, 4.6, 4.7, 8.2, 8.4 |

**Responsibilities & Constraints**
- 並び: ⑴ 在否の確かめ → ⑵ 通知領域の確かめと絵の用意 → ⑶ 上流の入口 → ⑷ 持ち物を落とす（絵の一時ファイルを含む）→ ⑸ `Ended` を送る。⑴⑵ が通らなければ ⑶ を呼ばない。止める旗は ⑴ の前・⑴ の後・⑵ の後の 3 か所で見て、立っていれば ⑶ を呼ばずに ⑷ へ進む。
- スレッドの本体が持つ守り（`Drop` で働く値）が、どの出口でも `Ended` をちょうど 1 回送り、`delivered()` を呼ぶ。入口の外の panic でスレッドが巻き戻るときも送る。
- 仕事は、土台の窓が出来た後に、線から送られた順に取り出して実行する。止める旗が立っていれば、残りの仕事を実行せずに停止へ進む。
- 知らせを送るたびに `areka_actor::delivered()` を呼ぶ。主スレッドの答えは待たない。
- WinUI3 の物・`LocalSender`・土台の窓はスレッド固有の置き場（`thread_local!`）に持ち、線へ載せない。`DispatcherQueueHandler` とイベントの受け手は `Send + Sync` を求めるので、閉包は何も抱えず、置き場を引くだけにする（確認済み: 生成した束縛の境界）。

**Contracts**: Event [x]

##### Event Contract
型の置き場は `bridge.rs`（`Ticket` もここ）。
```rust
/// 主スレッド → reactor のスレッド（送った順）。
pub(crate) enum Job {
    Open { ticket: Ticket, at: ScreenPoint, part: PartDescription },
    Close { ticket: Ticket },
    Stop,
}
/// reactor のスレッド → 主スレッド（出た順）。
pub(crate) enum Event {
    Ready { startup: Duration },
    PartOutcome { ticket: Ticket, end: PartEnd },
    Ended(EndCause),
}
pub(crate) enum PartEnd { Selected(ItemId), Dismissed, Failed { detail: String } }
pub(crate) enum EndCause {
    Prep(UnavailableReason),     // 準備が通らず入口を呼ばなかった
    EntryFailed,                 // 入口が Err を返した
    Returned,                    // 入口が Ok で戻った
    Unwound,                     // 入口の外で panic した
}
```
- 並びと届き方: どちらの線も 1 本で、順は線の順。`Ended` は必ず最後の 1 件。
- 記録（出すのは検知した側が 1 回）: `reactor_runtime_check`（在るとき `info!`＝見つけた版／使えないとき `warn!`＝無い・版が足りない〔見つけた版と要る版〕・確かめの失敗。差し替えのときは `pretended=true`）・`reactor_notify_icon_unavailable`（`error!`）・`reactor_ready`（`info!`・`startup_ms` と準備・入口の内訳）・`reactor_start_failed`（`error!`）・`reactor_ended_unexpectedly`（`error!`）・`reactor_job_failed`（`error!`）・`reactor_part_opened`／`reactor_part_closed`（`debug!`）。

#### `runtime_check`（在否の確かめ）

| Field | Detail |
| --- | --- |
| Intent | 上流の入口が自分で窓を出す前に、同じ答えを先に得る |
| Requirements | 8.1, 8.2, 8.3, 8.4, 8.8, 11.7 |

**Responsibilities & Constraints**
- 門: `TryCreatePackageDependency(NULL, 族, 2.6.4.0, 今のプロセスの CPU の種別 | Neutral, プロセスの寿命, NULL, 0, &id)` → `AddPackageDependency(id, 0, 0, …)`。引数は上流（`src/native/bootstrap.rs`）と同じ。どちらも HRESULT を返すだけで窓を出さない。
- どちらかが `STATEREPOSITORY_E_DEPENDENCY_NOT_RESOLVED` を返したら、`GetPackagesByPackageFamily` で族の正式名を並べ、同じ CPU の種別の最大の版を読んで「無い／版が足りない」を見分ける（純粋な関数 `classify`）。
- 門が通ったら、`AddPackageDependency` が返す正式名から見つけた版を読む（純粋な関数 `parse_full_name`）。
- それ以外の失敗は `StartFailed(RuntimeCheckFailed)`。入口は呼ばない。
- 族の名と要る版は上流の非公開の定数と同じ値を自分で持つ（`lib_tests` が上流のソースと突き合わせる）。
- `RuntimeCheck::PretendAbsent` のときは OS を呼ばずに「無い」を答える。記録と結果の道は本物の「無い」と同じ。差し替えは OS を呼ばないので、門の本物の「解決できない」の答えは実機の確かめでは通らない（読み分けは `classify` の決定論テストで固定する）。Windows App Runtime の入っていない機械での走りを行っていないことは `measurements.md` に明記する。

**Contracts**: Service [x]

```rust
pub(crate) enum RuntimeReport {
    Present { found: RuntimeVersion },
    Missing,
    TooOld { found: RuntimeVersion },
    CheckFailed { detail: String },
}
pub(crate) fn check(mode: RuntimeCheck) -> RuntimeReport;
/// 純粋: 族の正式名の並びと CPU の種別から、門が「解決できない」と答えた理由を読む。
pub(crate) fn classify(full_names: &[String], arch: Arch, required: RuntimeVersion) -> RuntimeReport;
/// 純粋: "Microsoft.WindowsAppRuntime.2_2.7.2.0_x64__8wekyb3d8bbwe" → (版, CPU の種別)。
pub(crate) fn parse_full_name(full_name: &str) -> Option<(RuntimeVersion, Arch)>;
```
- 門が通った後は、プロセスのパッケージの並びにランタイムが入った状態になる。上流の入口が同じ 2 つを呼び直しても答えは変わらない見込み（未確認: 実装の最初の実機の走りで確かめる）。
- 残る窓は 1 つだけ: 門が通ってから上流が呼び直すまでのあいだにランタイムが機械から外された場合の、上流の `MessageBoxW`。areka の側に止める口は無い。

#### `notify_icon`（通知領域のアイコンの絵の用意）

| Field | Detail |
| --- | --- |
| Intent | 上流が panic する条件（絵が読めない・通知領域が登録を受け付けない）を、宣言の前に断る |
| Requirements | 2.13, 2.14, 8.10 |

- 通知領域の確かめ: 上流は `Shell_NotifyIconW(NIM_ADD)` が断ると呼び戻しの中で panic する（確認済み: `notifyicon/mod.rs` の `build` と `app/application.rs` の `builder.build().unwrap()`）ので、登録が通ることを先に確かめてから入口を呼ぶ。
  - ⑴ `FindWindowW("Shell_TrayWnd", NULL)` が無ければ `StartFailed(NotificationAreaMissing)`。
  - ⑵ 在れば、自分の見えない窓を持ち主にして、見えない状態の登録（`Shell_NotifyIconW(NIM_ADD)`・`NIF_STATE`・`NIS_HIDDEN`）を試し、通ったらすぐ取り消す（`NIM_DELETE`）。断られたら短い間を置いて試し直し、起動の上限に届くか止める旗が立ったらやめる。上限まで通らなければ `StartFailed(NotificationAreaMissing)` と `error!`。
  - 見えない状態の登録が実際に通ること・通知領域に何も見えないことは未確認（実機の最初の走りで確かめる。見えてしまうなら ⑵ を外して ⑴ だけに戻し、開発者へ知らせる）。
- 残る道（areka の側に止める口が無い・受け入れる）: 確かめてから上流が登録するまでのあいだに通知領域が登録を断るようになった場合と、Explorer が起こし直されたときの上流の出し直しの失敗（`recover().unwrap()`）。どちらもプロセスごと止まり、落ちの報告に残る。上流へ返す事実（`upstream.md`）に、この `unwrap` の 2 か所を載せる。
- 絵: `ico_bytes` を `ico_path` へ書き（同じフォルダの一時の名で書いてから改名）、上流と同じ `LoadImageW(NULL, 道, IMAGE_ICON, SM_CXSMICON, SM_CYSMICON, LR_LOADFROMFILE)` で読めることを確かめて `DestroyIcon` する。書けない・読めないときは `StartFailed(NotifyIconUnavailable)` と `error!`。
- 上流が絵を読むのは宣言を当てた 1 回だけ（道が変わらない限り読み直さない・確認済み）。ファイルは `Ready` の後に消し、準備の失敗・入口の失敗・巻き戻りの道でもスレッドの本体の守り（`Drop`）が消す（消せなくても記録だけ）。

```rust
/// `give_up` は「起動の上限に届いた・止める旗が立った」を答える（登録の試し直しをやめる合図）。
pub(crate) fn prepare(source: &NotifyIconSource, give_up: &dyn Fn() -> bool) -> Result<(), StartFailure>;
pub(crate) fn discard(source: &NotifyIconSource);
```

#### `ReactorApp`（`windows-reactor` の入口）

| Field | Detail |
| --- | --- |
| Intent | 上流の `Application` を実装し、通知領域のアイコン 1 つを宣言し続ける |
| Requirements | 2.10, 2.11, 2.12 |

- `create`: 自分の束縛で `DispatcherQueue::GetForCurrentThread` を取り、控えへ置く。`ApplicationContext::sender()` をスレッド固有の置き場へ置く。土台の窓を作る仕事を `TryEnqueue` で予約する（`create` の中では作らない）。
- `update`: メッセージは「終了」の 1 つだけで、`context.exit()` を呼ぶ。
- `view`: いつも同じ宣言を返す — 鍵 `"areka"`・`NotifyIcon::new(ico_path).tooltip(文言)`。`on_activate` も `menu` も付けない（クリック・右クリック・ダブルクリックに何もしない）。
- 窓は宣言しない。アプリケーションが終わるのは `context.exit()` のときだけになる（通知領域のアイコンが在るあいだ上流は自分から終わらない）。
- `windows_reactor` を綴るのはこのファイルだけ。公開の項目は `pub(super)` に限る。

#### `XamlHost`（XAML の土台の窓）

| Field | Detail |
| --- | --- |
| Intent | 部品を載せる、見えない窓を 1 つだけ持つ |
| Requirements | 2.8, 5.1, 5.2, 5.3, 5.8 |

- Win32 の窓（自分の束縛で作る）: 2×2 px・`WS_POPUP`・`WS_EX_LAYERED`（不透明度 0）・`WS_EX_TOOLWINDOW`・`WS_EX_NOACTIVATE`・`WS_EX_TRANSPARENT`・`WS_EX_TOPMOST`。持ち主の窓も親の窓も持たない（主スレッドの窓と結ばない）。
- その上に `DesktopWindowXamlSource`（`Initialize(WindowId)`・`ShouldConstrainPopupsToWorkArea(false)`・`SiteBridge().ResizePolicy = ResizeContentToParentWindow`）と、根の `Grid`・その中の 1×1 の `Grid`（部品を出す基準の要素。以下「基準の要素」）。基準の要素の `Loaded` で「仕事を受けられる」になり、`Ready` を送る。
- 土台の窓は作り直さない。部品を開くたびに `SetWindowPos(…, SWP_NOACTIVATE)` で座標へ動かすだけ。`SetForegroundWindow` は呼ばない。
- 落とす順は `DesktopWindowXamlSource` → 窓。

#### `MenuPart`（メニューの形の部品）

| Field | Detail |
| --- | --- |
| Intent | 記述から `MenuFlyout` を組み、基準の要素に出し、閉じたときに結果を 1 回決める |
| Requirements | 4.10, 5.3, 5.4, 5.5, 5.6, 5.7, 6.2 |

- 開く: 土台の窓を座標へ動かす → `MenuFlyout`（`Placement = BottomEdgeAlignedLeft`・`ShouldConstrainToRootBounds = false`・`XamlRoot` は基準の要素の物）→ 項目ごとに `MenuFlyoutItem`（`Text`・`Click`）→ `ShowAt(基準の要素)`。メソッドは排他のインターフェース（`IFlyoutBase` ほか）へ `cast` して呼ぶ。
- 結果: `Click` で id を控え、`Closed` で 1 回決める — 控えが在れば `Selected(id)`、無ければ `Dismissed`。`Job::Close` は `Hide()` を呼ぶだけで、結果は同じ `Closed` の道を通る。
- 開いている部品が在るときに次の `Open` が来たら、先の部品の結果を `Dismissed` で確定して閉じてから、新しい部品を開く（土台の窓が 1 つで、基準の要素の位置が 1 つのため）。
- 失敗（どの呼び出しかの HRESULT）は `PartEnd::Failed` と `error!`。土台の状態は変えない。項目 0 個の記述も `Failed`。
- 記録: `reactor_part_opened` に、指定の座標・出た矩形（`Opened` の時点で、reactor のスレッドの見えている最上位の窓のうち土台の窓でない物の `GetWindowRect`）・開くまでの時間・開く前と開いた後の前面の窓が同じか（`GetForegroundWindow` の値の比べ）。`reactor_part_closed` に結果と、閉じた後の前面の窓が同じか。

### areka-reactor: 束縛と検査

#### WinUI3 の束縛

| Field | Detail |
| --- | --- |
| Intent | WinUI3 と、土台が使う Win32 の名前を、自分だけの非公開の束縛として持つ |
| Requirements | 6.5, 7.1, 7.2, 7.3, 7.4, 7.5, 7.6, 7.7, 7.8, 7.9 |

- 指示書 `crates/tool-bindings/src/areka-reactor.txt`:
  ```
  --in crates/tool-bindings/winmd/winui
  --in default
  --out crates/areka-reactor/src/bindings.rs
  --dead-code
  --filter
    Microsoft.UI.Dispatching.DispatcherQueue::GetForCurrentThread
    Microsoft.UI.Dispatching.IDispatcherQueue::TryEnqueue
    Microsoft.UI.Xaml.Hosting.DesktopWindowXamlSource::CreateInstance
    Microsoft.UI.Xaml.Controls.Primitives.IFlyoutBase::{add_Closed, add_Opened, Hide, ShowAt, …}
    …（WinUI の名前）
    SetWindowPos
    TryCreatePackageDependency
    …（Win32 の名前）
  ```
- 今の決まりから外れるのは「入力に WinUI の winmd を足す」の 1 点。そこから出る書き方が 1 つ在る: **WinUI の名前は名前空間つき（`Microsoft.UI.…`）で書く**。既定のメタデータに同じ短い名（`Windows.System.DispatcherQueue`・`Windows.UI.Xaml.Controls.MenuFlyout` ほか）が在り、短い名で書くと両方が同じファイルに作られて組めない（確認済み）。Win32 の名前は今までどおり短い名で書く。`--full`・`--sys`・`--modules`・`--compose`・`--implement` は書かない。
- 使っていない名前の警告 0 は今の決まりのまま保てる（確認済み: 試しで出た警告は、試しのコードが呼ばなかった名前の分だけ）。
- 束縛が外へ求めるクレートは `windows-core` と `windows-collections`（`IVector`）の 2 つ（確認済み）。イベントの受け手は閉包を直に受け、`EventRevoker` を返す。
- 指示書の出力先が `crates/areka-reactor/src/bindings.rs` なので、段 `bindings api guard` の対象に自動で入る。`INSTRUCTIONS` に名を足すので、段 `bindings drift check` に自動で入る。
- **winmd の置き場**: `crates/tool-bindings/winmd/winui/` に、上流 `microsoft/windows-rs` のコミット `ac9f713f12ba61f08ad93636c7b5d602988b8320` の `crates/tools/reactor-metadata/winmd` の 27 ファイル（2,511,016 バイト）をそのまま置く。フォルダの中に他のファイルを置かない（git の木のハッシュが上流の `6e34c79412d7c464dae7e911e87fc1ce68b4bea1` と同じになる）。土台の名前が届くのは `Microsoft.UI.Xaml.winmd` と `Microsoft.UI.winmd` の 2 つだけで、2 つだけを入力にしても同じ束縛が出る（確認済み）。
- **出どころの記録** `crates/tool-bindings/winmd/README.md`: リポジトリ・コミット・フォルダ・木のハッシュ・元の Windows App SDK の版（2.6.4・上流の道具 `tool-reactor-metadata` の定数）・ライセンス（上流の根の `MIT OR Apache-2.0`）・対応する `windows-reactor` の版・写し直しの手順（版を上げるとき、その版のコミットの同じフォルダで差し替える）。
- 生成器は指示書のフォルダの `*.winmd` だけを読む（確認済み: `windows-bindgen` 0.103.1 の `expand_input`）。winmd を読むのは `tool-bindings` だけで、ビルドもテストも読まない。配布 zip は最上位の許可表で winmd を通さない（今のまま）。

#### `lib_tests`（常設の字面の検査）

| Field | Detail |
| --- | --- |
| Intent | 境界の決まりのうち、型の検査で守れないものを字面で固定する |
| Requirements | 1.2, 1.7, 6.3, 6.4, 6.6, 10.3 |

| 検査 | 見る物 | 赤になる条件 |
| --- | --- | --- |
| 綴りの在りか | `crates/areka-reactor/src/**/*.rs`（試験のファイルを除く） | `windows_reactor` の綴りが `reactor_thread/app.rs` の外に在る・`app.rs` に `pub(super)` でない公開の項目が在る |
| 依存の在りか | `crates/*/Cargo.toml` | `windows-reactor` を書くのが `areka-reactor` の外に在る・`areka-reactor` を書くのが `areka` の外に在る・`areka-reactor` の依存に要件 6.3 のクレートが在る・`[patch]` が在る・`windows-reactor` の版が `=` で始まらない |
| 指示書の在りか | `crates/tool-bindings/src/*.txt` | WinUI の winmd を入力に取る指示書が `areka-reactor.txt` の外に在る |
| 上流の定数 | `cargo metadata` で引いた `windows-reactor` のソースの `src/native/bootstrap.rs` | `RUNTIME_VERSION`・`FRAMEWORK_FAMILY` の字面が `areka-reactor` の定数と違う（通信しない。ソースが見つからなければ赤） |

### 本体（`crates/areka/src/reactor/`）

#### `reactor::desk`（窓口）

| Field | Detail |
| --- | --- |
| Intent | `Foundation` を主スレッドの資源として持ち、起こす・汲む・止めるを本体の決まった位置につなぐ |
| Requirements | 2.1, 2.6, 2.9, 2.11, 3.1, 4.2, 4.3, 8.7 |

- `ReactorDesk` は World の `NonSend` の資源（プロセスに 1 つ・席にもゴーストにも結ばない＝切替・読み直し・席の増減で触らない）。
- `install(world)`: `fn main` が `app.run()` の直前（最初のゴーストの起動と追加の席の起動の後）に呼ぶ。`FoundationConfig` を組んで `Foundation::start` し、資源に置き、起動の上限の時刻で刻みが回るように `TickWaker::wake_after` を預ける。`TickWaker` が預かるのは最も早い 1 つだけなので、`pump` は状態が「起動中」のあいだ、上限までの残りの長さで毎回預け直す（`mcp/wait_user_response.rs` と同じ作法）。
  - 絵: `include_bytes!("../../icon/tray.ico")`。書き出す先は OS の一時フォルダの下の `areka\notify-icon-<プロセスの番号>.ico`（本番の一時の物の今の置き方＝`temp_dir()` の下の `areka` フォルダに揃える）。文言は `"areka"`。
  - 在否の指定: `reactor::env` が読んだ値（既定は `RuntimeCheck::Os`）。
- `register(world)`: 汲む系 `pump` を `Input` 段へ足す（`BODY_SYSTEMS.after_input` から・MCP の汲む系と同じ段）。`pump` は資源が在るときだけ `Foundation::pump(Instant::now())` を呼ぶ。`pump` は系の組（`SystemSet`）`ReactorPumped` に入れ、結果を読む系は `.after(ReactorPumped)` で並べる（後に続く spec の系も同じ名で並べる＝並びを名前で保証する）。
- `stop(world, budget)`: 資源が在れば `Foundation::stop(予算の残り)` を呼び、答えを記録する — `Stopped` は `info!`（`reactor_stop`・待った長さ）、`TimedOut` は `error!`（`reactor_stop_timeout`・待った長さと上限。上限 0 は「待つ予算が残っていなかった」と読める）、`NothingToStop` は `debug!`。終了コードにも起動中の印にも触れない。
- 定数: `START_LIMIT` = 10 秒・`STOP_LIMIT` = 3 秒（通常の道だけ。OS のセッションの終了の道は渡された予算の残り）。
- 土台が使えないことは記録だけに残す（台詞も告知も出さない）。

#### `reactor::env`（環境変数の読み）

| Field | Detail |
| --- | --- |
| Intent | 確かめの走りの入口 2 つを、環境に触れない純粋な関数で読み解く |
| Requirements | 9.3, 11.7 |

| 環境変数 | 値 | 働き |
| --- | --- | --- |
| `AREKA_REACTOR_RUNTIME` | `absent` | 在否の確かめを「無い」に差し替える（`RuntimeCheck::PretendAbsent`）。`areka.exe` を子として起こすテストは、`reactor_real_run.rs` の在る机の走りを除いて、既定でこれを渡す |
| `AREKA_REACTOR_TRIAL` | `<筋書き>:<x>,<y>`（筋書き＝最小の消費者が行う手順の種別。`cycle`・`block`・`pick`） | 最小の消費者を起こす |

- 未設定・空は「指定なし」。読み解けない値は `warn!` を 1 件残して「指定なし」。効いた値は `info!` で 1 件残す（`tick_gate_config` と同じ作法）。
- どちらも利用者向けの説明書と `--help` には載せない。`tech.md` の環境変数の節と `doc/testing.md` に書く。

#### `reactor::trial`（最小の消費者）

| Field | Detail |
| --- | --- |
| Intent | 主スレッドから橋を通して項目 1 つのメニューの形の部品を開き、閉じ、結果を主スレッドで受けて記録する |
| Requirements | 9.1, 9.2, 9.3, 9.4, 9.5, 9.6, 11.5, 11.6 |

- `AREKA_REACTOR_TRIAL` が在るときだけ、資源 `TrialRun` と系（`pump` の後）を足す。無ければ系も資源も無い。
- 筋書きの進め方は純粋な状態機械 `TrialScript`（入力: 土台の状態・受けた結果・時刻／出力: 開く・閉じる・主スレッドを塞ぐ・次に起きる時刻）。系はそれを実行し、待ちは `TickWaker::wake_after` で預ける。
- 記述は項目 1 つ（id は固定の 1・名は固定の文字）。

| 筋書き | 進め方 | 示すこと |
| --- | --- | --- |
| `cycle` | 「起動中」を抜けるまで待つ → 開く → 200 ms 後に閉じる → 結果を受ける、を 20 回 | 20 回とも開く・出た矩形・前面の窓・結果が主スレッドに届く |
| `block` | 開く → 主スレッドを 700 ms 塞ぐ → 閉じる仕事を送る → さらに 700 ms 塞ぐ → 戻る | 塞いでいるあいだに開いて閉じる・塞ぎが解けた後の刻みで結果が届く |
| `pick` | 開いて、結果が届くまで待つ（30 秒で閉じる） | 項目が選ばれたときの id |

- 受けた結果は `info!` の `reactor_trial_outcome` に 1 件ずつ残す（`Selected` は id、`Unavailable` は理由）。`Unavailable`・`Stopped` を受けたら筋書きを終える。`block` は塞ぎの前後に `reactor_trial_block_begin`／`reactor_trial_block_end` を残す。

### 終了の口

| Field | Detail |
| --- | --- |
| Intent | 2 本の道の同じ位置で reactor のスレッドを止める |
| Requirements | 3.1, 3.2, 3.4, 3.5, 3.8 |

- `areka_session::body_systems::BodySystems` に `stop_reactor: fn(&mut World, WaitBudget)` を足す。本体の `BODY_SYSTEMS` は `reactor::stop` を据える。
- `session_end::end_session_from`: `closing.wait(…)` の直後に `(BodySystems::of(world).stop_reactor)(world, budget)`。予算は入った時点からの 3 秒の残りで、残りが 0 なら待たずに 1 回だけ確かめる。
- `fn main` の後始末の閉包: `closing.wait(exit_budget)` の直後・`write_failure::tell_at_close` の前に `reactor::stop(world, WaitBudget { started: 今, limit: STOP_LIMIT })`。`down?` より前なので、降ろす失敗があっても通る。後始末の閉包は World を握っていないので、`ReactorDesk` は席と同じく閉包の前に World から取り出して閉包へ渡し、閉包の中では取り出した値に対して止める（`BodySystems::stop_reactor` と同じ中身の関数を通す）。OS のセッションの終了の道で先に止めてあれば、取り出した値の状態は「止まった」で、何もしない。
- 止める呼び出しの戻りは終了コードの判定に入れない（`finish_after_run` の `cleanup` の `Result` に混ぜない）。
- 文書: `main.rs` と `session_end.rs` の頭書きの終了の並び・`structure.md` の `areka-reactor` の節に、位置と上限を書く。

## 上流に頼る所の一覧（要件 10.3）

| 頼っている所（`windows-reactor` 0.101.0 の公開の約束に無い作り） | 崩れたときに落ちる確かめ |
| --- | --- |
| `Application::create` が reactor のスレッドの上で、XAML の `Application` が出来た後に呼ばれ、その時点で `DispatcherQueue::GetForCurrentThread` が取れる | 実機 `cycle`（`reactor_ready` が出ず `reactor_start_failed`） |
| 別のスレッドからの入口が、自分の束縛の `DispatcherQueue::TryEnqueue` で足りる | 実機 `cycle`（部品が開かない） |
| 通知領域のアイコンが在るあいだアプリケーションが自分から終わらず、`context.exit()` で `run_application` が `Ok` で戻る | 実機 `cycle`（途中で `reactor_ended_unexpectedly`）・停止が上限の内 |
| 要る版 `2.6.4` と族の名 `Microsoft.WindowsAppRuntime.2_8wekyb3d8bbwe`（非公開の定数） | `lib_tests`「上流の定数」 |
| 在否の呼び出しの形（2 つの関数・引数）と、解決できないときに `MessageBoxW` を出すこと | `lib_tests`「上流の定数」と同じファイルの目視（版を上げる手順）・実機「無い道」は入口を呼ばないので変わらない |
| 通知領域のアイコンの絵がファイルの道で、`LoadImageW(LR_LOADFROMFILE, SM_CXSMICON)` で読まれ、読めないと panic する | `notify_icon` の先の確かめ・実機（受け口の窓が 1 つ） |
| `Shell_NotifyIconW(NIM_ADD)` が断ると panic する。Explorer の起こし直しの出し直しの失敗でも panic する | 先の確かめ（`Shell_TrayWnd` と見えない状態の登録の試し）・落ちの報告（`panic_report`）。確かめの後の隙と、Explorer の起こし直しの出し直しの失敗は残る（受け入れる） |
| 呼び戻しの中の panic は巻き戻らず、プロセスごと止まる | 落ちの報告（検知の対象外） |
| 止まるとき通知領域のアイコンが消える（`Drop` の `NIM_DELETE`） | 実機（止めた後に受け口の窓が 0） |
| 通知領域のアイコンの受け口の窓の題 `windows-notifyicon`（クラス名は `windows-window.Window.0.101.0`） | 実機の確かめの窓の列挙 |
| 起動のときのプロセス全体の操作: `SetProcessDpiAwarenessContext(PER_MONITOR_AWARE_V2)`（戻り値は捨てる）・呼んだスレッドの `CoInitializeEx(STA)`・`AddPackageDependency` がプロセスのパッケージの並び（DLL の探し先）に Windows App Runtime を足す（areka の門の呼び出しも同じ） | areka は `WinApp` の初期化で同じ値を先に決めている（確認済み）ので上流の呼び出しは何も変えない。reactor のスレッドは `spawn_actor` の新しいスレッドで、先に COM を初期化する物が無い（確認済み）。実機 `cycle` の出た矩形と `reactor_ready` |
| XAML の `Application` はプロセスに 1 つ | `foundation_tests`（2 回目の `start` を断る） |
| 一部の失敗を `eprintln!` で出す（絵・文言の差し替えの失敗の 2 か所） | 絵も文言も変えないので通らない（確かめ無し） |

## 先に確かめる前提

次の 4 つは、崩れると部品の約束か準備の形が変わる。設計の段では窓を出す試しをしていない（生成と `cargo check` まで）。タスクは、reactor のスレッドの中身（準備・入口・土台の窓・メニューの形の部品）と最小の消費者を先に通し、この 4 つを実機（排他テストの机）で確かめてから、残り（終了の口の仕上げ・文書・測り）へ進む順に並べる。

| 前提 | 確かめ方 | 通ったと言える条件 | 崩れたときに戻る先 |
| --- | --- | --- | --- |
| 前面を取らない土台の窓の上で、メニューの形の部品の項目のクリックが届き、前面の窓が変わらない | 筋書き `pick` | `reactor_trial_outcome` が `Selected` と id を持つ・開く前後と閉じた後の前面の窓が同じ | 設計へ戻る: 土台の窓の旗の組（`WS_EX_TRANSPARENT`・不透明度 0・`WS_EX_NOACTIVATE`）を見直す。どう組んでも前面を取らないと届かないなら、要件 5 の 3（前面の窓を変えない）を開発者と見直す |
| areka の門と上流が `AddPackageDependency` を 1 回ずつ呼んでよい | 筋書き `cycle` の起動 | `reactor_runtime_check` が在るで、`reactor_ready` が出る | 設計へ戻る: 門を `TryCreatePackageDependency` だけにする（要件は変わらない） |
| `tray.ico` が `LoadImageW(LR_LOADFROMFILE, SM_CXSMICON)` で読める | 筋書き `cycle` の起動 | `reactor_notify_icon_unavailable` が出ず、受け口の窓 `windows-notifyicon` が 1 つ | 設計へ戻る: 絵の作り（`tools/app-icon.ps1` が作る `tray.ico` の寸法の持ち方）を見直す（要件は変わらない） |
| 今の `areka.exe` のマニフェストのままで `DesktopWindowXamlSource` が動く | 筋書き `cycle` | `reactor_ready` が出て部品が 20 回開く | 設計へ戻る: マニフェストに要る申告を足す（足す中身は開発者へ示す） |

## Error Handling

### Error Strategy
- 土台の失敗は、状態（「使えない」と理由）と結果（`Failed`・`Unavailable`・`Stopped`）で呼び手へ返す。`areka-reactor` は窓も告知も出さない。
- 黙る失敗の道を作らない: 起こせなかった・異常に終わった・仕事が失敗した・止まらなかった、は `error!`。在否の「使えない」は `warn!`。受け取りをやめた結果を捨てたときは `info!`。
- 上流の中の panic が呼び戻しの中で起きる条件のうち、先に断れるもの（ランタイムが無い・絵が読めない・通知領域が無い）は準備で断る。断れないものはプロセスごと止まり、落ちの報告に残る。

### Error Categories and Responses

| 場面 | 状態 | 残っている受け口 | 記録 |
| --- | --- | --- | --- |
| Windows App Runtime が無い・版が足りない | 使えない（理由） | `Unavailable(理由)` | `warn!`（1 件） |
| 在否の確かめの失敗・通知領域が無い・絵を用意できない | 使えない（起こせなかった） | `Unavailable(StartFailed(…))` | `warn!` または `error!` |
| 入口が失敗を返した・起動の上限 | 使えない（起こせなかった） | 同上 | `error!` |
| 「使える」の後に、終了の指示なしに終わった | 使えない（途中で終わった） | `Failed` | `error!` |
| 仕事の実行の失敗 | 使えるのまま | その 1 件に `Failed` | `error!` |
| 止めた | 止まった | `Stopped` | `info!` |
| 止まらなかった（上限） | 止まった | `Stopped` | `error!`（終了コードと起動中の印は変えない） |

### Monitoring
- 記録の target は `areka_reactor`（crate）と `areka::reactor`（本体）。部品の開閉は `debug!` なので、実機の確かめは `RUST_LOG` でこの 2 つを `debug` まで開ける。
- reactor のスレッドの CPU 時間は、今の報告器（`areka::perf`）に `actor:reactor` の 1 行で出る。

## Testing Strategy

### 決定論テスト（WinUI3 も Windows App Runtime も使わない）
- `ledger_tests.rs`: 状態の表の全部の行（上の State Management の表）。「起動中」に 3 件預かって `Ready` → 状態だけ変わり結果は出ない／`Ended(準備の失敗)` → 3 件とも同じ理由／同じ番号の知らせ 2 回 → 2 回目は捨てる／起動の上限の前後／`request_stop` の後の知らせは捨てる（要件 2.4・2.5・3.3・3.7・4.4・4.8・4.9・4.10）。
- `foundation_tests.rs`（偽のスレッドの本体）: 送った順に仕事が届く／受け口を落とした結果は捨てて記録 1 件／本体が `Ended` を送らずに巻き戻る → `Drop` の守りが送って「使えない」と `Failed`／本体が止める旗を見ない → `stop` が上限で `TimedOut` を返し、上限の 2 倍までに戻る／終わっているスレッドへの `stop` は `NothingToStop`／`stop` の 2 回目は待たない／本番の `start` の 2 回目は `AlreadyStarted` で断る（要件 2.6・3.4〜3.6・4.1・4.11）。
- `runtime_check_tests.rs`: 正式名の読み（版・CPU の種別・形の崩れた名）／`classify`（族が空 → 無い・別の CPU の種別だけ → 無い・古い版だけ → 版が足りない〔最大の版〕・要る版以上が在る → 確かめの失敗）／`PretendAbsent` は OS を呼ばずに「無い」（要件 8.2・8.4・8.8・11.7）。
- `notify_icon_tests.rs`: 書き出しの先が作れない道 → `NotifyIconUnavailable`／中身の違う古いファイルが在っても置き換わる（置き場は `target\` の下・`temp-path-kit`）／登録の試しの進め方（偽の登録の口: 断られ続けて上限でやめる・何回目かで通る・止める旗でやめる）（要件 2.13・2.14）。
- `lib_tests.rs`: 上の 4 つの検査。
- `env_tests.rs`・`trial_tests.rs`: 値の読み解き（未設定・空・読めない値・3 つの筋書き）／筋書きごとの出力の列（`cycle` が 20 回で終わる・`Unavailable` を受けたら 1 回で終わる・`block` の塞ぎの順）（要件 9.3〜9.6）。
- `desk_tests.rs`: 資源が無いときの `stop` は何もしない／`stop` の答えごとの記録の重さ（`log-capture-kit`）。
- `areka-session` の `session_end` の試験: `stop_reactor` が背景の書き込みの待ちの後に、同じ予算で 1 回呼ばれる（偽の `BodySystems`）。予算を使い切った後でも呼ばれ、後始末の全体が上限を越えない（要件 3.2・3.4）。
- `main_finish_after_run_tests.rs`: 止める呼び出しの答えが終了コードを変えない（要件 3.5）。

### 実機の確かめ（`crates/areka/tests/reactor_real_run.rs`）
- `AREKA_REACTOR_REAL_RUN` が無ければ飛ばす。排他テストの机を取って回す。子の areka は `real-run-kit` で立て、有界の自動終了（`AREKA_APP_SMOKE_EXIT_MS`）で終える。子の `TEMP`／`TMP` を回の置き場（`target\` の下）へ向け、絵の一時ファイルも `target\` の下に落とす。
- 在る机の走り（筋書き `cycle`）: `reactor_runtime_check`（在る・見つけた版）→ `reactor_ready` → 子のプロセスに `windows-notifyicon` の窓が 1 つ → `reactor_part_opened` が 20 件（出た矩形が指定の座標の近く・前面の窓が同じ）→ `reactor_trial_outcome` が 20 件 → `reactor_stop`（上限の内）→ 止めた後に `windows-notifyicon` の窓が 0 → 終了コード 0（要件 11.5）。
- 筋書き `pick`: 試験が `reactor_part_opened` の矩形の中を今の実機の入力の支え（SendInput）で押し、`reactor_trial_outcome` が `Selected` と id を持つこと、前面の窓が変わらないことを見る（要件 5.5・9.4・11.5）。
- 筋書き `block`: `reactor_part_opened`・`reactor_part_closed` が塞ぎの始まりと終わりの記録のあいだに在り、`reactor_trial_outcome` が塞ぎの終わりの後に在る（要件 11.6）。
- 無い道の走り（`AREKA_REACTOR_RUNTIME=absent` ＋ `cycle`）: 起動する・`reactor_runtime_check` が「無い」・`reactor_ready` が無い・子のプロセスにダイアログ（`#32770`）の窓も `windows-notifyicon` の窓も無い・`reactor_trial_outcome` が `Unavailable` と理由を 1 件・終了コード 0（要件 11.7）。
- arm64: `tools/package.ps1 -Arch arm64` が通ることを記録する。arm64 の実機の動きは確かめていないことを `measurements.md` に明記する（要件 11.8）。

### 全体テスト（`tools/test-all.ps1`）
- 段は足さない。新しい crate は段 `x64 workspace tests` に、指示書は段 `bindings drift check`・`bindings api guard` に自動で入る。`-License` の段が足した 6 クレートを通す。
- 本物の入口（`App::run_application`）を常時テストから呼ばない。`areka.exe` を子として起こすテスト（環境変数の入口を持たない常時テスト `crates/areka/tests/smoke_boot_loop_exit.rs`・`embedded_icon_test.rs` と、今の実機の試験の全部）は、子に `AREKA_REACTOR_RUNTIME=absent` を渡して土台を「使えない」で走らせる。`real-run-kit` の子の起こし方（`crates/real-run-kit/src/launch.rs` の `child_command`）がこれを既定にし、あわせて子の `TEMP`／`TMP` を回の置き場（`target\` の下）へ向ける。`real-run-kit` を通さずに子を起こしている所は、同じ値を渡すか `real-run-kit` を通す形へ直す。本物の土台を起こすのは `reactor_real_run.rs` の在る机の走りだけで、そこだけが既定を外す。Windows App Runtime の無い機械でも緑で、窓も部品も通知領域のアイコンも出ない（要件 11.2・11.4・11.9）。

## Performance & Scalability

合否の線は置かない。測って `measurements.md` に数値と手順（机・ビルドの種別・回数・値の読み方）を残す。

| 測るもの | 値の出どころ |
| --- | --- |
| reactor のスレッドの起動に掛かる時間 | `reactor_ready` の `startup_ms` と内訳 |
| 最初のゴーストの起動の台詞が出るまでの時間の差 | 起動の台詞の記録の時刻。土台なしは `AREKA_REACTOR_RUNTIME=absent` の走り |
| 待機中の常駐のメモリの差 | `areka::perf` の `perf(process)`。土台なしは同上 |
| 待機中の reactor のスレッドの CPU 時間 | `perf(thread)` の `actor:reactor` |
| 部品が開くまでの時間（最初の 1 回と 2 回目以降） | `reactor_part_opened` の開くまでの時間（筋書き `cycle` の 1 件目と残り） |
| areka.exe と配布 zip の大きさの差 | `tools/package.ps1` の出力（この spec の前後） |

## Security Considerations
- winmd は束縛を作る道具だけが読むデータで、実行しない。出どころはコミットと木のハッシュで記録する。
- 絵の一時ファイルは利用者自身の一時フォルダに置く。差し替えられても読まれるのは絵だけで、権限は変わらない。
- `AREKA_REACTOR_RUNTIME`・`AREKA_REACTOR_TRIAL` は確かめの走りの入口で、外からの入力（台本・MCP・SHIORI）からは届かない。

## Open Questions / Risks

設計討議で、次の 10 件を【仮定】のとおりに確定した（7 は、見えない状態の登録の試しを足した形で確定した）。

1. **「reactor のスレッドを起こさず」の読み**。【仮定】在否の確かめと絵の用意は、`spawn_actor("reactor", …)` のスレッドの上で、上流の入口を呼ぶ前に行う。「起こす」は入口 `App::run_application` を呼ぶことを指し、準備が通らなければ入口を呼ばずにスレッドを終える。別の形: 準備だけを行う短命のスレッドを先に起こし、通ったときだけ reactor のスレッドを起こす。
2. **結果を主スレッドへ届ける道**。【仮定】`mpsc`＋`areka_actor::delivered()`＋刻みの系（次の画面更新で汲む・遅れは最大で画面更新 1 周期）。別の形: `areka_actor::spawn_ui`（メッセージが配られた時点で届くが、World を借りられないあいだの預かりを別に組む）。
3. **止める位置と上限**。【仮定】背景の書き込みの待ちの後・告知の前の 1 か所で「依頼＋上限つきの待ち」を 1 回。通常の道は止める呼び出しから 3 秒、OS のセッションの終了の道は 3 秒の予算の残り（SHIORI が使い切れば待たずに打ち切りの記録になる）。別の形: 停止の依頼だけを後始末の先頭で先に送り、待ちを今の位置に置く（予算の残りが 0 でも止まり切る見込みが上がる）。
4. **絵の置き場と持ち方**。【仮定】本体が `tray.ico` を `include_bytes!` で持ち（exe が約 18 KB 増える）、OS の一時フォルダへプロセスの番号つきの名で書き出し、「使える」になったら消す。配布 zip にはファイルを足さない。別の形: 書ける根の下に置く（読み取りだけの走りで書けない）・zip に `.ico` を足す（承認が要る）。
5. **写す winmd の範囲**。【仮定】上流のフォルダの 27 ファイルをそのまま（2.5 MB）。土台に要るのは 2 ファイル（1.9 MB）で、2 つだけでも同じ束縛が出る。
6. **指示書の WinUI の名前の書き方**。【仮定】名前空間つきで書き、要件 7.5 の「1 点」から出る書き方として `tech.md` の例外の文に書く。
7. **通知領域が登録を受け付けないときの守り**。`Shell_TrayWnd` が無いとき、または見えない状態の登録の試しが起動の上限まで通らないときは、入口を呼ばず「使えない（起こせなかった）」にする（要件 2.14）。確かめの後の隙と、Explorer の起こし直しの出し直しの失敗は残り、受け入れる。
8. **開いている部品が在るときの次の開く仕事**。【仮定】先の部品を「何も選ばれなかった」で確定して閉じ、新しい部品を開く。別の形: 新しい仕事を `Failed` で断る。
9. **確かめの走りの入口**。【仮定】`AREKA_REACTOR_TRIAL`（筋書き 3 つ）と `AREKA_REACTOR_RUNTIME=absent` の 2 つの環境変数。
10. **`windows-reactor` の型の見張り**。【仮定】crate の中の字面の検査で持ち、`tools/bindings_api_guard.py` は広げない。

実装の段で最初に確かめる危うい所（未確認）:
- 前面を取らない土台の窓の上で、項目のクリックが届き、押しても前面の窓が変わらないこと（筋書き `pick`）。届かない・前面が変わるなら、土台の窓の旗の組を見直す。
- areka と上流が `AddPackageDependency` を 1 回ずつ呼ぶ形で困ることが無いこと。困るなら門を `TryCreatePackageDependency` だけにする。
- `tray.ico`（8 寸法・PNG の中身）が `LoadImageW` で小さい寸法として読めること。読めなければ準備が断るので、絵の作り（`tools/app-icon.ps1`）の側を見直す。
- areka.exe のマニフェスト（今は comctl32 の申告だけ）のままで `DesktopWindowXamlSource` が動くこと。
- arm64 の最終のリンク（`cargo check` までは確認済み）。
- OS のセッションの終了のとき、reactor のスレッドの窓が受ける `WM_ENDSESSION` と停止の順が当たらないこと（待ちは上限つきなので、当たっても終了は続く）。
