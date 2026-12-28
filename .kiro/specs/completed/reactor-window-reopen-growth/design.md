# Design Document: reactor-window-reopen-growth

## Overview

**Purpose**: 文章の窓を開閉するたびに残るメモリの持ち主を決め、areka の側に原因が在れば止める。あわせて、閉じた文章の窓の記述を areka が手放すようにする。

**Users**: areka を何日も起動したままにする利用者と、WinUI3 の窓を足す後の開発者が使う。

**Impact**: 足すのは、開閉をくり返して測る走り（実機の試験 1 本）と、比べるための小さいプログラム 2 本である。製品のコードで必ず変わるのは、`areka-reactor` の `app.rs` と `window/` の「閉じた窓の記述を手放す」部分だけである。増えの直しは、持ち主が areka の側と決まったときにだけ行う。

### Goals

- 1 回の走りを 10 分以内で終え、1 回あたりの増えとハンドルの増えを同じ計算で出す。
- 持ち主を、areka の側・上流の側・WinUI の側のどれかに、測った値を根拠に決める。
- 閉じた文章の窓の記述を手放す。頼みを失わず、中身の空な窓も開かない。
- 測った値・持ち主・手当ての可否を `research.md` に残す。

### Non-Goals

- 右クリックメニューの増えの直し。
- 設定の窓の記述の手放し。
- 窓を使い回す作り、OS 標準の題名の帯への差し替え。可否の記録だけを行う。
- 外部クレートのフォークと `[patch]`、上流への新しい報告。

## Boundary Commitments

### This Spec Owns

- 窓の開閉をくり返す走りと、増えの計算（`crates/areka/tests/window_reopen_real_run.rs`）。
- 比べるためのプログラム 2 本（`crates/areka-reactor/examples/`）。
- 文章の窓の記述を持つ期間と、手放してよいかの判断（`reactor_thread/app.rs`・`reactor_thread/window/`）。
- この調べの記録（`research.md`）と、版を上げるときの確かめへの追記（`.kiro/steering/tech.md`）。

### Out of Boundary

- `crates/areka-reactor/src/reactor_thread/{mod,menu,pointed}.rs`・`crates/areka-reactor/src/bindings.rs`・`crates/areka/src/reactor/`。どれも触らない。
- `Foundation` の公開の口の変更。文章の窓を閉じる口も足さない。
- 説明書の読み取りと Markdown の描き方。
- ヒープの記録の仲介役（`tools/perf/heap-trace-broker.ps1`）の検査を広げること。

### Allowed Dependencies

- `windows-reactor` 0.101.0 の公開の口。
- `areka-reactor` の公開の口（example から使う）。
- `real-run-kit` と、`crates/areka/tests/` の共有の補助（`real_screen/common.rs`・`reactor_real_run/desktop.rs`・`support/bindings.rs`）。中身は変えない。
- 登録済みの仲介役と `tools/perf/heap-map.py`（条件つきの調べだけ）。
- 新しい依存は足さない。`Cargo.toml` と根の `Cargo.lock` は変えない。

### Revalidation Triggers

- `windows-reactor` か Windows App Runtime の版を上げたとき（「上流に頼る所」の読み直しと、測り直し）。
- 文章の窓を閉じる道を足すとき、または `WM_CLOSE` を受けても閉じない窓にするとき。
- 記述に、次の頼みで送り直されない情報を足すとき。

## Architecture

### Existing Architecture Analysis

- `app.rs` の `texts` は、一度出した文章の窓の記述を持ち続け、`view()` が毎回それを宣言する。
- 上流も、宣言された記述を窓の鍵ごとの `WindowSlot.root` に 1 つ持つ。`texts` から外して描き直さない限り、こちらは残る。
- `bounds.rs` は、開いた窓のウィンドウプロシージャを自分の処理へ差し替えている。窓ごとの控えを持ち、`WM_NCDESTROY` で消す。
- 文章の窓を出す頼みは、毎回、記述の全体を運ぶ（`Job::ShowTextWindow`）。閉じた窓の記述を手放しても、次の頼みで中身がそろう。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    Runner[window_reopen_real_run]
    Areka[areka.exe]
    Up[example window_reopen]
    Found[example foundation_reopen]
    Win[window mod.rs]
    Held[window held.rs]
    App[app.rs texts]
    Text[text.rs]
    Bounds[bounds.rs]
    Reactor[windows-reactor]
    Runner -->|MCP and WM_CLOSE| Areka
    Runner -->|stdin and WM_CLOSE| Up
    Runner -->|stdin and WM_CLOSE| Found
    Areka --> App
    Found --> App
    App --> Win
    Win --> Held
    Win --> Text
    Text --> Held
    Text --> Bounds
    Text -->|閉じた知らせ| App
    App --> Reactor
    Up --> Reactor
