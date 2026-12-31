# ギャップ分析: crate-tangle-src-folders

- 日付: 2026-12-23（UTC）
- 対象のコード: `main` `42f78cf` のソース（作業ブランチの先頭 `6b577bb` は spec の文書だけを足している）
- 要件の状態: この文書を書いた時点では未承認。12 章の指摘と 5 章の扱い（案 b）は、要件の話し合いで反映した。
- 調べ方: リポジトリの読み取りと、リポジトリの外に置いた写しでの**試しの移動**。写しで 836 本を実際に動かし、Windows 向けの型検査と、Linux で走る見張りを回した。リポジトリのソースには触っていない。
- 確かめていないこと: Windows でのリンク・テストの実行・`tools/test-all.ps1`。対象の 7 クレートと本体のテストが「赤になる」「緑のまま」という記述は、断りが無い限りコードを読んだ結果である。
- 数は今の `main` での値で、着手するときに測り直す（要件 1.1）。

## 1. 要約

- **移動は機械でできる**。使い捨てのスクリプトで `mod` の宣言をたどり、4 本以上のかたまり 69 個・836 本を移した。書き換えた参照は 169 か所だけで、ワークスペース全体の Windows 向けの型検査が 1 回で通った。クレートごとに分けた 7 回のコミットでも、毎回通った。
- **`mod.rs` の形は、`<名>.rs` を直下に残す形より直す所が少ない**。`#[path]` の書き換えは 2 行と 680 行の差になる。残す形は、テストを同じフォルダの兄弟に置く今の決まりからも外れる。
- **ただ動かしただけで、黙って緑のまま範囲が狭くなるテストは見つからなかった**。狭くなる見張りは 4 つあるが、4 つとも別の判定で赤になる。危ないのは赤を直すときである。ファイル名だけで集める形のまま直すと、`mod.rs` が 1 件に重なって範囲が減る。
- **逆に、範囲が広がる見張りがある**。`golden_tests.rs` と `ghost_switch_test_support.rs` が `mod.rs` になると、名前の末尾でテストを除く見張りが、この 2 本を本番と読む。
- **クラウド（Linux）でも型検査はできる**。要件の「確かめていない」は、型検査については書き換えられる。リンクとテストの実行は、今も Windows の PC が要る。

## 2. 今のコード

### 2.1 直下の本数とかたまり

要件の「今の値」の表と、4 本以上の列は全部一致した（別に書いたスクリプトで数えた）。

| クレート | 直下 | 切るフォルダ | 動かす本数 | 分けた後の直下 | 最も多いフォルダ（元からの分を含む） |
|---|---|---|---|---|---|
| areka-runtime | 222 | 8 | 134 | 88 | `frame/` 140（移す 61＋元の 79） |
| areka-emo-text | 209 | 11 | 177 | 32 | `actor/` 59 |
| areka-placement | 199 | 13 | 129 | 70 | `follow/` 60（42＋18） |
| areka-session | 190 | 15 | 113 | 77 | `ghost_session/` 24 |
| areka-seriko | 168 | 9 | 137 | 31 | `looper/` 49 |
| areka-emo-compose | 125 | 7 | 54 | 71 | `plan/` 15 |
| areka-emo-present | 123 | 6 | 92 | 31 | `presenter/` 68（41＋27） |
| 合計 | 1,236 | 69 | 836 | 400 | |

- 移す先に同じ名前のファイルがある例は 0。決まりのとおりに分けられないかたまりも 0。
- どの `mod` からも届かない `.rs` は 0。
- 同じファイルを `#[cfg]` で 2 回宣言する所が areka-runtime にある（`frame.rs:41` と `:43`、`balloon_visibility.rs:525` と `:528` など。機能の有無で `pub mod` と `mod` を替える形）。数えるときは、ファイルの重なりを除く。

### 2.2 フォルダを持つモジュールの今の形

ワークスペースの `src/` の直下のフォルダを数えた。

| 形 | 数 | 例 |
|---|---|---|
| `<名>/mod.rs` | 51 | `areka-kanade/schedule`・`areka-session/ghost_swap`・`areka-session/roots`・`areka/menu` |
| `<名>.rs` と `<名>/` | 9 | `areka-runtime/frame`・`areka-placement/follow`・`areka-emo-present/presenter`・`areka-session/readme`・`areka-session/log_file` |

`structure.md` の「モジュール分割パターン」は、大きくなったファイルを `{module}/mod.rs` とサブモジュールへ分ける方針を書いている。同じ文書の areka-placement の節は、`follow.rs` を「ファサード形式の代表例」と呼ぶ。`mod.rs` へ移すと、この 1 文は実物と合わなくなる（要件 7.6 で直す対象）。

`frame`・`follow`・`presenter` は、2 種類の置き方が混ざっている。

- 本番の子は素の `mod attach;` で引き、`frame/attach.rs` に置く（`frame.rs:36` から。`follow.rs:29` からも同じ）。
- テストは `#[path = "frame_…_tests.rs"]` で引き、`src/` の直下に置く（`frame.rs:355` から 57 行・`follow.rs` に 40 行・`presenter.rs` に 39 行）。

### 2.3 `mod` と `#[path]` が探す場所

| 宣言を書くファイル | 素の `mod x;` が探す所 | `#[path = "x_tests.rs"]` の基準 |
|---|---|---|
| `src/foo.rs`（素の `mod foo;` で読まれる） | `src/foo/x.rs` | `src/`（`foo.rs` のあるフォルダ） |
| `src/foo/mod.rs` | `src/foo/x.rs` | `src/foo/` |
| `#[path]` で読まれるファイル | そのファイルと同じフォルダの `x.rs` | そのファイルのあるフォルダ |

`foo.rs` を `foo/mod.rs` にすると、素の `mod x;` の行き先は変わらない。`#[path]` の行は、相手のテストも一緒に `foo/` へ移るので、そのまま届く。

この表は、試しの移動の型検査で裏付けた。移す前後で、7 クレートの全部のモジュールの道が一致した。

### 2.4 公開の範囲と `super::`

ファイルを動かしても、モジュールの木は変わらない。`pub(super)`・`pub(crate)`・`super::`・`use super::*` はモジュールの木で決まるので、書き換えは要らない。

