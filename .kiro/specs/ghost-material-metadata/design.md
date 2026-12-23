# Design Document: ghost-material-metadata

## Overview

**Purpose**: 素材（ゴースト・シェル・バルーン・劇）を 1 つの文字列（素材 ID）で指し、決まった順で 1 つのフォルダに決める。素材の作者が `descript.txt` に書いた支援先・「借りないで」の印・アクターの差し替えの宣言を読み、利用者には「情報」メニューで作者と利用条件を見せる。遊ぶ人がアクターのシェルを差し替えた選択を覚え、出すシェルと大きさの比を答える。

**Users**: 演劇の作者は素材 ID と `actor*` の宣言を書く。素材の作者は `supporturl`・`borrowable` を書く。利用者は「情報」→「作者」「利用条件」を使う。`composite-shell`・`shell-multi-compose`・差し替えを選ぶ画面の spec は、この spec の関数を呼ぶ。

**Impact**: 目録の素性（`Identity`）が 7 項目から 11 項目に増える。シェル専用だった 3 段の識別子が 4 種類の素材で共通になる。ID も新しいキーも無い素材の動きは変えない。

この設計は Linux のクラウドのセッションで書いた。**Windows のビルド・テスト・実機の動き・SSP の動き・処理時間は確かめていない**。確かめていない値は「Windows で測る値」の節にまとめ、測ることを最初のタスクに置く。

### Goals
- 素材 ID の読み書き・探す順・かぶり・未導入・「借りないで」を、絵も World も要らない関数で持つ。
- 作者の案内（作者のページ・支援先・取得先・利用条件）を、着地した日から「情報」メニューで使える。
- 呼び手がまだ無い部品（借りる判定・アクターの宣言・選択の記憶・比）を、決定論のテストで固めた関数と狭い口にし、呼ぶ spec を名指しする。
- 作る順を 2 段にする。先に要件 1〜8 と 13、後に要件 9〜12。

### Non-Goals
- 舞台に役者を描くこと、`\![actor,enter,…]` の引数を受けること、比を拡大率に掛けること（`shell-multi-compose`）。
- 差し替えを選ぶ画面（結果を描く側の spec）。
- UUID の計算と照合（`ghost-uuid`）、`play/` の目録と劇の起動（`play-package`）、master フォルダの解き方（`master-folder-resolve`）。
- 新しいキーを SHIORI のプロパティに見せること（`property-catalog-lists`）。
- 表示の側の既定のサーフェスの読み元を直すこと（次の棚卸へ渡した 3 番）。
- `pasta_check` の変更。

## Boundary Commitments

### This Spec Owns
- 素材 ID の文法（種別・親・id・`%` の逃がし）と、その読み書き。
- 3 段の識別子（`id` → `directory` → フォルダ名）を 4 種類の素材へ当てる関数。
- 探す順（置き場の並び・識別子 → フォルダ名の 2 段の当て方・エイリアス・親の決め方）と、答えの 4 区分（当たり・未導入・借りないで・`descript.txt` が読めない）。
- かぶりの検出と、その記録を 1 度に抑える仕組み。
- 新しいキー `supporturl`・`borrowable`・`depend*`・`actor*.name`・`actor*.swappable`・`actor*.require.surface` の読み手と、書き方に合わない値の扱い。
- 「借りないで」の判定。
- `Identity` の 4 項目の追加。
- 「情報」→「作者」「利用条件」の項目と、URL を開く入口（出どころの印つき）。
- 今借りているシェルを知らせる口（知らせるのは借りる側の spec）。
- アクターの宣言の解釈、相手への要求の検査、選択の記憶の書式と置き場、出すシェルの決め方、大きさの比の計算。
- 借りた素材の状態をしまうフォルダの決め方（中身は決めない）。
- 作者向けの文書 `doc/material-metadata.md`、対応表の行、`dist/README.txt` と `doc/settings-map.md` の直し。

### Out of Boundary
- 借りたシェルを読み込んで描くこと、比を掛けること、状態（着せ替えなど）の中身。
- 差し替えを選ぶ画面と、その画面を開く入口。
- `areka-emo-present` の `composite-shell` の読み込みに判定をつなぐ口の形（`composite-shell` が決める。この spec は、上の層から呼べる関数を用意する）。
- `play/` の走査、劇の master フォルダの決め方。
- `\![change,shell,…]`・`\![change,balloon,…]`・`\![change,ghost,…]` の探し方（名前とフォルダ名のまま）。
- `areka.compose`・`areka.colorspace` の読み方（キーの大小を区別するまま）。
- メニューの枠組み（`menu/mod.rs` の `Frame`・`plan.rs`・`describe.rs`）。

### Allowed Dependencies
- クレートの向き: `areka-parsers` ← `areka-ghost` ← `areka-placement` ← `areka-runtime` ← `areka-session` ← `areka`。`areka-emo-present` は `areka-parsers` と `areka-emo-compose` だけを知る。この向きに逆らう依存を足さない。新しい外部の依存は足さない。
- `areka-ghost` の新しいファイルは、`areka-parsers`・`areka-sylphya`（`profile_areka_root` 経由）・`tracing` だけを使う。絵・COM・World を使わない。
- `areka-sylphya` には、覚える鍵を 1 つ足すだけにする。
- `popup-menu-redesign`（PC で実装済み・`main` に未着地）が `MenuItem` の形を変える。メニューの実装は、その着地の後に行い、`MenuItem` の組み立てをその形に合わせる。
- `master-folder-resolve` が先に着地していれば、master フォルダはその関数で引く。着地していなければ `ghost/master` と書き、引く所を `material_ident.rs` の 1 関数に閉じる。

### Revalidation Triggers
- 素材 ID の文法、`Lookup`（答えの 4 区分）、`Borrower` の形が変わる → `composite-shell`・`shell-multi-compose`・`areka-usage-stats`・外の U1。
- 新しいキーの名前か値の書き方が変わる → pasta（`pasta_check`）・`property-catalog-lists`・作者向けの文書。
- `Identity` の項目が変わる → `ghost-uuid`・`property-catalog-lists`・`master-folder-resolve`。
- 選択の記憶の鍵 `areka.actor.swap` か書式が変わる → 差し替えを選ぶ画面の spec。
- `ShellFacts`（表情と側の事実の口）が変わる → `composite-shell`・`shell-surfaces-split-files`（別名の集め方を変える spec）。
- SSP が知らないキーを読み飛ばさないと分かった → この spec の要件 5 から決め直す（骨組みが変わる）。

## Architecture

### Existing Architecture Analysis
- 目録（`crates/areka-ghost/src/catalog.rs`）は、呼ばれるたびにフォルダを読む。ためておく表は無い。`descript.txt` は `parse_kv_lowercased` で読み、キーは小文字、値が空のキーは無い。
- 3 段の識別子は `shell_id.rs` の `resolve` にある。引数は「`descript.txt` の `id` の値」と「`install.txt` を持つフォルダ」だけで、シェルに固有の所は型の名前だけである。
- 根の並びは `catalog_roots.rs` の `merge` が「エイリアス → 根の順」に並べる。`list_ghosts`・`list_balloons` は最後にフォルダ名で並べ直すので、「根の並びで先」を選ぶ用途には使えない。
- 記録は、判断の関数が値を返し、`areka-session/src/roots/report.rs` が起動・インストール・並びの変更の 3 つの場面で出す形が先例である。
- URL は `areka_session::readme::opener` の専用のスレッドが `ShellExecuteExW` で開き、失敗は記録だけにする。行き先（`Destination`）は `tag` の欄を持つ。
- 表情の別名は `areka_emo_compose::SurfaceKeys`（`character_alias`・`surface_name`）が持ち、面の番号は `EmoWorld::surface_ids` が返す。どちらも絵を復号せずに `EmoWorld::build_with_images_quiet` で作れる。
- 覚える値は sylphya の `PersistKey`（`Copy`・文字列を持てない）で、層ごとの `<根>/sylphya.sqlite` に入る。読み取りだけの走りと、書けないときの扱いは sylphya が持つ。
- 1 ファイル 1,000 行の上限がある。`catalog.rs` 636・`catalog_roots.rs` 605・`shell_target.rs` 992・`boot_config.rs` 811。新しい働きは新しいファイルに置く。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    subgraph parsers[areka-parsers]
        MatId[material id]
        MatKeys[material keys]
    end
    subgraph ghost[areka-ghost]
        Ident[material_ident]
        Store[material_store]
        Lookup[material_lookup]
        Borrow[material_borrow]
        Clash[material_clash]
        WriteId[material_write]
        State[material_state]
        Swap[actor_swap]
        Cand[actor_swap_candidates]
        Catalog[catalog Identity]
    end
    subgraph present[areka-emo-present]
        Inv[shell_target_inventory]
    end
    subgraph placement[areka-placement]
        Facts[shell_facts]
        Ratio[actor_swap_ratio]
    end
    subgraph session[areka-session]
        Report[roots material_report]
        OpenUrl[readme open_url]
        Borrowed[borrowed_shells]
        Port[actor_swap port]
    end
    subgraph app[areka]
        Sheet[menu author_sheet]
        AuthorFrame[menu author_frame]
        TermsFrame[menu terms_frame]
    end
    MatId --> Lookup
    MatKeys --> Catalog
    MatKeys --> Swap
    Ident --> Store
    Store --> Lookup
    Lookup --> Borrow
    Lookup --> WriteId
    Borrow --> Cand
    Swap --> Cand
    Inv --> Facts
    Facts --> Port
    Ratio --> Port
    Cand --> Port
    Borrow --> Port
    Clash --> Report
    Catalog --> Sheet
    Borrowed --> Sheet
    Lookup --> Sheet
    Sheet --> AuthorFrame
    OpenUrl --> AuthorFrame
    Sheet --> TermsFrame
