# 設計レビュー: ghost-uuid

> 2026-12-23・`/kiro-validate-design`（対話なし）。`design.md`・`requirements.md`・`research.md` を、作業木のソース（`crates/` は `main` `23fc674` と同じ）と突き合わせた。ソースを読んで確かめただけで、組み立て・テスト・SSP での測定はしていない。例の UUID だけは Python で計算し直し、`R5dVNluBvKjtQqjP0dAuoA==` に一致した。

## 要約

**判定は GO**。今の引く関数の最後に照合を 1 段足す設計は、コードの作りに合っている。名前とフォルダ名で当たる結果は変わらず、要件にも抜けが無い。直す所は、ソースに置く正典の URL の書き方が決まっていないことの 1 件と、軽い直し 9 件である。どれも部品の分け方を変えない。

## 重大な指摘

### 🔴 指摘 1: 正典の URL をソースに書く決まりが、網羅台帳の検査とぶつかる

- **問題**: このリポジトリでは、プロパティの読み手や `descript.txt` の欄に `// ukadoc: <URL>` を付けている（`ghost_session_balloon_props.rs`・`catalog.rs` の `Identity`）。今回足す `uuid`・`uuid_base`・`metainfo`・`githubrepo` は、正典の写し `catalog.toml` に 1 件も無い。設計は、この行を書くかどうかに触れていない。
- **影響**:
  - 慣例どおりに書くと、`ukadoc-survey` の検査が `SourceUrlNotInCatalog` で赤になる。`cargo test -p ukadoc-survey` にも、実データの未解決の URL が 0 件であることを求めるテストがある。
  - 書かずに終えると、後で 13 行を台帳に `implemented` で足したときに `ImplementedWithoutEvidence` で赤になる。申し送る内容（13 行・状態・持ち主）には、ソースに URL を足す作業が入っていない。
- **提案**: 設計に次の 3 つを書く。
  1. 写しに項目が無い間は、`ukadoc:` を付けず `// 正典: <URL>` と書く。`areka-kanade` の `schedule/events.rs` の `OnMoveComplete` に前例がある。
  2. 要件 8.3 の申し送りに、「`implemented` で足す行は、同じ変更でソースの `正典:` を写しの URL の `ukadoc:` に替える」と、替えるファイルの名前を足す。
  3. 要件 8.2 の道（写しに項目がある）では、同じ書き替えの後に `report` と `report-summary` を走らせ、`doc/ukadoc-coverage/report/` も変えるファイルに入れる。
- **要件**: 8.2・8.3
- **設計の該当箇所**: 「変えるファイル（文書）」「記録の手順」
- **根拠**: `crates/ukadoc-survey/src/evidence/resolve.rs`・`src/check/content.rs`・`tests/consistency/checks.rs` の `an_unknown_canon_url_in_a_source_turns_red`

ほかに、作り直しが要る指摘は無い。

## 軽い直し

> 今の形: 起動の結線は `areka_runtime::prepare_runtime` → `areka_session` の `runtime_boot::boot_runtime`（`ghost_session::boot_wired` が直に呼ぶ）→ `PreparedRuntime::finish`。`wire_runtime` と型 `BootRuntimeFn` は無い。