- 試しの移動で、`use`・`super::`・公開の範囲の書き換えは 0 行だった。
- 対象の 7 クレートに `pub(in …)` は 1 件も無い。
- 記録の出所の名前（`module_path!` と `tracing` の既定の target）は、モジュールの道で決まるので変わらない。
- **変わる物もある**: `file!()` と `Location::caller()` は、新しいファイルの道を返す。使う所は、テストの失敗の文と待ちの名札（`ghost_switch_test_support.rs:792`・`seat_closing_stop_tests.rs:90` など）で、値を決まった文字列と比べる所は見つからなかった。本番の記録にファイルの道を出す設定（`with_file`）も見つからなかった。panic の知らせに出る道は変わる。

`brief.md` の案の「フォルダのモジュールの再公開で保つ」は要らない。要件 3.3・3.4 は、このまま満たせる。

## 3. 置く形の比べ

### 3.1 3 つの案

- **案 A**: 先頭のモジュールを `<名>/mod.rs` にする（要件の決め 5）。
- **案 B**: 先頭のモジュールを `<名>.rs` のまま直下に残し、ほかを `<名>/` へ移す。
- **案 C**: 新しく切るフォルダは案 A、今 `<名>.rs` と `<名>/` の形の 3 つ（`frame`・`follow`・`presenter`）は案 B。

A と B は写しで実際に動かして測った。C は B の数から拾った見積もりで、動かしていない。

| 比べる点 | A | B | C（見積もり） |
|---|---|---|---|
| 動かす本数 | 836 | 767 | 833 |
| `#[path]` の書き換え | 2 行 | 680 行 | 約 136 行 |
| `include_str!` ほかの書き換え | 139 か所 | 125 か所 | A に近い |
| `crate_source!` の書き換え | 28 か所 | 14 か所 | A に近い |
| 書き換えるファイル | 36 本 | 101 本 | 未計測 |
| 分けた後の直下（合計） | 400 | 469 | 403 |
| ワークスペースの型検査（Windows 向け） | 通った | 通った | 未確認 |
| `frame.rs` のような今の道 | 切れる | 残る | 3 つだけ残る |
| テストの名前の決まり | `mod.rs` の行がそのまま当たる | 外れる（下に書く） | 3 つは外れる |

**案 B が決まりから外れる理由**: `structure.md` は、テストを「同一ディレクトリの兄弟ファイル」に置き、`<stem>` を同じフォルダの中で探すと決めている。B では `foo.rs` が `src/`、`foo_tests.rs` が `src/foo/` に分かれる。`#[path = "foo/foo_tests.rs"]` という 3 つ目の書き方が要り、決まりの文も直すことになる。A なら `bar/mod.rs` の `<stem>` は親のフォルダの名前、という今の行のとおりに `frame/frame_…_tests.rs` が正しい名前になる。

**案 A の弱い所**:

- エディタのタブや検索の結果に `mod.rs` が 69 本並ぶ。ワークスペースには今も 51 本ある。
- `actor.rs` のような裸の名前を書いた文書とコメントが、実在しないファイルを指す（5 章）。
- 名前の末尾でファイルを見分ける見張りが、`mod.rs` を見分けられない（4 章）。

**案 A でも書き換える `#[path]`** は次の 2 行で、どちらも `../` を消す。

- `crates/areka-runtime/src/frame/work_area_sync.rs:295`
- `crates/areka-emo-present/src/presenter/hit.rs:179`

### 3.2 分けた後も残る混ざり

- `frame/` の中に、接頭辞の無い名前（`dpi_resolve_tests.rs`）と付いた名前（`frame_…_tests.rs`）が並ぶ。`follow/`・`presenter/` も同じ。要件 2.4・2.5 のとおりなら、名前は揃えない。
- areka-session の `readme`・`log_file` と areka-placement の `test_support` は、直下のファイルが 3 本以下なので、`<名>.rs` と `<名>/` の形のまま残る。
- 対象でないクレートの同じ形（areka-emo-atlas の `decode`、本体の `roots`・`taskbar_button`）も残る。

## 4. ソースの字面を読むテスト

### 4.1 分け方

試しの移動（案 A・`include_str!`・`crate_source!`・`#[path]` だけを直した状態）を基準に、4 つに分けた。

- **止**: 直さないとコンパイルが止まる。
- **赤**: コンパイルは通り、テストが赤になる。
- **緑**: 直さなくても緑で、範囲も同じ。
- **広**: 緑のまま、範囲が広がる。

「黙って狭くなる」に当たる物は、今は無い。

### 4.2 コンパイルのときに読む物

> 今の形: `body_systems.rs`・`body_systems_tests.rs`（`areka-session` と `areka/src/session_tests/` の両方）は無い。

`include_str!` と `crate_source!` で、動かすファイルを読む所は 25 ファイル・166 か所ある。読む側も一緒に動き、相手の名前が変わらない所は、書き換えなくてよい。それ以外は「止」になる。

