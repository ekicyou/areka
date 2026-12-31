# 設計の検証: property-catalog-lists

- 検証日: 2026-12-23
- 対象: `design.md`（550 行・コミット `a8b00c1`）・`requirements.md`・`research.md`
- 確かめ方: 設計の主張を、ソースの読みと検索で当たった。`cargo`・実機・SSP は動かしていない。下の問題はコードの読みで立てたもので、赤いテストはまだ無い。
- 要件ディスカッションの決め 10 件は、開発者が確定したものとして扱い、見直していない。

## まとめ

判定は **GO（条件つき）**。写しを 1 つ持ち、読み手は写しだけを読む形は、今の読み口の約束とクレートの向きに合う。起動の前に読み手を登録する口も、SHIORI のスレッドより前に呼べる位置に在る。

ただし、このまま実装すると要件に届かない所が 2 つ在る。どちらも局所の直しで済むので、**タスクを作る前に設計へ書き足すこと**を条件にする。

## 直すべき問題（2 件）

### 🔴 問題 1: `OnOtherGhostClosed` の台本が、終わったゴーストをまだ一覧に見る

- **何が起きるか**: 1 体が終わると、`take_down_seat` は先に周りのゴーストへ `OnOtherGhostClosed` を送り、名簿をファイルへ書き、その後で `unseat` を呼ぶ。設計が `settle` を呼ぶのは `unseat` の終わりなので、知らせを受けた SHIORI（別のスレッド）が `activeghostlist` を読む時点では、終わったゴーストが残っていることがある。UI のスレッドとの競争なので、答えは走りごとに変わりうる。
- **なぜ直すか**: この知らせの台本で残りのゴーストを数えると、答えが 1 つ多くなることがある。終わるゴーストの kanade は知らせの前に止まっているので、5.1 の「終了が終わった後に始まる台本」に当たる。
- **直し方**: `GhostLists` に、席を 1 つ外すだけの口（例 `drop_active(seat)`）を足し、`take_down_seat` が知らせを送る直前に呼ぶ。`unseat` の `settle` はそのまま残す。外してから `unseat` までは同じ UI の処理の中なので、MCP の `get_active_ghost_list` との食い違いは外から見えない。知らせを `unseat` の後へ動かす案は取れない。今のテストが「席を外す前に送る」順を固定している。テストは、B の偽の SHIORI が `OnOtherGhostClosed` を受けた時に `activeghostlist.count` を読み、1 が返ることを確かめる 1 本を足す。
- **要件**: 5.1・8.4
- **設計の場所**: 「一覧を新しくする点」の表の「席を据えた・降ろした・忘れた」の行（`design.md:225`）
- **根拠**: `crates/areka-session/src/seat_closing.rs:458`（送る）・`:472`（`unseat`）、`crates/areka-session/src/seat_closing_notice_tests.rs` の `a_handshake_tells_the_rest_with_the_farewell_before_the_seat_is_unseated`（順の固定）

### 🔴 問題 2: 写しを書く側どうしの決まりが足りず、新しい一覧が消えるか、UI が背景の走査を待つ

> 今の形: `areka-session/src/hooks.rs` は無い。バルーンの切り替えの書き換えは `areka-runtime/src/frame/switch.rs` の `set_current_balloon`。写し `GhostLists` は `areka-runtime/src/ghost_lists.rs` に置き、ここから直に呼ぶ。中身は `design.md` が正本。

- **何が起きるか（消える）**: 写しは 3 つの一覧を 1 つの `Arc` にまとめ、丸ごと差し替える。`rescan` と `refresh_*` は走査の鍵で 1 つずつ通るが、`settle` と、`begin_boot` が起きている並びを載せる所は、どの鍵の下で読み直して書くかが決まっていない。次の順で起きると、入れたばかりのゴーストが次の起動まで一覧に出ない。
  1. UI の `settle` が古い写しを読む。
  2. `install` のスレッドの `rescan` が新しい写しを入れる。
  3. `settle` が、古い `ghosts`・`balloons` に新しい `active` を合わせて入れる。
