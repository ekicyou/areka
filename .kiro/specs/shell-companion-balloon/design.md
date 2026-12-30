# Design Document: shell-companion-balloon

> 2026-12-23。コードは `main` `e501787` の上のブランチで読んだ。文書だけのウェーブの設計で、組み立て・テスト・SSP での測定は 1 つもしていない。行番号は実装を始めるときにずれている前提で、関数の名前で探す。パスの `session`・`runtime`・`ghost`・`sylphya` は `crates/areka-session/src`・`crates/areka-runtime/src`・`crates/areka-ghost/src`・`crates/areka-sylphya/src` を指す。

> 2026-12-23 に範囲を足した。推奨の警告（要件 9）と設定のリセット（要件 11）で、設計は「追加の範囲」の節にまとめた。バルーンの削除（要件 10・欠番）は、同じ日の開発者の決めで spec `balloon-delete` に分けた。

## Overview

**Purpose**: シェルに添えたバルーン、または `descript.txt` に書いたバルーンを、そのシェルに着替えたときと、初めて起こすゴーストで使えるようにする。利用者が自分で選んだバルーンは、ゴーストとシェルの組ごとに覚える。

加えて、推奨から外れたバルーンを選ぶときの警告と、1 体のゴーストの設定のリセットを作る。

**Users**: シェルにバルーンを添えて配る作者と、着替える利用者が使う。

**Impact**: 今の着替えはバルーンに触れない。この設計では、着替えの入口でバルーンを決め、違うものに決まれば、同じ台詞の切れ目でシェルに続けて替える。起動の鎖には 3 段（シェルの履歴・推奨・シェルの標準）が増える。前回のバルーンを覚えているゴーストの起動は変わらない。

### Goals
- 着替えと起動が、名前で指す段の 1 つの一覧を共用する。順が 2 か所に書かれることがない。
- `OnBalloonChange` と `OnShellChanged` を、両方の後始末が済んだ後に送る。
- `frame/switch.rs`（937 行）を分け、1,000 行の上限の内に収める。

### Non-Goals
- バルーンの削除と、指定されたバルーンを消すときの警告（spec `balloon-delete`）。ゴーストとシェルの削除。
- areka 全体の設定のリセット、SHIORI の保存したファイルの消去。
- シェルのフォルダの中の `balloon/`、1 つの台本に 2 つの切り替えを並べたときの扱い、書庫の読み方と入れ先。

## Boundary Commitments

### This Spec Owns
- シェルの標準バルーンと推奨バルーンの読み手。
- 名前で指す段の並びと、段ごとの「見つからない」警告。
- シェルの履歴（鍵 `areka.last.shellballoon(…)`・書く時・読む時）と、履歴のためのシェルの見分け方。
- 着替えでバルーンを決める所と、シェルの段に続けてバルーンの段を進める相。
- 操作の前に「はい／いいえ」を尋ねる机 `AskDesk`（同時に 1 つ）。
- 推奨から外れるかの判定、記憶の鍵を「リセットで消す／残す」に分ける表。

### Out of Boundary
- バルーンの一覧と隠れ方（`balloons_for`）、シェルの探し方（`find_shell`）、フリーシェルの識別子の決め方（`shell_id`）。どれも今のまま使う。
- 名前と UUID の照合の中身（`ghost-uuid`）、master フォルダの選び方（`master-folder-resolve`）。
- seriko のアクター・表示の橋渡し・kanade。変えない。
- 台本の影響の段（`script-impact-tiers`）と同意の窓（`script-consent-window`）。`AskDesk` を同意の窓に使うかは、`script-consent-window` が決める。
- バルーンを消す手順と、消している間の守り（`balloon-delete`）。この spec は、削除があることを前提にしない。
- 設定の窓とその部品（`reactor-compact-settings`・`areka-reactor`）。変えない。
- 起動の最後の手段（`LastResort`）に入る条件と、そのときに記憶を書かない決まり。

### Allowed Dependencies
- 依存の向きは今のまま: `areka-sylphya` → `areka-ghost` → `areka-runtime` → `areka-session` → `areka`（右が左を使う）。外部の依存は増やさず、束縛の指示書も変えない。
- `session` の中では `boot_resolve` → `balloon_choice` → `boot_config`・`shell_balloon_switch`（右が左を使う）。`boot_resolve` は `balloon_choice` を引かない。
- `runtime` は段の名前（`BalloonRoute`）を知らない。受け取るのは替える先のバルーンだけ。
- バルーンを名前で引くのは `find_balloon_by_name`、フォルダ名で引くのは `find_balloon` だけ。別の照合を書かない。

### Revalidation Triggers
- 名前で指す段の並びか、`BalloonRoute` の腕を変えたとき。
- 履歴の鍵の作り方（`shell_key`）を変えたとき。公開した後に変えると、利用者の履歴が引けなくなる。
- `SwitchChain` の段と、イベントを送る時を変えたとき: `currentghost-property-others`・`balloon-directional-offset-keys` を見直す。
- `PersistKey` に腕を足したとき: `reset_class` の `match` が網羅でないとビルドが止まるので、足した側が「消す／残す」を決める。
- `AskDesk`・`tell_not_done`・推奨とシェルの読み手・`request_ghost_reset`・鎖の引数 `running` の形を変えたとき: `balloon-delete` を見直す。
- `balloons_for` が空になる条件を変えたとき: 起動の最後の手段（完了 `ghost-switch-balloon-fallback`）を見直す。

## Architecture

### Existing Architecture Analysis
- 起動・ゴーストの切り替え・2 体目からの呼び出し・並びの復元・`\![reload,ghost]` は、どれも `resolve_balloon_or_last_resort` → `resolve_balloon_for_ghost` → `resolve_balloon` を通る。
- 着替えは `request_skin_switch_with`（入口・UI のスレッド）→ 台詞の切れ目の待ち → 背景の資産づくり → seriko への依頼 → 返信がそろったら後始末、の順に進む。進行中の印は席に 1 つ。読み直しは入口を通らず `accept_skin` を直に呼ぶ。
- `PersistKey` は `Copy` の列挙で、`areka.window.scope(*)` のように選択子つきの形を持てる。鍵の表 `KEY_TABLE` は `(*)` の 1 行で、中の値が違う全部の鍵を受ける。
- バルーンだけの置き換えが失敗するのは、表示の対象が登録されていないときだけである（`presenter/replace.rs` の `apply_replace`）。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    Keys[catalog shell and recommended keys] --> Wishes[balloon_choice BalloonWishes]
    ShellKey[shell_id shell_key] --> Memory[persist ShellBalloon]
    Memory --> Wishes
    Wishes --> Steps[boot_resolve pick_named]
    Steps --> Boot[boot_config boot chain]
    Steps --> Dress[balloon_choice decide_dress_up]
    Dress --> Entry[shell_balloon_switch entry]
    Entry --> Build[switch_assets build]
    Build --> Phase[frame switch]
    Phase --> Chain[frame switch_chain]
    Phase --> Finish[frame switch_finish]
    Chain --> Finish
    Finish --> LastSkin[runtime last_skin]
    LastSkin --> Memory