```

**Architecture Integration**:
- 採った形: 下の層に「値を返す関数」、上の層に「World と記憶と記録」を置く。`research.md` 4.1 の案 C（識別子は共通の関数に寄せ、ほかは新しいファイルに分ける）に当たる。spec は分けない。
- 責任の分け方: 文字列の読み書きは `areka-parsers`。フォルダを読んで素材を決めるのは `areka-ghost`。シェルの中身（表情・高さ）を知るのは `areka-emo-present` と `areka-placement`。記憶・記録の場面・World は `areka-session`。メニューは `areka`。
- 保つ形: 目録は毎回読む。失敗は `warn!` 1 行で、メッセージボックスを出さない。テストは同じフォルダの `*_tests.rs`。
- 新しい部品の理由: 「Components and Interfaces」の表の Intent に書く。
- steering との整合: `structure.md` のクレートの向きと 1,000 行の上限、`tech.md` の「新しい依存を足さない」を守る。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| 文字列の読み書き | Rust（`areka-parsers`・std だけ） | 素材 ID と新しいキー | 新しい依存なし |
| 素材の解決 | Rust（`areka-ghost`・`tracing`） | 識別子・探す順・印・宣言・出すシェル | 絵・COM・World を使わない |
| シェルの事実 | `areka-emo-present`・`areka-emo-compose`（今の版） | 面の番号と別名 | 絵を復号しない |
| 高さ | `areka-placement` の `measure_char_native` | 既定のサーフェスの高さ | COM と WIC が要る。Windows だけ |
| 記憶 | `areka-sylphya` の `PersistKey`（sqlite） | 差し替えの選択 | 鍵を 1 つ足す |
| メニュー | `areka` の `menu/`（WinUI3 と Win32） | 「作者」「利用条件」 | `popup-menu-redesign` の後に実装 |

### 設計で決めたこと（`research.md` 9.2 の 12 件）

| 番号 | 事柄 | 決め | 理由 |
|---|---|---|---|
| 1 | 目録を毎回読むか、表を持つか | 毎回読む。識別子と置き場の表は、メモリーにもファイルにも持たない | 要件 4.5・4.6・6.9 が、作り直しの呼び忘れなしに成り立つ。今の目録と同じ作りである。素材を引くのは、起動・アクターの登場・メニューを開いたときで、回数が少ない |
| 2 | 選択の記憶の書式 | sylphya の鍵 `areka.actor.swap`（`PersistScope::Ghost`）1 つに、全部のアクターを 1 本の文字列で入れる。1 行が 1 アクターで、`逃がした名前=素材 ID,側` と書く | `PersistKey` は文字列を持てないので、アクターの名前を鍵に入れられない。名前の大小と記号をそのまま保てる。読み取りだけの走りと、書けないときの扱いを sylphya に任せられる。先例は `areka.baseware.roots` |
| 3 | 借りた素材の置き場のフォルダ名 | `<借りた側の master>/profile/areka/borrowed/<種別>/<親の名前>/<素材の名前>/`。名前は今の `memory_folder`（`id-…`）で作り、親と素材を別の段にする | 親と素材を 1 つの名前につなぐと、識別子が `foo/default` の最上位のシェルと同じ名前になる（`research.md` 2.2 の 5）。`borrowed/` を分けるので、最上位のシェルの今の場所（`…/shell/id-…`）と混ざらない |
| 4 | 識別子の型の名前と `shell_id` の残し方 | 型は `Ident`・`IdentSource`（`material_ident.rs`）。`shell_id.rs` は残し、`ShellId`・`ShellIdSource` を型の別名に、`shell_id()` を共通の関数の呼び出しにする。`memory_folder`・`shell_memory_root` はそのまま | 3 段の決まりが 1 か所になる。今の呼び手とテストは名前を変えずに通る。最上位のシェルの識別子と記憶のフォルダ名は変わらない（要件 1.6） |
| 5 | 記録を 1 度に抑える所 | 2 つに分ける。⑴ 最上位のかぶりと、キーの値の警告は、判断の関数が値で返し、`areka-session` が起動・インストール・更新・置き場の変更の 4 つの場面でだけ記録する。メニューが読む目録は記録を出さない。⑵ 入れ物の中のかぶり（指されたときに出す）は、`MaterialNotes`（出した鍵の集まり）で 1 度に抑え、同じ 4 つの場面で空にする | ⑴ は `report.rs` の先例と同じで、覚える物が要らない。⑵ だけは「指されたとき」に出すので、覚える物が要る。`MaterialNotes` は引数で渡すので、テストは毎回新しい物を使えて、並んで走っても結果が変わらない |
| 6 | 素性に識別子を入れるか | 入れる（要件 7.1）。`Identity.ident` に値と段を持つ | 要件のとおり。`id` の無い素材では `install.txt` も読むので、読む時間を最初のタスクで測る |
| 7 | 別名の集め方の置き場 | `areka-emo-present` の `shell_target_inventory.rs` の 1 か所。`shell_target.rs` の読み込みと同じ関数を同じ順で呼び、絵を復号せずに面の番号と別名（`SurfaceKeys`）を返す | 別名を混ぜる処理は今 `areka-emo-present` の中にしか無い。同じファイルの子モジュールに置けば、`composite-shell`・`shell-surfaces-split-files` が集め方を変えたときに、検査も同じ結果になる |
| 8 | `composite-shell` へ判定を渡す形 | `areka-ghost` に `borrow`（探す順と印の判定を 1 回で行う関数）を置く。`areka-emo-present` からは呼べないので、`areka-ghost` を知る上の層（`areka-placement` より上）が `borrow` を呼び、解けたフォルダを読み込みへ渡す。口の形は `composite-shell` が決める | クレートの向きを変えない。判定が 1 つの関数に入っているので、探す順だけを通して印を通さない呼び方ができない |
| 9 | 高さを測る時機 | アクターが登場したときに、役者を描く側が 1 回測り、アクターが出ている間はその値を持つ。この spec は、比を計算する関数と、フォルダから 1 つの側の高さを測る関数を用意する。比は覚えない | 差し替えたシェルは、描く側がどのみち読み込む。作者の指定のシェルだけを、測るために読む。値をファイルに覚えると、シェルが更新されたときに古い値になる |
| 10 | URL を開く口の出どころの印 | `areka_session::readme::open_url(world, seat, url, tag)` を足す。`http://`・`https://` だけを通し、`tag` を `Destination.tag` に入れる。`tag` は `menu:author:page`・`menu:author:support`・`menu:author:source` | 今の `open_link` は `mailto:` も通し、`tag` が説明書のリンク用の固定の値である。開く処理そのもの（専用のスレッドと記録）は今のまま使う |
| 11 | キーの大小の扱いを先例にも当てるか | 当てない。新しい 6 つのキーは大小を区別しない（要件 5.4）。`areka.compose`・`areka.colorspace` は今のまま区別する | 要件の「変えないこと」に、2 つのキーの読み方がある。新しいキーは目録と同じ `parse_kv_lowercased` の道で読むので、区別しない方が自然である |
| 12 | 素材 ID の種別の大小と、番号の細部 | 種別は大小を区別せずに読み（`Shell:` も通す）、書くときは小文字にする。`%25`・`%2F`・`%3A`・`%2C` の 16 進も大小を区別しない。この 4 つ以外の `%` は、その字のまま読む。番号は 10 進の数字だけで、先頭の 0 を許し、`u64` に入らない番号のキーは知らないキーとして読み飛ばして警告を残す | 識別子（要件 1.3）とキー（要件 5.4）が大小を区別しないので、種別だけ区別すると手で書く人が迷う。書く側は `%` を必ず `%25` にするので、読む側が緩くても読み戻し（要件 2.7）は崩れない |

### Windows で測る値（仮の答えと、外れたら直す所）

| 事柄 | 仮の答え | 外れたら直す所 | 骨組みが変わるか |
|---|---|---|---|
| SSP が `descript.txt` の知らないキー（`supporturl`・`borrowable`・`depend0`・`actor0.name` ほか）を読み飛ばすか。ゴースト・シェル・バルーンの 3 種類 | 読み飛ばす | キーを `descript.txt` に書く形そのもの。要件 5.8 のとおり、ここで止めて開発者に報告し、書く場所を決め直す。`material/keys.rs` の文字列の読み手は残せるが、`Identity` の読み元と要件 5・6・8・9 の前提を直す | **変わる** |
| 素材が多い根（100 体ほど）で、目録と `log_material_survey` に掛かる時間。`id` の無い素材で `install.txt` を読む分を含む | メニューを開くときの遅れが、人に分かるほど増えない | ⑴ `Identity.ident` を、要るときに求める関数に替える（`catalog.rs` の `identity` と `author_sheet.rs`）。⑵ 起動のときの調べを、動いているゴーストと最上位の素材だけに絞る（`material_report.rs`） | 変わらない |
| WinUI3 と Win32 のメニューで、4 段（情報 → 作者 → 素材 → 作者のページ）が使いやすく出るか | 出る（計画と記述は再帰で、段の数に上限が無い） | 素材の段をやめ、「作者」の直下に、選べない見出し（名前と作者）と動作の行を並べる。直すのは `author_frame.rs` だけ | 変わらない |
| フォルダから 1 つの側の高さを測る時間（絵の復号を含む） | アクターの登場のたびに測っても、舞台が止まって見えない | 描く側が、測った高さをアクターの名前ごとにメモリーに持つ（`shell-multi-compose` の側）。この spec の関数は変えない | 変わらない |

## File Structure Plan

### Directory Structure
```
crates/areka-parsers/src/
├── material/
│   ├── mod.rs                    # 公開する型と関数をまとめる
│   ├── id.rs                     # 素材 ID の読み書きと % の逃がし
│   ├── id_tests.rs
│   ├── keys.rs                   # supporturl・borrowable・craftmanurl と depend* の読み
│   ├── keys_tests.rs
│   ├── actor_keys.rs             # actor*.name・swappable・require.surface の読み
│   └── actor_keys_tests.rs
crates/areka-ghost/src/
├── material_ident.rs             # 3 段の識別子（4 種類の素材で共通）と master フォルダの引き方
├── material_ident_tests.rs
├── material_store.rs             # 1 つの置き場を読み、識別子 → フォルダ名の順で当てる
├── material_store_tests.rs
├── material_lookup.rs            # 置き場の並び・親の決め方・答えの 4 区分・記録
├── material_lookup_tests.rs
├── material_lookup_parent_tests.rs
├── material_borrow.rs            # 「借りないで」の判定と、借りる入口 borrow
├── material_borrow_tests.rs
├── material_clash.rs             # 最上位のかぶり（3 種類）と MaterialNotes
├── material_clash_tests.rs
├── material_write.rs             # フォルダから、引き直せる素材 ID を作る
├── material_write_tests.rs
├── material_state.rs             # 借りた素材の状態のフォルダ
├── material_state_tests.rs
├── actor_swap.rs                 # ShellFacts の口・要求の検査・選択の書式・出すシェルの決め方
├── actor_swap_tests.rs
├── actor_swap_memory_tests.rs
├── actor_swap_candidates.rs      # あるアクターに選べるシェルと側の一覧
└── actor_swap_candidates_tests.rs
crates/areka-emo-present/src/
├── shell_target_inventory.rs     # 絵を復号せずに、面の番号と別名を読む
└── shell_target_inventory_tests.rs
crates/areka-placement/src/
├── shell_facts.rs                # ShellFacts の実装（既定のサーフェスの順・在る側）
├── shell_facts_tests.rs
├── actor_swap_ratio.rs           # 高さの測りと比
└── actor_swap_ratio_tests.rs
crates/areka-session/src/
├── roots/material_report.rs      # 4 つの場面の記録と MaterialNotes の持ち主
├── roots/material_report_tests.rs
├── borrowed_shells.rs            # 今借りているシェルを知らせる口
├── borrowed_shells_tests.rs
├── actor_swap.rs                 # 差し替えの 5 つの口（記憶の読み書きを含む）
└── actor_swap_tests.rs
crates/areka/src/menu/
├── author_sheet.rs               # 「作者」に並べる中身を組む（World を読むだけ）
├── author_sheet_tests.rs
├── author_frame.rs               # 「作者」の項目と動作
├── author_frame_tests.rs
├── terms_frame.rs                # 「利用条件」のファイルの決め方と動作
└── terms_frame_tests.rs
doc/
└── material-metadata.md          # 作者向けの文書（キーの一覧の変わらない置き場）
```

### Modified Files
- `crates/areka-parsers/src/lib.rs` — `pub mod material;` を足す。
- `crates/areka-ghost/src/lib.rs` — 新しいモジュールの宣言と、`//!` の一覧の行を足す。
- `crates/areka-ghost/src/shell_id.rs` — `ShellId`・`ShellIdSource` を型の別名にし、`shell_id()` と `shell_id_clashes()` を共通の関数の呼び出しにする。`memory_folder` を `pub(crate)` にする。`shell_memory_root` は変えない。
- `crates/areka-ghost/src/catalog.rs` — `Identity` に 4 項目を足し、`identity()` で組む。`//!` と `Identity` のコメントの「7 項目」を直す。
- `crates/areka-ghost/src/catalog_tests.rs` — `Identity` の全項目を書いている 5 か所を直す（797 行。足りなければ新しい `catalog_identity_tests.rs` に分ける）。
- `crates/areka-emo-present/src/shell_target.rs` — 子モジュールの宣言と `pub use` の 3 行だけを足す（992 行 → 995 行）。実装のときに 997 行を越えていたら、`shell_target_inventory.rs` を `lib.rs` の直下に置き、使う 3 つの関数を `pub(crate)` に上げる形に替える。
- `crates/areka-placement/src/descript_window_keys.rs` — `DefaultSurfaces` に、スコープごとの値から作る `pub(crate)` の作り手を 1 つ足す。表示の側の読み方は変えない。
- `crates/areka-placement/src/lib.rs` — 新しいモジュールの宣言。
- `crates/areka-sylphya/src/persist/mod.rs`・`keytable.rs` — `PersistKey::ActorSwap` と、`file("areka.actor.swap")` の行。
- `crates/areka-session/src/roots/report.rs` — `ReportOccasion::Update` を足す。`log_shell_id_clashes` は残し、`material_report.rs` から呼ぶ。
- `crates/areka-session/src/roots/mod.rs`・`lib.rs` — 新しいモジュールの宣言。
- `crates/areka-session/src/readme.rs` — `open_url` と `tag` の定数を足す（364 行）。
- `crates/areka-session/src/boot_config.rs`・`crates/areka/src/install/worker.rs`・`crates/areka/src/roots/edit.rs`・`crates/areka/src/update/worker.rs` — `log_shell_id_clashes` の呼び出しを `log_material_survey` に替える（更新の後は新しく足す）。
- `crates/areka/src/menu/info_frame.rs`・`captions.rs` — 「情報」の子に「作者」「利用条件」を足す。`mod.rs` は、新しいファイルの `mod` の行だけ。
- `crates/areka/src/menu/readme_load.rs` — 1 つのファイルを読んで 1 タブの記述を組む関数を公開する（今の `read_one` を使う）。
- `doc/COMPAT_ARCHITECTURE.md` §8・`dist/README.txt`「■ 右クリックメニュー」・`doc/settings-map.md` 5.6・`doc/ukadoc-coverage/ledger/*.toml`（`craftmanurl` の行の `owner`）。

`popup-menu-redesign` が書き換える範囲と重なるのは `info_frame.rs`・`captions.rs` と `MenuItem` の組み立てだけである。ほかの spec が持つファイルへの直しは、上に挙げた行に限る。

## System Flows