- **何が起きるか（待つ）**: `refresh_ghost`・`refresh_balloon` は UI のスレッドで走査の鍵を取る。落ちた NAS を根に足した後は、`roots-log` の `rescan` がその鍵を長く持つ。その間にバルーンを切り替えるか descript を読み直すと、手元のフォルダ 1 つを読むだけなのに窓が止まる。表の「走査は UI を止めない」（`design.md:231`）が成り立たない。
- **直し方**: 設計に、書く側の決まりを次の 3 点で書く。
  1. 差し替えは、書き込みの鍵を取り、その中で今の写しを読み直し、自分の持ち分だけを替えて入れる。`rescan` は `ghosts`・`balloons` だけ、`settle` は `active` だけを替える。`refresh_*` は該当の項目だけを替える。ファイルの読みは、`settle` が直に読む分も含めて、鍵を取る前に済ませる。
  2. 走査の鍵の代わりに通し番号を使う。走査は、根を写し取る時に番号を取り、入れる時に、自分より新しい番号の走査が済んでいれば結果を捨てる。
  3. `refresh_*` も番号を取り、その番号と項目を控える。それより前に始まった走査が後から入るときは、控えた項目を重ねる。

  こうすると UI は背景の走査を待たない。`begin_boot` は自分の走査だけを待つ。テストは、走査の途中で止めた `rescan` に `settle`・`refresh_balloon`・新しい `rescan` を割り込ませ、どれの結果も失われず、割り込んだ側が待たないことを `ghost_lists_tests.rs` で確かめる。
- **要件**: 5.1・5.2・5.6・3.12
- **設計の場所**: 「GhostLists（写し）」の不変の条件（`design.md:394`）、「ghost_lists/boot」の `settle`（`design.md:441`）、`ghost_lists_tests.rs` の行（`design.md:490`）
- **根拠**: `crates/areka/src/roots/edit.rs:333`（落ちた NAS でも UI を止めない約束）、`crates/areka/src/install/worker.rs:298`（背景で書く）、`crates/areka-session/src/hooks.rs:91`・`:121`（UI で呼ばれる）

## 良い点

1. **起動の最初の台本に確実に間に合う。** `boot_wired`（`crates/areka-ghost/src/runtime.rs:627`）では、読み口を作った後に SHIORI・kanade・台本のスレッドが起きる。`on_reader` をその間に置くので、待ちも測りも要らず 5.4 を満たす。`BootHooks` に直す呼び手が本番 2・委譲 1・テスト 3 だけなのも、検索と一致した。
2. **今の決まりを写さずに使う。** `catalog_roots` の `union` は項目の型を選ばず、隠れと並びがメニューと同じになる。`Identity` を広げないので、`ghost-material-metadata`・`ghost-uuid` と型を取り合わない。

## 軽い指摘（タスクを止めない）