```

**形**: 決め方は新しいファイル 1 つに集める。後始末は今の関数を分けて共用し、写しを作らない。

### 設計の判断

| # | 判断 | 理由と採らなかった案 |
|---|---|---|
| D1 | 履歴はゴーストの記憶に置く（要件 3.9） | 要件の話し合いで決定済み |
| D2 | シェルごとに 1 つの鍵 `areka.last.shellballoon(s<16 桁の 16 進>)` を持つ | 並びを 1 つの値に入れる案は「読む → 直す → 書く」になる。書きは番人への投函で、済むのを待たないので、続けて 2 回選ぶと前の 1 件を失いうる。鍵を分ければ読まずに書ける |
| D3 | 鍵の中身は、段と名前から作る 64 ビットの値にする | `PersistKey` は `Copy` で文字列を持てない。フォルダ名を字のまま入れると、`(`・`)` を含む名前を鍵として読めないことがある。字のまま見分けられない代わりに、書いたときの記録にシェルのフォルダを載せる |
| D4 | 履歴と前回のバルーンを 1 回の投函で書く | 片方だけが残らない。書けないときの扱いも前回のバルーンと同じになる（要件 3.11） |
| D5 | 着替えのバルーンは入口（UI のスレッド）で決める | 背景で決めると、`runtime` から `session` の鎖を呼べない。待ちの間は別の切り替えが断られるので、決めたものが古くならない |
| D6 | シェルの段が済んだら、切れ目を待ち直さずにバルーンの段を頼む | 1 つの荷物で同時に替えるには、seriko のアクターと橋渡しを変える必要がある。数フレームの間、新しいシェルと古いバルーンが並ぶ。長さは測っていない |
| D7 | スコープを足す後始末 `settle_after_switch` は、最後に 1 回だけ呼ぶ | シェルの段で呼ぶと、古いバルーンで組み立てが始まる |
| D8 | 起動のシェルは「記録しない問い」で先に決める | 結果を運ぶ案は 3 つの入口の引数が変わり、`master-folder-resolve` と同じ所を触る。問いは記憶を書かず乱数も使わないので、2 回聞いても同じ答えになる |
| D9 | 最後の手段で既定のゴーストを解くときも、そのゴーストのシェルの指定を見る | 同じ鎖を使うため。入る条件と記憶を書かないことは変わらない（要件 4.6） |
| D10 | 利用者の選択かどうかは型 `SkinMemory` の腕で渡す | 真偽の引数だと、呼び手を読んでも意味が分からない |
| D11 | 消えたシェルの行は消さない | 入れ直したシェルで履歴を使うため（要件 3.10）。1 行は 100 バイトに満たず、読むのは鍵の合う 1 行だけ |

追加の範囲の判断（D12〜D17）は「追加の範囲」の節にある。

### Technology Stack

| Layer | Choice | Role | Notes |
|---|---|---|---|
| 言語 | Rust 2024 | 全部 | 依存の追加なし |
| 記憶 | `areka-sylphya`（SQLite） | 履歴の鍵 1 種 | 表の形は変えない |
| 尋ねる画面 | 今の `alert.rs`（`TaskDialogIndirect`） | 推奨・リセット | 警告のアイコンと「いいえ」を既定にした種類を足す |

## File Structure Plan

### 新しいファイル

```
crates/areka-session/src/balloon_choice.rs            # 指定を集める BalloonWishes・着替えの決め・履歴の読み
crates/areka-session/src/balloon_choice_tests.rs      # 段の優先と外れ・着替えの「決まらない」・記録
crates/areka-session/src/boot_config_shell_balloon_tests.rs            # 起動の鎖と、実際に立つシェル
crates/areka-session/src/shell_balloon_switch_dress_up_tests.rs        # 入口: 決めたバルーンが依頼に載るか
crates/areka-session/src/shell_balloon_switch_session_dress_up_tests.rs # 実 GPU の足場で着替えを通す
crates/areka-runtime/src/frame/switch_finish.rs       # 後始末（switch.rs から移す）
crates/areka-runtime/src/frame/switch_chain.rs        # シェルの段の後: バルーンの段の開始と締めくくり
crates/areka-ghost/src/catalog_shell_balloon_tests.rs # シェルと推奨の読み手
crates/areka/src/runtime_tests/frame/switch_dress_up_tests.rs  # 2 段の進み方（偽の返信・GPU なし）
crates/areka/src/session_tests/dress_up_memory_tests.rs        # 履歴・前回のバルーン・着替えの後の再起動
crates/areka-session/src/ask_desk.rs                  # ここから追加の範囲。尋ねる机（同時に 1 つ・答えは UI のスレッドで受ける）
crates/areka-session/src/ask_desk_tests.rs
crates/areka-session/src/recommend.rs                 # 推奨から外れるかの判定・警告の文・前の答えの控え
crates/areka-session/src/recommend_tests.rs
crates/areka-session/src/shell_balloon_switch_recommend_tests.rs  # 入口: 尋ねる・やり直す・捨てる
crates/areka-session/src/ghost_reset.rs               # 消す鍵と残す鍵の表・消す手順・始める口
crates/areka-session/src/ghost_reset_tests.rs
crates/areka/src/session_tests/ghost_reset_boot_tests.rs  # リセットの後の起動が、記憶の無い起動と同じか
crates/areka/src/menu/reset_ghost_frame.rs            # 「このゴーストの設定を初めに戻す…」の葉
crates/areka/src/menu/reset_ghost_frame_tests.rs
```

### 変えるファイル（コード）

| ファイル（今の行数） | 変えること |
|---|---|
| `sylphya/persist/mod.rs`（395） | `PersistKey::ShellBalloon { shell: u64 }` と正規名の行き来 |
| `sylphya/keytable.rs`・`keytable_tests.rs` | `file("areka.last.shellballoon(*)")` の 1 行と網羅のテスト |
| `ghost/catalog.rs`（639） | `shell_standard_balloon_keys`・`recommended_balloon_keys` |
| `ghost/shell_id.rs`（143）・`shell_id_tests.rs` | `shell_key` |
| `session/boot_resolve.rs`（729） | `BalloonRoute` の 4 つの腕、`NamedChoice`・`pick_named`、`resolve_balloon` の段 3・4 の置き換え、`choose_boot_shell`・`boot_shell_dir`、`read_shell_balloon`。`BalloonRoute` の型は `areka-interface/src/seat_current.rs`。今の段 3・4 の繰り返しが消えるので、増える分は 100 行以内 |
| `session/boot_config.rs`（811） | `resolve_balloon_for_ghost`・`resolve_balloon_or_last_resort` に引き継ぐシェルを足し、指定の集めを `BalloonWishes` に替える |
| `session/ghost_session.rs`（763） | `prepare_with_shell` の「使っていたシェルが在るか」を `running_shell_dir_if_usable` に替える |
| `session/ghost_switch_boot.rs`・`ghost_seat_extra.rs` | `boot_into` は引き継ぐシェルを渡し、2 体目は無しを渡す |
| `session/shell_balloon_switch.rs`（483） | 入口で着替えのバルーンを決め、`accept_skin_with` へ渡す。終了の片付けの記録に段を足す（席を畳むときの `switch_seat.rs` の記録も同じ語にそろえる） |
| `runtime/last_skin.rs` | `record_chosen_balloon`（`frame` の `record_memory` が呼ぶ） |
| `session/alert.rs` | `remembered_text` に `ShellBalloon` →「シェルごとのバルーン」 |
| `session/lib.rs` | `balloon_choice` の宣言 |
| `runtime/skin_switch.rs` | `SwitchChain`・`ShellDone`・`SkinMemory`、`SkinSwitchInFlight::chain`、`SwapFinish::Shell::next_balloon` |
| `runtime/switch_assets.rs`（354） | `SwitchBuildRequest::Shell::next_balloon`・`SwapBuilt::Shell::next_balloon`・`BalloonSwap` |
| `runtime/frame.rs`・`frame/switch.rs`（937 → およそ 700） | 後始末を移し、送る部分を `send_swap` に分け、シェルの段の後を `switch_chain` へ渡す |
| `areka/src/runtime_tests/frame/switch.rs` | テストの宣言 1 つ |

追加の範囲で変えるファイル:

| ファイル（今の行数） | 変えること |
|---|---|
| `ghost/catalog.rs` | バルーンの `recommended_ghost_keys`。`ghost_at` を crate の外から呼べるようにする |
| `session/alert.rs`（546） | `Dialog::Caution`（警告のアイコン・はい／いいえ・`nDefaultButton` は `IDNO`）と `ask_caution`、行えなかった知らせ `tell_not_done` |
| `session/shell_balloon_switch.rs` | 入口に推奨の判定、`SkinVerdict::Asking`、「はい」の後の入り直し |
| `session/reload.rs`（847） | `ReloadInFlight::reset` と、起動の由来・シェルの引き継ぎ・面の控えの 3 か所の分かれ目。`start_switch`・`own_switch` を crate の中へ開く。`ReloadInFlight` の型は `areka-interface/src/reload_in_flight.rs`。25 行以内。始める口は `ghost_reset.rs` に置く |
| `session/ghost_switch_boot.rs`（469） | 窓を閉じた直後に `ghost_reset::erase_if_requested` を呼ぶ 1 行 |
| `runtime/skin_switch.rs` | `SkinVerdict::Asking` |
| `areka/src/body_register.rs` | 窓口の登録 |
| `areka/src/menu/{mod,captions,icons,layout}.rs` | 枠 1 つ（`ResetGhost`）。「設定・情報」のまとまりに置く |

`SkinSwitchInFlight`・`SwapFinish::Shell`・`SwitchBuildRequest::Shell`・`BalloonInputs` を欄ごとに組むテストは、欄を足すだけの直しになる。`next_default_basis` を引くテスト 2 つ（`frame_switch_basis_tests.rs`・`frame_display_scaling_boot_test_support.rs`）は `use` の行を替える。引数 `running` を足すので、`boot_config_balloon_tests.rs`・`boot_config_roots_tests.rs`・`boot_config_last_resort_tests.rs`・`ghost_switch_balloon_tests.rs`・`crates/areka/src/session_tests/boot_config_input_tests.rs` の呼び出しも直す。満杯に近い `switch_finish_tests.rs`（956）・`switch_tests.rs`（934）には足さない。

### 変えるファイル（文書）
「文書と台帳」の節の表にまとめる。

## System Flows

### バルーンを決める順

| 順 | 段 | 突き合わせ | 起動・ゴーストの切り替え | 着替え |
|---|---|---|---|---|
| 1 | 起動の引数 | — | 使う（引数で渡した起動だけ） | 使わない |
| 2 | 前回のバルーン | フォルダ名 | 使う | 使わない |
| 3 | シェルの履歴 | フォルダ名 | 使う | 使う |
| 4 | 推奨の `recommended.balloon.path` → `recommended.balloon` | フォルダ名 → 名前 | 使う | 使う |
| 5 | シェルの `default.balloon.path` → `balloon` → 同梱 | フォルダ名 → 名前 → フォルダ名 | 使う | 使う |
| 6 | ゴーストの `default.balloon.path` → `balloon` → 同梱 | 同上 | 使う | 使う |
| 7 | 唯一 → 既定 → 無作為 | — | 使う | 使わない（使用中のまま） |

3〜6 は 1 つの関数 `BalloonWishes::steps` が並べる。「名前」は `find_balloon_by_name`（`name` → フォルダ名。`ghost-uuid` の後は UUID も）である。候補はどの段も `balloons_for` の一覧（エイリアス → ゴーストの中 → 根）で、フリーシェルの指定にも同じ一覧を使う。

### 着替えの流れ

```mermaid
sequenceDiagram
    participant Entry as Entry
    participant Kanade as Kanade
    participant Build as Build worker
    participant Phase as Switch phase
    participant Seriko as Seriko
    Entry->>Entry: decide balloon and log once
    Entry->>Kanade: await talk gap
    Entry->>Build: shell and next balloon
    Build-->>Phase: shell assets and balloon result
    Kanade-->>Phase: gap reached
    Phase->>Seriko: replace shell
    Seriko-->>Phase: replies
    Phase->>Phase: finish shell and remember shell
    Phase->>Seriko: replace balloon in same frame
    Seriko-->>Phase: replies
    Phase->>Phase: finish balloon and settle once
    Phase->>Kanade: OnBalloonChange then OnShellChanged
```

### 2 段の状態

```mermaid
stateDiagram-v2
    [*] --> Waiting
    Waiting --> Dropped: cancel or shell build failure
    Waiting --> ShellCommitted: gap and assets
    ShellCommitted --> Failed: shell reply failure
    ShellCommitted --> Closing: no balloon or balloon not sendable
    ShellCommitted --> BalloonCommitted: balloon sent
    BalloonCommitted --> Closing: replies done or failed
    BalloonCommitted --> Dropped: wiring replaced
    Closing --> [*]
    Failed --> [*]
    Dropped --> [*]