### 素材を探す

```mermaid
flowchart TD
    A[素材 ID を読む] -->|読めない| X1[警告を残し 未導入と答える]
    A --> B{親が書かれているか}
    B -->|無い| C[エイリアス 自分の入れ物 最上位の順に置き場を並べる]
    B -->|在る| D[親を決める]
    D -->|決まらない| N[未導入]
    D --> E[親に結び付いたエイリアスと 親の中の置き場だけを並べる]
    C --> F[置き場を 1 つ取る]
    E --> F
    F --> G{識別子の合う素材が在るか}
    G -->|在る| H[フォルダ名の順で先の 1 つ]
    G -->|無い| I{フォルダ名の合う素材が在るか}
    I -->|在る| H
    I -->|無い| J{次の置き場が在るか}
    J -->|在る| F
    J -->|無い| N
    H --> K{descript.txt が読めるか}
    K -->|読めない| U[descript.txt が読めない]
    K -->|読める| L[当たり]
```

- 1 つの置き場の中で識別子に当たらなければ、次の置き場へ進む前に同じ置き場をフォルダ名で当てる（要件 3.6）。
- `borrow` は、この流れの「当たり」の後に印を見て、貸さないときは「借りないで」と答える。別の素材は探し直さない。
- 「未導入」「借りないで」の記録は `areka-ghost` の関数が 1 行出す。呼び手は重ねて出さない。

### アクターに出すシェルを決める

```mermaid
flowchart TD
    S[アクターが登場] --> A{宣言が在り swappable が 1 か}
    A -->|いいえ| AU[作者の指定を使う]
    A -->|はい| B{選択の記憶が在るか}
    B -->|無い| AU
    B -->|在る| C[選んだシェルを borrow で引く]
    C -->|未導入 借りないで 読めない| W1[理由を警告に残す 記憶は消さない]
    C -->|当たり| D{側が在り 要求を満たすか}
    D -->|いいえ| W1
    D -->|はい| CH[選んだシェルと側 比は高さの比]
    W1 --> AU
    AU --> E{作者の指定が使えるか}
    E -->|はい| R1[作者の指定 比は 1]
    E -->|いいえ| F{入れ物の既定のシェルが使えるか}
    F -->|はい| R2[既定のシェル 比は 1 警告]
    F -->|いいえ| R3[出すシェルが無い 警告]
```

- 比が 1 でないのは「選んだシェル」の枝だけである。高さが 0 か測れないときは、その枝でも 1 にして警告を残す（要件 11.6）。
- 側を指さずに選んだ記憶は、決めるときに作者の指定の側を使い、その側が選んだシェルに無ければ 0 を使う（要件 10.5）。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|-------------|---------|------------|------------|-------|
| 1.1 | 3 段の識別子 | material_ident | `ident_at` | − |
| 1.2 | 4 種類に同じ決め方 | material_ident | `ident_of_ghost`・`ident_of_leaf`・`master_dir` | − |
| 1.3 | 大小を区別しない | material_store | `fold_key` で比べる | 素材を探す |
| 1.4 | 取った段の記録 | material_lookup | `material_resolved` の記録の `source` 欄 | 素材を探す |
| 1.5 | 読めないファイルは次の段 | material_ident・material_store | `ident_at`・`StoreEntry::Unreadable` | 素材を探す |
| 1.6 | 最上位のシェルの値を保つ | shell_id（直し） | `shell_id`・`memory_folder` | − |
| 1.7 | `id` の無い素材は前と同じ | material_ident・catalog | 今の関数の答えを変えない | − |
| 2.1 | `種別:id` | material id | `MaterialId`・`MaterialKind` | − |
| 2.2 | 親を前に付ける | material id・material_write | `MaterialId.parents` | − |
| 2.3 | 劇の配下の書き方 | material id・material_lookup | `parents` は 0〜2 個 | 素材を探す |
| 2.4 | `%` の逃がし | material id | `escape_segment`・`unescape_segment` | − |
| 2.5 | 読めない ID | material id・material_lookup | `MaterialIdError`・`material_id_unreadable` の記録 | 素材を探す |
| 2.6 | 引き直せる形で書く | material_write | `material_id_of` | − |
| 2.7 | 読み戻すと同じ | material id | `Display` と `parse_material_id` | − |
| 2.8 | 世界で 1 つを保証しない | 作者向けの文書 | − | − |
| 3.1 | 親なしの探す順 | material_lookup | `locate`・`Borrower` | 素材を探す |
| 3.2 | 根の順とフォルダ名の順 | material_store・material_lookup | `stores_for` | 素材を探す |
| 3.3 | 親つきは親の中だけ | material_lookup | `locate` | 素材を探す |
| 3.4 | 親の決め方 | material_lookup | `resolve_parent` | 素材を探す |
| 3.5 | ほかのゴーストの中に当てない | material_lookup | `stores_for` に含めない | 素材を探す |
| 3.6 | 同じ置き場をフォルダ名でも探す | material_store | `find_in_store` | 素材を探す |
| 3.7 | エイリアスを先に | material_lookup | `stores_for` | 素材を探す |
| 3.8 | 最上位のシェルを探さない根 | material_lookup | `holds_shared_shells` を使う | − |
| 3.9 | `menu,hidden` も当てる | material_store | 隠しシェルを除かずに読む | − |
| 3.10 | 未導入の記録と答え | material_lookup | `Lookup::NotInstalled`・`material_not_installed` | 素材を探す |
| 3.11 | 答えの区別 | material_lookup・material_borrow | `Lookup` の 4 つの値 | 素材を探す |
| 3.12 | UUID の照合の段 | material_lookup | 「どこにも当たらない」の直前の 1 か所（`ghost-uuid` がつなぐ） | 素材を探す |
| 4.1 | 同じ根の中のかぶり | material_clash・material_report | `top_level_clashes` | − |
| 4.2 | 違う根のかぶり | material_clash・material_report | `top_level_clashes` | − |
| 4.3 | 入れ物の中のかぶり | material_store・material_lookup | `Found.clash`・`MaterialNotes` | 素材を探す |
| 4.4 | 記録は場面につき 1 度 | material_report・MaterialNotes | `log_material_survey`・`MaterialNotes::clear` | − |
| 4.5 | 起動のたびに今の中身で引く | material_lookup | 表を持たない | − |
| 4.6 | 再起動なしで反映 | material_lookup | 毎回フォルダを読む | − |
| 5.1 | 正典のキーを使う | material keys・catalog | `MaterialFlags.craftmanurl` | − |
| 5.2 | 新しい 6 つのキー | material keys・actor keys | `material_flags`・`borrower_keys` | − |
| 5.3 | 番号の読み方 | material keys・actor keys | `numbered_key` | − |
| 5.4 | キーの大小を区別しない | material keys | 小文字にそろえた表を読む | − |
| 5.5 | 書き方に合わない値 | material keys・material_report | `KeyIssue`・`material_key_invalid` | − |
| 5.6 | 知らないキーを読み飛ばす | material keys | 6 つのキーの形だけを拾う | − |
| 5.7 | キーが無ければ前と同じ | material keys・catalog | 既定の値 | − |
| 5.8 | SSP での測定 | 最初のタスク | 「Windows で測る値」 | − |
| 5.9 | ライセンスのキーを作らない | material keys・terms_frame | キーの表に無い | − |
| 6.1 | 印が無ければ借りられる | material_borrow | `borrow_verdict` | − |
| 6.2 | シェルの `borrowable,0` | material_borrow | `borrow_verdict` | − |
| 6.3 | ゴーストの `borrowable,0` | material_borrow | `borrow_verdict` | − |
| 6.4 | 使い方ごとに分けない | material_borrow | 入口は `borrow` の 1 つ | − |
| 6.5 | 自分のシェルは使える | material_borrow | `Found.owner` | − |
| 6.6 | 値が `0`・`1` でない | material keys | `borrowable_of` | − |
| 6.7 | 貸さなかった記録 | material_borrow | `material_borrow_refused` | − |
| 6.8 | 自分のゴーストの切り替えを制限しない | 今の切り替えの道 | `borrow` を呼ばない | − |
| 6.9 | 更新で付いた印 | material_borrow | 毎回 `descript.txt` を読む | − |
| 7.1 | 素性の 4 項目 | catalog | `Identity` | − |
| 7.2 | ほかの項目を足さない | catalog | `Identity` | − |
| 7.3 | 無い値は「無し」 | catalog・material keys | `Option` | − |
| 7.4 | 並び・隠れ・除外を保つ | catalog | 走査の関数を変えない | − |
| 8.1 | 「情報」→「作者」 | author_sheet・author_frame・info_frame | `author_item` | − |
| 8.2 | 借りているシェルを並べる | borrowed_shells・author_sheet | `BorrowedShells` | − |
| 8.3 | 名前と作者・2 つの URL | author_sheet・author_frame | `AuthorEntry` | − |
| 8.4 | 作者も URL も無い素材 | author_frame | 選べない項目 | − |
| 8.5 | 選んだときだけ開く | author_frame・open_url | `open_url` | − |
| 8.6 | 開けないときは記録だけ | open_url（今の opener） | `open_external_*` の記録 | − |
| 8.7 | `http`・`https` 以外の URL | material keys・open_url | `http_url`・`KeyIssue` | − |
| 8.8 | 「利用条件」 | terms_frame・info_frame | `find_terms_file`・`terms_item` | − |
| 8.9 | 借りた最上位のシェルの利用条件 | author_sheet・terms_frame | `AuthorEntry.terms` | − |
| 8.10 | 未導入の素材と取得先 | author_sheet・material_lookup | `AuthorEntry::Missing` | − |
| 8.11 | 未導入の記録に取得先 | material_lookup | `Borrower.depends` | 素材を探す |
| 9.1 | 1 行 1 項目の宣言 | actor keys | `ActorDecl` | − |
| 9.2 | 名前は大小を区別 | actor_swap | `find_decl` | 出すシェルを決める |
| 9.3 | `swappable,1` だけ | actor_swap | `ActorDecl.swappable` | 出すシェルを決める |
| 9.4 | 要求を全部持つ側だけ | actor_swap | `missing_requirements` | 出すシェルを決める |
| 9.5 | 番号・範囲・名前 | actor keys・shell_facts・shell_target_inventory | `SurfaceReq`・`ShellFacts` | − |
| 9.6 | 名前は書かれたとおり | actor keys・actor_swap | 文字列をそのまま比べる | − |
| 9.7 | 番号を読み替えない | actor_swap | 番号を変える関数を持たない | − |
| 9.8 | 側が在る条件 | shell_facts | `ShellFacts::side_exists` | 出すシェルを決める |
| 9.9 | 同じ名前の宣言 | actor keys | `KeyIssue::DuplicateActor` | − |
| 9.10 | 名前の無い番号 | actor keys | `KeyIssue::ActorWithoutName` | − |
| 10.1 | 5 つの口 | actor_swap port | `swappable_actors`・`spawn_candidates`・`choose`・`reset`・`casting` | − |
| 10.2 | 選択を覚える | actor_swap port・actor_swap | `SwapChoice`・`encode_choices` | − |
| 10.3 | SHIORI に保存も通知もしない | actor_swap port・keytable | `FixedWriterOnly` の行 | − |
| 10.4 | 選べるシェルの一覧 | actor_swap_candidates・actor_swap port | `list_candidates`・`spawn_candidates` | − |
| 10.5 | 側を指さない選択 | actor_swap | `SideChoice::SameAsAuthor` | 出すシェルを決める |
| 10.6 | 登場したときの答え | actor_swap・actor_swap port | `decide_casting`・`casting` | 出すシェルを決める |
| 10.7 | 選択が使えないとき | actor_swap | `CastNote` | 出すシェルを決める |
| 10.8 | 作者の指定も使えないとき | actor_swap | `CastShell::ContainerDefault`・`None` | 出すシェルを決める |
| 10.9 | 元に戻す | actor_swap port | `reset` | − |
| 10.10 | 同じシェルを複数のアクターに | actor_swap | 記憶はアクターごと | − |
| 10.11 | 受け付けない選択 | actor_swap port | `ChooseRefusal` | − |
| 11.1 | 比の式 | actor_swap_ratio | `size_ratio` | 出すシェルを決める |
| 11.2 | 高さの決め方 | actor_swap_ratio | `measure_side_height` | − |
| 11.3 | 既定のサーフェスの順 | shell_facts | `swap_default_surfaces` | − |
| 11.4 | 1 つの差し替えの間は同じ値 | actor_swap_ratio | 引数に表情・着せ替え・拡大率が無い | − |
| 11.5 | 差し替えていなければ 1 | actor_swap・actor_swap_ratio | `CastShell` | 出すシェルを決める |
| 11.6 | 測れなければ 1 | actor_swap_ratio | `size_ratio` | 出すシェルを決める |
| 11.7 | 座標と切り抜きを直さない | actor_swap_ratio | 比のほかを返さない | − |
| 12.1 | 選択は借りた側の `profile/areka/` | actor_swap port・sylphya | `PersistScope::Ghost`・`areka.actor.swap` | − |
| 12.2 | 貸した側に書かない | material_state | `material_state_root` | − |
| 12.3 | 親まで含めて分ける | material_state | `borrowed/<種別>/<親>/<素材>` | − |
| 12.4 | 最上位のシェルは今の場所 | material_state・shell_id | `shell_memory_root` | − |
| 12.5 | 自分の素材とエイリアスは素材のフォルダ | material_state | `StateHome::InMaterial` | − |
| 12.6 | パスを書かない | actor_swap | `SwapChoice` は素材 ID だけ | − |
| 12.7 | 見つからない記憶を残す | actor_swap・actor_swap port | `CastNote::NotInstalled` | 出すシェルを決める |
| 12.8 | 壊れた記憶 | actor_swap | `decode_choices` | − |
| 12.9 | 個人の情報を書かない | actor_swap | 書式の 3 欄だけ | − |
| 13.1 | 作者向けの文書 | `doc/material-metadata.md` | − | − |
| 13.2 | 守ること | 同上 | − | − |
| 13.3 | 印は利用条件の代わりにならない | 同上 | − | − |
| 13.4 | 横の中心がずれる | 同上 | − | − |
| 13.5 | 対応表 | `doc/COMPAT_ARCHITECTURE.md` §8 | − | − |
| 13.6 | 決定論のテスト | 各 `*_tests.rs` | Testing Strategy | − |
| 13.7 | 今の検体が前と同じ | 回帰のテスト | Testing Strategy | − |
| 13.8 | 利用者向けの説明 | `dist/README.txt`・`doc/settings-map.md` | − | − |