| # | 指摘と根拠 | 直し方 | 開発者の決め |
|---|---|---|---|
| 1 | 根の並びを変えた直後の台本は古い一覧を読む。5.2 の文を字面どおりに読むと満たさない（設計の Open Questions の 1）。`roots-log` は先に `log_change` の `survey` で全部の根を走査するので（`roots/edit.rs:390-`）、`rescan` をその後に置くと待ちが倍になる。 | `rescan` を記録より先に行う。5.2 には「根の並びの変更は、走査が終わった後に始まる台本から」と条件を足す。 | 要（要件の文が変わる） |
| 2 | `ListedItem.dir` は絶対パスに直すが、`me`・`begin_boot`・`settle` に渡すゴーストのフォルダを直すと書いていない。MCP は `absolute(session.ghost_dir())` を使う（`mcp/resolve.rs` の `active`）。相対のパスで起きると `ghostlist.current` が値なしになる。 | `folder_key` へ渡す前に、どのフォルダも `std::path::absolute` を通すと書く。 | 不要 |
| 3 | 形 `ghostlist.index(*).name` を `PullShape::parse` に渡すと `BadIndex` になる（`areka-sylphya/src/key.rs` の `parse_seg` は `index` の括弧に数字を求める）。 | 引き方の表の `index` は `index(0)` と綴ると書く。形は `(*)` に寄る。 | 不要 |
| 4 | 「触れると赤くなる今のテスト」の表に、引数か欄が変わって組めなくなるテストが無い。`edit_log_order_tests.rs`（4 か所）・`switch_copy_tests.rs`（6）・`install/worker_tests.rs`（3）・`install/desk_overwrite_tests.rs`（1）・`update/worker_panic_tests.rs`（1）・`update/shared_shell_tests.rs`（2）。 | 表に足す。`edit_log_order_tests.rs` は、`queue_change_log` の型を変えず `work` の閉包に `GhostLists` を持たせれば触らずに済む。ただし閉包はスレッドを起こす時の 1 回だけ使われるので、同じ `GhostLists` を持ち続けることを確かめる。 | 不要 |
| 5 | `refresh_ghost` がフォルダを読めなかったときの扱いが無い。`reload_names` は読めなければ今の名前を保って先に戻る（`reload.rs:714-`）。 | 「名前を替えられた時だけ呼ぶ。読めなければ両方の一覧の項目を保つ」と書く。 | 不要 |
| 6 | 起動中のゴーストへの上書きでは、`install_into` の後に `Extracted` を頼むと UI が起動を始める（`install/worker.rs:333-` の `overwrite_running`）。`rescan` をどちらに置くかが無い。 | `gate.end()` の後、`Extracted` の頼みの前に置くと書く。 | 不要 |
| 7 | 切り替えと呼び出しの写しでは、写しのスレッドの `rescan` の直後に `begin_boot` がもう一度走査する。答えを送る前に置くと、写し待ちの起動がその分遅れる。 | 答えを送った後に `rescan` する。起動は自分の走査で新しくなり、予約が下りた時だけこの走査が要る。問題 2 の直しが前提になる。 | 不要 |
| 8 | ゴーストのフォルダの外に在る `icon` は、書かれていてファイルも在るのに値なしになる（`icon_image::resolve` の `OutsideGhost`）。3.8・3.9 はこの場面を書いていない。 | 値なしのままとし、`compat-architecture.md` 8 節の `icon` の行に書く。 | 推奨どおりでよい |

## 確かめて合っていた主張

- 数: 形 82（34・31・17）、待っている名前 49、台帳の持ち主の行 120、`owner_count` の 66・6・42 の足し算。台帳の内訳（11・9・46・21・4・4・25）は合計だけを確かめ、行ごとには数えていない。`roadmap-draft.md` の今の値（120・2・38）も一致した。
- クレートの向きと `Cargo.toml`: `areka-ghost` は `areka-sakura` に、`areka-session` は `areka-runtime` と `areka-sylphya` にすでに依存している。変更は要らない。
- 更新と入れた後の知らせは同じ背景のスレッドが送るので、書いた直後の `rescan` は知らせに間に合う（`update/procedure.rs` の `run_target`、`install/worker.rs`）。
- `areka-session`・`areka` の、ゴーストとバルーンのフォルダへ写す・入れる・更新する経路を検索した。設計の表に無いものは、起動の前の写しとインストール、既定へ戻すときの写し（`ghost_switch_boot.rs` の `switch_to_default`）で、どれも続く `begin_boot` の走査が拾う。
- 起動の文脈（`BootContext`）は、1 体目を起こす前に据わる（`crates/areka/src/main.rs` の `boot_first_ghost` の説明文）。空の根で走査することは無い。
- `OnOtherGhostBooted`・`OnOtherGhostChanged` は起動の台詞が終わった後に送られるので、一覧は新しい。

## 最終の判定

**GO（条件つき）**。理由: 骨格は今のコードに合い、見つけた 2 件は、`GhostLists` の書き方の決まりと呼ぶ所 1 つを足せば閉じる。

次にすること:

1. 問題 1・2 を `design.md` に書き足す（新しくする点の表・不変の条件・テスト）。
2. 軽い指摘の 1 を、設計ディスカッションで開発者に確かめる。2〜7 は設計へ書き足し、8 は推奨どおり進める。
3. その後に `/kiro-spec-tasks property-catalog-lists` へ進む。