| 読むテスト（`crates/` を省く） | 行 | 読む物 | 数 |
|---|---|---|---|
| `areka-emo-text/src/lib.rs` | 209-523 | 名簿 `PURE_SOURCES` | 95 |
| `areka-emo-text/src/draw_format_metrics_tests.rs` | 573-903 | `DRAW_RS`・`DRAW_FACADE_SOURCES` | 8 |
| `areka-emo-text/src/layout_styled_tests.rs` | 699-703 | `layout*.rs` の 5 本 | 5 |
| `areka-emo-text/src/layout_cursor_overflow_tests.rs` | 410-411 | `layout_scan*.rs` | 2 |
| `areka-emo-text/src/state_decoration_reset_tests.rs` | 556・620 | `state_decoration.rs` | 2 |
| `areka-emo-text/src/look_font_tag_tests.rs` | 392 | `look.rs` | 1 |
| `areka-emo-compose/src/composer_tests.rs` | 277-314 | `plan*.rs`・`look_apply.rs` | 6 |
| `areka-placement/src/measure_template_tests.rs` | 184-248 | `measure*.rs` | 4 |
| `areka-placement/src/spawn_zorder_chain_wiring_tests.rs` | 253 | `spawn.rs` | 1 |
| `areka-placement/src/zorder_group_ledger_state_tests.rs` | 517・532 | `zorder_group_ledger.rs` | 2 |
| `areka-runtime/src/balloon_visibility_phase_zorder_chain_tests.rs` | 232 | `balloon_visibility_phase.rs` | 1 |
| `areka-runtime/src/frame/phase_cost_tests.rs` | 108・149 | `../frame.rs` | 2 |
| `areka-runtime/src/frame_harness_tests.rs` | 40 | `frame_test_support.rs` | 1 |
| `areka-runtime/src/frame_move_order_tests.rs` | 127・163 | `frame.rs` | 2 |
| `areka-runtime/src/frame_text_advance_tests.rs` | 193 | `frame.rs` | 1 |
| `areka-runtime/src/frame_work_area_resnap_tests.rs` | 235 | `frame.rs` | 1 |
| `areka-runtime/src/frame_work_area_sync_tests.rs` | 387 | `frame.rs` | 1 |
| `areka-runtime/src/zorder_wiring_tests.rs` | 245 | `frame.rs` | 1 |
| `areka-session/src/body_systems_tests.rs` | 246 | `ghost_session.rs` | 1 |
| `areka-session/src/other_ghost_line_tests.rs` | 126 | `other_ghost_line.rs` | 1 |
| `areka/src/tick_gate_config_producers_tests.rs` | 22-192 | emo-text・runtime | 7 |
| `areka/src/placement_tests/zorder_group_branch_coverage_tests.rs` | 54-88 | placement | 8 |
| `areka/src/placement_tests/zorder_inversion_branch_coverage_tests.rs` | 37-62 | placement | 8 |
| `areka/src/placement_tests/measure_template_tests.rs` | 25-55 | runtime | 3 |
| `areka/src/runtime_tests/zorder_wiring_tests.rs` | 33・77 | session | 2 |

ほかに、検体の `surfaces.txt` を `../tests/fixtures/…` で読む `include_str!` があり、読む側が 1 段深くなる分だけ `../` が増える（areka-emo-compose・areka-emo-present・areka-seriko）。これも「止」になる。

**見出しの文字列は「緑」のまま古くなる**。`("draw.rs", include_str!(…))` の左や、`"areka-placement/zorder_group_ledger_tests.rs"` は表示用の名前なので、直さなくても赤にならない物がある（`zorder_group_branch_coverage_tests.rs:53` など）。要件 5.1 はソースのコメントだけを名指していて、この文字列を書いていない。

**同じ名前の別のファイルに当たる危険**: 移した先で、相対の道がたまたま別のファイルに届く例を探した。0 件だった。

### 4.3 走るときにフォルダを列挙する物

列挙と絞り込みの条件を写し取り、試しの移動の前と後で、読むファイルの集まりを比べた。

| 見張り | 場所 | 前 → 後 | 分類 | 訳 |
|---|---|---|---|---|
| 純粋層の名簿の突き合わせ | `areka-emo-text/src/lib.rs:650` | 208 → 31 | 赤 | `read_dir` が 1 段だけ。50 本を超えることを確かめる判定（`:668`）と、消えたファイルの判定で落ちる |
| `draw*.rs` の名簿 | `areka-emo-text/src/draw_format_metrics_tests.rs:595` | 5 → 0 | 赤 | 名簿との等値で落ちる |
| `TextLayout` の生成口は 1 つ | `areka-emo-text/src/draw_line_store_tests.rs:785` | 77 → 19 | 赤 | `name == "draw.rs"` の本体が見つからず、`inside > 0` で落ちる |
| `zorder_` の名簿（placement） | `areka-placement/src/test_support.rs:534`・`spawn_zorder_pair_deferred_tests.rs:220` | 2 → 0 | 赤 | `zorder_group_ledger/mod.rs` は `zorder_` で始まらない。較正と名簿の実在で落ちる |
| `zorder_` の名簿（runtime） | `areka-runtime/src/placement_tests/spawn_zorder_pair_deferred_tests.rs:110` | 3 → 3 | 緑 | 今は動かす物が当たらない |
| `state.actors()` の走査点 | `areka-runtime/src/frame_attach_tests.rs:607`・`:624` | 1,420 → 1,422 | 赤・広 | `crates/areka-emo-text/src/actor_frame_whole.rs` の道が変わる |
| 記憶のファイルの名前の持ち主 | `areka-session/src/sylphya_spelling_tests.rs:15`・`:103` | 1,419 → 1,420 | 赤・広 | 持ち主の `areka-session/src/alert.rs` の道が変わる |
| 刻みを起こす口の名簿 | `areka/src/tick_gate_config_producers_tests.rs:19`・`:460` | 458 → 459 | 赤・広 | 左の見出しが、列挙した道と比べられる |
| 期限つきの降ろしの許可表 | `areka/src/session_tests/session_end_deadline_body_tests.rs:19` | 323 → 324 | 赤・広 | `areka-session/session_end.rs` を 4 か所で名指す（`:25`・`:29`・`:142`・`:156`） |
| `WinHttp` の綴り | `areka/src/update/worker_tests.rs:889` | 325 → 326 | 広 | |
| OS の「開く」の綴り | `areka/src/session_tests/readme_body_tests.rs:16` | 同じ | 緑 | `readme/` は動かない |
| `engage` の呼び手 | `areka/src/session_tests/readonly_body_tests.rs:56` | 651 → 651 | 緑 | `readonly` は 2 本で動かない。後で `readonly/` を切ると、前方一致 `readonly_` が外れて赤になる |
| 規則の表の target の実在 | `areka/src/session_tests/log_history_convention_body_tests.rs:33` | — | 緑 | `<名>.rs` と `<名>/mod.rs` の両方を探す |
| 合成の形式の定数（wintf） | `wintf/src/ecs/graphics/format_tests.rs:164` | 306 → 306 | 緑 | areka-emo-text・areka-emo-present も歩く |
| 記録の捕捉の例外表 | `log-capture-kit/tests/with_default_guard_test.rs:131`・`:135` | — | **赤（実際に走らせた）** | `follow_transition_diag_tests.rs`・`follow_window_move_diag_tests.rs` の道が変わる。2 件が落ちた |
| 同期の送信の許可表 | `log-capture-kit/tests/sync_send_guard_test.rs:90` | 1,343 → 1,345 | **広（実際に走らせて緑）** | |
| 1,000 行の見張り | `log-capture-kit/tests/file_length_guard_test.rs:64` | — | **緑（実際に走らせた）** | 例外の 1 本は `placement_tests/` の中で動かない |
| 永続化を止める口・一時パス・束縛の公開・確保の数え・走査器の較正 | `log-capture-kit/tests/` の 5 本 | — | **緑（実際に走らせた）** | 名簿に動かすファイルが無い |
| ukadoc の台帳の突き合わせ | `ukadoc-survey/tests/consistency.rs` ほか | — | **緑（実際に走らせた）** | 移す前と後で結果が同じ。前から落ちる 6 件は、Windows の道の形を前提にする単体テスト |
| `sample_path_guard_test.rs`・`doc_tree_guard_test.rs` | `log-capture-kit/tests/` | — | 未実行 | 読んだ限り、動かすファイルの道は名簿に無い |