## Components and Interfaces

| Component | Domain/Layer | Intent | Req Coverage | Key Dependencies (P0/P1) | Contracts |
|-----------|--------------|--------|--------------|--------------------------|-----------|
| material id | areka-parsers | 素材 ID の文字列と型を行き来する | 2.1〜2.5・2.7 | なし | Service |
| material keys | areka-parsers | 新しいキーを読み、合わない値を値で返す | 5.1〜5.7・5.9・6.6・7.3・8.7 | kv（P0） | Service |
| actor keys | areka-parsers | `actor*` の行を宣言にまとめる | 9.1・9.5・9.6・9.9・9.10 | kv（P0） | Service |
| material_ident | areka-ghost | 3 段の識別子を 4 種類の素材に当てる | 1.1・1.2・1.5〜1.7 | catalog（P0） | Service |
| material_store | areka-ghost | 1 つの置き場から 1 つの素材を選ぶ | 1.3・1.5・3.2・3.6・3.9・4.3 | material_ident（P0） | Service |
| material_lookup | areka-ghost | 置き場の順に探し、4 区分で答える | 1.4・2.3・2.5・3.1〜3.12・4.5・4.6・8.11 | material_store・catalog_roots（P0） | Service |
| material_borrow | areka-ghost | 印を見て貸すかを決める | 6.1〜6.7・6.9 | material_lookup（P0） | Service |
| material_clash | areka-ghost | 最上位のかぶりを数え、記録の 1 度を覚える | 4.1〜4.4 | material_ident（P0） | Service・State |
| material_write | areka-ghost | フォルダから引き直せる素材 ID を作る | 2.2・2.6 | material_lookup（P0） | Service |
| material_state | areka-ghost | 借りた素材の状態のフォルダを決める | 12.2〜12.5 | shell_id（P0） | Service |
| catalog（直し） | areka-ghost | 素性に 4 項目を足す | 7.1〜7.4・5.1 | material keys・material_ident（P0） | State |
| actor_swap | areka-ghost | 要求の検査・選択の書式・出すシェルの決め方 | 9.2〜9.4・9.7・10.2・10.5〜10.8・10.10・12.6〜12.9 | material_borrow（P0） | Service |
| actor_swap_candidates | areka-ghost | 選べるシェルと側の一覧 | 10.4 | material_borrow・material_write・actor_swap（P0） | Service |
| shell_target_inventory | areka-emo-present | 絵を復号せずに面の番号と別名を読む | 9.5 | shell_target の読み（P0） | Service |
| shell_facts | areka-placement | `ShellFacts` を実装する | 9.5・9.8・11.3 | shell_target_inventory（P0） | Service |
| actor_swap_ratio | areka-placement | 高さを測り、比を答える | 11.1〜11.7 | measure（P0） | Service |
| material_report | areka-session | 4 つの場面で記録し、`MaterialNotes` を持つ | 4.1・4.2・4.4・5.5 | material_clash（P0） | Batch・State |
| open_url | areka-session | `http`・`https` の URL を出どころの印つきで開く | 8.5〜8.7 | opener（P0） | Service |
| borrowed_shells | areka-session | 今借りているシェルを受け取る | 8.2 | なし | State |
| actor_swap port | areka-session | 差し替えの 5 つの口 | 10.1〜10.4・10.9・10.11・12.1・12.7 | actor_swap・shell_facts・sylphya（P0） | Service・State |
| author_sheet | areka | 「作者」に並べる中身を組む | 8.1〜8.4・8.9・8.10 | catalog・borrowed_shells・material_lookup（P0） | Service |
| author_frame | areka | 「作者」の項目と動作 | 8.1・8.3〜8.5 | author_sheet・open_url（P0）・`popup-menu-redesign`（P1） | Service |
| terms_frame | areka | 「利用条件」の項目と動作 | 8.8・8.9・5.9 | readme_load・reactor（P0） | Service |

下の `interface` の欄は Rust の署名で書く。細部の名前は実装で変えてよいが、引数と答えの形は保つ。署名に出る `seat: GhostSeatId` は、今のコードが持つ「動いているゴーストの番号」で、アクターとは関係が無い。

### areka-parsers

#### material id

| Field | Detail |
|-------|--------|
| Intent | 素材 ID の文字列と型を行き来する |
| Requirements | 2.1, 2.2, 2.3, 2.4, 2.5, 2.7 |

**Responsibilities & Constraints**
- 形は `種別:区切り 1〜3 個`。区切りは `/` で分け、最後が id、前が親（0〜2 個）である。
- 種別ごとの親の数: `ghost` は 0〜1、`shell`・`balloon` は 0〜2、`play` は 0。越えれば読めない。
- 前後の空白を落とす。種別は大小を区別しない。空の区切りは読めない。
- 逃がすのは `%`・`/`・`:`・`,` の 4 字だけ。書くときは必ず逃がす。読むときは 4 つの形だけを戻し、ほかの `%` はそのままにする。
- fs・記録に触れない。

**Contracts**: Service [x]

##### Service Interface
```rust
pub enum MaterialKind { Ghost, Shell, Balloon, Play }

pub struct MaterialId {
    pub kind: MaterialKind,
    /// 外側の親から順に 0〜2 個。逃がしを戻した値。
    pub parents: Vec<String>,
    /// 逃がしを戻した値。
    pub id: String,
}

pub enum MaterialIdError { NoKind, UnknownKind, EmptySegment, TooDeep }

pub fn parse_material_id(text: &str) -> Result<MaterialId, MaterialIdError>;
impl std::fmt::Display for MaterialId { /* 種別は小文字・4 字を逃がす */ }
```
- Postconditions: 任意の `MaterialId` について `parse_material_id(&id.to_string()) == Ok(id)`（要件 2.7）。
- Invariants: `parents` と `id` は空でない。

#### material keys / actor keys

| Field | Detail |
|-------|--------|
| Intent | 新しいキーを読み、書き方に合わない値を「問題」として値で返す |
| Requirements | 5.1, 5.2, 5.3, 5.4, 5.5, 5.6, 5.7, 5.9, 6.6, 7.3, 8.7, 9.1, 9.5, 9.6, 9.9, 9.10 |

**Responsibilities & Constraints**
- 単独のキー（`craftmanurl`・`supporturl`・`borrowable`）は、目録が既に持つ「キーを小文字にした表」から読む。値が空のキーは表に無いので、書かれていないのと同じになる（要件 6.6 の後半）。
- `borrowable` は `1` → `Some(true)`、`0` → `Some(false)`、ほかの値 → `Some(false)` と問題 1 件（要件 6.6）。
- URL は `http://`・`https://`（大小を区別しない）で始まる値だけを通す。ほかは `None` と問題 1 件（要件 8.7）。
- 番号つきのキーは、復号した文から行の順を保って読む（`parse_kv_with_line`）。`actor01.name` と `actor1.name` は同じ番号で、後の行が勝ち、問題 1 件を返す。
- `depend*` の値は最初の `,` で素材 ID と URL に分ける。素材 ID が読めなければ、その行を無いものにして問題 1 件。URL が `http`・`https` でなければ、URL だけを無いものにして問題 1 件。
- `actor*.require.surface` は `,` で分け、前後の空白を落とす。数字だけ → 番号。`数字-数字`（始めが終わり以下）→ 範囲。ほか → 名前（書かれたとおり）。空の区切りや逆向きの範囲が 1 つでもあれば、そのキーを無いものにして問題 1 件（要件 5.5）。
- `actor*.swappable` は `1`・`0` だけ。ほかは `0` として問題 1 件。
- 同じ名前の宣言は番号の若い方を残し（要件 9.9）、`name` の無い番号は捨てる（要件 9.10）。どちらも問題 1 件。
- 6 つの形に合わないキー（番号の無い `depend`・`actor.name` を含む）は、問題にもせずに読み飛ばす（要件 5.3・5.6）。
- ライセンスのキーは読まない（要件 5.9）。

**Contracts**: Service [x]

##### Service Interface
```rust
pub struct MaterialFlags {
    pub craftmanurl: Option<String>,
    pub supporturl: Option<String>,
    /// None は書かれていない（借りてよい）。
    pub borrowable: Option<bool>,
}
pub fn material_flags(descript: &BTreeMap<String, String>) -> (MaterialFlags, Vec<KeyIssue>);

pub struct Depend { pub number: u64, pub id: MaterialId, pub url: Option<String> }
pub enum SurfaceReq { Id(u32), Range { start: u32, end: u32 }, Name(String) }
pub struct ActorDecl {
    pub number: u64,
    pub name: String,
    pub swappable: bool,
    pub require: Vec<SurfaceReq>,
}
pub struct BorrowerKeys {
    /// 番号の若い順。
    pub depends: Vec<Depend>,
    /// 番号の若い順。同じ名前は 1 つ。
    pub actors: Vec<ActorDecl>,
    pub issues: Vec<KeyIssue>,
}
pub fn borrower_keys(descript_text: &str) -> BorrowerKeys;

pub struct KeyIssue { pub key: String, pub value: String, pub kind: KeyIssueKind }
pub enum KeyIssueKind {
    NotFlag, NotHttpUrl, BadMaterialId, BadRequirement, NumberTooLarge,
    DuplicateNumber, DuplicateActor, ActorWithoutName,
}
```
- Invariants: 6 つのキーが 1 つも無い文からは、既定の値と空の一覧だけが返る（要件 5.7）。

**Implementation Notes**
- `areka-parsers` は crates.io に出す候補のクレートである。新しいキーは接頭辞の無い名前なので、ほかのベースウェアが同じ読み手を使える。
- リスク: `parse_kv_with_line` は `pub(crate)` で、同じクレートの中から使う。公開の範囲は広げない。

### areka-ghost

#### material_ident

| Field | Detail |
|-------|--------|
| Intent | 3 段の識別子を 4 種類の素材に当てる 1 か所 |
| Requirements | 1.1, 1.2, 1.5, 1.6, 1.7 |

**Responsibilities & Constraints**
- `shell_id.rs` の `resolve` をここへ移す。中身は変えない。
- シェルとバルーンは、`descript.txt` も `install.txt` もその素材のフォルダで読む。ゴーストと劇は、`descript.txt` を master フォルダ、`install.txt` を入れ物の最上位で読む。
- `master_dir(container)` は今 `container/ghost/master` を返す。`master-folder-resolve` の関数が在れば、それを呼ぶ。master フォルダを綴るのは、新しいコードではこの関数だけにする。
- `install.txt` が読めないときは、今の `catalog::install_text` が警告を残して次の段へ進む（要件 1.5）。

**Contracts**: Service [x]