```

`Closing` は 1 つの関数 `close_dress_up` で、次の順に行う。①`settle_after_switch(Some(&declared))` を 1 回。②バルーンの段が済んでいれば `OnBalloonChange`。③`OnShellChanged`。④`skin_switch_done` を 1 件。

| 起きたこと | シェル | バルーン | 記憶 | イベント |
|---|---|---|---|---|
| 両方済んだ | 新 | 新 | 前回のシェル・前回のバルーン | `OnBalloonChange` → `OnShellChanged` |
| 決まったバルーンが使用中と同じ・決まらない | 新 | 今のまま（作り直さない） | 前回のシェル | `OnShellChanged` |
| バルーンの資産を作れない・頼めない・返信の失敗 | 新 | 今のまま | 前回のシェル | `OnShellChanged`（`error!` 1 件） |
| シェルの資産を作れない・返信の失敗 | 今と同じ失敗 | 触らない | 書かない | なし |
| `OnShellChanging` の台詞の中断 | 旧 | 旧 | 書かない | なし |
| シェルの段の後にゴーストの切り替えが始まった | 新 | 今のまま | 前回のシェル | `OnShellChanged` を送る（kanade が捨てうる。今と同じ） |
| シェルの段の後に席の結線が別のゴーストのものに替わった | — | — | 前回のシェル | なし（`skin_switch_dropped`・`reason=wiring_replaced`） |
| シェルの段の後に終了が始まった | 新 | 今のまま | 前回のシェル | なし（`skin_switch_dropped`・`reason=exit`） |

バルーンの置き換えが失敗するのは、表示の対象が登録されていないときだけである。スコープの片方だけが替わるのを防ぐため、`begin_balloon_stage` は頼む前に、荷物の全部のスコープで `presenter.target_visible(balloon_target(scope))` が `Some` かを確かめる。1 つでも `None` なら何も頼まず、`error!` を 1 件残して `balloon=failed` で締めくくる。対象を外す `remove_scope` も UI のスレッドで動くので、確かめてから置き換えるまでに外れる道は見つかっていない。seriko のスレッドが途中で倒れたときは表示の全体が止まるので、この扱いの外とする。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|---|---|---|---|---|
| 1.1 | 3 つの指定の順 | BalloonWishes | `steps` | 決める順 |
| 1.2 | ゴーストと同じ読み方 | BalloonKeyReaders・NamedSteps | `shell_standard_balloon_keys`・`companion_balloon`・`find_balloon*` | 決める順 |
| 1.3 | 探す場所と優先 | NamedSteps | `balloons_for` の一覧 | 決める順 |
| 1.4 | フリーシェルの指定 | BalloonKeyReaders | シェルのフォルダだけを受ける | — |
| 1.5 | 入れ直し不要 | BalloonKeyReaders | 使うときに読む | — |
| 1.6 | UUID | NamedSteps | `find_balloon_by_name` | 決める順 |
| 1.7 | 無い・読めない | BalloonKeyReaders | 今の `read_descript`・`install_text` | — |
| 2.1 | 着替えの順 | DressUpDecision | `decide_dress_up` | 決める順 |
| 2.2 | 違えば替える | DressUpDecision・SwitchEntry | `replaces` | 着替えの流れ |
| 2.3 | 同じなら作り直さない | SwitchEntry | `next_balloon: None` | 2 段の状態 |
| 2.4 | 決まらなければ変えない | DressUpDecision | 戻り値 `None` | 2 段の状態 |
| 2.5 | 特別に戻さない | DressUpDecision | 前のシェルを引数に取らない | — |
| 2.6 | 全部の入口 | SwitchEntry | `request_skin_switch_with` | 着替えの流れ |
| 2.7 | 引数のバルーン | DressUpDecision・SwitchEntry | 引数の段が無い・フォルダの場所で比べる | 決める順 |
| 3.1 | 覚える切り替え | ShellHistory・SwitchFinish | `SkinMemory::ChosenBalloon` | — |
| 3.2 | 組ごとに分ける | ShellHistory | ゴーストの記憶と `shell_key` | — |
| 3.3 | 覚えない切り替え | SwitchFinish・ShellHistory | `SkinMemory::FollowedBalloon` | — |
| 3.4 | 自動では前回だけ | SwitchFinish | 同上 | 2 段の状態 |
| 3.5 | 選択で前回も書く | ShellHistory | `record_chosen_balloon` | — |
| 3.6 | 見つからない履歴 | NamedSteps | 消さずに次の段 | 決める順 |
| 3.7 | 前の版の記憶 | ShellHistory | 写す処理を作らない | — |
| 3.8 | 読み取りだけ | ShellHistory | 今の控えの仕組み | — |
| 3.9 | ゴーストの側だけ | ShellHistory | `PersistScope::Ghost` | — |
| 3.10 | 入れ直しと更新の後 | ShellHistory | 鍵をフォルダ名か識別子から作る | — |
| 3.11 | 書けないとき | ShellHistory | 前回のバルーンと 1 回の投函 | — |
| 4.1 | 起動の順 | BootChain | `resolve_balloon` | 決める順 |
| 4.2 | 全部の起動 | BootChain | `resolve_balloon_or_last_resort` | — |
| 4.3 | 実際に立つシェル | BootShellQuestion | `boot_shell_dir` | — |
| 4.4 | 着替えの後の起動 | SwitchFinish・BootChain | 前回のシェルと前回のバルーン | 2 段の状態 |
| 4.5 | 起動でイベントなし | BootChain | 送る処理を足さない | — |
| 4.6 | 最後の手段 | BootChain | 一覧が空のときだけ `NoBalloon` | — |
| 5.1 | 同じ切れ目 | SwitchChain | `begin_balloon_stage` | 着替えの流れ |
| 5.2 | 両方の後に 1 回ずつ | SwitchChain | `close_dress_up` | 着替えの流れ |
| 5.3 | Reference | SwitchFinish | `ChangedNotice` | — |
| 5.4 | 順と残る台詞 | SwitchChain | `close_dress_up` | 着替えの流れ |
| 5.5 | 中断 | FrameSwitch | 今の `CancelledByUser` | 2 段の状態 |
| 5.6 | シェルの失敗 | SwapBuild・FrameSwitch | `Err` を返す | 2 段の状態 |
| 5.7 | バルーンだけの失敗 | SwapBuild・SwitchChain | `next_balloon: Some(Err)`・`close_dress_up` | 2 段の状態 |
| 5.8 | 印・説明書・更新・プロパティ | SwitchFinish | `set_current_balloon`・`install_scope_props` | — |
| 6.1 | 今のシェル自身 | SwitchEntry | `same_root` | — |
| 6.2 | 読み直し | SwitchEntry | `accept_skin` は決めない | — |
| 6.3 | 外れの警告 | NamedSteps | `pick_named` | 決める順 |
| 6.4 | 決めの記録 | DressUpDecision | `dress_up_balloon_decided` | 着替えの流れ |
| 6.5 | 空の値 | BalloonKeyReaders・ShellHistory | 空は `None` | — |
| 7.1 | 対応表 | 文書と台帳 | — | — |
| 7.2 | 台帳の行 | 文書と台帳 | — | — |
| 7.3 | 写しに無い 2 行 | 文書と台帳 | — | — |
| 7.4 | 作者向け | 文書と台帳 | — | — |
| 7.5 | 利用者向け | 文書と台帳 | — | — |
| 7.6 | 対応表（追加の範囲） | 文書と台帳 | — | — |
| 7.7 | 利用者向け（追加の範囲） | 文書と台帳 | — | — |
| 7.8 | 作者向け（追加の範囲） | 文書と台帳 | — | — |
| 8.1 | 段の優先と外れ | Testing Strategy | — | — |
| 8.2 | 標準バルーンの指定 | Testing Strategy | — | — |
| 8.3 | 履歴 | Testing Strategy | — | — |
| 8.4 | 着替えの場合分け | Testing Strategy | — | — |
| 8.5 | 再起動 | Testing Strategy | — | — |
| 8.6 | 決定論 | Testing Strategy | — | — |
| 8.7 | 推奨の警告のテスト | Testing Strategy | — | — |
| 8.8 | 欠番（`balloon-delete`） | — | — | — |
| 8.9 | リセットのテスト | Testing Strategy | — | — |
| 9.1 | 切り替える前に尋ねる | RecommendCheck・AskDesk・SwitchEntry | `recommend_miss`・`ask` | 尋ねる流れ |
| 9.2 | メニューと台本 | SwitchEntry | `request_skin_switch_with` | 尋ねる流れ |
| 9.3 | 2 つの鍵 | RecommendCheck | `recommend_miss` | — |
| 9.4 | 読み方と、入っていない指定 | RecommendCheck | `find_balloon*`・`resolve_switch_target` | — |
| 9.5 | 警告の中身・1 回 | RecommendCheck | `RecommendMiss` | — |
| 9.6 | 「はい」の後 | SwitchEntry | 確かめ済みの入り直し | 尋ねる流れ |
| 9.7 | 「いいえ」 | SwitchEntry | 何も呼ばない | 尋ねる流れ |
| 9.8 | 自動のとき | RecommendCheck・DressUpDecision・BootChain | `recommend_mismatch_followed` | — |
| 9.9 | 台本の繰り返し | RecommendCheck | `AnsweredPairs` | 尋ねる流れ |
| 9.10 | 尋ねている間 | AskDesk | 背景のスレッド・`Asking` | 尋ねる流れ |
| 9.11 | 答えを捨てる | AskDesk・SwitchEntry | `AskGround` | 尋ねる流れ |
| 9.12 | 出せないとき | SwitchEntry | `Answer::NotShown` | — |
| 11.1 | メニューと確かめ | ResetGhostFrame・AskDesk | `Frame::ResetGhost` | リセットの流れ |
| 11.2 | 消す値 | GhostReset | `reset_class` | リセットの流れ |
| 11.3 | 残す値 | GhostReset | `reset_class` | — |
| 11.4 | 全部か 0 か | GhostReset | `remove_scope_keys` を 1 回 | — |
| 11.5 | 起こし直しの決め方 | GhostReset・BootChain | `running: None` | リセットの流れ |
| 11.6 | イベント | GhostReset | `BootOrigin::Plain` | リセットの流れ |
| 11.7 | 消せないとき | GhostReset | `write_failure::fatal` | — |
| 11.8 | 進んでいるとき | GhostReset | `request_ghost_reset` の判定 | — |
| 11.9 | 読み取りだけ・抑止 | ResetGhostFrame・GhostReset | 同上 | — |

要件 10 は欠番（`balloon-delete` へ移した）。

## Components and Interfaces

| Component | 場所 | Intent | Req | Dependencies | Contracts |
|---|---|---|---|---|---|
| BalloonKeyReaders | `ghost/catalog.rs` | シェルと推奨の指定を読む | 1.1, 1.2, 1.4, 1.5, 1.7, 6.5 | `read_descript`（P0） | Service |
| ShellHistory | `ghost/shell_id.rs`・`sylphya/persist/mod.rs`・`session/boot_resolve.rs`・`runtime/last_skin.rs` | 履歴の鍵・書き・読み | 3.1–3.11, 6.5 | sylphya（P0） | State |
| NamedSteps | `session/boot_resolve.rs` | 名前で指す段を順に突き合わせ、外れを警告する | 1.2, 1.3, 1.6, 3.6, 6.3 | `find_balloon*`（P0） | Service |
| BalloonWishes | `session/balloon_choice.rs` | 段の並びを 1 か所で作る | 1.1, 2.1, 4.1 | BalloonKeyReaders・ShellHistory（P0） | Service |
| DressUpDecision | `session/balloon_choice.rs` | 着替えのバルーンを決めて記録する | 2.1–2.5, 2.7, 6.4 | BalloonWishes（P0） | Service |
| BootShellQuestion | `session/boot_resolve.rs` | 起こすシェルを記録なしで答える | 4.3 | `find_shell`（P0） | Service |
| BootChain | `session/boot_config.rs`・`boot_resolve.rs` | 起動の鎖 | 4.1, 4.2, 4.4–4.6 | BalloonWishes・BootShellQuestion（P0） | Service |
| SwitchEntry | `session/shell_balloon_switch.rs` | 着替えで決めを呼び、依頼に載せる | 2.2, 2.3, 2.6, 2.7, 6.1, 6.2 | DressUpDecision（P0） | Service |
| SwapBuild | `runtime/switch_assets.rs` | シェルとバルーンの資産を作り、失敗を分ける | 5.6, 5.7 | 今の `build_*`（P0） | Batch |
| FrameSwitch | `runtime/frame/switch.rs` | 待ちと依頼と返信 | 5.5, 5.6 | seriko（P0） | State |
| SwitchChain | `runtime/frame/switch_chain.rs`・`runtime/skin_switch.rs` | シェルの段の後を進め、締めくくる | 5.1, 5.2, 5.4, 5.7 | SwitchFinish（P0） | State, Event |
| SwitchFinish | `runtime/frame/switch_finish.rs` | 片方ずつの後始末 | 3.1, 3.3, 3.4, 4.4, 5.3, 5.8 | `areka-interface` の席の状態・`runtime/last_skin.rs`（P0） | Service |
| AskDesk | `session/ask_desk.rs`・`alert.rs` | 尋ねて、答えを UI のスレッドへ返す | 9.1, 9.10, 9.11, 11.1, 11.8 | `alert.rs`（P0） | State |
| RecommendCheck | `session/recommend.rs`・`ghost/catalog.rs` | 推奨から外れるかの判定と文 | 9.1–9.5, 9.8, 9.9 | `find_balloon*`・`resolve_switch_target`（P0） | Service, State |
| ResetGhostFrame | `areka/src/menu/reset_ghost_frame.rs` | メニューの葉 | 11.1, 11.9 | GhostReset・AskDesk（P0） | — |
| GhostReset | `session/ghost_reset.rs`・`reload.rs`・`ghost_switch_boot.rs` | 記憶を消して起こし直す | 11.2–11.9 | sylphya・切り替えの道（P0） | Service, State |

### areka-ghost

#### BalloonKeyReaders

```rust
/// シェルの `descript.txt` の標準のバルーンの指定（フリーシェルとエイリアスも同じ）。
pub fn shell_standard_balloon_keys(shell_dir: &Path) -> StandardBalloonKeys;