前後の数が「同じ」「1 増えた」の行も、**中身が 1 対 1 で対応すること**を確かめた。失われたファイルは、上の 4 行（名簿 3 つと placement の `zorder_`）のほかに 0 本だった。

対象のクレートを読まないので外した物: areka-impl-watch の `main_layering_tests.rs`、areka-reactor の `lib_tests.rs`、wintf の `zorder_*`・`tick_gate_tests.rs`、areka-placement の `zorder_property_deferral_tests.rs`（areka-sylphya を読む）。

### 4.4 直すときに範囲が狭くなる所

1. **`mod.rs` が重なる**: `areka-emo-text/src/lib.rs:651` は、ファイル名だけを `BTreeSet<String>` へ集める。`read_dir` を下まで歩く形に替えても、ファイル名のままだと、11 本の `mod.rs` が 1 件に重なる。10 本が載っていなくても気付けない。`src/` からの相対の道（`actor/mod.rs`）を鍵にすると防げる。
2. **見分けの名前**: `draw_line_store_tests.rs` の `name == "draw.rs"` を `name == "mod.rs"` に替えると、ほかのフォルダの `mod.rs` にも当たる。ここも相対の道で比べる。
3. **頭の一致**: `draw` で始まる名前の絞り込みは、`draw/` の下かどうかに替えられる。`src/` の直下の `draw*.rs` も見続けないと、後から直下に足したファイルを逃す。
4. **`zorder_` の絞り込み**: `zorder_chain_compose/mod.rs` を拾うには、`mod.rs` のときに親のフォルダの名前を見る。この部品は areka-runtime の片割れも使う（`areka-placement/src/test_support.rs:534`）。
5. **テストの除き方**: `golden_tests/mod.rs`（areka-emo-compose）と `ghost_switch_test_support/mod.rs`（areka-session）は、`_tests.rs`・`_test_support.rs` の絞り込みを抜ける。今は広がった分に見張りの語が無く、余計な赤は出ない見込み。ただし `ghost_switch_test_support` は `sylphya.toml` を綴る（`:492`・`:503`）。`sylphya_spelling_tests.rs` は道の全体で `test_support` を探すので、これは今も除かれる。要件 4.3 は「同じであること」を求めるので、広がる側も直す対象になる。

5 の扱いには次の 3 つがある。

- **(a)** 6 つの見張りの絞り込みに「`mod.rs` なら親のフォルダの名前で見る」を足す。
- **(b)** 先頭のモジュールがテストか支えのかたまりは、`mod.rs` にせず直下に残す。要件 2.1・2.9 に例外が要る。直下は 11 本増える。
- **(c)** 広がることを認め、要件 4.3 の「同じ」を「欠けない」に緩める。

(a) は、後から切るフォルダにも効く。

### 4.5 狭くなっていないことの示し方

| 手段 | 分かること | 限界 | どこで走るか |
|---|---|---|---|
| rustc の依存の一覧（`target/…/deps/*.d`）を前後で比べる | `include_str!` を含めて、コンパイルが読んだファイルの全部 | クレートごとの合計で、テストごとには分かれない | Linux でもできる。**試した。7 クレートと本体で、差は 0** |
| 列挙の条件を写したスクリプトで、前後の集まりを比べる | 4.3 の表の形で、欠けと増えの両方 | 条件の写し間違いがありうる | Linux でもできる。**試した** |
| 見張りの中で、読んだファイルの一覧を一時的に書き出す | テストが本当に読んだ物 | 書き出しを戻し忘れない手順が要る | Windows だけ |
| わざと違反を 1 行入れ、赤になるのを見る | 移した先のファイルを本当に見ていること | 見張りの数だけ手間がかかる | Windows だけ（log-capture-kit の一部は Linux でも） |
| 名簿の件数の定数を変えない（`PURE_SOURCES` の 122 など） | 手書きの名簿の減り | 列挙する側には効かない | 常時 |

依存の一覧と、列挙の条件の比べの 2 つで、要件 4.2・4.3 の大半を示せる。わざと違反を入れる確かめは、列挙の仕方を書き換える 4 つ（4.3 の表の上の 4 行）に絞る案がある。

テストの名前は、モジュールの道と `#[test]` の関数の名前の組を、前後で比べた。7 クレートの 8,600 本が全部一致した（字面で数えた物で、マクロが作るテストは含まない）。`cargo test -- --list` での突き合わせは、Windows で行う。

## 5. 道具と文書の道

案 A で動くファイルの名前が現れる所を数えた。「道つき」は `<クレート>/src/<名>.rs` の形、「名前だけ」は `actor.rs` のような形である。`mod.rs` ができるので、同じ名前のファイルがほかのクレートにもあるときは、どちらを指すかを文から読む必要がある。

| 場所 | 道つき | 名前だけ | 覚え書き |
|---|---|---|---|
| `doc/compat-architecture.md` | 228 | 46 | ほかに `presenter/show.rs` のような短い道が 13 |
| `doc/ukadoc-coverage/` | 125 | 80 | 短い道 265 は、ほとんどがほかのクレートの同名のファイル（`areka-sylphya` の `actor.rs` など） |
| `.kiro/steering/structure.md` | 8 | 97 | 要件 7.6 の対象 |
| `.kiro/steering/roadmap.md` | 13 | 188 | 要件 5.1 の範囲に入っている |
| `doc/roadmap-overview-2026-10-16.html` | 0 | 81 | 日付つきの過去の記録 |
| 対象のソースほかのコメント（`crates/**/*.rs`） | 43 | 751 | 先頭のモジュールを名前だけで書いた所が 268。うち 184 は同じ名前のファイルがほかにもあり、動かないファイルを指す物が混ざる |
| `doc/anchor-compat.md` ほか `doc/` の残り | 14 | 13 | |
| `tools/package.ps1`・`tools/perf/` | 5 | 3 | コメントだけ。道を読む処理は無い |
| `.claude/`・`tech.md`・`product.md`・`logging.md` | 4 | 2 | |
| `crates/**/*.md` | 約 32 | 約 13 | **要件 5.1 の範囲に入っていない**。areka-seriko の検体の README が 1、ほかは `crates/pilot/` の調べの記録 |

