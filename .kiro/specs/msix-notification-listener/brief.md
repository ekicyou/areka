# Brief: msix-notification-listener

> 起票: 2026-12-16。MSIX 版とストア公開の 4 本の 2 本目。区分 A・版 v0.4.2。始めるのはタグ `v0.4.1` の後。

## Problem
Windows のトースト通知（メールやチャットの知らせ）にゴーストが反応できない。OS の `UserNotificationListener` で通知を読めるが、届いたときに知らせる `NotificationChanged` は package identity が無いと購読の時点で 0x80070490 で失敗する。MSIX 版をストアで配る目的はこの identity を得ることにある。

## Current State
- 通知を拾うコードは無い（`UserNotificationListener`・`NotificationChanged`・ポーリングのどれも無い）。新しい機能。
- identity の判定は `msix-app-identity` が作る。
- `userNotificationListener` は一般の capability（`uap3`）で、ストアへの届け出は要らない。宣言は `msix-package-build` のマニフェストが持つ。
- `RequestAccessAsync` は UI スレッドから呼ぶ決まりで、利用者に同意を求める。拒まれると、以後は Windows の設定からしか許せない。許可は利用者がいつでも取り消せ、取り消されると API は黙って空を返す＝読む前に `GetAccessStatus` を見る。
- `NotificationChanged` が包まれた full-trust の Win32（Rust）で本当に発火するかは、公式の記載が見つからない（WPF で購読が 0x80070490 で失敗した報告がある）。最初のタスクで実機で確かめる。

## Desired Outcome
- identity があるときは `NotificationChanged` で、無いときは `GetNotificationsAsync` のポーリングで、新しく届いた通知を拾う。購読が失敗したときもポーリングへ落ちる（落ちたことは記録に出る）。
- 拾った通知は、areka 独自の SHIORI イベントでゴーストへ渡す（Reference に送り元のアプリ名・題・本文）。イベントの名前は要件の段で ukadoc に同じ働きの正典が無いことを確かめてから決める（案 `OnOSNotification`）。
- areka は通知の中身を保存しない・外へ送らない・ログに本文を書かない。
- 同意の求め・拒まれたとき・取り消されたときの動きが決まっていて、どれも黙って失敗しない。

## Approach
OS の口（WinRT の `Windows.UI.Notifications.Management.UserNotificationListener`）を包む小さな層を作り、届いた通知を「新しく来た ID の並び」に直してから SHIORI のイベントへ渡す。拾い方（イベントかポーリングか）は identity の判定と購読の成否で選び、上の層は拾い方を知らない。

決めたこと:
- **ゴーストへ渡すだけで、保存も外部への送信もしない**。これがプライバシーポリシー（`msix-store-release`）の書き方の元になる。
- **zip 版もポーリングで同じイベントを出す**。

## Scope
- **In**: 許可の確かめと同意の求め（いつ求めるか・拒まれたら何もしない）・イベントでの購読・ポーリング（間隔・重複を出さない・areka 自身の通知を除くかどうか）・購読の失敗からポーリングへの切り替え・SHIORI のイベントの名前と Reference の並び・本文を記録に出さない決まり・止めるときの購読の解除・決定論テスト（OS の口を差し替えて）・実機の確かめ（MSIX 版と zip 版の両方）・`doc/` のイベントの説明。
- **Out**: 通知を消す・既読にする・areka から通知を出す・バックグラウンドタスク（`UserNotificationChangedTrigger`）・通知を受けるかどうかの設定画面の項目（`reactor-settings-window` の後で足せる）・MSIX のマニフェスト。

## Boundary Candidates
- OS の口の包み（許可・取得・購読）。
- 「新しく来た通知」を決める純粋な部分（前回の ID の集合と今回の並び → 新しいもの）。
- 拾い方の選択（イベント／ポーリング／失敗時の切り替え）。
- SHIORI のイベントへの写し。

## Out of Boundary
- identity の判定（`msix-app-identity`）。
- capability の宣言（`msix-package-build`）。
- プライバシーポリシーの文（`msix-store-release`）。

## Upstream / Downstream
- **Upstream**: `msix-app-identity`（identity の判定）。実機での MSIX 版の確かめは `msix-package-build` の手元のスクリプトがあると楽（無ければ loose file の登録で確かめる）。
- **Downstream**: `msix-store-release`（掲載情報・プライバシーポリシー・認定の注意書きの「動作確認の手順」はこの spec の動きを書く）。

## Existing Spec Touchpoints
- **Extends**: なし（新しい機能）。
- **Adjacent**: SHIORI のイベントを出す層（`areka-session`）・`reactor-settings-window`（受けるかどうかの項目を後で足す先）。

## Constraints
- 同意の求めは UI スレッドから。areka の UI スレッドを長く止めない。
- 通知の本文は記録（ログ・panic の知らせ・MCP の `get_log`）に出さない。
- ポーリングの負荷は待機の CPU を目に見えて上げない（間隔は要件の段で決める）。
- 要件の段の議題の候補: 同意をいつ求めるか（初回の起動か、ゴーストがイベントを受けると宣言したときか、メニューか）・ポーリングの間隔・本文まで渡すか（題だけ・設定で選ぶ案もある）・areka 自身や特定のアプリの通知を除くか。