/// ゴーストの descript.txt の推奨のバルーンの指定。書かれていない鍵・空の値は `None`。
pub struct RecommendedBalloonKeys { pub path: Option<String>, pub balloon: Option<String> }
pub fn recommended_balloon_keys(ghost_dir: &Path) -> RecommendedBalloonKeys;
```

- どちらも `read_descript` を 1 回だけ呼ぶ。`charset`・鍵の大小・空の値・読めないときの `warn!(catalog_descript_unreadable)` は、今の `standard_balloon_keys` と同じになる。
- 同梱は、今の `companion_balloon` にシェルのフォルダを渡す。
- `recommended_balloon_keys` は `master_descript_keys` を通し、`ghost/master` を自分で組まない。

#### ShellHistory の鍵

```rust
/// ゴーストの記憶の中でシェルを見分ける値。公開した後に変えると、利用者の履歴が引けなくなる。
pub fn shell_key(roots: &BasewareRoots, ghost_dir: &Path, shell_dir: &Path) -> u64;
```

| シェルの段（`shell_tier`） | 元の文字列 |
|---|---|
| ゴーストの中 | `ghost:` ＋ フォルダ名 |
| エイリアス | `alias:` ＋ 先のフォルダ名 |
| フリーシェル | `shared:` ＋ 識別子（`shell_id` の値） |

- フォルダ名と識別子は `fold_key` で大文字と小文字をそろえてから、今の `fnv1a_64` に渡す。
- 段の名前を頭に付けるので、同じ名前のゴーストの中のシェルとフリーシェルは混ざらない。64 ビットの値が偶然重なる場合は扱わない。
- 識別子の同じフリーシェル 2 つは履歴を共有する。今の警告 `shared_shell_id_clash` がそれを知らせる。

### areka-sylphya

- `PersistKey::ShellBalloon { shell: u64 }` の正規名は `areka.last.shellballoon(s{shell:016x})`。頭の `s` は、16 桁が全部数字のときに番号として読まれるのを防ぐ。`from_canonical_key` は、桁数と小文字を往復で確かめる今の決まりに従う。
- 鍵の表の行は `file(…)`。名前での読みはでき、名前での書きは今の `areka.last.balloon` と同じに断られる。
- 値はバルーンのフォルダ名で、前回のバルーンと同じ。前の版の areka は知らない鍵として読み飛ばす。

### areka-session

#### NamedSteps

```rust
/// 名前で指す段の 1 つの指定。
pub(crate) struct NamedChoice<'a> { pub origin: NamedOrigin, pub value: &'a str }

pub(crate) enum NamedOrigin {
    LastBalloon,
    ShellHistory,
    Recommended(NameKey),
    ShellDescript(NameKey),
    ShellCompanion,
    GhostDescript(NameKey),
    GhostCompanion,
}
/// 値の書き方。`Path` はフォルダ名、`Name` は `name` → フォルダ名で引く。
pub(crate) enum NameKey { Path, Name }

/// 並びの順に突き合わせ、最初に当たったものを返す。外れは指定ごとに `warn!` を 1 件残す。
pub(crate) fn pick_named<'l>(
    choices: &[NamedChoice<'_>],
    listed: &'l [BalloonEntry],
    stores: &[PathBuf],
) -> Option<(BalloonRoute, &'l BalloonEntry)>;
```

- `BalloonRoute` に `ShellHistory`・`Recommended`・`ShellDescript`・`ShellCompanion` を足す。`writes_memory` は「書かない 3 つ」を挙げる形なので、足した 4 つは前回のバルーンを書く。
- 警告は当たるまでの段にだけ出る。今の 3 つのイベント名と欄は変えない。

| 段 | イベント | 欄 |
|---|---|---|
| 前回のバルーン | `last_balloon_not_found`（今のまま） | `memory` |
| シェルの履歴 | `shell_history_balloon_not_found` | `value` |
| 推奨 | `recommended_balloon_not_found` | `key`・`value` |
| シェルの descript | `shell_balloon_not_found` | `key`・`value` |
| シェルの同梱 | `shell_companion_balloon_not_found` | `companion` |
| ゴーストの descript・同梱 | `descript_balloon_not_found`・`companion_balloon_not_found`（今のまま） | 今のまま |

どれも `balloon_store` を載せる。

#### BalloonWishes・DressUpDecision

```rust
/// あるゴーストがあるシェルを着るときの、名前で指す指定の全部（集めるだけで選ばない）。
pub(crate) struct BalloonWishes {
    history: Option<String>,
    recommended: RecommendedBalloonKeys,
    shell: StandardBalloonKeys,
    shell_companion: Option<String>,
    ghost: StandardBalloonKeys,
    ghost_companion: Option<String>,
}
impl BalloonWishes {
    /// `shell_dir` が無ければ、履歴とシェルの指定は無しにする。
    pub(crate) fn read(roots: &BasewareRoots, ghost_dir: &Path, shell_dir: Option<&Path>) -> Self;
    /// 決める順の 3〜6（値の在るものだけ）。6 は `ghost_steps` をつなぐ。
    pub(crate) fn steps(&self) -> Vec<NamedChoice<'_>>;
    /// 決める順の 6（ゴーストの標準バルーン）だけ。
    pub(crate) fn ghost_steps(&self) -> Vec<NamedChoice<'_>>;
}

/// 着替えのバルーン。どの段でも決まらなければ `None`。
pub(crate) struct DressUpBalloon { pub route: BalloonRoute, pub target: SkinCandidate }
pub(crate) fn decide_dress_up(
    roots: &BasewareRoots, ghost_dir: &Path, shell_dir: &Path,
) -> Option<DressUpBalloon>;
```

- `resolve_balloon` は `memory` を `NamedOrigin::LastBalloon` として先頭に置き、`steps` をつないで `pick_named` に渡す。`BalloonInputs` の 3 欄（`default_balloon_path`・`balloon_name`・`companion`）は `named: &[NamedChoice]` の 1 欄に替わる。
- **記録**（要件 6.4）: 入口が `info!(event = "dress_up_balloon_decided", seat, ghost, shell, shell_dir, route, balloon_dir, replace, elapsed_ms)` を 1 件残す。`route` は決まらなければ `none`、`balloon_dir` は使い続けるものを含めた着替えの後のバルーン。`replace` は「替えると決めたか」で、実際に替え終えたかは `skin_switch_done` の `balloon` の欄に載る。
- 着替えでは `ghost_balloon_hides_root` を残さない。起動とゴーストの切り替えでだけ残す今の決まりに従う。

#### ShellHistory の書きと読み

```rust
/// 利用者の選択: `LastBalloon` と `ShellBalloon` を 1 回の投函で書く。
pub fn record_chosen_balloon(publisher: &SylphyaPublisher, folder: &str, shell: u64, shell_dir: &Path);
/// 履歴を実ファイル（読み取りだけなら控え）から直に読む。空の値は `None`。
pub(crate) fn read_shell_balloon(roots: &BasewareRoots, ghost_dir: &Path, shell_dir: &Path) -> Option<String>;
```

| 契機 | 書く鍵 |
|---|---|
| メニュー・`\![change,balloon]` の完了（使用中と同じバルーンを含む） | 前回のバルーン ＋ 着ているシェルの履歴 |
| 着替えに続くバルーンの段の完了 | 前回のバルーン |
| 起動・ゴーストの切り替えの成功、バルーンだけのインストール | 前回のバルーン（今のまま） |
| バルーンの読み直し | なし（今のまま） |

- **着ているシェル**は `SeatGhost::current_shell_dir`（`areka-interface` の `seat_ghost`）。バルーンだけの切り替えの間は、別の着替えが断られるので替わらない。実行系が無ければ前回のバルーンだけを書き、`warn!(shell_history_not_recorded)` を残す。
- **起動の読み**: 番人はまだ居ないか、前の実行系の番人が書きを片づけて止まった後なので、直に読める。
- **着替えの読み**: 投函した書きが済んでいないことがある。入口が `SeatGhost::memory_publisher` で送り手を取り、`decide_dress_up` を呼ぶ前に `barrier_within(1 秒)` で待つ。超えたら `barrier_within` が `error!` を 1 件残すので、そのまま読む。
- **2 つの席**: 同じフォルダのゴーストは 1 つの席でしか動かない（`seat_running`）ので、同じ記憶に 2 つの書き手は無い。
- **読み取りだけ**: 書きは控えられ、読みは控えを先に見る。足すコードは無い。

#### BootShellQuestion・BootChain

```rust
/// 起動のシェルの答え。記録はしない。
pub(crate) struct BootShellChoice {
    /// 起こす処理へ渡す名前（今の `decide_boot_shell` の値）。
    pub field: Option<String>,
    /// 実際に立つシェルのフォルダ（既定のシェルも含む・どの段にも無ければ無し）。
    pub dir: Option<PathBuf>,
    /// 見つからなかった前回のシェルの名前。
    pub missing: Option<String>,
}
pub(crate) fn choose_boot_shell(roots: Option<&BasewareRoots>, ghost_dir: &Path) -> BootShellChoice;
/// 引き継ぐシェルの `descript.txt` が在ればそのフォルダ。無ければ `None`（記録はしない）。
pub(crate) fn running_shell_dir_if_usable(ghost_dir: &Path, shell: &str) -> Option<PathBuf>;
/// 起こすシェルのフォルダ（引き継ぐシェル → `choose_boot_shell`）。
pub(crate) fn boot_shell_dir(roots: &BasewareRoots, ghost_dir: &Path, running: Option<&str>) -> Option<PathBuf>;
```

- `decide_boot_shell` は `choose_boot_shell` を呼び、`missing` が在れば今の `warn!(boot_shell_missing)` を 1 件残して `field` を返す包みになる。`prepare_with_shell` は今の順のままで、`running_shell_missing` もそこだけが残す。バルーンの側は記録しない方だけを呼ぶので、警告は増えない。
- `resolve_balloon_for_ghost(roots, ghost_dir, running, pick)` と `resolve_balloon_or_last_resort(roots, ghost_dir, running, last, pick)` に `running: Option<&str>` を足す。

| 入口 | `running` |
|---|---|
| `resolve_boot_with`・`boot_extra_seat_with`・既定のゴーストへの戻し・最後の手段の既定のゴースト | `None` |
| `boot_into`（`\![reload,ghost]` と更新の後の読み直し） | 引数の `shell` |

- 根の並びは、どの入口も起動の文脈 `BootContext.roots` と同じ値（最初の起動では、その元の `ResolvedRoots`）を使う。シェルの準備と違う根を見ることは無い。
- 起動の引数でバルーンを渡したときは、今のとおり鎖を通らず、シェルも調べない。

#### SwitchEntry
- 受理が決まった後、種別がシェルで、切り替え先のフォルダが今のシェルと `same_root` で違うときだけ `decide_dress_up` を呼ぶ。同じなら `next_balloon` は無しで、`dress_up_balloon_decided` も残さない（着替えではないため）。
- 決まったバルーンのフォルダが、使用中（`SwitchContext.balloon_dir`）と `same_root` で違うときだけ `next_balloon` に載せる。フォルダ名では比べない。ゴーストの中と根の同じ名前や、引数で渡した根の外のバルーンを区別するためである。
- `accept_skin`（読み直しの窓口）は、いつも `next_balloon` を無しで渡す。

### areka-runtime

#### 切り替えの型（`skin_switch.rs`・`switch_assets.rs`）

```rust
pub struct SkinSwitchInFlight {
    // 今の kind・target・stage（着替えでは、2 段目の間も kind=Shell・target=シェル）
    pub chain: SwitchChain,
}
pub enum SwitchChain {
    /// 片方だけの切り替え。
    Single,
    /// シェルの段が済んだら、このバルーンへ替える。
    ThenBalloon(SkinCandidate),
    /// シェルの段は済んだ。バルーンの段の返信を待っている。
    ShellDone(ShellDone),
}
pub struct ShellDone {
    pub balloon: SkinCandidate,
    pub declared: BTreeSet<usize>,
    pub shell_changed: ChangedNotice,
    pub started_at: Instant,
    /// シェルの後始末が済んだ時刻（2 段の間の長さの起点）。
    pub shell_finished_at: Instant,
    /// シェルの段を済ませた結線の置き場（`Weak::ptr_eq` で同じ結線かを見る）。
    pub wiring: Weak<Mutex<Option<SwapPayload>>>,
}
/// 後始末の後に送るイベント。
pub struct ChangedNotice { pub id: &'static str, pub references: Vec<String> }

/// 記憶へ書くもの（`frame` の `record_memory` が受ける値）。
pub enum SkinMemory<'a> { Shell(&'a str), ChosenBalloon(&'a str), FollowedBalloon(&'a str) }