1. **`activeghostlist` の値の出どころ**: 「重なりの約束」は、3 つの一覧の 4 つの名前を `Identity::uuid_keys` から出すと書く。`activeghostlist` は起きているゴーストの一覧なので、起動の後に `descript.txt` が書き換わると、要件 5.6 の値（起こしたときの値）と食い違う。`activeghostlist` だけは `RunningUuid` から出すと書き分ける。
2. **`RunningUuid` の読む口**: `sstp-receive` の `Get…MetaInfoList` と 1 の `activeghostlist` は、`uuid()` のほかに 3 つの元の値も使う。型は `pub(crate)` なので、`areka-session` の外からも読めない。今は広げず、「後に着地した方が、`UuidKeys` の写しを返す口を足す」と書けば足りる。
3. **2 席のテストの支えが `put_session` を通らない**: `ghost_seats_pair_test_support.rs` の `add_seat_for_test` は `GhostSeats::put` を直に呼ぶので、席に `RunningUuid` が付かない。`other_ghost_target_tests` と同じ支えを使う `other_ghost_uuid_tests` では、UUID がいつも一致しなくなる。このファイルを変えるファイルに足し、`GhostSession::for_test` は空の値で作り、テストが UUID を渡せる口を 1 つ用意する。
4. **記録に書くフォルダ名の出どころ**: 切り替えの途中の席にはセッションが無く、`ghost_dir()` を読めない。UUID はその席にも一致するので、`note_uuid_match` へ渡すフォルダ名は席の決め（`seat_current` と `running_folder`）から取ると書く（要件 2.6）。
5. **`find_by_uuid` と表示中の席**: この関数は先頭の 1 件だけを返す。「表示中の席を優先」は、表示中の席を先頭に置いた並びを渡せば満たせる。`RunningUuid::uuid()` は `String` を返すので、席と UUID の組を先に集めてから渡す。この 2 点を OtherGhostTarget に 1 文ずつ足す。
6. **`PathSeg` の比べ方の説明**: `derive` のままにすると、UUID の形の名前では、大小だけが違う 2 つが等しくなくなる。設計は、UUID の形でない名前のことしか書いていない。本番のコードに `PropPath` を `==` で比べる所や表の鍵にする所は見つからず、動きは変わらない。ただし `parse_dotted` の説明「大文字だけが違う入力は同じ Ok か同じ Err になる」は正しくなくなるので、直す説明に足す。
7. **読み手を登録する時点**: `boot_wired` は `wire_runtime` から戻った後でしか登録できず、そのときには kanade に起動の知らせが届いている。SHIORI がすぐに `currentghost.uuid` を読むと、値なしになりうる。今のほかの読み手も同じ条件なので許せる。`descript.txt` の読み取りは実行系を起こす前に済ませ、戻った直後（`rewire_runtime_consumers` より前）に `wire` だけを呼ぶ順にすると、この間を短くできる。
8. **`BalloonDescriptNames` を組む順**: `balloon_descript_names` の中の `take` は、表から `name` と `homeurl` を取り除く。`uuid_keys` は `take` より前に作らないと、`name` か `homeurl` を元にするバルーンの UUID が無くなる。順を設計に書き、`catalog_uuid_tests` に、`name` だけのバルーンの一覧の UUID と `balloon_descript_names` の UUID が同じになるテストを足す。
9. **`\![reload,shiori]` で差し替える時点**: `refresh` は、新しい実行系が起きた後に呼ぶと書く。先に呼ぶと、起こせなかったときに席の UUID だけが新しくなる。

## 残った問いへの見立て

`\![reload,shiori]` は、設計のとおり「読み直したとき」に数えるのがよい。`rebuild_runtime_in_place` は `areka_ghost` の起動をもう一度通り、`resolve_with_shell` が `descript.txt` を読み直す。要件 5.6 と 6.6 の文にも合う。席の名前が書き直されないのは前からの動きで、この spec では変えない。

## 良い所

1. **今の結果を変えない形になっている**: シェルとバルーンの照合を 2 周の後に置く判断は正しい。周の中に置くと、最上位のシェルの名前より UUID が先に当たる。引く関数の戻り値も変わらないので、呼び手を直さずに要件 2.7 を満たせる。
2. **後の spec とぶつかりにくい**: `Identity` に足すのは 1 欄だけで、計算は別のファイルにある。`GENERIC_PROP_NAMES` を変えない判断も、`rule_of` が根の行を先に見ることと合い、覚えている自由な鍵を壊さない。

## 確かめたこと

| 設計の主張 | 結果 |
|---|---|
| ゴースト・シェル・バルーンの素性は、どれも `identity()` を通る | 合っている |
| 4 つの引く関数は、1 つの指定につき 1 回だけ呼ばれる | 合っている（本番の呼び手を全部読んだ） |
| 本番で席にセッションを入れる道は `put_session` だけ | 合っている。テストの支えには例外がある（軽い直し 3） |
| `\![reload,ghost]`・切り替え・2 体目の呼び出しは `boot_wired` を通る | 合っている |
| `\![reload,shiori]` は席の名前を書き直さない | 合っている |
| 書き込みは今のままで断られる | 合っている（`rule_of` の根の行） |
| `displayed_seat` は、交代モードでなければ `None` | 合っている |
| `BCryptHash` の束縛は `windows-core` だけで足りる | 合っている（`NTSTATUS` は `windows_core` の型） |
| 束縛・`unsafe`・1,000 行の見張りに触れない | 合っている。束縛の見張りは公開の `bindings` だけを数え、`unsafe` を書くファイルの見張りは `areka-update` の中だけを見る |
| `PathSeg` を組む所は `key.rs` と `key_paren_dot_tests.rs` だけ | 本番は `key.rs` だけで合っている |
| `Identity` を組むほかの crate のテスト | どれも `Default` で残りを埋めるので、欄を足しても直さずに済む |
| 重なる 7 本の spec に `design.md` が無い | 2026-12-23 の `origin/main` で合っている |

## 判定

**GO**。構造の食い違いも、満たせない要件も見つからなかった。指摘 1 は、記録の手順に数行を足せば解ける。Windows での組み立てと SSP の 4 点の測定が残ることは、文書だけのウェーブの約束どおりで、判定の妨げにしない。

**次にすること**: 設計の話し合いで指摘 1 と軽い直しを `design.md` に反映し、`/kiro-spec-tasks ghost-uuid` へ進む。