##### Service Interface
```rust
pub enum IdentSource { Descript, Install, Folder }
pub struct Ident { pub value: String, pub source: IdentSource }

/// descript の id の値（読めた表から取った物）と、install.txt を持つフォルダ、フォルダ名を取るフォルダ。
pub(crate) fn ident_at(descript_id: Option<String>, install_dir: &Path, folder_dir: &Path) -> Ident;
pub fn ident_of_leaf(dir: &Path) -> Ident;        // シェル・バルーン
pub fn ident_of_container(dir: &Path) -> Ident;   // ゴースト・劇
pub(crate) fn master_dir(container: &Path) -> PathBuf;
```
- `shell_id.rs`: `pub type ShellId = Ident; pub type ShellIdSource = IdentSource; pub fn shell_id(dir) -> ShellId { ident_of_leaf(dir) }`。
- Postconditions: 今の検体のシェルについて、`shell_id` の答えと `memory_folder` の名前は、この spec の前と同じ（要件 1.6）。

#### material_store / material_lookup

| Field | Detail |
|-------|--------|
| Intent | 素材 ID から素材のフォルダを 1 つに決め、4 区分で答える |
| Requirements | 1.3, 1.4, 1.5, 2.3, 2.5, 3.1, 3.2, 3.3, 3.4, 3.5, 3.6, 3.7, 3.8, 3.9, 3.10, 3.11, 3.12, 4.3, 4.5, 4.6, 8.11 |

**Responsibilities & Constraints**
- **置き場**は「ある入れ物の `<種別>/`」「ある根の最上位の `<種別>/`」「エイリアスの並び」のどれかである。エイリアスの並びは 1 つの置き場として扱い、表の順に見る。
- `material_store` は、置き場の直下のフォルダをフォルダ名の順に読み、3 つに分ける: 読めた素材・`descript.txt` が在るのに読めない素材・素材でないフォルダ（`descript.txt` が無い）。読めない素材の識別子は `install.txt` → フォルダ名で求める（要件 1.5）。`menu,hidden` のシェルも除かない（要件 3.9）。
- 1 つの置き場の中では、識別子（`fold_key` で比べる）の合う最初の 1 つを選ぶ。合う物が 2 つ以上あれば、選ばなかったフォルダを答えに添える（要件 4.3）。1 つも無ければ、同じ置き場をフォルダ名（`same_folder_name`）で当てる（要件 3.6）。
- 親の無い ID の置き場の順（要件 3.1・3.2・3.7・3.8）:
  1. その種別のエイリアス。シェルのエイリアスは、借りる側の入れ物に結び付いた行だけ。
  2. 借りる側の入れ物の `<種別>/`。種別が `ghost` のときは、借りる側が劇のときだけ見る（ゴーストの入れ物の `ghost/` は master フォルダの置き場で、ゴーストの置き場ではない）。
  3. 見つかる根を並びの順に、最上位の `<種別>/`。シェルは `holds_shared_shells` の根だけ。
- 親を 1 つ書いた ID（要件 3.3・3.4・3.7）: 親の識別子が借りる側の入れ物の識別子と合えば、借りる側を親にする。合わなければ、種別 `ghost` の親なしの順でゴーストを探す。親が決まったら、「親に結び付いたシェルのエイリアス → 親の `<種別>/`」だけを見る。
- 親を 2 つ書いた ID（要件 2.3・3.4）: 外側の親が借りる側の劇の識別子と合うときだけ進み、その劇の `ghost/` の中で内側の親を当てる。合わなければ未導入にする（ほかの劇の中は借りられない）。
- 種別 `play` の ID は、`play/` の目録が無いので未導入と答える。`play-package` が、置き場の順の 3 番に `play/` を足す。
- UUID の照合（要件 3.12）は、「どこにも当たらない」と答える直前の 1 か所に入る。この spec は段を作らない。`ghost-uuid` が先に着地していれば、その照合の関数をそこで呼ぶ。後なら、`ghost-uuid` がその 1 か所に足す。
- 表を持たない。呼ばれるたびに今のフォルダを読む（要件 4.5・4.6）。
- 記録: 当たり → `info!`（`event = "material_resolved"`・`source`＝識別子の段・`matched_by`＝`ident` か `folder`。要件 1.4・3.6）。未導入 → `warn!`（`event = "material_not_installed"`・借りる側・素材 ID・`depend*` に取得先が在ればその URL。要件 3.10・8.11）。読めない ID → `warn!`（`event = "material_id_unreadable"`・書かれていた所と値。要件 2.5）。入れ物の中のかぶり → `warn!`（`event = "material_ident_clash"`）を `MaterialNotes` が初めてと答えたときだけ。

**Dependencies**
- Inbound: material_borrow・material_write・author_sheet（P0）
- Outbound: material_ident・`catalog::subdirs`・`catalog_roots::{BasewareRoots, fold_key, same_folder_name}`・`catalog_shells::holds_shared_shells`（P0）

**Contracts**: Service [x]

##### Service Interface
```rust
pub enum ContainerKind { Ghost, Play }

/// 借りる側（探す起点）。合成シェルが最上位に在るときは、それを使っているゴーストか劇。
pub struct Borrower {
    pub container: PathBuf,
    pub kind: ContainerKind,
    pub ident: Ident,
    /// 借りる側の descript の depend*（未導入の記録に取得先を載せる）。
    pub depends: Vec<Depend>,
}
impl Borrower {
    /// 入れ物のフォルダから組む。descript が読めなければ depends は空。
    pub fn load(container: &Path, kind: ContainerKind) -> Borrower;
}

pub struct LookupContext<'a> {
    pub roots: &'a BasewareRoots,
    pub notes: &'a MaterialNotes,
}

pub enum Owner {
    /// 借りる側の入れ物の中か、借りる側に結び付いたエイリアス。
    Own,
    /// 根の最上位（どの入れ物にも属さない）。
    TopLevel,
    /// ほかのゴースト。フォルダはそのゴーストの入れ物。
    Other(PathBuf),
}

pub struct Found {
    pub kind: MaterialKind,
    pub dir: PathBuf,
    pub ident: Ident,
    pub owner: Owner,
    pub menu_hidden: bool,
    pub identity: Identity,
    /// 同じ置き場で、同じ識別子を持つのに選ばなかったフォルダ。
    pub clash: Vec<PathBuf>,
}

pub enum Lookup {
    Found(Box<Found>),
    NotInstalled,
    /// 「借りないで」。locate は返さず、borrow だけが返す。
    Refused { craftman: Option<String> },
    /// descript.txt が在るのに読めない。
    Unreadable(PathBuf),
}

/// 印を見ずに探す（手元に在るかを知りたい呼び手用）。
pub fn locate(ctx: &LookupContext, borrower: &Borrower, id: &MaterialId) -> Lookup;
/// 素材 ID の文字列から。読めない ID は警告を残して NotInstalled。
pub fn locate_text(ctx: &LookupContext, borrower: &Borrower, written_at: &str, text: &str) -> Lookup;
```
- Preconditions: `borrower.container` は在るフォルダ。
- Postconditions: 同じフォルダの中身と同じ引数からは、同じ答えが返る。fs に書かない。
- Invariants: 親の無いシェルの ID は、ほかのゴーストの中のシェルに当たらない（要件 3.5）。

**Implementation Notes**
- 置き場の順は `catalog_roots::merge` と同じ「エイリアス → 根の順」だが、`merge` はフォルダ名のかぶりを隠すための関数なので使わない。根の並びは `roots.present()` で取る。
- 劇の入れ物の中の並びは、`play-layer-folders-2026-11-28.md` の決め（`<劇>/ghost/<ゴースト>/`・`<劇>/shell/`・`<劇>/balloon/`）を仮定する。`play-package` が違う形に決めたら、`stores_for` の 2 番だけを直す。
- リスク: `material_lookup.rs` が長くなる。親の決め方は `material_lookup.rs`、1 つの置き場の当て方は `material_store.rs` に分けて、どちらも 400 行より短く保つ。

#### material_borrow

| Field | Detail |
|-------|--------|
| Intent | 探す順と「借りないで」の判定を 1 回で行う、借りるときのただ 1 つの入口 |
| Requirements | 6.1, 6.2, 6.3, 6.4, 6.5, 6.6, 6.7, 6.9 |

**Responsibilities & Constraints**
- `Owner::Own` は、印に関わらず通す（要件 6.5）。
- `Owner::TopLevel` のシェルは、シェルの `borrowable` が `Some(false)` のときだけ断る。
- `Owner::Other` のシェルは、そのゴーストの `borrowable` が `Some(false)` なら断る。シェルの `borrowable,1` があっても断る（要件 6.3）。ゴーストに印が無ければ、シェルの印で決める。
- 判定はシェルにだけ当てる。バルーンとゴーストは通す。
- 断ったときは `warn!`（`event = "material_borrow_refused"`・借りる側・素材 ID・作者の名前）を 1 行出し、`Lookup::Refused` を返す。ほかの素材を探し直さない（要件 6.7）。
- 呼ばれるたびに `descript.txt` を読むので、更新で付いた印は次に探したときから効く（要件 6.9）。
- `\![change,shell,…]` とメニューの切り替えは、この関数を呼ばない（要件 6.8）。

**Contracts**: Service [x]

##### Service Interface
```rust
pub enum BorrowVerdict { Allowed, Refused }
/// 記録を出さない判定（一覧を作る側が使う）。
pub fn borrow_verdict(found: &Found) -> BorrowVerdict;
/// 探して、印を見る。台本の指名・差し替え・合成シェルの借用の全部がここを通る。
pub fn borrow(ctx: &LookupContext, borrower: &Borrower, id: &MaterialId) -> Lookup;
```

**Implementation Notes**
- 呼ぶ spec: `composite-shell`（ほかの入れ物のシェルのサーフェスを取り込む前）・`shell-multi-compose`（`\![actor,enter,…]` の `--shell` を解くとき）・この spec の `actor_swap`。
- `composite-shell` の読み込みは `areka-emo-present` で起きる。そこからは `areka-ghost` を呼べないので、`areka-ghost` を知る層が先に `borrow` を呼び、`Found.dir` を読み込みへ渡す。先に着地した側に判定が無ければ、後に着地した側がつなぐ（要件の Adjacent expectations）。

#### material_clash

| Field | Detail |
|-------|--------|
| Intent | 最上位のかぶりを 3 種類で数え、指されたときの記録を 1 度に抑える |
| Requirements | 4.1, 4.2, 4.3, 4.4 |

**Contracts**: Service [x] / State [x]

##### Service Interface
```rust
pub struct IdentClash { pub kind: MaterialKind, pub id: String, pub chosen: PathBuf, pub skipped: PathBuf }
/// 見えている最上位の素材のうち、同じ識別子の組。根の並びの順・根の中はフォルダ名の順で先が chosen。
pub fn top_level_clashes(roots: &BasewareRoots, kind: MaterialKind) -> Vec<IdentClash>;

#[derive(Default)]
pub struct MaterialNotes { /* Mutex<HashSet<String>> */ }
impl MaterialNotes {
    /// この鍵を初めて見たら true。
    pub fn first_time(&self, key: &str) -> bool;
    pub fn clear(&self);
}
```
- `shell_id_clashes` は `top_level_clashes(roots, Shell)` を今の型に写すだけにする。
- State: `MaterialNotes` の持ち主は `areka-session`（World の資源）。テストは毎回新しい値を作る。
- 4.2 の「違うフォルダ名」: 同じフォルダ名のかぶりは、今の「隠れ」の記録が既に出す。ここでは、見えている素材どうしを比べる。

#### material_write

| Field | Detail |
|-------|--------|
| Intent | 素材のフォルダから、同じ所から引き直すと同じ素材に当たる素材 ID を作る |
| Requirements | 2.2, 2.6 |

**Responsibilities & Constraints**
- 親: `Owner::Own` と `Owner::TopLevel` は親を書かない。`Owner::Other` は、そのゴーストの識別子を親に書く。
- id: まず識別子で書き、`locate` で引き直す。同じフォルダに当たればそれを返す。当たらなければフォルダ名で書いて引き直す。それでも当たらなければ `None` を返す（自分の入れ物の同じ識別子のシェルに隠れた最上位のシェルなど、どの書き方でも指せない素材）。
- `None` の素材は、選べるシェルの一覧に出さない。

##### Service Interface
```rust
pub fn material_id_of(ctx: &LookupContext, borrower: &Borrower, found: &Found) -> Option<MaterialId>;
```
- Postconditions: `Some(id)` なら、`locate(ctx, borrower, &id)` は `found.dir` と同じフォルダを返す（要件 2.6）。

#### material_state

| Field | Detail |
|-------|--------|
| Intent | 借りた素材の状態をしまうフォルダを決める（中身は借りる側の働きが決める） |
| Requirements | 12.2, 12.3, 12.4, 12.5 |