```

- **走りは 1 本、開かれる側は 3 つ**: 開く・閉じる・待つ・測る・計算するの 5 つは走りだけが持つ。3 つの相手で条件がそろう。
- **手放しの判断は純粋な型に置く**: 窓も上流も要らない試験で固定できる。
- **守る決まり**: `windows_reactor` の綴りは `app.rs` と `window/` の中だけに書く（`examples/` は見張りの外）。窓は `ApplicationView::window` で作り続ける。

### Technology Stack

| Layer | Choice / Version | Role | Notes |
|---|---|---|---|
| 走り | Rust の実機の試験・`real-run-kit` | 起動・開閉・測り・計算 | 検体の写し・MCP・記録の待ちが既に在る |
| 数の読み取り | `pwsh` の `Get-Process` | private とハンドルの数 | 1 本を起こしたままにし、頼むたびに 1 行を返させる。新しい束縛は要らない |
| 比べる相手 | `windows-reactor` 0.101.0 | 上流だけの開閉 | `cargo build --release -p areka-reactor --examples` |
| ヒープの記録 | 登録済みの仲介役（xperf） | 条件つきの調べ | プロセスの名前が `areka` のものだけ |

## File Structure Plan

### 新しいファイル

```
crates/areka-reactor/examples/
├── window_reopen.rs        # windows-reactor だけで窓を開閉する（最小の再現を兼ねる）
└── foundation_reopen.rs    # Foundation の公開の口だけで、文章の窓とメニューを開閉する
crates/areka-reactor/src/reactor_thread/window/
├── held.rs                 # 閉じた文章の窓の記述を手放してよいかの判断
└── held_tests.rs
crates/areka-reactor/src/reactor_thread/
└── app_tests.rs            # 閉じた知らせで、その鍵の記述だけを手放すことの試験
crates/areka/tests/
├── window_reopen_real_run.rs  # 走りの入口と、開閉のくり返し・結果の書き出し
└── window_reopen_real_run/
    ├── areka.rs            # areka を起こし、MCP から台本を送って開閉する
    ├── child.rs            # 比べるプログラムの起動と、private とハンドルの読み取り
    ├── fresh.rs            # `reopen_fresh`: 開き直した窓の見え方を画素で比べる
    ├── growth.rs           # 1 回あたりの増えの計算と判定
    ├── growth_tests.rs     # 上の計算の、窓を出さない試験
    ├── menu.rs             # 右クリックメニューの開閉と、サムネイルを出す操作
    ├── races.rs            # `close_races`: 閉じる前後に説明書を頼む
    ├── ways.rs             # `close_ways`: 4 つの閉じ方
    └── shell_find.ps1      # タスクバーのボタン・見本・メニューの項目を探す（`ways.rs` が使う）
.kiro/specs/completed/reactor-window-reopen-growth/
└── title-bar-comparison.png   # 今の帯と OS 標準の題名の帯の画像
```

### Modified Files

- `crates/areka-reactor/src/reactor_thread/app.rs` — 閉じた知らせを受け、記述と宣言を外す。
- `crates/areka-reactor/src/reactor_thread/window/mod.rs` — `held` を足し、`app.rs` が使う関数を出す。
- `crates/areka-reactor/src/reactor_thread/window/text.rs` — 開いたことを控えへ伝え、破棄のときに知らせる。
- `crates/areka-reactor/src/reactor_thread/window/bounds.rs` — `WM_CLOSE` を受けた窓に印を付け、開いているかを答える。
- `crates/areka-reactor/src/reactor_thread/window/{bounds,text}_tests.rs` — 上の 2 つの試験。
- `.kiro/steering/tech.md` — 「上流に頼る所」へ手放しが頼る動きを足す。上流か WinUI の側の増えが残るときは、測り直しも足す。
- `.kiro/steering/structure.md`・`doc/testing.md` — 足したファイルと、走らせ方。
- `.kiro/specs/completed/reactor-window-reopen-growth/research.md` — 測った値と結論。

**条件つき**: 持ち主が areka の側と決まったときだけ、`reactor_thread/app.rs`・`window/` の持ち主の所と隣の試験を直す。それ以外のファイルに原因が在れば、直す前に開発者の判断を仰ぐ。

## System Flows

### 調べの順

測った値がまだ無いので、分かれ道を先に決めておく。番号の順に進める。

```mermaid
flowchart TD
    S1[1 走りと example を作る] --> S2[2 当たりの走り 20 から 30 回]
    S2 --> S3[3 直す前の値 説明書と待つだけ]
    S3 --> Q1{説明書に増えが在る}
    Q1 -->|無い| S7[7 設定とメニューの測り]
    Q1 -->|在る| S4[4 上流だけの比べ]
    S4 --> Q2{タイトルバー無しの増えが 0.2 MB 以下でハンドルもほぼ無く 有りでは増えが在る}
    Q2 -->|はい| O1[持ち主は WinUI の側]
    Q2 -->|いいえ| S5[5 ヒープの記録]
    O1 --> Q3{土台との差か本体との差が 0.2 MB を超える}
    Q3 -->|いいえ| S6[6 手当ての可否と画像]
    Q3 -->|はい| S5
    S5 --> Q4{残る物の持ち主}
    Q4 -->|areka| F[直し 直す前と同じ走りで確かめ]
    Q4 -->|上流か WinUI| S6
    Q4 -->|半分を説明できない| D[開発者の判断を仰ぐ]
    F --> S7
    S6 --> S7
    S7 --> S8[8 記録]