pub struct BalloonSwap { pub assets: BalloonAssets, pub natives: SwapNatives }
// SwitchBuildRequest::Shell に next_balloon: Option<PathBuf>
// SwapBuilt::Shell・SwapFinish::Shell に next_balloon: Option<Result<BalloonSwap, SwitchBuildError>>
```

- 2 段目へ進むかは `SwitchChain::ThenBalloon` だけで決める。`SwapFinish::Shell::next_balloon` は資産の置き場で、`ThenBalloon` なのに無ければ、`Some(Err)` と同じ失敗として扱う。
- `kind`・`target` を 2 段目の間もシェルのままにするので、`skin_phase_ended` は着替え 1 回につき 1 度だけ、シェルの鍵で呼ばれる。
- ほかの spec が「シェルの後始末の前か」を問うときは、`Committed` かつ `chain` が `ShellDone` でないことを見る。

#### SwapBuild
- シェルの資産が先。失敗すれば今と同じ `Err` で、バルーンは作らない。
- バルーンは、シェルと同じ「新しい集まりかつ依頼のスコープ」で作る。依頼の列のまま作ると、シェルの段で外した窓の分が残る。
- バルーンの失敗は、今の `error!(switch_assets_failed)` を `kind=balloon` で 1 件残し、`Some(Err)` に入れて返す。バルーンの側だけを `catch_unwind(AssertUnwindSafe(..))` で包み、パニックも `SwitchBuildError` に足す腕 `Panicked` として `Some(Err)` にする（要件 5.7）。シェルの側は包まず、パニックは今と同じく着替え全体の失敗にする（要件 5.6）。前例は `session/seat_reaper.rs` と `crates/areka/src/menu/readme_load.rs`。パニックの記録は、今の `panic_report.rs` がどちらでも残す。

#### FrameSwitch・SwitchChain
- `commit` から、置き場へ置いて seriko に頼むまでを `send_swap(kind, target, built, …) -> Option<SentSwap>` に分ける。1 段目も 2 段目も同じ関数を使い、失敗は今の `error!(skin_switch_failed)` に、その段の `kind` と `to` を載せて残す。
- シェルの返信がそろったフレームで、`finish_shell` → 標準の大きさ → `swap_shell_sources` まで進める。`ThenBalloon` なら続けて `begin_balloon_stage` を呼ぶ。ゴーストの切り替えが進んでいれば頼まず、`info!(skin_switch_dropped, kind=Balloon, reason=ghost_switch)` を残して締めくくる。
- 2 段目を頼むときに `cancel_pending` を呼ばない。呼ぶと、1 段目の確定から預かっている指令（`committed_held`）を捨てる。印は `Committed` のままなので、スコープの名指しは締めくくりまで預けられる。
- 2 段目は、返信を見る前に `ShellDone.wiring` が今の結線と同じかを確かめる。違えば締めくくりを行わない。行うと、前のシェルのスコープを新しいゴーストに足し、知らせも新しいゴーストへ送ってしまう。
- 2 段目の返信がそろえば、`remove_unkept` → `finish_balloon` → 標準の大きさ → `swap_balloon_sources` → `close_dress_up` の順に進む。返信の失敗では `error!(skin_switch_failed, stage=attach, kind=Balloon)` を残して `close_dress_up` へ進む。
- `skin_switch_done` に欄 `balloon` を足す。値は `-`（続きなし）・`replaced`・`failed`・`skipped`（頼まなかった）。`since_commit_ms` は 1 段目の確定から測る。欄 `stage_gap_ms` は、シェルの後始末からバルーンの後始末までの長さで、続きが無ければ載せない。

#### SwitchFinish
- `next_default_basis`・`finish_shell`・`finish_balloon`・`record_memory`・`raise_changed` を移す。最初のタスクでは、動かすだけで中身を変えない。
- `finish_shell`・`finish_balloon` は、イベントを送らずに `Option<ChangedNotice>` を返す形へ替える。読み直しなら `None`。片方だけの切り替えも、`settle_after_switch` の後に呼び手が送る。seriko への出し直しの依頼とイベントの送り先は別の線で、順が替わっても表示の結果は変わらない見込みである（テストで確かめる）。
- `finish_balloon` は、呼び手が組んだ `SkinMemory` を受ける。
- `finish_shell` が古いバルーンの値で配置を解き、`finish_balloon` が新しい値で解き直す。ふつうに 2 回切り替えたときと同じ計算になる。

## 追加の範囲（要件 9・11）

### 判断

| # | 判断 | 理由と採らなかった案 |
|---|---|---|
| D12 | 尋ねる画面は今の `alert.rs` のダイアログ。背景のスレッドで出す | 利用条件と Runtime の案内が同じ形で、Windows App Runtime が無くても出る。ゴーストも止まらない。WinUI の窓は部品がまだ無い |
| D13 | 尋ねるのはプロセスで同時に 1 つ | 画面が重なると、どの答えがどの操作のものか分からない |
| D14 | 推奨は受け付けの前に尋ね、「はい」で受け付けを初めからやり直す | 印を置いて待つと、答えが来るまでほかの切り替えも台詞の切れ目も止まる |
| D15 | 台本の分だけ、（ゴースト・バルーン）の答えをプロセスの間だけ控える | 毎秒の台本が切り替えを命じても、画面が出続けない。ファイルには書かない |
| D16 | リセットは「降ろす → 記憶を消す → 起こす」。今の切り替えの道に乗せる | 動いたまま 1 つずつ戻すと、位置・倍率・着せ替えの戻し方をそれぞれ書くことになる。起こし直せば、起動の鎖が全部を決める |
| D17 | リセットの起動は、ふつうの起動（`BootOrigin::Plain`）にする | 読み直しの起動は知らせを送らないので、面の控えが無いと姿が出ない。控えると、前の着せ替えが残る。`OnBoot` を送れば、2 回目からの起動と同じに立つ |

### AskDesk

```rust
/// 尋ねる中身。
pub struct Question { pub title: String, pub body: String }
/// 尋ねた時の席とゴースト。答えを使う前に、同じかを見る。
pub struct AskGround { pub seat: GhostSeatId, pub ghost_dir: PathBuf }
pub enum Answer { Yes, No, /** 抑止されているか、画面を出せなかった。 */ NotShown }
/// 尋ねる。別の問いが出ていれば `false`（呼び手が断りを記録する）。
pub fn ask(
    world: &mut World, ground: AskGround, question: Question,
    then: Box<dyn FnOnce(&mut World, Answer)>,
) -> bool;
pub fn is_asking(world: &World) -> bool;
```

- `ask` は専用のスレッドで `alert::ask_caution` を呼び、答えを `wintf` の `waking_channel` で返す。ふつうの線では、画面が静かなときに答えを取り出す巡が来ない。`Input` の段の系が受け取り、席が在って同じゴーストで、終了が始まっていないときだけ `then` を呼ぶ。合わなければ `info!(ask_answer_dropped)` を 1 件残して捨てる。
- 終了の待ちには登記しない。画面が出たままでも areka は終われる。
- `then` は UI のスレッドだけが持ち、スレッドへは渡さない（`Send` を求めない）。
- 抑止は `alert::alerts_suppressed` で見る（`AREKA_NO_ALERT` と、有界の自動終了の両方）。抑止のときは画面を出さず、同じ道で `NotShown` を返す。
- 画面を出す口は `AskDesk` の欄 `show: fn(&Question) -> Answer` に持ち、テストは偽の口に差し替える。既定の口は、`cfg!(any(test, feature = "test-support"))` の組み立てでは画面を出さずに `NotShown` を返す。入口のテストが推奨の指定に当たっても、本物の画面で止まらない（前例は `runtime_guide.rs` の `dialog_suppressed`）。
- 行えなかった知らせ `tell_not_done` も、抑止を同じ口で見て、背景のスレッドで出す。画面を出す口は `AskDesk` の欄 `tell: fn(&str, &str)` に持ち、テストは偽の口に差し替える。既定の口は、`show` と同じ条件の組み立てでは画面を出さずに記録だけを残す。

### 推奨の警告

```rust
/// 推奨から外れた理由（書かれた値のまま）。どちらも無ければ外れていない。
pub(crate) struct RecommendMiss {
    /// ゴーストの推奨バルーン。外れていなければ空。
    pub by_ghost: Vec<String>,
    /// バルーンの推奨ゴースト。同上。
    pub by_balloon: Vec<String>,
}
pub(crate) fn recommend_miss(
    ghost: &GhostEntry, balloon: &BalloonEntry,
    from_ghost: &RecommendedBalloonKeys, from_balloon: &RecommendedGhostKeys,
) -> Option<RecommendMiss>;
/// 警告に出す名前（見つかれば名前、無ければ書かれた値）。外れたときだけ一覧を読む。
pub(crate) fn recommend_names(roots: &BasewareRoots, ghost_dir: &Path, miss: &RecommendMiss) -> RecommendMiss;
```

- **当たりの判定**: 選んだバルーン 1 つだけの一覧に `find_balloon`・`find_balloon_by_name` を当てる。今のゴースト 1 つだけの一覧に、フォルダ名の比べと `resolve_switch_target` を当てる。1 つだけの一覧で見るので、同じ名前のバルーンが 2 つあっても、どちらも推奨どおりになる。`ghost-uuid` の後は UUID も当たる。
- 全体の一覧は、外れて尋ねるときに `recommend_names` が初めて読む。推奨どおりの選択では、全部のゴーストの `descript.txt` を UI のスレッドで読まない。自動のときの記録は、書かれた値のまま残す。
- **今のゴースト**は席のフォルダから `ghost_at` で読む。起動の引数で直に渡したゴーストにも使える。
- **入口の順**: 切り替え先を決める → 推奨の判定（種別がバルーンで、使用中と違うときだけ）→ `ghost_switch::yield_auto_update`（`network-update-canon-order` の後）→ `accept_skin_with`。推奨から外れれば `ask` を呼び、`SkinVerdict::Asking` を返す。
- **入り直し**: 「はい」と `NotShown` では、決まっていた `SkinCandidate` のフォルダを `SkinSpec::Folder` で指し、推奨の判定だけを飛ばして入口を初めから通る。出どころ（`SkinOrigin`）は元の要求のものを渡す。インストール中に断られるのはメニューの要求だけなので、替えると判定が変わる。更新中などの断りは、その時点の状態で掛かる。消えていれば今の `skin_switch_unknown` になる。
- **前の答え**: `AnsweredPairs`（ゴーストのフォルダ・バルーンのフォルダ → はい／いいえ）を World に置く。出どころが台本のときだけ読み書きする。`NotShown` は控えない。
- **自動のとき**: 起動の鎖・ゴーストの切り替え・`decide_dress_up` は、決まった後に `recommend_miss` を呼び、外れていれば `info!(recommend_mismatch_followed, route, balloon, by_ghost, by_balloon)` を 1 件残す。

```mermaid
sequenceDiagram
    participant User as Menu or script
    participant Entry as Switch entry
    participant Desk as AskDesk
    participant Dialog as Dialog thread
    User->>Entry: choose balloon
    Entry->>Entry: resolve and check recommendation
    Entry->>Desk: ask
    Desk->>Dialog: show
    Note over Entry,Dialog: ghost keeps talking and other switches pass
    Dialog-->>Desk: yes or no
    Desk->>Desk: same seat and ghost
    Desk->>Entry: re enter with chosen folder on yes