## `settings-screen-map` の決まり（申し送り）

- 設定画面の地図は `doc/settings-map.md`。この spec の設定画面の項目は今は 0 件（地図の 7.4 ⑷）。
- 通知を読む同意は Windows の許可で決まる。同意の入口（メニューに置くか）は、この spec の要件の議題。
- 通知を受けるかの値を足すときは、地図の 5 節の手順 4 で「通信とプライバシー」の P の行として足し、地図の 4 節・7.2 節にも行を足す。

## 申し送り（`msix-app-identity` より・2026-12-24）

- MSIX 版かどうかは `areka_session::package::is_msix()` で見分ける。別のアプリの identity を持つ起動は zip 版の扱いにし、ポーリングで拾う。
- 出どころ: `completed/msix-app-identity/design.md`「申し送り」。

## 2026-12-28 棚卸67の再測定（main 13ced3d8c）

- 前提の変化: `msix-single-application` が着地し、待つ物は無くなった。`areka.exe` は `--mcp-bridge` を付けると中継としても動く。`main.rs` の先頭で中継へ分かれるので、通知の系の登録は分かれ道より後ろ（`package::run()` と、`main` の中の `install` の並びの後）に足す。中継は同じ package identity を持つが、通知を拾わない。
- 前提の変化: 下書きの試しで、`userNotificationListener` への警告は出なかった。マニフェストの雛形は宣言済みなので、`dist/msix/` には触らない。MSIX 版の実機の確かめは `tools/package.ps1 -Msix` と `tools/msix-local.ps1` でできる。MSIX 版かは `areka_session::package::is_msix()` で見る。
- 依存は足すことになる見込み: 通知の口の束縛は `windows-future`（`IAsyncOperation`）と `windows-collections`（`IVectorView`）の型を使う。届いた時刻を読むなら `windows-time` も要る。3 つとも `Cargo.lock` に 0.101.0 で在るが、`crates/areka/Cargo.toml` には無く、`windows-future` と `windows-time` は根の `Cargo.toml` にも無い。`Cargo.lock` の `areka` の欄が変わるので、`Cargo.lock` の席を使う。
- 触るファイル（見込み）: 通知を拾う新しいモジュールとテスト（`crates/areka/src/` の下）・`crates/areka/src/main.rs`（748。`mod` の行と系の登録）・`crates/areka/Cargo.toml`・根の `Cargo.toml`・`Cargo.lock`・`crates/areka-kanade/src/schedule/events_allowed.rs`（198。末尾に足す）と、名前の一覧を写した `events_tests.rs`・`crates/tool-bindings/src/areka.txt`（113）と生成物 `crates/areka/src/bindings.rs`（799）・`doc/compat-architecture.md`・`book/src/authors.md`。
- UI のスレッドを起こす口を使うなら、`crates/areka/src/tick_gate_config_producers_tests.rs` の表（今 65 件）にも行を足す。
- kanade の `msg.rs`・`actor.rs` には触らない。イベントは今ある `KanadeMsg::RaiseEvent` で送る（手本は `crates/areka/src/key_press/mod.rs`）。`mcp-shiori-query` が足した口は使わない。
- `composite-shell` と重なるのは `doc/compat-architecture.md` だけ。取り込む口は無い。
- `msix-store-release` と分け合うファイルは無い見込み。並べて走れるが、着地はこの spec が先。設計で決まった同意の求め方・イベント・本文の扱いを、向こうのセッションへ知らせる。
- 同じウェーブに置かない相手: `minute-hour-events`・`dressup-change-events`（`events_allowed.rs`）・`double-boot-guard`（`main.rs`）・ほかに依存を足す spec。同意の入口をメニューに置くなら、`popup-menu-shell-look` とも `menu/` で重なる。
- 規模: 12〜18 タスク。優先度の区分: A。要件定義のモデル: Opus。クラウド: 文書だけなら可。分割はしない。
- 古くなった記述: 「Upstream」の「無ければ loose file の登録で確かめる」は要らなくなった。

## C53 の進め方（2026-12-28 開発者の指示）

- **`composite-shell` の着地は待たない**。タスク分解が承認されたら、そのまま `/kiro-impl` に入ってよい。ソースコードの重なりは無い。`doc/compat-architecture.md` だけが重なるので、競合したら両方の行を残す。
- 着地の前に `main` を取り込む。
- `dist/README.txt` と `book/src/install.md` は `msix-store-release` が書く。この spec は触らない。

## 要件の討議での変更（2026-12-28）

- kanade の `actor.rs` に触らない約束は、SHIORI へ送る中身の記録（`shiori_request`）の 1 行に限って解く。行数は増やさない。`msg.rs` には触らないまま。
- 同意の入口をメニューに置くので、`crates/areka/src/menu/` と `book/src/usage-menu.md` も触るファイルに入る。
- 実機の試しは設計の前に行った（`research.md` の 12 章）。どちらの版でも Windows の同意の窓は出ず、最初から許可済みだった。「受け取るか」の選択を areka が保存するので、`doc/settings-map.md` も触るファイルに入る。