```

| 段 | いつ行うか | 行うこと |
|---|---|---|
| 1〜3 | 必ず | 直す前の値は、手放しの変更を入れる前のビルドで取る |
| 4 | 説明書に増えが在るとき | 下の「走りの一覧」の上流と土台の走り |
| 5 | 段 4 の比べで持ち主が決まらない増えが残るとき | areka へのヒープの記録 |
| 直し | 持ち主が areka の側のとき | 直し・窓なしの試験・直す前と同じ 100 回の走りと待つだけの走り |
| 6 | 持ち主が上流か WinUI の側のとき | 再現の手順・手当ての可否。タイトルバーなら画像も |
| 7・8 | 必ず | 設定・メニュー・選択欄の確かめと記録 |

- 上流だけのプログラムでタイトルバー無しにも増えが在るときも、段 5 に進む。仲介役は `areka` しか記録しないので、areka の説明書の走りで経路を見る。上流だけのプログラムの増えのうち、経路で説明できない分は、量と一緒にそう記録する。
- 「ハンドルもほぼ無い」は、1 回あたり 5 個以下とする。上流の報告は 1 窓あたり約 56 個である。
- 設定の窓に増えが在るときは、タイトルバーを置いた上流だけの走りと比べる。差が 0.2 MB 以下なら、文章の窓と同じ持ち主とする。超えれば段 5 に進む。
- 記述の手放しは調べの結果に左右されない。ただし、入れると `areka.exe` が変わり、`areka_idle` と比べられなくなる。areka の走り（段 3 と、段 7 の設定・サムネイル）を全部取り終えてから入れる。

### 判断の表

上から順に見る。差は、どれも待つだけの分を引いた値どうしの差とする。

| 比べ | 線引き | 当てはまるとき |
|---|---|---|
| `areka_readme` | 0.2 MB 以下 | 文章の窓に増えは無い。文章の窓の切り分けと直しを行わない |
| `upstream_text_os_caption` と `upstream_text` | 前者が 0.2 MB 以下・5 個以下で、後者が 0.2 MB を超える | タイトルバーの分は WinUI の側と決める |
| `upstream_text_os_caption` | 0.2 MB を超えるか、5 個を超える | 段 5。タイトルバーの外にも残る物が在る |
| `foundation_text` − `upstream_text` | 0.2 MB を超える | 段 5。窓の土台か、文章の窓の部品が持つ |
| `areka_readme` − `foundation_text` | 0.2 MB を超える | 段 5。本体の側（台本・説明書の読み取り・記述の受け渡し）か、説明書の中身が持つ |
| `areka_settings` − `upstream_text` | 0.2 MB を超える | 段 5。設定の窓の部品か areka が持つ |

`foundation_text` は `TabView`・スクロール・焦点のタイマーも足すので、差が在るだけでは areka の側と決めない。段 5 の経路で決める。

### 走りの一覧

どの走りも 100 回で、1 本 10 分以内とする。

| 走りの名 | 相手 | 中身 | 待つだけの相手 |
|---|---|---|---|
| `areka_idle` | areka | 窓を開かず、同じ間隔で空の台本を送る | − |
| `areka_readme` | areka | 説明書（今の文章の窓） | `areka_idle` |
| `areka_settings` | areka | 設定の窓 | `areka_idle` |
| `upstream_idle` | `window_reopen` | 開かない | − |
| `upstream_blank` | 同上 | タイトルバー＋中身なし（中身の無い窓） | `upstream_idle` |
| `upstream_text` | 同上 | タイトルバー＋文だけ（文だけの窓） | `upstream_idle` |
| `upstream_text_os_caption` | 同上 | OS 標準の題名の帯＋文だけ | `upstream_idle` |
| `foundation_idle` | `foundation_reopen` | 開かない | − |
| `foundation_text` | 同上 | 文章の窓 1 タブ・`upstream_text` と同じ文 | `foundation_idle` |
| `foundation_menu` | 同上 | メニュー（サムネイルなし・マウスを動かさない） | `foundation_idle` |
| `areka_menu_thumbnail` | areka | 右クリックメニュー（サムネイルあり） | `areka_idle` |

選択欄の包みの確かめ `upstream_list` だけは 20〜30 回の走りで、増えの判定には使わない。`upstream_text_os_caption` は「タイトルバーの部品を置かない窓」と「OS 標準の題名の帯に替えた窓」の両方の値になる。

### 閉じた窓の記述を手放す流れ

```mermaid
sequenceDiagram
    participant W as 窓
    participant T as TextWindow
    participant A as ReactorApp
    participant U as windows-reactor
    W->>W: WM_CLOSE で閉じ始めの印
    W->>U: 閉じた知らせ
    A->>A: 途中に届いた頼みを控えに入れる
    U->>T: 部品を捨てる
    T->>A: 閉じた知らせ
    alt 控えに頼みが無い
        A->>U: 鍵のない宣言
        U->>U: 記述と待っている頼みを捨てる
    else 控えに頼みが在る
        A->>U: 新しい記述の宣言のまま
        U->>T: その記述で窓を開く
        T->>A: 開いたので控えから外す
    end