##### Service Interface
```rust
pub fn material_state_root(roots: &BasewareRoots, borrower: &Borrower, id: &MaterialId, found: &Found) -> PathBuf;
```
- `Owner::Own`（自分の入れ物の中とエイリアス）→ `profile_areka_root(found.dir)`（要件 12.5）。
- `Owner::TopLevel` のシェル → 今の `shell_memory_root` と同じ場所（要件 12.4）。
- ほか → `profile_areka_root(master_dir(borrower.container))/borrowed/<種別>/<memory_folder(親)>…/<memory_folder(id)>`。親の段は `id.parents` の数だけ作る（要件 12.2・12.3）。
- fs に触れない。フォルダを作るのは呼び手。
- 呼ぶ spec: `composite-shell`・`shell-multi-compose`・`actor-enter`。差し替えの選択は、ここではなく sylphya の鍵に入れる。

#### catalog（直し）

| Field | Detail |
|-------|--------|
| Intent | 素性に、識別子と段・`craftmanurl`・`supporturl`・`borrowable` を足す |
| Requirements | 5.1, 7.1, 7.2, 7.3, 7.4 |

##### State Management
```rust
pub struct Identity {
    pub folder: String,
    pub name: Option<String>,
    pub craftman: Option<String>,
    pub craftmanw: Option<String>,
    /// descript の id の値（今のまま）。
    pub id: Option<String>,
    pub readme: Option<PathBuf>,
    pub has_thumbnail: bool,
    /// 3 段で決めた識別子と段。
    pub ident: Ident,
    pub craftmanurl: Option<String>,
    pub supporturl: Option<String>,
    /// None は書かれていない。
    pub borrowable: Option<bool>,
}
```
- `Ident` は `Default`（値は空・段は `Folder`）を持つ。`..Default::default()` で組んでいる今のテストと `special_name.rs` は直さなくてよい。
- `identity()` は記録を出さない。合わない値は `None`（`borrowable` は `Some(false)`）にそろえるだけで、警告は `material_report` が場面ごとに出す。
- 走査・並び・隠れ・除外の関数は変えない（要件 7.4）。`sakura.name`・`homeurl` などは足さない（要件 7.2）。

#### actor_swap

| Field | Detail |
|-------|--------|
| Intent | 宣言と選択と作者の指定から、出すシェルを決める。シェルの事実は口から受け取る |
| Requirements | 9.2, 9.3, 9.4, 9.7, 10.2, 10.5, 10.6, 10.7, 10.8, 10.10, 12.6, 12.7, 12.8, 12.9 |

**Responsibilities & Constraints**
- シェルの中身（面の番号・別名・側）は `ShellFacts` の口で受け取る。`areka-ghost` は `surfaces.txt` を読まない。
- 宣言はアクターの名前の完全一致（大小を区別する）で引く（要件 9.2）。
- `swappable` が 1 の宣言が無ければ、記憶が在っても使わず、作者の指定を答える（要件 9.3）。
- 要求の検査は、挙げた要求のうち持っていない物の一覧を返す。空なら満たす（要件 9.4）。番号を別の番号に写す関数は持たない（要件 9.7）。
- 選択の書式（鍵 `areka.actor.swap` の値）: 1 行 1 アクターで `名前=素材 ID,側`。名前は `%`・`=`・改行を `%25`・`%3D`・`%0A` にする。側は 10 進の数字か、`*`（作者の指定と同じ側）。素材 ID は `,` と `=` を含まない形で書かれる（`,` は逃がされ、`=` は名前の後の最初の 1 つで分ける）。パスも、ほかの情報も書かない（要件 12.6・12.9）。
- 読めない行は、その行を無いものにして問題を返す。全体が読めなければ空の選択にする（要件 12.8）。
- 既定のシェルは、借りる側の入れ物の `shell/master`（フォルダ名）とする。無ければ「出すシェルが無い」と答える（要件 10.8）。

**Contracts**: Service [x]

##### Service Interface
```rust
/// 1 つのシェルの、絵を読まずに分かる事実。実装は areka-placement。
pub trait ShellFacts {
    fn has_surface(&self, id: u32) -> bool;
    /// その側の surface.alias の別名か、サーフェスの name に在るか。
    fn has_expression(&self, side: u32, name: &str) -> bool;
    /// その側の既定のサーフェスが、このシェルに在るか。
    fn side_exists(&self, side: u32) -> bool;
    /// 在る側（0・1 と、別名か descript に現れる 2 以上）。
    fn sides(&self) -> Vec<u32>;
}
pub trait ShellFactsSource {
    /// シェルのフォルダと、それを持つゴーストの入れ物（最上位のシェルは None）。
    fn facts(&self, shell_dir: &Path, owner_ghost: Option<&Path>) -> Result<Box<dyn ShellFacts>, String>;
}

pub fn missing_requirements(decl: &ActorDecl, facts: &dyn ShellFacts, side: u32) -> Vec<SurfaceReq>;

pub enum SideChoice { Explicit(u32), SameAsAuthor }
pub struct SwapChoice { pub shell: MaterialId, pub side: SideChoice }
pub struct SwapChoices { /* アクターの名前 → SwapChoice。BTreeMap */ }
pub fn decode_choices(value: &str) -> (SwapChoices, Vec<String>);
pub fn encode_choices(choices: &SwapChoices) -> String;

/// 台本が指定したシェルと側。
pub struct AuthorCast { pub shell: MaterialId, pub side: u32 }

pub enum CastShell { Chosen, Author, ContainerDefault, None }
pub enum CastNote {
    NotSwappable, NotInstalled, Refused, Unreadable, SideMissing,
    LacksExpressions(Vec<SurfaceReq>), AuthorUnusable, DefaultUnusable,
}
pub struct CastDecision {
    pub shell: CastShell,
    /// CastShell::None のときだけ None。
    pub found: Option<Box<Found>>,
    pub side: u32,
    /// Chosen のときの、高さを測る相手（作者の指定）。作者の指定が使えなければ None。
    pub author: Option<Box<Found>>,
    pub notes: Vec<CastNote>,
}
pub fn decide_casting(
    ctx: &LookupContext,
    borrower: &Borrower,
    facts: &dyn ShellFactsSource,
    decls: &[ActorDecl],
    choices: &SwapChoices,
    actor: &str,
    author: &AuthorCast,
) -> CastDecision;
```
- Postconditions: `notes` の 1 件ごとに `warn!` を 1 行出す（`event = "actor_swap_fallback"`・アクター・理由）。`choices` は変えない（要件 10.7・12.7）。
- Invariants: 同じシェルを複数のアクターが選んでいても、互いに影響しない（要件 10.10）。

#### actor_swap_candidates

| Field | Detail |
|-------|--------|
| Intent | あるアクターに選べるシェルと側の組を答える |
| Requirements | 10.4 |

##### Service Interface
```rust
pub struct Candidate { pub shell: MaterialId, pub side: u32, pub name: Option<String>, pub craftman: Option<String> }
pub struct Candidates {
    pub usable: Vec<Candidate>,
    /// 要求を満たさない組と、足りない表情。
    pub lacking: Vec<(Candidate, Vec<SurfaceReq>)>,
}
pub fn list_candidates(
    roots: &BasewareRoots,
    borrower: &Borrower,
    facts: &dyn ShellFactsSource,
    decl: &ActorDecl,
) -> Candidates;
```
- 範囲: 借りる側の入れ物の中のシェル（エイリアスを含む）・最上位のシェル・最上位のゴーストの中のシェル。
- 除く物: `borrow_verdict` が断るシェル・`menu,hidden` のシェル・`material_id_of` が `None` のシェル・事実を読めないシェル（`debug!` を残す）。
- 引数はどれも `Send` にできる値で、World を読まない。呼び手は UI のスレッドの外で呼べる。記録の 1 度を覚える `MaterialNotes` は、中で使い捨ての物を作る（一覧のためのかぶりの記録を出さない）。

### areka-emo-present

#### shell_target_inventory

| Field | Detail |
|-------|--------|
| Intent | 絵を復号せずに、シェルの面の番号と別名を読む |
| Requirements | 9.5 |

**Responsibilities & Constraints**
- `shell_target.rs` の読み込み（`load_shell_target_with`）の前半と同じ関数を同じ順で呼ぶ: ファイル名の一覧 → `select_surface_images` → `surfaces.txt` を `parse_all` → `alias.txt` を混ぜる（記録なし）→ 数字の画像の解決 → `EmoWorld::build_with_images_quiet`。
- 返すのは `surface_ids` の集まりと `alias_snapshot`（`SurfaceKeys`）と、シェルの `descript.txt` の表。絵は読まない。COM は要らない。
- 記録は出さない（読めないときは `Err` の文）。

##### Service Interface
```rust
pub struct SurfaceInventory {
    pub surfaces: BTreeSet<u32>,
    pub keys: SurfaceKeys,
    /// シェルの descript.txt（キーは書かれたまま）。無い・読めないときは空。
    pub descript: BTreeMap<String, String>,
}
pub fn read_surface_inventory(shell_dir: &Path) -> Result<SurfaceInventory, ShellLoadError>;
```

**Implementation Notes**
- 検証: 検体のシェルで、`read_surface_inventory` の面の番号と別名が、`load_shell_target_quiet` で組んだ `EmoWorld` の `surface_ids`・`alias_snapshot` と同じであることをテストで固める（絵の復号が要るので Windows のテスト）。
- リスク: `shell-surfaces-split-files`・`composite-shell` が読み込みの前半を変えたとき、この関数も同じ変更を受ける必要がある。上のテストが食い違いを見つける。

### areka-placement

#### shell_facts

| Field | Detail |
|-------|--------|
| Intent | `ShellFacts`・`ShellFactsSource` を、フォルダを読んで実装する |
| Requirements | 9.5, 9.8, 11.3 |

**Responsibilities & Constraints**
- 既定のサーフェスの番号は、シェルの `descript.txt` の `*.seriko.defaultsurface` → そのシェルを持つゴーストの `descript.txt` の同じキー → 正典の既定（本体側 0・ほか 10）の順で決める（要件 11.3）。この順は、差し替えの検査と比にだけ使う。表示の側（`DefaultSurfaces` をゴーストだけから作る今の道）は変えない。
- `has_expression(side, name)` は `keys.character_alias(side, name)` か `keys.surface_name(name)` のどちらかが在れば真（要件 9.5）。
- `side_exists(side)` は、その側の既定のサーフェスの番号が `surfaces` に在れば真（要件 9.8）。
- `sides()` は、0・1 と、別名の持ち主か `descript.txt` の `char<N>.` に現れる N のうち、`side_exists` が真の物。

##### Service Interface
```rust
pub fn swap_default_surfaces(
    shell_descript: &BTreeMap<String, String>,
    owner_ghost_descript: Option<&BTreeMap<String, String>>,
) -> DefaultSurfaces;

pub struct FolderShellFacts;   // ShellFactsSource の実装
```

#### actor_swap_ratio

| Field | Detail |
|-------|--------|
| Intent | 1 つの側の高さを測り、比を答える |
| Requirements | 11.1, 11.2, 11.3, 11.4, 11.5, 11.6, 11.7 |

**Responsibilities & Constraints**
- 高さは、`swap_default_surfaces` の既定のサーフェス（`initial_surface`）を今の `measure_char_native` で合成した絵の縦の画素の数である。余白も数える（要件 11.2）。絵の外形は着せ替えの入り切りで変わらない（`plan_extent.rs`）ので、着せ替えなしの合成と初期の着せ替えの合成は同じ高さになる。
- 比は `作者の指定の高さ ÷ 差し替えたシェルの高さ`（要件 11.1）。どちらかが 0 か測れなければ 1 にして `warn!` を 1 行出す（要件 11.6）。
- 引数は 2 つの高さだけで、表情・着せ替え・切り抜き・台本の拡大率を取らない。同じ 2 つのシェルと側からは同じ値になる（要件 11.4）。
- 比のほかの値（座標の補正など）を返さない（要件 11.7）。
- `CastDecision.shell` が `Chosen` でなければ、測らずに 1 を答える（要件 11.5）。

##### Service Interface
```rust
/// 既に組んだ面の表から測る（描く側が読み込んだシェル用）。
pub fn side_height_in_tables(side: u32, shell: (&EmoWorld, &AtlasTable), defaults: &DefaultSurfaces) -> Result<u32, String>;
/// フォルダから読んで測る（作者の指定のシェル用）。COM を初期化したスレッドで呼ぶ。
pub fn measure_side_height(shell_dir: &Path, owner_ghost: Option<&Path>, side: u32) -> Result<u32, String>;
/// 純粋な計算。
pub fn size_ratio(author_height: Result<u32, String>, chosen_height: Result<u32, String>) -> f32;
/// 決めた結果から比を答える。Chosen のときだけ measure_side_height を 2 回呼び、ほかは測らずに 1。
pub fn ratio_for(decision: &CastDecision) -> f32;
```
- 呼ぶ spec: `shell-multi-compose`。アクターの登場のときに 1 回呼び、アクターが出ている間はその値を拡大率に掛ける。