- **道つき**は、対応表で機械に置き換えられる。`crates/<クレート>/src/` まで付いていれば、指すファイルは 1 つに決まる。
- **名前だけで、先頭のモジュールでない物**（`actor_box.rs` など）は、名前が変わらないので、そのままでも検索で見つかる。
- **名前だけで、先頭のモジュールの物**（`draw.rs` など）は、実在しない名前になる。機械では決まらず、数も多い。
- 決め 7 の「約 390 か所」は、対象のクレートの `src/` を名指す所の全部（今は 409）に近い。そのうち動くファイルを指すのは 228 である。
- `tools/` に、`src/` を歩いて数える処理は見つからなかった。1,000 行の上限を見るのは `file_length_guard_test.rs` で、下のフォルダも歩く。

名前だけの物の扱いには次の 3 つがある。

- **(a)** 全部直す。800 か所を超え、1 つずつ読む手間がかかる。
- **(b)** 道つきの全部と、`structure.md` の全部を直す。コメントの名前だけの物は直さない。要件 5.3 の「移す前の道」を「`/` を含む道」と定める。
- **(c)** (b) に加えて、対象の 7 クレートのコメントにある先頭のモジュールの名前（最大 268）を、`draw.rs` から `draw` のようにモジュールの名前へ直す。

## 6. 移動を機械で行う

### 6.1 手順

試したスクリプトは約 150 行の Python で、次のことをする。設計で同じ物を作り直せるよう、要点を書く。

1. コメントと文字列を空白に替えてから、`mod` の宣言と `#[path]` を拾い、`lib.rs` からたどって木を作る。
2. 先頭のモジュールごとに、直下のファイルを重なり無しで数え、4 本以上を選んで対応表（前の道 → 後の道）を作る。
3. `#[path]`・`include_str!`・`include_bytes!` の相対の道を、前の場所で実物に解き、対応表を通し、後の場所からの相対の道に直す。
4. `crate_source!` の 2 つ目の文字列を、対応表で置き換える。
5. `git mv` で動かす。
6. もう一度木を作り、モジュールの道の一覧が前と同じことを確かめる。
7. `cargo fmt --all` をかける。道が長くなって折り返しが変わる所が 19 ファイルで出た。

このスクリプトが直さない物: 名簿と許可表の文字列、列挙の仕方、見出し、コメント、文書。4 章と 5 章の作業が残る。

差分は、動いた 836 本のうち 812 本が中身の変更なし（git の類似度 100%）、残りも 97% 以上だった。squash でまとめても、git は名前の変更として追える見込み。

先頭のモジュールを `lib.rs` が `#[path]` で宣言する例がある（areka-placement の `placement_prepare_tests.rs` など 10 個、areka-seriko の `lib_test_support.rs`）。今はどれも 3 本以下で、動かない。着手のときに 4 本以上になっていれば、`lib.rs` の `#[path]` を消し、フォルダの名前をモジュールの名前（`prepare_tests`）にする。このとき中のファイルの `<stem>`（`placement_prepare_tests`）はフォルダの名前と合わない。要件 1.4 で動かさない扱いにする案もある。

### 6.2 クレートの順

下の順で動かし、7 回とも型検査が通った（ほかの順は試していない。クレートどうしの待ちは無い見込み）。クレートをまたいで読むのは本体のテスト 5 ファイルと、道を文字列で持つ見張りなので、そのクレートのコミットに入れる。

| 順 | クレート | 参照の書き換え | 一緒に直すほかのクレート | 見張りの直し |
|---|---|---|---|---|
| 1 | areka-emo-present | 2 | なし | なし |
| 2 | areka-seriko | 2 | なし | なし |
| 3 | areka-emo-compose | 14 | なし | `golden_tests/mod.rs` の除き方 |
| 4 | areka-emo-text | 101 | 本体・areka-runtime | 列挙の 3 つ・`frame_attach_tests.rs:608`・刻みの名簿の見出し |
| 5 | areka-placement | 22 | 本体・log-capture-kit | `zorder_` の名簿・`with_default_guard_test.rs` |
| 6 | areka-runtime | 24 | 本体 | 刻みの名簿の見出し |
| 7 | areka-session | 4 | 本体 | `alert.rs`・`session_end.rs` の道・`ghost_switch_test_support/mod.rs` の除き方 |

小さい所から始めると、スクリプトの誤りが早く見つかる。要件 6.5 の「どのコミットでもビルドできる」は、型検査の範囲では満たせると確かめた。テストも各コミットで緑にするなら、見張りの直しを同じコミットに入れる。

### 6.3 確かめられる場所

| 確かめ | Linux（クラウド） | Windows（PC） |
|---|---|---|
| ワークスペース全体の型検査（テストと例を含む） | **できる**。`cargo check --target x86_64-pc-windows-msvc --workspace --all-targets`。`libsqlite3-sys` の C のビルドだけは、空のファイルを作る偽の `cl.exe`・`lib.exe` に差し替えた | できる |
| `cargo fmt --all -- --check` | できる | できる |
| モジュールの道・テストの名前・依存の一覧の比べ | できる | できる |
| log-capture-kit の見張り | 8 本はできた（`rustc --test` で 1 本ずつ組む。クレートとしては Linux で組めない） | できる |
| `ukadoc-survey` の突き合わせ | できる（別の理由で落ちる 6 件を除く） | できる |
| 7 クレートと本体のテストの実行、`cargo test -- --list` | **できない**（リンクできず、Windows の API が要る） | できる |
| `tools/test-all.ps1` | できない | できる |
| `crate-tangle-survey` の道具（`crate-survey`） | 実装がまだ無い。設計では Linux でも走る | 実装がまだ無い |