```

**決めたこと**: 記述を軽いものに替えず、鍵ごと宣言から外す。中身の空な記述はどこにも作られないので、空の窓は開かない。鍵を外すと上流に残っていた頼みも消えるので、外す前に「まだ窓になっていない頼み」が無いことを控えで確かめる。

#### 上流の動き（ソースで読んだこと）

`windows-reactor` 0.101.0 の `src/native/app/{application,mod}.rs` で確かめた。

1. 上流の 1 巡は、届いた知らせを全部 `update` に渡す → 1 回描き直す → 待っている頼みを処理する、の順に進む。
2. 頼みは、窓が開いていれば前へ出して消える。閉じている途中なら残る。窓が無ければ、その時点の `WindowSlot.root` で窓を開いて消える。
3. 宣言から鍵が無くなると、上流は `WindowSlot` を捨て、その鍵の待っている頼みも捨てる。
4. 閉じた窓の部品は、閉じた知らせの処理の中で捨てられる。窓の処理とアプリの処理は同時に走らない。したがって、`Drop` から送った知らせを `update` が受けるとき、古い窓は表に無い。
5. 描き直しは、閉じた窓の番号にも入力の更新を 1 件積む。その間は頼みが次の巡へ延びるだけで、消えない。
6. 宣言に無い鍵へ `show_window` を頼むと、プロセスが止まる。

#### 順ごとの結果

| 順 | 頼みを受けたとき | 閉じた知らせのとき | 結果 |
|---|---|---|---|
| 閉じた後に出す | 窓が無いので控えに入れる | − | 新しい記述で開く |
| 開いている窓へ出す | 届くので控えに入れない | − | 前へ出る。中身が違えば替わる |
| `WM_CLOSE` で閉じている途中に出す | 印が在るので控えに入れる | 控えに在るので持ち続ける | 閉じ終わった後に開く |
| Esc で閉じている途中に出す | 取っ手の控えが消えているので控えに入れる | 同上 | 同上 |
| 開いている窓へ出した直後に閉じる | 届くので控えに入れない | 控えに無いので外す | 閉じたまま |
| 頼みと閉じた知らせが同じ巡に届く（どちらの順でも） | 部品は既に無いので控えに入れる | 頼みが先なら持ち続ける。後なら外した後に入れ直す | 開く |
| 開く途中（部品はできたが、開いた知らせの前）に出す | 控えに入れる | − | 前へ出る。開いた知らせで控えから外れる |

- **開いている窓へ出した直後に閉じる**: 頼みが届いた時点で窓は開いていたので、後の閉じる操作を優先する。今は、上流が頼みを処理する前に閉じると窓がもう一度開く。この順の結果だけが変わる。
- **開いた知らせの前に閉じた窓**: 控えに頼みが残り、記述は次に開いて閉じるまで残る。頼みは失わず、空の窓も出ない。
- **印を付けられなかった窓**（ウィンドウプロシージャの差し替えに失敗）: いつも控えに入る。記述は今と同じく残る。

**推測に頼る所**: 題名の帯の「×」・Alt+F4・タスクバーの「閉じる」は、どれも `WM_CLOSE` を通り、WinUI は `WM_CLOSE` を受けた後に閉じた知らせを出す、と見ている。Windows の決まりと上流の `Closed` の使い方からの推測で、WinUI のソースは読んでいない。外れると、閉じ始めてから窓が壊れる（`WM_NCDESTROY`）までの短い間に届いた頼みを失う。実機で 3 つの操作の `WM_CLOSE` を確かめる（「Testing Strategy」）。2026-12-28 に確かめ、3 つとも見立てのとおりだったので、手放しを続ける（`research.md` の 26 節）。外れた道が在れば、手放しをやめて今の持ち方に戻し、理由を記録する。

## Requirements Traceability

| Requirement | Summary | Components | Flows |
|---|---|---|---|
| 1.1 | 1 回 10 分以内 | 走り（5 秒の間隔・上限の時計） | 走りの一覧 |
| 1.2 | 100 回・開く前と 3 秒後の値 | 走り | 走りの一覧 |
| 1.3 | 増えと判定を出す | 走り（計算） | − |
| 1.4 | 条件をそろえる | 走り・example 2 本 | 走りの一覧 |
| 1.5 | 待つだけの走り | 走り（`*_idle`） | 走りの一覧 |
| 1.6 | 10 分を超えるのは完了の 1 本だけ | 走り（10 分を超える走りを持たない） | 調べの順 |
| 1.7 | 静かな PC を前提にしない | 走り（待つだけとの差） | − |
| 1.8 | 机を持つ | 走りの使い方 | − |
| 1.9 | `target\` の下に置く | 走り・`real-run-kit` | − |
| 1.10 | 開かない・閉じない回の扱い | 走り（失敗の扱い） | Error Handling |
| 1.11 | 当たりの走り | 走り（回数の指定） | 調べの順 2 |
| 2.1 | 直す前の値 | 走り | 調べの順 3 |
| 2.2 | 3 段の比べ | `window_reopen`・走り | 調べの順 4 |
| 2.3 | タイトルバーの有無と土台 | `window_reopen`・`foundation_reopen` | 調べの順 4 |
| 2.4 | 選択欄の包みの解放 | `window_reopen` の `list` | 調べの順 7 |
| 2.5 | 最小の大きさの控えの数 | 走り（記録の行の数） | 調べの順 3・7 |
| 2.6 | リポジトリに残る・コマンド 1 つ | example 2 本・走り | − |
| 2.7 | 増えが無いとき | − | 調べの順 Q1 |
| 3.1 | ヒープの記録 | ヒープの記録の手順 | 調べの順 5 |
| 3.2 | 持ち主を決める | 判断の表 | 調べの順 |
| 3.3 | 解放と使い回しの有無 | ヒープの記録の手順 | 調べの順 5 |
| 3.4 | 上限まで使い回す控え | ヒープの記録の手順 | 調べの順 5 |
| 3.5 | 半分を説明できないとき | ヒープの記録の手順 | 調べの順 Q4 |
| 3.6 | タイトルバーで決まるとき | 判断の表 | 調べの順 Q2 |
| 3.7 | 残りの増え | 判断の表 | 調べの順 Q2・Q3 |
| 4.1 | areka の側のリークを残さない | 条件つきの直し | 調べの順 直し |
| 4.2 | 直した後の値 | 走り（直す前と同じ条件） | 調べの順 直し |
| 4.3 | 直した後に残る増え | 記録 | 調べの順 6 |
| 4.4 | 最小の再現 | `window_reopen` | 調べの順 6 |
| 4.5 | 手当ての可否 | 手当ての調べ | 調べの順 6 |
| 4.6 | フォークしない・公開の口 | Allowed Dependencies | − |
| 4.7 | 直しの試験 | 条件つきの直し | Testing Strategy |
| 4.8 | OS 標準の帯の値と画像 | `upstream_text_os_caption`・走りの写し | 調べの順 6 |
| 5.1 | 閉じたら手放す | `held.rs`・`app.rs` | 手放す流れ |
| 5.2 | 閉じている途中の頼み | `held.rs`・`bounds.rs` | 手放す流れ |
| 5.3 | 同じ中身でもう一度開く | `app.rs` | 手放す流れ |
| 5.4 | 空の窓を開かない | `app.rs`（空の記述を作らない） | 手放す流れ |
| 5.5 | ほかの窓を変えない | `app.rs`（鍵ごと） | 手放す流れ |
| 5.6 | 手放せないとき | 今の持ち方に戻す | 推測に頼る所 |
| 6.1 | 設定の窓 | `areka_settings` | 調べの順 7 |
| 6.2 | メニュー 2 通り | `foundation_menu`・`areka_menu_thumbnail` | 調べの順 7 |
| 6.3 | 設定の窓の直し | 条件つきの直し | 調べの順 |
| 6.4 | メニューの記録と受け渡し | 記録 | 調べの順 7・8 |
| 6.5 | マウスは 1 本だけ | `areka_menu_thumbnail` | 調べの順 7 |
| 7.1 | 開き直したときの表示 | `text.rs`（部品の作り直しは変えない） | − |
| 7.2 | 開いている窓を前へ | `app.rs`（`show_window` のまま） | 手放す流れ |
| 7.3 | その窓だけ閉じる | `app.rs`（鍵ごと） | 手放す流れ |
| 7.4 | 終わり方 | `text.rs`（終わりの知らせは捨てる） | Error Handling |
| 7.5 | 今の実機の試験 | − | Testing Strategy |
| 8.1 | 走りごとの表 | 記録 | 調べの順 8 |
| 8.2 | 窓の種類ごとの結論 | 記録 | 調べの順 8 |
| 8.3 | 版を上げるときの確かめ | `tech.md` | 調べの順 8 |

## Components and Interfaces

| Component | Layer | Intent | Req | Contracts |
|---|---|---|---|---|
| `window_reopen_real_run` | 実機の試験 | 開閉・測り・計算 | 1.1〜1.11, 2.1〜2.7, 4.2, 4.8, 6.1, 6.2, 6.5 | Batch |
| `window_reopen` | example | 上流だけの開閉 | 2.2, 2.3, 2.4, 2.6, 4.4, 4.8 | Batch |
| `foundation_reopen` | example | 土台を通した開閉 | 2.3, 2.6, 6.2 | Batch |
| `held` | 窓の区画 | 手放してよいかの判断 | 5.1〜5.5 | State |
| `bounds` の印 | 窓の区画 | 閉じ始めた窓を見分ける | 5.2 | State |
| `app` の手放し | 上流の入口 | 記述と宣言を外す | 5.1〜5.5, 7.2, 7.3 | Event |
| ヒープの記録の手順 | 条件つき | 残る物の経路を出す | 3.1〜3.5 | Batch |
| 手当ての調べ | 条件つき | 可否を記録する | 4.5 | − |

### 測り

#### window_reopen_real_run

**使い方**: 環境変数 `AREKA_WINDOW_REOPEN` に回数を入れ、走りの名を 1 つ指す。未設定なら、どの走りも何もせずに終わる。

```powershell
$env:AREKA_WINDOW_REOPEN="100"; pwsh -NoProfile -File <絶対パス>\tools\real-run.ps1 -- cargo test --release --manifest-path <絶対パス>\Cargo.toml -p areka --test window_reopen_real_run areka_readme -- --exact --nocapture
```

`AREKA_REACTOR_REAL_RUN` とは別の変数にし、門の判断もこの試験の中に書く。今ある実機の試験を回すときに、長い走りが一緒に始まらない。

##### Batch / Job Contract

- **回数**: 20〜30 は当たりの走り、100 は判定の走り。時間の上限はどちらも 10 分とする。直した後の判定も、直す前と同じ 100 回で行う。Requirement 1.6 が 1 本だけ許す 30 分以内の走りは使わない。
- **1 回の進み**:
  1. 開く。
  2. 開いたことを確かめ、0.5 秒待つ。
  3. 閉じる。
  4. 閉じたことを確かめ、3 秒待って private とハンドルの数を読む。
  5. 始まりから数えて 5 秒ごとの次の時刻まで待つ。遅れたらすぐ次へ進み、遅れた回を記録する。
- **時間の見込み**: 100 回で 500 秒。起動と落ち着くまでの 50 秒を足して 10 分に収まる。
- **待つだけの走り**: 同じ 5 秒の間隔で数を読む。areka では、開く台本の代わりに何もしない台本 `\0\e` を送り、台本を流すこと自体の増えを差し引けるようにする。
- **計算**: 21 回目から最後までの private とハンドルの数を、それぞれ最小二乗の直線に当てはめる。同じ名の組の `*_idle` の傾きを引いた値が、1 回あたりの増えになる。0.2 MB を超えれば「増えが在る」とする。
- **段の扱い**: どの走りにも 26〜28 MB 増える段が 1 回ずつ在り、1 本の直線では段だけで 0.2 MB/回 を超えうる。3 回以内に 15 MB 以上増え、その後の 5 回でも戻らない所を「段」とし、回と大きさを出す。21 回目以降の段が 1 つなら、段の前と後で切片だけを分け、同じ傾きで当てはめる。段の途中の回は使わない。2 つ以上なら「判定できない」とし、取り直す。待つだけの走りにも同じ式を使う。
- **待つだけの結果の受け渡し**: `*_idle` は、傾き・回数・実行ファイルの更新時刻を書き出す。ほかの走りはそれを読む。無いか、回数か更新時刻が違えば、判定を出さずに理由を出す。
- **子の寿命**: `RealRun` の `safety_exit`（既定 45 秒）と `deadline`（既定 60 秒）を、10 分の上限より長くする。開閉の待ちは、秒数を渡せる `common::wait_new` で 10 秒とする。
- **検体**: 説明書が無ければ、`before_spawn` で短い `readme.txt` を置く。
- **当たりの走り**: 6 回目から最後までで傾きを出し、判定の代わりに「当たりだけ」と出す。
- **出力**: `target\window-reopen\<走りの名>.txt` に、条件・開く前の値・回ごとの値・結果の行を置く。端末にも結果の行を出す。

**開き方と閉じ方**

| 相手 | 開く | 開いた確かめ | 閉じる | 閉じた確かめ |
|---|---|---|---|---|
| areka の説明書 | MCP の `sakurascript` で `\0\![open,readme]\e` | 記録 `reactor_text_window_opened` の 1 件増 | 題で探した窓へ `WM_CLOSE` を送る | 記録 `reactor_text_window_closed` の 1 件増と、窓が無いこと |
| areka の設定の窓 | 同じく `\0\![open,configurationdialog]\e` | 記録 `reactor_settings_window_opened` | 同上 | 記録 `reactor_settings_window_closed` |
| areka のメニュー | キャラクターの上で右クリック | 記録 `reactor_part_opened` と、行を指した後の `menu_thumbnail_shown` | Esc | 記録 `reactor_part_closed` |
| example の窓 | 標準入力へ `open` | 題で探した窓が見える | `WM_CLOSE` | 窓が無い |
| example のメニュー | 標準入力へ `open` | 標準出力の `opened` | 標準入力へ `close` | 標準出力の `closed` |

- MCP の道はソースで確かめた。`sakurascript` は台本を流す役へ渡り、`readme_cue.rs` が 2 つのタグを受け、`main.rs` の結線で `show_readme` と `settings::open_from_script` に届く。くり返しは実機で試していない。
- バージョン情報を開くタグは見つからなかった。説明書と同じ部品 `TextWindow` で作られ、鍵と記述だけが違うので、測りの対象にしない。`research.md` には「測っていない・説明書と同じ部品」と書く。
- **開けないときの代わり**: 当たりの走りで台本の道が動かなければ、文章の窓は `foundation_text` で判定する。設定の窓は、`foundation_reopen` に設定の窓の記述を 1 つ足して測る。`crates/areka/src/reactor/` の筋書きは広げない。
- サムネイルは、右クリックの後にキーで行を選んで出るかを先に試す。出ればマウスを動かすのは最初の 1 回だけになる。出なければマウスで行を指す。

**2.5 の確かめ**: `areka_readme` と `areka_settings` の終わりに、閉じた窓の記録と `reactor_window_minimum_released` の数を比べ、違えば走りを失敗にする。記録の段は `areka_reactor=debug` を含める。

**机**: `*_idle` は、窓を開閉せずメモリの量を観測するだけなので机を取らない。ほかの走りは、1 本ごとに排他テストの机を取って返す。

**帯**: 画面に窓を出す走りは、マウスやキーを送らなくても、すべて `tools/real-run.ps1` で包んで回す。`*_idle` も包む。`areka_idle` は areka を、`upstream_idle` は操作の窓を画面に出し、`foundation_idle` は目に見えない土台の窓（2×2 画素・完全に透明）を出すためである。

**この形にした理由**: 外からのスクリプト（PowerShell）でも書けるが、検体の写し・MCP の接続・窓の列挙・記録の待ちを作り直すことになる。実機の試験なら、足すのは開閉のくり返しと計算だけで済む。

#### window_reopen（example）

- `windows_reactor` だけを使う。`App::run_component` で小さい操作の窓を 1 つ開いたままにし、標準入力の `open` のたびに `context.open_window` で確かめの窓を開く。標準入力が閉じたら終わる。
- 引数は 1 つで、確かめの窓の中身を選ぶ。

| 引数 | 外枠 | 中身 |
|---|---|---|
| `blank` | `window_frame`（`TitleBar` を置く） | なし |
| `text` | 同上 | `TextBlock` 1 つ |
| `text-os-caption` | `window_title` だけ（OS 標準の帯） | `text` と同じ |
| `text-strip` | `window_frame`。開いて 500 ミリ秒後に `TitleBar` を宣言から外し、標準出力へ `stripped` を 1 行出す | `text` と同じ |
| `list` | `window_frame` | `Border` で包んだ `ComboBox` |

- `list` は、マウスが入ったときの処理に、破棄されると標準出力へ `released` を 1 行出す値を持たせる。閉じた数と `released` の数が合えば、処理は解放されている。`Border` そのものは、`upstream_text` と比べてハンドルが増えないことで見る。
- 窓を開く道は areka と少し違う（areka は `ApplicationView::window`）。どちらも上流の `open_component_window` と `close_component_window` を通るので、比べに使える。
- example には areka のマニフェストが埋まらない。窓が出るかは、最初に確かめる。出なければ、走りが areka のマニフェストの写しを `<名>.exe.manifest` として実行ファイルの隣に置く。それでも出なければ、そこで止めて開発者に報告する。

#### foundation_reopen（example）

- `Foundation::start` で土台を起こし、標準入力の `open`・`close` を `show_text_window`・`open`・`close` に渡す。50 ミリ秒ごとに `pump` を呼ぶ。引数は `text` か `menu`。
- 通知領域のアイコンの元は `crates/areka/icon/tray.ico` を使い、書き出す先は `target\window-reopen\` の下にする。
- 終わるときは `Foundation::stop` を呼ぶ。

### 記述の手放し

#### held

| Field | Detail |
|---|---|
| Intent | まだ窓になっていない頼みを控え、閉じた窓の記述を手放してよいかを答える |
| Requirements | 5.1, 5.2, 5.4 |

##### State Management

```rust
/// まだ窓になっていない、文章の窓を出す頼みの控え。
#[derive(Default)]
struct Waiting(BTreeSet<TextWindowId>);