### areka-session

#### material_report

| Field | Detail |
|-------|--------|
| Intent | 起動・インストール・更新・置き場の変更の 4 つの場面でだけ、かぶりとキーの警告を記録する |
| Requirements | 4.1, 4.2, 4.4, 5.5 |

**Contracts**: Batch [x] / State [x]

##### Batch / Job Contract
- Trigger: `boot_config.rs`（起動）・`install/worker.rs`（インストールの後）・`update/worker.rs`（ネットワーク更新の後）・`roots/edit.rs`（置き場の変更）。
- Input: 今の `BasewareRoots` と `ReportOccasion`。
- Output: ⑴ `top_level_clashes` の 3 種類を `warn!`（シェルは今の `log_shell_id_clashes` の行のまま。ゴーストとバルーンは `event = "material_ident_clash"`）。⑵ 見えている素材（ゴースト・最上位のシェル・バルーン・ゴーストの中のシェル）の `descript.txt` から `KeyIssue` を集め、1 件につき `warn!`（`event = "material_key_invalid"`・フォルダ・キー・値・理由）。⑶ `MaterialNotes::clear`。
- Idempotency: 同じ場面で 2 回呼ばない。メニューを開く道からは呼ばない（要件 4.4）。

```rust
pub fn log_material_survey(world: &World, roots: &BasewareRoots, occasion: ReportOccasion);
/// World の資源。LookupContext を組むときに借りる。
pub struct MaterialNotesRes(pub Arc<MaterialNotes>);
```

#### open_url / borrowed_shells

| Field | Detail |
|-------|--------|
| Intent | URL を出どころの印つきで開く入口と、今借りているシェルを受け取る口 |
| Requirements | 8.2, 8.5, 8.6, 8.7 |

```rust
pub const AUTHOR_PAGE_TAG: &str = "menu:author:page";
pub const AUTHOR_SUPPORT_TAG: &str = "menu:author:support";
pub const AUTHOR_SOURCE_TAG: &str = "menu:author:source";
/// http・https だけを開く処理へ渡す。ほかは warn! を 1 行残して何もしない。
pub fn open_url(world: &World, seat: GhostSeatId, url: &str, tag: &str);

pub struct BorrowedShell { pub id: MaterialId, pub dir: PathBuf, pub top_level: bool }
/// 動いているゴースト（GhostSeatId）ごとの、今借りているシェル。
pub fn set_borrowed_shells(world: &mut World, seat: GhostSeatId, shells: Vec<BorrowedShell>);
pub fn borrowed_shells(world: &World, seat: GhostSeatId) -> &[BorrowedShell];
```
- 開けなかった失敗は、今の開く専用のスレッドが記録する（要件 8.6）。メッセージボックスは出さない。
- `set_borrowed_shells` を呼ぶのは `composite-shell` と `shell-multi-compose`。着地の時点では呼び手が無く、一覧は空である。劇の窓の鍵は、劇を起こす spec が `GhostSeatId` に載せるか、別の鍵を足すかを決める。
- ゴーストが降りたときに、その番号の一覧を消す。

#### actor_swap port

| Field | Detail |
|-------|--------|
| Intent | 差し替えを選ぶ画面と、役者を描く働きが使う 5 つの口 |
| Requirements | 10.1, 10.2, 10.3, 10.4, 10.9, 10.11, 12.1, 12.7 |

**Contracts**: Service [x] / State [x]

##### Service Interface
```rust
pub enum ChooseRefusal {
    NotSwappable, NotInstalled, Refused, Unreadable, SideMissing,
    LacksExpressions(Vec<SurfaceReq>), Unwritable,
}

/// 差し替えてよいアクターの一覧（宣言の番号の順）。
pub fn swappable_actors(world: &World, seat: GhostSeatId) -> Vec<ActorDecl>;
/// あるアクターに選べるシェルの一覧を、別のスレッドで作る。
pub fn spawn_candidates(world: &World, seat: GhostSeatId, actor: &str) -> std::io::Result<Receiver<Candidates>>;
/// 選ぶ。受け付けなければ理由を返し、前の記憶を変えない。
pub fn choose(world: &mut World, seat: GhostSeatId, actor: &str, shell: &MaterialId, side: SideChoice) -> Result<(), ChooseRefusal>;
/// 元に戻す（そのアクターの記憶を消す）。
pub fn reset(world: &mut World, seat: GhostSeatId, actor: &str);
/// あるアクターに出すシェルと比。
pub fn casting(world: &World, seat: GhostSeatId, actor: &str, author: &AuthorCast) -> (CastDecision, f32);
```
- `choose` の検査: 宣言が在り `swappable` が 1 であること → `borrow` で当たること → 側が在ること → 要求を満たすこと。`SideChoice::SameAsAuthor` のときは、在る側のどれか 1 つが要求を満たせば受け付け、登場のときにもう一度確かめる（「Open Questions」の 3）。
- `casting` の比は、`CastDecision.shell` が `Chosen` のときだけ `measure_side_height` を 2 回呼んで求める。COM を初期化したスレッドで呼ぶ。描く側が自分の読み込んだ表で測りたいときは、`decide_casting` と `side_height_in_tables`・`size_ratio` を直に使う。

##### State Management
- 記憶: 借りる側の master フォルダの `profile/areka/sylphya.sqlite` の鍵 `areka.actor.swap`（`PersistScope::Ghost`。要件 12.1）。
- 読み: 動いているゴーストは sylphya の読み手から、動いていない入れ物は `load_scope` から読む。
- 書き: 動いているゴーストは `sylphya_publisher().persist_put`、動いていない入れ物は `save_scope` を使う（`ghost_swap/memory.rs` と同じ分け方）。読み取りだけの走りでは sylphya が書きを控える。
- 鍵の表の行は `file("areka.actor.swap")` で、名前での書き（`\![set,property,…]`）は断られる。areka は SHIORI へ保存も通知もしない（要件 10.3）。`\![get,property,areka.actor.swap]` で読めるかは、今の読み手に `areka.*` を断る所が無いので、読める見込みである（「Open Questions」の 2）。

### areka

#### author_sheet / author_frame

| Field | Detail |
|-------|--------|
| Intent | 「作者」に並べる中身を組み、項目と動作にする |
| Requirements | 8.1, 8.2, 8.3, 8.4, 8.5, 8.9, 8.10 |

**Responsibilities & Constraints**
- `author_sheet` は World を読むだけで、並べる中身を値で返す。記録を出さない（メニューを開くたびに呼ばれる）。
- 並び: 今のゴースト → 今のシェル → 今のバルーン → 借りているシェル（`borrowed_shells` の順）→ 未導入の素材（`depend*` の番号の順）。
- 各素材の見出しは `名前（作者）`。作者は `craftmanw`、無ければ `craftman`。借りているシェルは `［借用］名前（作者）` と出す。
- 素材の下の子: 「作者のページ」（`craftmanurl` が在るとき）・「支援先」（`supporturl` が在るとき）・「利用条件」（借りている最上位のシェルに利用条件のファイルが在るとき）。子が 1 つも無い素材は、名前だけの選べない項目にする（要件 8.4）。
- 未導入の素材は、`depend*` の素材 ID を `locate` で引いて `NotInstalled` の物だけを並べる。見出しは `［未導入］素材 ID`。取得先が在れば「取得先」を子に出す（要件 8.10）。メニューのための `locate` は使い捨ての `MaterialNotes` を使い、記録の 1 度を消費しない。
- 動作は `open_url`（`tag` は 3 つの定数）と、利用条件を出す関数だけである。
- 項目名は `captions.rs` に定数で置く。正典に当たるリソース名が無いので、`caption_resource` は `None` にする。

```rust
pub(crate) enum AuthorEntry {
    Material {
        role: MaterialRole,            // Ghost | Shell | Balloon | BorrowedShell
        name: String,
        craftman: Option<String>,
        page: Option<String>,
        support: Option<String>,
        terms: Option<PathBuf>,        // 借りている最上位のシェルだけ
    },
    Missing { id: String, source: Option<String> },
}
pub(crate) fn author_sheet(world: &World, ctx: &MenuContext) -> Vec<AuthorEntry>;
pub(crate) fn author_item(world: &World, ctx: &MenuContext) -> MenuItem;
```

**Implementation Notes**
- `info_frame.rs` の `info_item` の子を「説明書」「作者」「利用条件」「バージョン情報」の順にする。`INFO_CHILD_CAPTIONS` は今の 2 件のまま残し、新しい 2 件は別の定数にする。
- `popup-menu-redesign` の着地の後に実装する。`MenuItem` にアイコンなどの欄が増えていれば、その決まりに合わせる。
- 劇の窓から開いたメニューは、劇の窓が出来たとき（`play-package`・`shell-multi-compose`）に、同じ `author_sheet` を劇の入れ物で呼ぶ。この spec では、ゴーストの窓のメニューだけを作る。

#### terms_frame

| Field | Detail |
|-------|--------|
| Intent | 利用条件のファイルを決めて出す |
| Requirements | 5.9, 8.8, 8.9 |

**Responsibilities & Constraints**
- `find_terms_file(dir)` は、`terms.md` → `terms.markdown` → `terms.rtf` → `terms.txt` の順で、`dir` の直下に在る最初の 1 つを返す。ゴーストは入れ物の最上位、シェルはシェルのフォルダを渡す。
- 「利用条件」の項目は、ファイルが無ければ選べない（要件 8.8）。
- 出し方: `.md`・`.markdown`・`.txt` は、説明書と同じ読み込みのスレッドで読み、土台の文字の窓に 1 タブで出す。`.rtf` と、土台が使えないとき（`readme_window::decide` が `Os` と答えるとき）は、OS の関連付けで開く。
- インストールのときの利用条件の画面（`install/terms.rs`・`terms.txt` → `terms.md`）は変えない。

```rust
pub(crate) fn find_terms_file(dir: &Path) -> Option<PathBuf>;
pub(crate) fn terms_item(world: &World, ctx: &MenuContext) -> MenuItem;
pub(crate) fn show_terms(world: &mut World, seat: GhostSeatId, file: &Path);
```

## Data Models

### Physical Data Model

**選択の記憶**（sylphya・`<借りた側の master>/profile/areka/sylphya.sqlite`）

| 鍵 | 層 | 値 |
|---|---|---|
| `areka.actor.swap` | `PersistScope::Ghost` | 1 行 1 アクター。`逃がした名前=素材 ID,側` |

例:
```
さくら=shell:example-dress,0
先生=shell:emily/master,*
```
- 行の区切りは `\n`。空の値は「選択が無い」。
- 書くたびに全部を置き換える。読めなかった行は、次に書くときに落ちる。

**借りた素材の状態のフォルダ**

| 素材 | 場所 |
|---|---|
| 自分の入れ物の中・エイリアス | `<素材のフォルダ>/profile/areka/`（今のまま） |
| 最上位のシェル | `<借りた側の master>/profile/areka/shell/id-…/`（今のまま） |
| ほかのゴーストの中のシェル | `<借りた側の master>/profile/areka/borrowed/shell/id-<親>/id-<シェル>/` |
| 劇の配下のゴーストのシェル | `…/borrowed/shell/id-<劇>/id-<ゴースト>/id-<シェル>/` |

## Error Handling

### Error Strategy
失敗は値で返し、`warn!` を 1 行残して続ける。メッセージボックスは出さない。areka を止める失敗は無い。

### Error Categories and Responses

| 起きること | 答え | 記録 |
|---|---|---|
| 素材 ID が読めない（要件 2.5） | 未導入 | `warn!` `material_id_unreadable`（所と値） |
| どこにも当たらない（要件 3.10） | `NotInstalled` | `warn!` `material_not_installed`（借りる側・ID・取得先） |
| 印で貸さない（要件 6.7） | `Refused` | `warn!` `material_borrow_refused`（借りる側・ID・作者） |
| `descript.txt` が在るのに読めない（要件 1.5・3.11） | `Unreadable` | 今の `catalog_descript_unreadable` |
| `install.txt` が読めない（要件 1.5） | 次の段の識別子 | 今の `install_text` の `warn!` |
| 入れ物の中のかぶり（要件 4.3） | フォルダ名の順で先 | `warn!` `material_ident_clash`（場面につき 1 度） |
| キーの値が合わない（要件 5.5・6.6・8.7） | 書かれていない扱い（`borrowable` は 0） | 4 つの場面で `warn!` `material_key_invalid` |
| URL が `http`・`https` でない（要件 8.7） | 項目を出さない・開かない | 同上。`open_url` でも `warn!` |
| ブラウザで開けない（要件 8.6） | 何もしない | 今の開く専用のスレッドの記録 |
| 選んだシェルが使えない（要件 10.7） | 作者の指定 | `warn!` `actor_swap_fallback`。記憶は残す |
| 作者の指定も使えない（要件 10.8） | 既定のシェルか「出すシェルが無い」 | `warn!` `actor_swap_fallback` |
| 高さが 0 か測れない（要件 11.6） | 比は 1 | `warn!` `actor_swap_ratio_unavailable` |
| 記憶が読めない・壊れている（要件 12.8） | 選択が無い | `warn!` `actor_swap_memory_broken` |
| 受け付けない選択（要件 10.11） | `ChooseRefusal` | `info!`（利用者の操作なので警告にしない） |