偽の `cl.exe` を使った型検査は、リンクの成否を示さない。

Windows の道の長さは、新しい道が最長で 91 字（今は 73 字）。260 字の上限には余裕があるが、開発者のワークツリーの置き場所での長さは測っていない。

## 7. ほかの spec との関わり

### 7.1 crate-tangle の列

> 今の形: `session_hooks.rs`・`body_systems.rs` は無い。ファイルの数は今の `main` で数える。

- **`crate-tangle-survey`**（2026-12-23 に設計が `main` に入ったので書き直した）: 要件・設計・タスク分解までが済み、道具 `crate-survey` の実装はまだ無い。クレートごとの直下の数（合計・本番・テスト）と、ファイル名の接頭辞の集まりを出す。どの集まりで切るかは本 spec に任せている（あちらの決め 7）。本 spec は接頭辞ではなく `mod` の木で数えるので、集まりの数は合わない。直下の数だけを比べる。許す値の表の数の名前は `src_root_files`、鍵は `crate`、`reason` は必須で、着地の時点の行は 0。使い方の決定は 14.4。
- **`crate-tangle-interface`**: 型が下のクレートへ移り、`session_hooks`・`body_systems` などが消えるか小さくなる。かたまりの本数は変わる。
- **`crate-tangle-tests-home`**: 本体の `runtime_tests/`・`session_tests/`・`placement_tests/` のテストが、runtime・session・placement へ移る。4.2 の本体の 5 ファイルも、読む相手のクレートへ移りうる。そのときは `crate_source!` が相対の `include_str!` に替わる。4 章の表は、着手のときに作り直す。

### 7.2 設計まで進んだ spec

`.kiro/specs/*/design.md` は 37 本あり、36 本が、動くファイルを名前で挙げている（名前がワークスペースで 1 つに決まる物だけを数えた）。多いのは `balloon-canon-residue`（23）・`choice-marker-styling`（22）・`emo-text-color-glyph-reuse`（21）・`balloon-inline-image`（19）・`range-choice-tag`（16）・`balloon-font-file`（16）。14 本は、対象のクレートに新しいファイルを足す（`ghost-uuid` の `ghost_session_uuid.rs` など）。

- **本 spec が先に着地したとき**: 残りの設計の道は古くなる。決め 7 のとおり `.kiro/specs/` を直さないなら、後の spec は `structure.md` の決まりと名前から新しい場所を読み取る。前の道 → 後の道の対応表を本 spec のフォルダに残すと、読み替えに使える。
- **ブランチが残ったまま着地したとき**: 動いたファイルへの変更は、git が名前の変更をたどって合わせる見込み。新しく足したファイルは直下に残り、親が `#[path]` で引く物なら、届かずにコンパイルが止まる見込み（どちらも試していない）。同じウェーブに置かない約束で避ける。
- **足して 4 本になるとき**: 要件 7.3 は、足した spec がフォルダを切ると定める。今 3 本のかたまりは 24 個ある（要件の表の 93 − 69）。1 本足しただけの spec が 4 本の移動と見張りの直しを負うので、その spec のタスクの見積もりが増える。

### 7.3 `doc-compat-architecture-rename`

`doc/COMPAT_ARCHITECTURE.md` の名前を変え、クレートのコメントを直す。本 spec が直す 228 か所と同じファイルを触る。どちらが先でも、対応表の置き換えは後からかけ直せる。

## 8. `structure.md` に足す文の案

テストの置き方の節（`Unit Tests`）の後に置く案。値は要件の決めのまま。