impl Waiting {
    /// 頼みが届いた。`reaches_open` は、開いていて閉じ始めていない窓に届くか。
    fn asked(&mut self, id: TextWindowId, reaches_open: bool);
    /// 窓が開いた。`still_open` は、今も閉じ始めていないか。
    fn opened(&mut self, id: TextWindowId, still_open: bool);
    /// 閉じた知らせを受けた。記述を手放してよければ `true`。
    fn releases(&self, id: TextWindowId, open: bool) -> bool;
}
```

- `asked` は、届かないときだけ控えに入れる。
- `opened` は、まだ開いているときだけ控えから外す。
- `releases` は、控えに無く、同じ鍵の新しい窓も開いていないときだけ `true` を返す。
- 控えは、今の取っ手の控え（`OPEN_HWNDS`）と同じく reactor のスレッドのスレッドローカルに 1 つ置く。`app.rs` と `text.rs` の両方が使うためである。

#### bounds の印

- `Kept` に `closing: bool` を足す。`minimum_proc` は `WM_CLOSE` を受けると、元の処理を呼ぶ前に印を付ける。
- `is_open(hwnd) -> bool` は、控えに在り、印の無い窓だけに `true` を返す。
- `WM_CLOSE` の定数は、今の `bindings.rs` に在る。
- 設定の窓にも印は付くが、使わない。

#### app と text の変更

##### Event Contract

- **`Message::ShowTextWindow`**: 頼みが届くかを `open_hwnd(id)` と `bounds::is_open` の両方で決め、`asked` を呼ぶ。記録の「前へ出した」と「頼んだ」の別も同じ答えで決める。`texts` への入れ方と `show_window` は変えない。
- **`text::Message::Opened`**: 取っ手を控えた後に `opened` を呼ぶ。
- **`TextWindow` の `Drop`**: 取っ手の控えを消した後に、新しい `Message::TextWindowClosed(id)` を `app.rs` へ送る。
- **`Message::TextWindowClosed`**: `releases` が `true` なら `texts` から外し、`reactor_text_window_released` を `debug!` で記録する。同じ巡の描き直しで、上流の 2 つ目の参照も消える。

**Implementation Notes**

- 閉じた知らせを受けた時点で古い部品は捨てられているので、同じ巡で「`show_window` を頼んだ鍵を外す」ことは起きない。起きるとプロセスが止まるので、「順ごとの結果」の並びを `held` の試験で固定する。
- `description_changed`・焦点・拡大率・タブの初期化には触らない。
- `window/mod.rs` には、判断と印をまとめた関数だけを出す。`app.rs` は控えの中身を知らない。

### 条件つきの調べと直し

#### ヒープの記録の手順

- **前提**: 段 4 で持ち主が決まらない増えが残った。
- `areka_readme` を 100 回で走らせ、走りが出すプロセスの番号で仲介役へ頼む。21 回目の後に始め、20 回分ほど取って止める。
- 出力は `target\perf\window-reopen\` の下に置く。仲介役の検査を通る場所である。
- `tools/perf/heap-map.py` を `--run-dir` なしで回し、生き残りの経路・大きさ・数を読む。1 回あたりの個数は、記録の間に閉じた回数で割る。
- 仲介役の始まりと止めは遅れうる。10 分に収まらなければ走りを短くして取り直す。記録を取った走りの増えは、判定に使わない。
- 残る物ごとに、解放する仕組みと使い回す仕組みを、クレートのソースも読んで調べる。説明できた量が増えの半分に届かなければ、開発者の判断を仰ぐ。Section と GPU の物はヒープの外に在るので、届かないことがある。

#### 手当ての調べ

持ち主が上流か WinUI の側のとき、次を `research.md` の表に残す。

| 手当て | 増えが止まるか | 調べ方 |
|---|---|---|
| OS 標準の題名の帯 | `upstream_text_os_caption` の値 | 測った値と、`upstream_text` と並べた画像 |
| 窓を閉じずに隠して使い回す | 作り直しが無くなる見込み | 上流の公開の口・知らせ・焦点への影響をソースで読む |
| 閉じる前にタイトルバーを宣言から外す | 分からない | `window_reopen` に引数を 1 つ足し、当たりの走りで見る |
| 上流の直しを待つ | 版による | 報告の状態と、使った版を記録する |

画像は、2 つの走りの 1 回目に開いた窓を走りが写す（`Records::shot`）。

#### areka の側の直し

持ち主が areka の側と決まったときだけ行う。直す所は、残る物の経路が指す 1 か所に絞る。窓を出さない試験を足し、直す前と同じ 100 回の走りで 0.2 MB 以下を確かめる。待つだけの走りも、直した後のビルドで取り直す。

## Error Handling

| 起きること | 扱い |
|---|---|
| 窓が 10 秒以内に開かない・閉じない | 走りを失敗にし、回と理由を書く。そこまでの値は残すが、判定は出さない |
| 走りの途中で子が終わる | 同上 |
| 時間の上限を過ぎる | 同上。間隔を詰めず、原因を見てから取り直す |
| 台本を受け付けない（起動の途中など） | 起動のトークが終わるまで待ってから始める。始めた後に断られたら失敗にする |
| `Drop` からの知らせを送れない | areka の終わりなので `debug!` だけを残す |
| ウィンドウプロシージャの差し替えに失敗する | 今ある警告を残し、記述は手放さない |

**記録**: 手放したときに `reactor_text_window_released`（`debug!`）を 1 行足す。今ある記録の名前と欄は変えない。

## Testing Strategy

### 窓を出さない試験（毎回回る）

- `held_tests.rs`: 「順ごとの結果」の 7 つの順を、呼び出しの並びと `releases` の答えで固定する（5.1・5.2・5.4）。
- `held_tests.rs`: 1 つの鍵の控えが、ほかの鍵の答えを変えないこと（5.5）。
- `held_tests.rs`: 新しい窓が開いた後に古い窓の知らせが届いても、手放さないこと（5.4）。
- `bounds_tests.rs`: `WM_CLOSE` を渡した窓が、元の処理が呼ばれる時点で「開いていない」と答えること。渡していない窓と、控えの無い窓の答え（5.2）。
- `app_tests.rs`: 閉じた知らせで、その鍵の記述だけが無くなり、ほかの鍵の記述は残ること（5.1・5.5）。
- `window_reopen_real_run/growth_tests.rs`: 傾きの計算（作った数の列。段なし・段 1 つ・段 2 つ・20 回ごとに 10〜20 MB 戻る列）と、待つだけの結果が無い・合わないときに判定を出さないこと（1.3・1.5）。

### 実機の試験（机を持って回す）

- `close_races`（`window_reopen_real_run.rs`）: 説明書の窓へ `WM_CLOSE` を送り、前後に少しずつずらして説明書を頼む。30 回くり返す（5.2・5.4）。
  - 記録 `reactor_text_window_requested` が、`WM_CLOSE` を送った後で、同じ回の `reactor_text_window_closed` より前に在れば「閉じている途中に当たった」と数え、回数を出す。0 回なら `research.md` に「実機では当たらなかった」と書き、5.2 の根拠は `held_tests.rs` と `bounds_tests.rs` とする。
  - 「頼んだ」記録の後には、必ず「開いた」記録が在る。
  - 開いた窓の `body_bytes` は 0 にならない。
  - 最後に閉じて 3 秒後に、手放した記録が在る（5.1）。
  - 別に開いた設定の窓の位置と取っ手は変わらない（5.5）。
- `close_ways`: 「×」・Alt+F4・タスクバーの「閉じる」・Esc で 1 回ずつ閉じ、手放した記録が在ることを見る。前の 3 つは、`bounds.rs` の `WM_CLOSE` の印が閉じた知らせより先に付くことを、一時の記録で確かめる。一時の記録は残さない。
- `reopen_fresh`: 巻き・タブ・拡大率を変えて説明書を閉じ、開き直した窓が初めの見え方に戻り、クリックなしで本文がキーを受けることを見る（7.1）。
- 今ある実機の試験のうち、`reactor_real_run` の `info`・`readme`・`settings` の試験と、`readme_markdown_real_run` に合格する（7.1〜7.5）。

### 測り

- 「走りの一覧」の走り。判定の走りは 1 条件 1 本とする。

## 結果の残し方

`research.md` に次の 2 つの表を置く。

1. 走りごと: 走りの名・条件・コミット・回数・開く前の値・最後の値・1 回あたりの増え・ハンドルの増え。
2. 窓の種類ごと（説明書・バージョン情報・設定・メニューのサムネイルあり・なし）: 増えの有無・持ち主・直したかどうか。0 と「測っていない」も書く。

`tech.md` の「版を上げるときに通す確かめ」には、手放しが頼る上流の動き（鍵を外すと待っている頼みも消えること、閉じている途中の頼みは閉じた後に開くこと）を足す。上流か WinUI の側の増えが残るときは、`upstream_idle`・`upstream_text`・`upstream_text_os_caption` の測り直しも足す。