```

### 設定のリセット

| 記憶の鍵 | 範囲 | リセット | 理由 |
|---|---|---|---|
| `LastShell`・`LastBalloon`・`ShellBalloon`（全部の行） | ゴースト | 消す | 見た目の選択。ukadoc も履歴を消すと書く |
| `WindowPos`・`WindowAdjacent` | ゴースト | 消す | 窓の位置 |
| `BalloonOffset`・`BalloonOffsetZoom` | ゴースト | 消す | バルーンのずれ |
| `DisplayZoom`・`BalloonSync` | ゴースト | 消す | 設定の窓の「このゴースト」の値 |
| `BootCount`・`VanishCount` | ゴースト | 残す | 設定でなく記録。消すと `OnFirstBoot` がまた送られる |
| `LastGhost`・`LastRunning`・`BasewareRoots`・`GhostSwapMode`・`AnimatedImage*`・`LogKeepDays` | areka 全体 | 残す | ほかのゴーストにも効く |
| シェルとバルーンの範囲の記憶 | シェル・バルーン | 触らない | 今の版に、書く操作が無い |

```rust
pub(crate) enum ResetClass { Clear, Keep }
/// 腕を全部書く（`_` を使わない）。鍵を足した側が、ここで必ず決める。
pub(crate) fn reset_class(key: PersistKey) -> ResetClass;
pub enum ResetVerdict { Started, Refused(&'static str) }
pub fn request_ghost_reset(world: &mut World, seat: GhostSeatId) -> ResetVerdict;
/// 降ろした後・起こす前に呼ぶ。リセットでなければ何もしない（`reload::own_switch` を通して見る）。
pub(crate) fn erase_if_requested(world: &World, seat: GhostSeatId, ghost_dir: &Path) -> Result<(), PersistFailure>;
```

```mermaid
sequenceDiagram
    participant Menu as Menu
    participant Reset as GhostReset
    participant Switch as switch_to
    participant Memory as Ghost memory
    participant Boot as Boot chain
    Menu->>Reset: yes
    Reset->>Switch: same ghost with reset mark
    Switch->>Switch: take down and close windows
    Switch->>Memory: remove clear keys in one transaction
    Switch->>Boot: no carried shell and plain origin
    Boot->>Boot: decide shell balloon position zoom
```

- **始める**: 今の読み直しの判定（切り替え・読み直しが無い）に、更新・インストールが忙しくないことを足す。断ったら `tell_not_done` で知らせる。別の問いが出ていて尋ねられないときは、`warn!(ghost_reset_refused, reason=asking)` を残し、`tell_not_done` で知らせる。`ReloadInFlight` に `reset: true` を付け、今の `start_switch` の道で頼む（`reload.rs` の私有なので、crate の中へ開く）。台詞の切れ目は kanade が待つ。
- **印の見方**: `erase_if_requested` と、`reset` で分かれる 3 か所（由来・シェルの引き継ぎ・面の控え）は、どれも `own_switch` を通して見る。印だけを見ると、ほかの切り替えに追い越されたときに、頼まれていない切り替えで記憶を消しうる。
- **消す**: `take_down` は実行系の番人が書きを片づけて止まるまで待つので、消した後に古い値が書かれることは無い。`try_load_scope` で今在る鍵を全部読み、`Clear` のものだけを `remove_scope_keys` へ 1 回で渡す。シェルごとの履歴も、今在る行がそのまま出てくるので、シェルの一覧から鍵を作り直さない。消えたシェルの行も消える。
- **失敗**: 消せなければ、名簿を書けないときと同じく予約を下ろして `write_failure::fatal` へ渡す。読めなければ（`None`）`error!(ghost_reset_memory_unreadable)` を残し、何も消さずに起こす。
- **起こす**: リセットのときは、引き継ぐシェル（`shell_to_reload`）と面の控え（`carries_shell_state`）を無しにし、由来を `BootOrigin::Plain` にする。記憶が無いので、シェルは既定、バルーンは推奨 → 既定のシェルの標準 → ゴーストの標準の順になる。位置は、記憶の無い起動と同じに SHIORI の答えと `descript.txt` から決まる。
- **起動の後**: 前回のシェルとバルーンは、今の決まりどおり起動の成功で書かれる。起動の回数も、今の起動と同じに扱う。
- **起こせなかったとき**: 今の切り替えの失敗（既定のゴーストへ戻す）になる。消した記憶は戻らない。
- **設定の窓**: 開いていれば、起こし直した席の値を読み直して出す（今の席の替わりと同じ道。テストで確かめる）。
- 記録は `info!(ghost_reset, seat, ghost, cleared, kept)` 1 件。

### 画面の文

| 場面 | 題 | 本文に載せること |
|---|---|---|
| 推奨 | 推奨と違うバルーンです | 選んだバルーン・今のゴースト・外れた側・推奨の一覧・「切り替えますか？」 |
| リセット | このゴーストの設定を初めに戻します | ゴーストの名前・消える物・残る物・「ゴーストを起こし直します。よろしいですか？」 |
| 行えなかった | 設定を初めに戻せませんでした | 理由 |

## Data Models

| 項目 | 値 |
|---|---|
| 置き場 | `<ゴースト>\ghost\master\profile\areka\sylphya.sqlite`（ゴーストの記憶。`master-folder-resolve` の後はそこで決まった場所） |
| 鍵 | `areka.last.shellballoon(s` ＋ `shell_key` の 16 進 16 桁 ＋ `)` |
| 値 | バルーンのフォルダ名（一覧の綴り） |
| 行の数 | そのゴーストで、バルーンを選んだことのあるシェルの数 |
| 移行 | なし。前の版の記憶からは写さない（要件 3.7） |

シェルの入れ直しと更新、作業フォルダのエイリアスでは、フォルダ名か識別子が同じなら同じ鍵になる。フリーシェルの作者が公開の後に `id` を変えると、前の履歴は引けない。シェルの記憶と同じである（`doc/freeshell.md` 4 章）。

## Error Handling

| 出来事 | 扱い | 記録 |
|---|---|---|
| 指定のバルーンが無い | 次の段へ進む。履歴は消さない（要件 3.6） | 指定ごとに `warn!` 1 件（NamedSteps の表） |
| `descript.txt`・`install.txt` が読めない | 指定なしとして続ける | 今の `catalog_descript_unreadable`・`catalog_install_unreadable` |
| 書きが 1 秒で片づかない | そのまま読む | `barrier_within` の `error!` 1 件 |
| 履歴を書けない | 前回のバルーンと同じ致命の道（areka が終わる） | `memory_write_failed`（`what` に 2 つの語） |
| バルーンの段だけの失敗 | 着替えは成功 | `error!` 1 件と `skin_switch_done`（`balloon=failed`） |
| 結線が替わった・終了が始まった | 締めくくらない | `info!(skin_switch_dropped)` |

追加の範囲の失敗と記録は、「追加の範囲」の各節に書いた。

## Testing Strategy

どのテストも一時フォルダと自作の材料を使い、SSP とネットワークを使わない（8.6）。検体にシェルの鍵を書いたものは無い。`areka-sylphya` のほかは Windows でだけ動く。「実 GPU」と書いたもののほかは GPU を使わない。

| ファイル | 確かめること | 要件 |
|---|---|---|
| `persist_tests`・`keytable_tests`（今のファイル） | `ShellBalloon` の正規名の往復。全部数字の 16 桁。大文字の 16 進と桁違いは戻らない。名前では書けない | 3.9 |
| `shell_id_tests`（今のファイル） | 3 つの段で `shell_key` が違う。大文字と小文字が同じ値になる。決まった入力（ASCII・日本語・全角の英字）の値を字のまま固定する | 3.2, 3.10 |
| `catalog_shell_balloon_tests` | 2 つの鍵・空の値・Shift_JIS・ファイルが無い・読めない。同梱の空の値で次の番号へ進まない。推奨の 2 つの鍵 | 1.1, 1.2, 1.7, 6.5, 8.2 |
| `balloon_choice_tests` | 着替えの各段が下の段より先に選ばれ、外れたら次へ進む。唯一と既定のバルーンが在っても `None`。外れの警告が指定ごとに 1 件で、空の値では 0 件。`accept` のあるシェルとフリーシェル。ゴーストの中と根の同じフォルダ名。1 つのフリーシェルを着る 2 体で同じ指定を使う。根の外のバルーンを使用中でも同じ答えになる | 1.1, 1.3, 1.4, 2.1, 2.4, 2.5, 2.7, 3.6, 6.3, 6.5, 8.1, 8.2 |
| `boot_resolve_balloon_tests`（今のファイル） | 前回のバルーンが履歴より先。足した 4 つの段の順と、今の段の警告の名前と欄が変わらないこと | 4.1, 6.3, 8.1 |
| `boot_config_shell_balloon_tests` | 前回のシェルが無いとき既定のシェルの指定を使い、`boot_shell_missing` は準備までを通して 1 件。引き継ぐシェルの指定を使う。候補が 0 なら最後の手段へ入る。前の版の記憶だけがある起動は、今と同じバルーンに決まり、履歴を書かない | 1.5, 3.7, 4.1–4.3, 4.5, 4.6, 8.3 |
| `shell_balloon_switch_dress_up_tests` | メニュー・名前・`random`・`lastinstalled`・隠し・フリーシェルで、決めたバルーンが依頼に載る。使用中と同じ・今のシェル自身・読み直しでは載らない。決めの記録が 1 件 | 2.2, 2.3, 2.6, 2.7, 6.1, 6.2, 6.4, 8.4 |
| `switch_assets_tests`（今のファイル・WIC） | バルーンだけの失敗と、バルーンの側のパニックが `Some(Err)` になる。シェルの失敗ではバルーンを作らない。スコープが新しい集まりで絞られる | 5.6, 5.7 |
| `switch_dress_up_tests` | 「2 段の状態」の表の 8 行。イベントの数・順・Reference、記憶の投函、表示の対象が 1 つでも無ければバルーンを 1 つも替えないこと、`settle_after_switch` が 1 回、`skin_switch_done` が 1 件、`skin_phase_ended` が 1 回、名指しと預かりが 2 段の間に失われないこと | 3.3, 3.4, 5.1–5.7, 8.4 |
| `dress_up_memory_tests` | 履歴になる切り替えとならない切り替え（インストールを含む）。使用中と同じバルーンの選び直し。同じフリーシェルを使う 2 体。`refresh,1` の入れ直しの後。読み取りだけの起動でファイルが変わらず、その間は使われること。書けないときに致命の道へ 1 件届くこと。着替えた後の再起動で同じ組に決まること | 3.1–3.5, 3.8–3.11, 4.4, 8.3, 8.5 |
| `shell_balloon_switch_session_dress_up_tests`（実 GPU） | 本物の段を回す。バルーンも替わる着替え（スコープが増える・減る）で、両方のイベントの台詞が新しい組の上に出て、`OnShellChanged` の台詞が残る。窓の数・標準の位置の材料・拡大率が、シェルとバルーンを別々に 2 回切り替えた値と同じ。バルーンの印・説明書の元・更新の対象・プロパティが新しい方 | 5.2, 5.4, 5.8, 8.4 |

追加の範囲:

| ファイル | 確かめること | 要件 |
|---|---|---|
| `ask_desk_tests` | 偽の画面で、同時に 1 つ。席が降りた・ゴーストが替わった・終了が始まったときに答えを捨てる。抑止（`AREKA_NO_ALERT`・有界の自動終了）で `NotShown`。既定の口がテストの組み立てで画面を出さない | 9.10–9.12, 8.7 |
| `recommend_tests` | 両方の側。`.path` だけ・名前だけ・両方で片方に当たる・入っていない指定・空の値。同じ名前のバルーン 2 つ。両方に外れて 1 回。一覧の名前 | 9.1, 9.3–9.5, 8.7 |
| `shell_balloon_switch_recommend_tests` | メニュー・台本・`random`・`lastinstalled` で尋ねる。使用中と同じ・読み直し・着替えでは尋ねない。「はい」で同じフォルダへ元の出どころのまま入り直し、更新中なら断る（インストール中はメニューだけ断る）。推奨どおりの選択では全体の一覧を読まない。「いいえ」で依頼・記憶・イベントが 0。台本の 2 回目は尋ねず、メニューの 2 回目は尋ねる。出せないときは切り替わる | 9.2, 9.6–9.9, 9.12, 8.7 |
| `boot_config_shell_balloon_tests`（上の表のファイル） | 自動で外れたときの記録が 1 件 | 9.8 |
| `reset_ghost_frame_tests` | 並び・選べる条件・読み取りだけで灰色・断りの知らせ | 11.1, 11.8, 11.9 |
| `ghost_reset_tests` | 全部の鍵の分け方。偽の置き場で、消す鍵が全部消え、残す鍵とほかのゴーストの記憶が残る。書けない・読めない。進んでいるときの断り。ほかの切り替えに追い越されたときに何も消さない | 11.2–11.4, 11.7–11.9, 8.9 |
| `ghost_reset_boot_tests` | リセットの後のシェル・バルーン・位置・倍率が、同じ材料で記憶の無い起動と同じ。`OnBoot` が 1 回で、`OnFirstBoot`・`OnGhostChanged` は 0。開いている設定の窓の値 | 11.5, 11.6, 8.9 |

今の着替えのテストには、ゴーストに標準バルーンが在る材料を使うものがある。新しい順ではバルーンも替わるので、期待する値を直すものが出る。実装のときに 1 件ずつ、要件 2.1 による変化かを確かめてから直す。

## SSP で測る 6 点（実装の最初のタスク）

下の答えは要件の決定に基づく仮のもので、SSP では確かめていない。最初のタスクで測り、結果を `research.md` に書く。違えば、要件・この設計・コードを SSP に合わせる。

| # | 測ること | 仮の答え | 外れたら直す所 |
|---|---|---|---|
| 1 | 着替えでバルーンも替わるときの 2 つのイベントの順と、残る台詞 | `OnBalloonChange` → `OnShellChanged`。後の台詞が残る（要件 5.4） | `switch_chain.rs` の `close_dress_up` の 2 行の順。後の台詞が残ること自体は kanade の今の決まり（`value_replaces_active_talk`）で、SSP が違えば範囲を相談する |
| 2 | シェルの `descript.txt` と同梱が違うバルーンを指すとき | `descript.txt` が先（要件 1.1） | `balloon_choice.rs` の `steps` の並び |
| 3 | 履歴の無いシェルを着たまま終了し、次に起動したときのバルーン | 前回のバルーン（要件 4.1） | `boot_resolve.rs` の `resolve_balloon` で、`LastBalloon` を並べる位置 |
| 4 | 今のシェルを `\![change,shell]` で指したとき | 決め直さない（要件 6.1） | `shell_balloon_switch.rs` の `same_root` の条件 1 つ |
| 5 | 推奨の警告が出る操作・選べる答え・入っていない指定・2 つの鍵 | メニューと台本で出る。はい／いいえ。入っていなくても出る。どちらかに当たればよい（要件 9.2〜9.4・9.8） | 操作は `shell_balloon_switch.rs` の出どころの条件。指定は `recommend.rs` の `recommend_miss` |
| 6 | 設定のリセットの入口・消える値・残る値・イベント | ゴーストごと。履歴と見た目の値を消し、回数は残す。`OnBoot`（要件 11.2・11.3・11.6） | `ghost_reset.rs` の `reset_class` と由来 |

5 と 6 は、要件の「追加の範囲で決めたこと」の A2（台本でも尋ねる）・A3（自動で外れたときは尋ねない）・A4（入っていない指定でも尋ねる）・A9（リセットの範囲）を含む。承認済みの答えでも、SSP が違えば SSP に合わせて直す。

どの答えでも、型とファイルの分け方は変わらない。5 で、着替えや起動のときにも尋ねると分かれば、答えを待つ間の見せ方を開発者に相談する。

## 重なりの約束

どちらが先に着地しても成り立つ形で書く。実装の時期は重ねず、始めるときに `/kiro-validate-design` で今のコードとのずれを確かめる。

| spec | 重なる所 | 約束 |
|---|---|---|
| `master-folder-resolve` | `catalog.rs`・`boot_config.rs`・`boot_resolve.rs`・`shell_id.rs`・`SwitchBuildRequest::Shell` | ゴーストの記憶と `ghost/master/descript.txt` を読む関数（`recommended_balloon_keys`・`read_shell_balloon`・`choose_boot_shell`・`BalloonWishes::read`・`decide_dress_up`）は、後に着地した側が `&GhostHome` を受ける形にする。`shell_standard_balloon_keys`・`companion_balloon`・`balloons_for`・`shell_key` は、シェルかゴーストの入れ物のフォルダのまま使う。最後の手段の既定のゴーストは `GhostHome::locate`、着替えは席の `home` を使う。この spec は `ghost/master` を自分で組まない |
| `ghost-uuid` | `boot_resolve.rs` の `find_balloon_by_name` | `NameKey::Name` は必ずこの関数で引く。UUID の照合も `uuid_matched` の記録も、あちらの実装がそのまま効く。UUID のテストは後に着地した側が、シェルの `balloon` と `recommended.balloon` に足す。`SkinCandidate` に足される `uuid` は、`decide_dress_up` が一覧の値を写す |
| `composite-shell` | `SwitchBuildRequest::Shell`・`switch_assets.rs`・`frame/switch.rs` | 欄は互いに独立（根の並びと `next_balloon`）。シェルの資産の失敗は今までどおり `Err`。バルーンの指定は、合成シェル自身のフォルダだけから読む |
| `balloon-font-file` | `finish_balloon` | フォントの置き場の入れ替えは `finish_balloon` の中に置く。着替えの 2 段目も同じ関数を通るので、足す所は 1 つ。関数の場所は `frame/switch_finish.rs` に移る。バルーンの資産に足される欄は `BalloonSwap.assets` で運ばれる |
| `currentghost-property-others` | `finish_shell`・`set_shell_dir`・`install_scope_props` | 値の入れ替えは今の関数の中に置く。2 つのイベントは両方の後始末の後なので、返事を作る SHIORI は新しい値を読む。2 段の間の数フレームは、新しいシェルと古いバルーンの値になる |
| `balloon-directional-offset-keys` | `finish_shell` と「後始末の前か」の答え | 「切り替えの型」の節に書いた見方で答える |
| `seriko-missing-surface-default` | `split` のシェルの腕 | あちらは `fallback` の欄、こちらは `next_balloon` の欄だけを触る |
| `balloon-canon-residue` | `SerikoReplace::Balloon` の `policies`・`finish_shell` の後の向きの相・遅れて届いた面の扱い | この spec の 2 段目は `finish_shell` の後、同じフレームで頼む。向きの相は、切り替えが `Committed` の間はスコープの印を残すだけにし、材料を送らない。送ると、古いバルーンの語で作った材料が、バルーンの依頼の後に seriko へ届く。遅れて届いた面を捨てない判定は、2 段目も `kind=Shell` のままなので、`kind` でなく `Committed` を見る。2 段目の荷物の `policies` は、**新しいシェルの既定の面と側**（左右と台本の向き）に、新しいバルーンの語を合わせて組む。前のシェルの材料は使わない（あちらの設計の「Revalidation Triggers」の約束）。2 段目は `finish_shell` の後に頼むので、新しいシェルの値がそろっている。後に着地した側が合わせる |
| `network-update-canon-order` | `resolve_balloon` の段 3・4 を抜き出す `declared_balloon`・入口の `ghost_switch::yield_auto_update` | `declared_balloon` は `pick_named(ghost_steps)` で作り、先頭の段に推奨の指定を置く。履歴とシェルの指定は、更新の対象を選ぶ所へ入れない。入口の順は、切り替え先を決める → `yield_auto_update` → `decide_dress_up` → `accept_skin_with`。後に着地した側が合わせる |
| `network-update-canon-order` | 印 `BUSY_UPDATE_RUNNING`・`reload.rs`（追加の範囲） | リセットを始める判定は、印 `ghost_switch::BUSY_UPDATE` を `is_busy` で見る。あちらが判定を分けた後は、「更新が動いているか」を答える方を使う。`ReloadInFlight::reset` は、更新の読み直しの終わりの知らせとは独立。`areka.update.*` の鍵は areka 全体の値なので、`reset_class` では残す |
| `ghost-material-metadata` | `PersistKey::ActorSwap`（追加の範囲） | ゴーストの記憶に入る利用者の選択なので、`reset_class` では消す。後に着地した側が腕を足す |
| `ghost-uuid` | 推奨の判定（追加の範囲） | `recommended.ghost` は `resolve_switch_target`、`recommended.balloon` は `find_balloon_by_name` で引くので、UUID もそのまま当たる。テストは後に着地した側が足す |
| `balloon-delete` | `AskDesk`・読み手・鎖の引数・切り替えの入口・`request_ghost_reset` | この spec が先に着地する。削除の間の断りは、あちらが入口（シェルとバルーンの切り替え・ゴーストの切り替え・読み直し・呼び出し・インストール・更新）とリセットの判定に後から足す。鎖の引数 `running` も、あちらが「候補から外すフォルダ」と合わせて 1 つの型にまとめる。この spec は、そのための口や欄を先に作らない |
| `script-impact-tiers` | なし | あちらは段の表と記録だけで、タグを止めない。推奨の警告は段を見ない |
| `script-consent-window` | 尋ねる画面 | 同意の窓は WinUI を待つ形で、この spec は `AskDesk` を使う約束をしない。`\![change,balloon]` で同意と推奨の警告が続けて出ないように、後に着地した側が順を決める |
| `config-parse-diagnostics` | `catalog.rs` のキーの読み手・読むキーの表 | この spec が読み始めるのは、シェルの `balloon`・`default.balloon.path`、ゴーストの `recommended.balloon`・`recommended.balloon.path`、バルーンの `recommended.ghost`・`recommended.ghost.path` の 6 つ。後に着地した側が、読み手を `Descript` の形にそろえ、6 つを「読む」にする |
| `audit-app-leftovers`・`timer-raise-directives`・`file-watch-directives` | `ghost_switch_boot.rs` の `take_down`（引数と中身） | この spec が触るのは、`switch_to` の中の窓を閉じた後の 1 行と、`boot_into` のバルーンを決める 1 行だけ。どちらが先でもよい。予約の片付け（`settle_for_restart`）は `take_down` の中なので、記憶を消すより前に済む |
| `reactor-compact-settings` | 設定の窓 | 触らない（リセットの入口はメニュー） |
| `audit-app-leftovers` | `areka/src/menu/`・`install/` のテストの記録の濾し方 | 新しいテストは初めから共有の `events_named`・`count_event` を使う |
| `double-boot-guard` | `alert.rs` | あちらは場面 `AlertScene` を、こちらは種類 `Dialog` と口を足す |
| `shell-tooltip` | `SwapFinish::Shell`・`accept_skin_with`・`finish_shell` | 欄は互いに独立（`tooltips` と `next_balloon`） |
| `network-update-canon-order`・`ghost-material-metadata` | `persist/mod.rs`・`keytable.rs`・`alert.rs` | 別々の鍵を足すだけ |
| `install-package-type`・`property-catalog-lists`・`ghost-material-metadata` | `resolve_boot_with`・`catalog.rs` | 触る関数が違う。`resolve_boot_with` でこちらが変えるのは、最後の手段を呼ぶ 1 行の引数だけ |

`frame/switch.rs` を分けると、上の spec の設計が書いた行番号はずれる。関数の名前は変えない。

## 文書と台帳

| ファイル | 変えること | 要件 |
|---|---|---|
| `doc/compat-architecture.md` §8 | 段の並びの行（今の 439 行）とゴーストの `balloon` の行（440 行）を新しい順に直す。今のシェル自身への切り替えの行（378 行）と切り替えの失敗の行（383 行）に、バルーンの扱いを足す。「シェルに紐づくバルーンとシェルの履歴」の行を足し、要件 1.1・3.1・3.7・3.9・4.1・5.1・5.4・5.7・6.1 の決めを書く。測定で変わった所は、変わった後を書く | 7.1 |
| `doc/ukadoc-coverage/ledger/assets.toml` | `descript_ghost` の `balloon`・`default.balloon.path` と `descript_install` の `*.directory` の備考を直す。`descript_ghost` の `recommended.balloon`・`recommended.balloon.path` と、`descript_balloon` の `recommended.ghost`・`recommended.ghost.path` を `implemented` にし、尋ねる場面を書く。`report/` は道具で作り直す | 7.2 |
| `doc/freeshell.md` | 「バルーンを同梱する」に、最初の 1 個が標準バルーンになることと `descript.txt` の 2 つの書き方を足す。4 章に、バルーンの履歴はゴーストの記憶に入ることを足す | 7.4 |
| `dist/README.txt`（説明がマニュアルへ移っていれば、その章） | メニューの「シェル」の項に、バルーンも替わりうることと、選んだバルーンがシェルごとに覚えられることを書く。「記憶の置き場」のゴーストの記憶の行に、シェルごとのバルーンを足す | 7.5 |

追加の範囲の文書:

| ファイル | 変えること | 要件 |
|---|---|---|
| `doc/compat-architecture.md` §8 | 「推奨の警告」「設定のリセット」の 2 行を足す。「メッセージボックスを出さない」決まりの例外（操作の前に尋ねる画面と、リセットを行えなかった知らせ）も書く | 7.6 |
| `dist/README.txt`（かマニュアルの章） | メニューの「このゴーストの設定を初めに戻す…」、推奨の警告、リセットで消える物と残る物 | 7.7 |
| `doc/freeshell.md` | 推奨の指定では、ほかのバルーンを選ぶたびに警告が出ることと、推奨をむやみに書かないこと | 7.8 |

**台帳の持ち主**: `owner` と `owner_count` の登記は、実装を始めるときに行う。

**ソースに書く URL**: 推奨の 4 つの鍵（ゴーストの 2 つとバルーンの 2 つ）は正典の写しに在るので、写しの URL で `// ukadoc: <URL>` と書き、台帳の備考の「根拠の場所」に載せる（`implemented` の行には、この URL が要る）。シェルの 2 つの鍵は写しに無いので `// 正典: <URL>` と書く。`// ukadoc:` と書くと検査が赤になる。書くのは `catalog.rs` の `shell_standard_balloon_keys` の上だけにする。

**完了のときの手順**（要件 7.3）:
1. `doc/ukadoc-coverage/catalog.toml` を、シェルの `balloon`・`default.balloon.path` で引く。
2. 在れば、台帳に 2 行（`implemented`・持ち主はこの spec）を足し、`正典:` を写しの URL の `ukadoc:` に替え、`report/` を作り直す。
3. 無ければ、足す 2 行・状態・持ち主と、`catalog.rs` の `正典:` を `ukadoc:` に替えることを `.kiro/specs/ukadoc-catalog-refresh/brief.md` へ書く。書くのは実装のときで、この文書だけの段では触らない。
4. `roadmap.md` に `balloon-delete` の行（この spec の後・9〜10 タスク）が在るかを確かめ、無ければ足す。

## 作る順

1. SSP の測定 6 点。
2. `frame/switch.rs` から後始末を動かす（中身は変えない）。
3. 鍵と読み手（`areka-sylphya`・`areka-ghost`）。
4. 段の一覧と起動の鎖、記録しない問い。
5. 履歴の書き分け。
6. 着替え: 資産づくり、2 段の進み方、入口。入口を最後につなぐので、途中の版では着替えが今のまま動く。
7. 尋ねる机と `alert.rs` の種類。
8. 推奨の警告。
9. 設定のリセット（5 の後）。
10. **2 段の間の長さを実機で測る**（6 の後）。バルーンも替わる着替えをリリースの組み立てで 10 回以上行い、`stage_gap_ms`・`since_commit_ms`・入口の `elapsed_ms` を `research.md` に書き、目でも見る。新しいシェルと古いバルーンの組が見て分かるなら、完了にする前に開発者へ報告し、同時に替える形（X2）をこの spec で作るかを決めてもらう。
11. 文書と台帳。

3〜5 と、6 の資産づくりは別々のファイルなので並べられる。8 と 9 は 7 の後なら並べられる。

**タスクの見積もり: 25〜28**。1 本の spec の上限 30 に収まる見込みである。

| まとまり | 見込み |
|---|---|
| SSP の測定 | 1 |
| 着替え・履歴・起動（要件 1〜6） | 12 |
| 2 段の間の長さの測定 | 1 |
| 尋ねる机 | 1 |
| 推奨の警告（要件 9） | 4〜5 |
| 設定のリセット（要件 11） | 4〜5 |
| 文書と台帳（要件 7） | 2〜3 |

2 段の間が目立ち、X2 をこの spec で作ると決まったときは、この見込みの外になり、30 を超えうる。

## Performance

着替えの入口で、`descript.txt` 2 つ・`install.txt` 2 つ・記憶 1 つ・バルーンの一覧の読みが UI のスレッドに増える。かかる時間は測っていない。`dress_up_balloon_decided` の `elapsed_ms` と `skin_switch_done` の `since_commit_ms` で、実装のときに実機で測って `research.md` に書く。

## Risks

- **見た目の変化**: ゴーストに標準バルーンが在ると、何も指定の無いシェルへの着替えでも、バルーンがそれに替わる。前の版で選んだバルーンは履歴に写さないので、最初の着替えで替わりうる。要件で決めた動きで、利用者向けの説明に書く。
- **2 段の間**: 新しいシェルと古いバルーンが数フレーム並ぶ。実機で目立てば、この spec を完了にする前に開発者へ報告し、1 つの荷物で同時に替える案（research.md の X2）をこの spec で作るかを決めてもらう。
- **片方だけの切り替えにも触れる**: イベントを送る時が `settle_after_switch` の後に動く。今のテストを残して、数と順が変わらないことを確かめる。
- **リセット**: 消した記憶は戻せない。尋ねる画面に消える物を全部挙げる。
- **推奨の警告**: 推奨を書いたゴーストでは、バルーンを選ぶたびに出る。ukadoc も「みだりに指定しないこと」と書く。
- **未確認**: 組み立てとテストの全部、SSP の 6 点、入口の読みと 2 段の間の時間。

## 設計の話し合いで決めたこと

2026-12-23。追加の範囲（要件 9〜11）を引き受けることは開発者が決めた。残りの議題の判断は、開発者の指示で親セッションが行い、下の 6 件を推奨案で確定した。

| # | 決めたこと | 採らなかった案 |
|---|---|---|
| 1 | シェルの段とバルーンの段の間の数フレームのずれを許す。実機で長さを測るタスクを置き、目立てば完了の前に開発者へ報告して、同時に替える形をこの spec で作るかを決めてもらう | 初めから同時に替える。seriko のアクターと表示の橋渡しが変わる |
| 2 | 履歴の鍵は、シェルごとに 1 件の 64 ビットの値にする。どのシェルかは書いたときの記録に残す | 読める一覧を 1 件にまとめる。続けて書くと片方を失いうる |
| 3 | 着替えの記録は決めた時点で 1 件残し、実際に替わったかは `skin_switch_done` に載せる | 最後に 1 件だけ残す。中断すると決めた内容が残らない |
| 4 | 片方だけの切り替えも、`settle_after_switch` の後にイベントを送る | 今の位置を保つ。流れが 2 本になる |
| 5 | エイリアスのシェルと、同じ名前のゴーストの中のシェルは、履歴を分ける | 名前で共有する。作者の試しの選択が普段の記憶に混ざる |
| 6 | 着替えの前に、記憶の書きを UI のスレッドで最大 1 秒待つ | 待たない。直前の選択を見落とすことがある |

同じ日に、開発者が「分けてダイアログも可」と決めた。これにより、バルーンの削除（要件 10）を spec `balloon-delete` へ移し、操作の前に尋ねる画面と行えなかった知らせにダイアログを使うことを確定した。