```markdown
#### `src/` のフォルダの切り方

- **かたまり**: `lib.rs`（無ければ `main.rs`）が宣言するモジュール 1 つと、そこから `mod` でたどって届くファイルのうち、`src/` の直下にある物。接頭辞では数えない（`balloon_limit` と `balloon_lock` は別のかたまり）。
- **切る基準**: かたまりが 4 本以上になったら `src/<モジュール名>/` へ全部移す。ファイルを足して 4 本にした spec が、その spec の中で切る。
- **形**: 先頭のモジュールは `<モジュール名>/mod.rs`。ほかのファイルの名前は変えない。`pub use` も、本番の宣言の `#[path]` も足さない。
- **直下に残す物**: `lib.rs`・`main.rs`・`bindings*.rs`・3 本以下のかたまり。
- **当てはまるクレート**: areka-runtime・areka-emo-text・areka-placement・areka-session・areka-seriko・areka-emo-compose・areka-emo-present と、直下が 100 本以上になったクレート。
- テストの名前（`<stem>_<モジュール名>.rs`）と 1 ファイル 1,000 行の目安は、フォルダの中でも同じ。
- **ソースの字面を読むテスト**は、下のフォルダまで歩き、`src/` からの相対の道で見分ける。ファイル名だけで集めると、`mod.rs` が 1 件に重なる。テストを除くときは、`mod.rs` なら親のフォルダの名前を見る。
```

同じ文書で、実物と合わなくなる所:

- 267 行の「モジュール分割パターン」（`mod.rs` を勧める文。食い違いは無く、上の節を指す 1 文を足せる）。
- areka-placement の節の `follow.rs`（ファサード形式の代表例）。
- areka-runtime の節の「`frame/` と `frame_*.rs`」「`spine*.rs`」。
- areka-session の節の「モジュールは `src/<name>.rs`・`src/roots/`・`src/readme/`」。
- areka-emo-text の節の主要なファイルの一覧と、「`src/*.rs` の実ファイル集合と突き合わせる検査」。

## 9. 要件と資産の対応

| 要件 | 使える物 | 足りない物 | 印 |
|---|---|---|---|
| 1 対象を着手のときに決める | `mod` の木をたどるスクリプト（試した物） | 着手のときの測り直し。道具の置き場所（残すか、使い捨てか） | Missing |
| 2 分ける決まり | `mod.rs` の先例 51 個 | `lib.rs` が `#[path]` で宣言する先頭のモジュールの扱い | Constraint |
| 3 道と振る舞いを変えない | モジュールの木が変わらない性質。前後の一致を確かめた | 無し | — |
| 4 字面を読むテスト | 較正と名簿の件数を持つ見張り | 列挙の 4 つの直し・許可表の道の直し・`mod.rs` のときのテストの除き方 | Missing |
| 5 道具と文書 | 対応表での置き換え | 名前だけの物の扱い・`crates/**/*.md` の扱い | Unknown |
| 6 前後の比べ | `tools/test-all.ps1` | `crate-survey`（設計まで済み・実装はまだ無い） | Constraint |
| 7 `structure.md` | テストの置き方の節・モジュール分割パターン | フォルダを切る基準の節 | Missing |

## 10. 進め方の案

| 案 | 中身 | 良い所 | 悪い所 |
|---|---|---|---|
| 1 | 全部のクレートを 1 つの PR で分ける。コミットはクレートごと（決め 6） | ほかの spec を止めるのは 1 回。見張りの書き換えも 1 回 | 848 ファイルの差分。レビューは、対応表と前後の比べに頼る |
| 2 | 先に見張りを直す PR、次に移動の PR | 移動の PR が、道の置き換えだけになる。先の PR は今の配置のまま緑で確かめられる | PR が 2 つ。「1 feature = 1 PR」の決まりから外れる |
| 3 | 案 1 の中で、最初のコミットを見張りの直しにする | PR は 1 つのまま、案 2 の良い所を持つ。下まで歩く形・相対の道・親のフォルダの名前を見る形は、動かす前の配置でも同じ結果になるはず（未確認） | 最初のコミットの直しが、まだ無いフォルダのための形になる |

**規模**: M（3〜7 日）。移動は機械で済み、時間は、見張り約 10 個の直し・文書の道・Windows での確かめにかかる。タスクは 12〜16 の見込みで、要件 1.6 の 30 には届かない。

**リスク**: 中。移動そのものは低い（型検査で止まる）。上げているのは、見張りの直しで範囲が狭くなること（4.4）と、上流の 2 本の着地で一覧が変わること。

設計で推す組み合わせは、**案 A（`mod.rs`）と進め方の案 3** である。決めるのは要件と設計の話し合いで行う。

## 11. 設計で決めること

1. 先頭のモジュールの形: `mod.rs`（A）・直下に残す（B）・3 つだけ残す（C）。
2. 列挙する見張りの鍵を、`src/` からの相対の道に揃えるか。`PURE_SOURCES` の左の名前も道にするか。
3. テストや支えが先頭のモジュールのかたまり（`golden_tests`・`ghost_switch_test_support`）の扱い（4.4 の a・b・c）。
4. 見張りの直しの順: 移す前のコミットに分けるか、クレートごとのコミットに入れるか。
5. 名前だけの参照（`draw.rs` など）をどこまで直すか（5 章の a・b・c）。`roadmap.md`・`doc/roadmap-overview-2026-10-16.html`・`crates/**/*.md` を範囲に入れるか。
6. 狭くなっていないことの示し方: 4.5 のどれを使い、わざと違反を入れる確かめを何個の見張りで行うか。
7. スクリプトと対応表の置き場所: 使い捨てにするか、対応表だけを本 spec のフォルダに残すか。
8. クレートの順と、コミットごとに走らせる確かめ（型検査だけか、触ったクレートのテストもか）。
9. `lib.rs` が `#[path]` で宣言する先頭のモジュールが 4 本以上になったときの扱い。
10. 見出しの文字列（赤にならない物）を直す範囲。
11. `crate-tangle-survey` の「接頭辞の集まり」と、本 spec の `mod` の木での数え方を揃えるか。
12. 要件 7.3 の「足した spec が切る」を、3 本のかたまり 24 個に近い spec へどう知らせるか。

## 12. 要件への指摘

1. **要件 5.3 と 5.4 が食い違う**。5.3 は「移す前の道が 1 つも残っていない」、5.4 は「残した道がありうる」と書く。5.3 に「5.4 で残した物を除いて」が要る。
2. **「道」の範囲が決まっていない**（要件 5.1・5.3）。`draw.rs` のような名前だけの物を含むかで、作業の量が大きく変わる。
3. **要件 5.1 の範囲に `crates/**/*.md` と、テストの中の見出しの文字列が無い**。
4. **要件 5.1 は `.kiro/steering/` の全部を含むので、`roadmap.md` も入る**。道つきが 13、名前だけが 188 ある。完了した spec の記録を含む文書なので、5.4 で残すのか、範囲から外すのかを書くと迷わない。
5. **決め 5 の「今の `#[path]` の行を書き換えずに済む」には例外が 2 行ある**（3.1）。要件 3.6 の範囲の直しなので、要件の文は変えなくてよい。
6. **決め 7 の「約 390 か所」は多い**。動くファイルを指すのは 228 か所である。
7. **要件 3.6 は「移したファイルの差分」だけを縛る**。試しの移動では、動かないファイルも 12 本書き換えた。3.7 が全体の差分を見るので抜けは無いが、3.6 を「移したファイルと、道を直したファイル」に広げると文が揃う。
8. **Boundary Context の「クラウドのセッション（Linux）では、対象のクレートのビルドとテストは確かめていない」**は、型検査ができると分かったので書き換えられる（6.3）。
9. **要件 4.3 の「同じであること」は、範囲が広がることも禁じる**。4.4 の 5 の 2 本がこれに当たる。意図どおりなら、そのままでよい。

## 13. 設計へ持ち越す調べ（Research Needed）

- Windows での、7 クレートと本体のテストの実行。4.3 の「赤」「緑」の見込みの突き合わせ。
- 開発者のワークツリーの置き場所での、道の長さ。
- 上流の `crate-tangle-interface`・`crate-tangle-tests-home` が着地した後の、対象の表と 4 章の一覧の作り直し。
- 見張りを相対の道で比べる形に直したとき、動かす前の配置でも同じ集まりになることの確かめ（進め方の案 3 の前提）。
- git が、836 本の名前の変更と、残っているブランチの変更を合わせるときの振る舞い。

## 14. 設計の段の調べと決定（2026-12-23）

- **調べの種類**: 今ある仕組みの手直しなので、軽い調べ（light）にした。移動と型検査の測り直しはしていない。新しいライブラリは無い。
- **読んだスキル**: `kiro-spec-design`（決まりのファイル 4 つ）・`japanese-writing`・`kiro-wave` の `docs-only.md` と `impl-ready.md`。