- 記憶には、選択と素材 ID のほかを書かない（要件 12.9）。記録にはフォルダの絶対パスが出る（今の記録と同じ）。
- メニューを開く道と、選べるシェルの一覧を作る道は、警告を出さない。

## Testing Strategy

どのテストも、ネットワークと実在の配布物を使わない（要件 13.6）。フォルダは `temp-path-kit` で作り、検体は `sample-ghost-kit` で引く。絵を復号するテストだけが Windows を要る。**この設計の時点では、どのテストも走らせていない**。

### Unit Tests
- material id: 4 種別・親 0〜2・4 字の逃がしと戻し・種別の大小・空の区切り・深すぎる親・`emily4` の `Emily/Phase4.5` の読み戻し（要件 2.1〜2.5・2.7）。
- material keys: `borrowable` の `1`・`0`・空・ほかの値、URL の `http`・`https`・`mailto:`・相対、`depend*` の最初の `,` での分け方と URL の省き、番号の飛び・先頭の 0・番号なし・大きすぎる番号、キーの大小（要件 5.2〜5.7・6.6・8.7）。
- actor keys: 4 行の例の読み、`0-8,微笑み` の 3 種類、逆向きの範囲、同じ名前の宣言、`name` の無い番号、`さくら/微笑み` を名前のまま持つこと（要件 9.1・9.5・9.6・9.9・9.10）。
- material_ident: 3 段のそれぞれ、ゴーストで master の `descript.txt` と最上位の `install.txt` を使うこと、読めない `install.txt`、今の検体での `shell_id` と `memory_folder` の値が変わらないこと（要件 1.1・1.2・1.5〜1.7）。
- actor_swap: `missing_requirements` の番号・範囲・名前、選択の書式の読み戻しと壊れた行、`decide_casting` の 8 つの枝（宣言なし・`swappable,0`・未導入・借りないで・側が無い・表情が足りない・作者の指定が使えない・既定も無い）を偽の `ShellFacts` で（要件 9.2〜9.4・9.7・10.5〜10.8・10.10・12.6〜12.9）。
- size_ratio: 普通の比・0・測れない・`Chosen` でないときの 1（要件 11.1・11.5・11.6）。

### Integration Tests
- material_lookup: 一時フォルダに根を 2 本とゴーストを作り、親なしの順（エイリアス → 自分 → 最上位）、根の順とフォルダ名の順、親つきは親の中だけ、ほかのゴーストの中に当てないこと、置き場ごとのフォルダ名の当て方、`menu,hidden`、一時の置き場、劇の借りる側と 3 段の ID、読めない `descript.txt`、未導入の記録に取得先が載ること（要件 3.1〜3.11・8.11）。
- `dot_sakura.nar`（3 つのシェルが同じ `id`）: `shell:dot_sakura/dot_sakura` が `master` に当たること、`sakura50` の `material_id_of` がフォルダ名の ID を返して引き直すと `sakura50` に当たること、かぶりの警告が `MaterialNotes` で 1 度になり `clear` の後にまた出ること（要件 2.6・3.6・4.3・4.4）。
- material_borrow: シェルの印・ゴーストの印とシェルの `1`・自分の入れ物・最上位のシェル・更新で付いた印が次の呼び出しから効くこと（要件 6.1〜6.7・6.9）。
- material_report: 4 つの場面でだけ警告が出て、目録を 2 回読んでも増えないこと（要件 4.1・4.2・4.4・5.5）。
- actor_swap port: 選ぶ → 置き場を読み直す → 同じ答え、元に戻す、受け付けない選択で記憶が変わらないこと、未導入になったシェルの記憶が残り戻れば使われること、`\![set,property,areka.actor.swap,…]` が断られること（要件 10.2・10.3・10.9・10.11・12.1・12.7）。
- 回帰: 新しいキーも `id` も無い検体（`emo2`・`claudia`・`konnoyayame`）で、目録の並び・起動の解決・シェルの切り替え・更新のテストが、この spec の前と同じに通ること（要件 1.7・5.7・6.8・7.4・13.7）。

### E2E/UI Tests
- `author_sheet`: 作者も URL も無い素材・URL が片方だけ・借りているシェル・未導入の素材と取得先を、World を組んで値で確かめる（要件 8.1〜8.4・8.9・8.10）。
- `author_frame`・`terms_frame`: 項目の並びと選べる・選べない、選んだときに `open_url` が正しい `tag` で 1 回だけ呼ばれること、メニューを開いただけでは何も開かないこと、利用条件の 4 つの名前の順（要件 8.5・8.7・8.8）。
- 実機（PC・最初のタスクと最後の確かめ）: SSP の測定、4 段のメニューの見え方、`craftmanurl` を持つ検体で「作者のページ」が既定のブラウザで開くこと。

### Performance
- 100 体ほどの作り物の根で、目録の一覧と `log_material_survey` の時間を、この spec の前後で比べる（「Windows で測る値」）。
- フォルダから 1 つの側の高さを測る時間を、検体のシェルで測る。

## Security Considerations
- 開く URL は `http://`・`https://` だけに絞る。`descript.txt` の値は作者が書く物なので、`file:`・`mailto:`・相対パスなどは項目にも出さない。
- 利用者が選ばない限り、どの URL も開かない（要件 8.5）。目録を読むこと・素材を探すことは、ネットワークに触れない。
- 素材 ID と識別子は、パスに直につながない。フォルダは置き場の一覧から当て、記憶のフォルダ名は `memory_folder` を通して作る。`..` や区切りを含む識別子で、置き場の外を指せない。
- 貸した側のフォルダには書かない（要件 12.2）。

## 作る順と規模

spec は分けない。2 段で作る。

**第 1 段（要件 1〜8・13。着地した日から使える）**
1. 測定と登記: SSP が知らないキーを読み飛ばすことを 3 種類の素材で測る。外れたら止めて報告する。網羅台帳の `owner` を登記し、`/kiro-validate-design` で今のコードとのずれを確かめる。
2. 素材 ID の読み書き（`material/id.rs`）。
3. 単独のキーと `depend*`（`material/keys.rs`）。
4. `actor*` の宣言（`material/actor_keys.rs`）。pasta へ知らせるキーの名前は、ここまでで `main` に入る。
5. 識別子を 4 種類へ（`material_ident.rs`・`shell_id.rs`）。
6. 素性の 4 項目（`catalog.rs` とテスト）。
7. 1 つの置き場の当て方（`material_store.rs`）。
8. 置き場の順・親・答えと記録（`material_lookup.rs`）。
9. 最上位のかぶりと `MaterialNotes`（`material_clash.rs`）。
10. 「借りないで」の判定（`material_borrow.rs`）。
11. 引き直せる素材 ID（`material_write.rs`）。
12. 4 つの場面の記録（`material_report.rs` と 4 つの呼び出し）。
13. 目録の時間の測定（PC）。
14. URL を開く入口と、借りているシェルの口（`readme.rs`・`borrowed_shells.rs`）。
15. 「作者」の中身（`author_sheet.rs`）。
16. 「作者」の項目と「情報」への差し込み（`author_frame.rs`・`info_frame.rs`・`captions.rs`）。4 段の見え方を PC で確かめる。
17. 「利用条件」（`terms_frame.rs`・`readme_load.rs`）。
18. 作者向けの文書の前半・対応表・`dist/README.txt`・`doc/settings-map.md`。
19. 今の検体の回帰。

**第 2 段（要件 9〜12。使う側を待つ）**
20. 面の番号と別名の読み（`shell_target_inventory.rs`）。
21. `ShellFacts` の実装と既定のサーフェスの順（`shell_facts.rs`）。
22. 要求の検査と選択の書式（`actor_swap.rs` の前半）。
23. 出すシェルの決め方（`actor_swap.rs` の後半）。
24. 選べるシェルの一覧（`actor_swap_candidates.rs`）。
25. 借りた素材の状態のフォルダ（`material_state.rs`）。
26. sylphya の鍵（`persist/mod.rs`・`keytable.rs`）。
27. 高さと比（`actor_swap_ratio.rs`）。
28. 5 つの口（`areka-session` の `actor_swap.rs`）。
29. 通しのテスト・作者向けの文書の後半（宣言と比）・pasta へ文書の置き場を知らせる。

**末端のタスクの見積もり: 29（幅は 26〜32）**。上限は 30 で、見積もりの中心は収まるが、幅の上の端は越える。越えると分かったときの選び方は「Open Questions」の 1 に書く。

第 2 段の部品は、着地の時点で本番の呼び手が無い。呼ぶ spec は次のとおりである。

| 部品 | 呼ぶ spec |
|---|---|
| `borrow`・`material_state_root`・`set_borrowed_shells` | `composite-shell`・`shell-multi-compose` |
| `decide_casting`・`casting`・`ratio_for`・`side_height_in_tables` | `shell-multi-compose` |
| `swappable_actors`・`spawn_candidates`・`choose`・`reset` | 差し替えを選ぶ画面の spec（次の棚卸で持ち主を決める） |
| `material_id_of`・`MaterialId` の書き方 | `areka-usage-stats`・外の U1 |

## Open Questions

1. **タスクの数が 30 を越えたとき**。見積もりは 29（26〜32）。仮定: 30 に収まる。越えると分かったら、要件を削らずに、次のどれかを開発者が選ぶ。⑴ 上限を越えるのを認める。⑵ 第 1 段の 2〜4 と 7〜8 をそれぞれ 1 つにまとめ、1 タスクを大きくする。⑶ 選べるシェルの一覧を別のスレッドで作る包み（`spawn_candidates`）だけを、差し替えを選ぶ画面の spec へ渡す（要件 10.4 の「画面の操作を止めない」は、一覧の関数が World を読まないことで満たす）。
2. **`areka.actor.swap` を SHIORI が `\![get,property,…]` で読めること**。仮定: 読めてよい（要件 10.3 は「保存も通知もしない」で、読むことは禁じていない）。読めないようにするなら、鍵の表に「名前で読むのを断る」行の種類を足す（`areka-sylphya` の直しが増える）。
3. **側を指さずに選んだときの、選ぶ時点の検査**。作者の指定の側は台本が走るまで分からない。仮定: 在る側のどれか 1 つが要求を満たせば受け付け、登場のときに作者の指定の側で確かめ直す。満たさなければ作者の指定に戻して警告を残す（要件 10.7）。
4. **劇（またはゴースト）自身の既定のシェル**。仮定: 借りる側の入れ物の `shell/master`。「前回使ったシェル」ではない（アクターごとの答えが、利用者の切り替えで変わらないようにする）。
5. **劇の窓のメニューに並べる借りたシェルの鍵**。仮定: `GhostSeatId`（動いているゴーストの番号）。劇の窓が別の鍵を持つなら、劇を起こす spec が `borrowed_shells` に鍵を足す。
6. **作者向けの文書の置き場**。仮定: `doc/material-metadata.md`。pasta へは、リポジトリの `main` のこのパスを変わらない URL として知らせる。配布物（`dist/`）にも入れるかは決めていない。
7. **`.rtf` の利用条件**。仮定: 土台の文字の窓では出さず、OS の関連付けで開く。
8. **起動のときに全部の素材のキーを調べる範囲**。仮定: ゴーストの中のシェルまで全部を調べる。時間が掛かると分かったら、動いているゴーストと最上位の素材に絞る（「Windows で測る値」）。

## Supporting References
- 探した資料・比べた案・考えた道筋は `research.md` の 12 章にある。1〜10 章は最初のギャップ分析で、`areka.*` の名前・差し替えの単位の古い呼び名・spec の分割は 11 章と `requirements.md` が退けた。
- 正典: ukadoc の各 `descript.txt` の `id`・`craftmanurl`、SSP ヘルプ「情報メニュー」、metainfo-standard。
- pasta の取り決め: `book/src/reference/baseware-contract.md`（版 3 で `\![actor,enter,…]` に書き換わる）。