### 14.1 見つけたこと: 案 (a) をそのまま当てると、見張りの範囲が狭くなる

4.4 の (a)（`mod.rs` なら親のフォルダの名前で見る）を、**今の配置**の 6 つの見張りに当て、読むファイルの集まりを比べた。条件をスクリプトに写した比べで、テストは走らせていない。

| 見張り | 今 | (a) を当てた後 | 外れるファイル |
|---|---|---|---|
| `frame_attach_tests.rs` | 1,420 | 1,415 | 下の 4 本と `wintf/src/ecs/layout/hit_test/mod.rs` |
| `sylphya_spelling_tests.rs` | 1,419 | 1,414 | 同じ 5 本 |
| `tick_gate_config_producers_tests.rs` | 458 | 454 | 下の 4 本 |
| `session_end_deadline_body_tests.rs` | 323 | 319 | 下の 4 本 |
| `update/worker_tests.rs` | 325 | 321 | 下の 4 本 |
| `sync_send_guard_test.rs` | 1,288 | 1,284 | 下の 4 本 |

- 4 本は、本体の `runtime_tests/mod.rs`・`session_tests/mod.rs`・`placement_tests/mod.rs` と、areka-runtime の `placement_tests/mod.rs`。どれもテストの木の根で、今は本番として読まれている。
- `hit_test/mod.rs` は本番のファイル。`_test.rs` の末尾の判定に (a) を当てると外れる。
- `sync_send_guard_test.rs` の 1,288 は、生成された束縛を除く条件を写していない数で、4.3 の 1,343 とも合わない。訳は調べていない。着手するときに `guards.toml` の条件で数え直す。外れるファイルの組には影響しない。ほかの 5 つの「今」の数は、4.3 の「前」の数と一致した。
- **設計への反映**: `_test` の末尾には (a) を当てない。外れるファイルは、見張りの中に名前を並べて読み続ける（D3）。10 章の案 3 の前提「動かす前の配置でも同じ結果になるはず」は、この 2 つを足して初めて成り立つ。

### 14.2 まとめ直し（synthesis）

- **まとめた物**: 名前の比べ（`draw.rs`）と末尾・頭の絞り込みは、どれも「`mod.rs` を何と呼ぶか」の問題なので、「見分けの名前」と「先頭のモジュールの道」の 2 つの決まりにまとめた。
- **在る物を使うか、作るか**: 移動の道具は作る。rust-analyzer のファイルの移動は、`include_str!` の道・名簿・対応表を扱わないため（使った確かめはしていない）。直下の数は `crate-tangle-survey` の道具を使う。
- **省いた物**: 見張りの共通の関数、道具の自分の検査（`.d` のファイルの一覧との突き合わせと型検査で足りる）、`tools/` への常設、自動で赤にする見張り。

### 14.3 決定（11 章の残り）

> 設計の話し合いで、見張りの直しのコミットの数・わざとの違反の範囲・読んだ道の書き出しの 3 つが変わった。`design.md` が正しい。

| 11 章 | 決定 | 設計 |
|---|---|---|
| 1 | `mod.rs`（案 A。要件の決め 5） | File Structure Plan |
| 2 | `src/` からの相対の道。`PURE_SOURCES` の左も | D1 |
| 3 | (a) に、読み続ける並びと `_test` の除外を足す | D2・D3 |
| 4 | 移す前の 1 コミット | D4 |
| 5 | 要件の決め 7 のとおり | RefFixes |
| 6 | `.d`・集まりの比べ・書き換えた見張りの全部へのわざとの違反 | コミットと確かめ |
| 7 | スクリプトも対応表も、この spec のフォルダに残す | D6 |
| 8 | 6.2 の順。コミットごとに型検査と、触ったクレートのテスト | D7・コミットと確かめ |
| 9 | 移す。フォルダはモジュールの名前 | D5 |
| 10 | 見出しの文字列も直す（要件 5.1） | `guards.toml` の `labels` |
| 11 | 揃えない。直下の数だけを比べる | LandingReport |
| 12 | `structure.md` の決まりと、`target-table.md` の 3 本のかたまりの一覧 | StructureRule・TargetTable |

見張りの中で読んだ一覧を一時的に書き出す案（4.5）は採らなかった。わざとの違反で、同じこと（本当に読んでいるか）を戻し忘れにくい形で示せるため。

### 14.4 `crate-survey` の設計に合わせた点

`crate-tangle-survey` の `requirements.md`・`design.md`・`tasks.md` を読んだ。道具は走らせていない（実装が無い）。

- 差の鍵は、クレート・モジュールの道・名前で、ファイルの道を含まない。本 spec はモジュールの道を変えないので、`added`・`removed`・`moved` はどれも 0 件になるはずである。`moved` は「モジュールの道だけが変わった物」の組なので、1 件でも出たら要件 3.1 に反している。
- `changed` に出るのは、対象のクレートの直下の数だけの見込み。例外は、テストの木（`runtime_tests/` など）の行数。`crate_source!` の道が長くなって折り返すと増える。
- 接頭辞の集まりと `unlinked_files` は差に出ない。前後の細部のファイルから直に読む。
- `<名>_tests` のフォルダは、`<名>` か `areka-<名>` のクレートがあると「持ち主でないテストの木」と数えられる。今の値の `golden_tests/` は当たらない。
- **要件 6.4 の文とのずれ**: 6.4 は「表に直下の数があれば、値を下げる」と書く。表は 0 行で着地し、整理の spec が自分の行を足す決まりなので、下げる行が無い見込みである。字のとおりなら何もしなくてよいことになるが、`brief.md` の「門の表を締める」と、あちらの設計に合わせ、行が無ければ足す。要件に反する作業ではない。
- 門は `tools/test-all.ps1` に入らず、手で回す。要件の決め 8（自動で赤にするテストは足さない）とぶつからない。

### 14.5 関門の結果

- 要件の番号 47 個が、すべて対応の表に在る（スクリプトで照合した）。
- 直しは 1 回。部品の表に抜けていた 3.5・6.5 を足し、途中で `main` を取り込んだときに `plan` と `apply` を回し直せる形にし、見張りの条件の前と後の採り方を書いた。
- 要件の矛盾は見つからなかった。2 回目の直しで、`crate-survey` の設計に命令・差の見方・表の行を合わせた（14.4）。
