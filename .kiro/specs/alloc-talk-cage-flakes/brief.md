# Brief: alloc-talk-cage-flakes

> 2026-12-26 `/kiro-discovery` で起票。出どころは `real-run-parts` の完了の全体テストの赤。`areka-test-parallel-flakes` の件 13 を、この spec へ移した。

## Problem

トークの前後でメモリの確保が残らないことを確かめる試験（`alloc_talk_tests`・`alloc_talk_shiori_tests`・`alloc_talk_ways_tests`）が、コードを変えていなくてもまれに赤になる。

- **開発者**: 完了の全体テストが赤になるたびに、マージを止めて、回し直しと判断が要る。2026-12-25〜26 の完了では `reactor-list-wait-cursor` と `real-run-parts` で続けて起きた。
- 本当にメモリが残るようになったときも、いつもの揺れと見分けにくい。

## Current State

試験は `crates/areka/src/runtime_tests/` に在る。足場は `alloc_talk_test_support.rs`、数える仕掛けは `crates/alloc-count-kit/src/lib.rs`。全体テストでは、3 つの組を別々のプロセスで並べて回す。

記録に在る赤（単位はバイト。期待との差）:

| 出どころ | 試験 | 期待との差 |
|---|---|---|
| `crate-tangle-survey` | `a_long_talk_leaves_nothing_beyond_a_short_one` | 短い → 短いの区間に 1,168（確保と解放の回数の差は 21） |
| `crate-tangle-survey` | `a_long_decorated_talk_leaves_nothing_beyond_a_short_one` | 長い → 短いの区間に 4,396 |
| `crate-tangle-survey` | `a_second_emo2_talk_through_shiori_leaves_no_live_bytes` | +496 |
| `crate-tangle-survey` | `one_allocation_carried_out_of_the_second_talk_turns_the_residue_cage_red` | −768（40 のはずが −728） |
| `crate-tangle-survey` | `one_allocation_carried_out_of_the_decorated_talk_turns_the_residue_cage_red` | −164（40 のはずが −124） |
| `crate-tangle-survey` | `a_second_balloon_timeout_through_shiori_leaves_no_live_bytes` | −508 |
| `crate-tangle-survey` | `a_second_box_talk_through_shiori_leaves_no_live_bytes` | +768 |
| `audit-app-leftovers` | `a_long_talk_leaves_nothing_beyond_a_short_one` | 長い → 短いと短い → 短いの残りが 0 と +164、別の回は +164 と −164 |
| `reactor-list-wait-cursor` | `a_balloon_timeout_after_a_long_talk_leaves_nothing_beyond_one_after_a_short_talk` | 長い → 短いに +1,168、短い → 短いに −1,168（どちらも回数の差は 21） |
| `real-run-parts` | `one_allocation_carried_out_of_the_second_talk_turns_the_residue_cage_red` | −164（40 のはずが −124。確保 2,401 回、解放 2,405 回） |
| `script-impact-tiers` | `a_long_emo2_talk_through_shiori_leaves_nothing_beyond_a_short_one` | 長い → 短いに +24、短い → 短いに −56（どちらも確保と解放の回数は同じ） |
| `msix-notification-listener` | `a_second_box_talk_through_shiori_leaves_no_live_bytes` | −3,584（期待 0） |
| `msix-notification-listener` | `one_allocation_carried_out_of_the_balloon_timeout_turns_the_residue_cage_red` | 204（期待 40） |
| `crate-tangle-interface` | `a_second_silent_second_change_round_trip_leaves_no_live_bytes` | −1,132（確保 55 回、解放 72 回） |
| `crate-tangle-interface` | `a_long_talk_through_shiori_leaves_nothing_beyond_a_short_one` | 長い → 短いに +260、短い → 短いに −260（どちらも回数の差は 5） |
| `crate-tangle-interface` | `a_second_emo2_talk_through_shiori_leaves_no_live_bytes` | −32（確保と解放の回数は同じ） |
| `crate-tangle-interface` | `one_allocation_carried_out_of_the_second_talk_through_shiori_turns_its_cage_red` | −164（40 のはずが −124。確保 891 回、解放 895 回） |
| `choice-marker-styling` | `a_second_identical_talk_leaves_no_live_bytes` | −164（確保 1,455 回、解放 1,460 回） |
| `choice-marker-styling` | `a_second_silent_second_change_round_trip_leaves_no_live_bytes` | −1,132（確保 57 回、解放 74 回） |
| `link-context-copy` | `a_long_talk_leaves_nothing_beyond_a_short_one` | 長い → 短いに −768、短い → 短いは 0（確保 181,520 回、解放 181,534 回） |
| `link-context-copy` | `one_allocation_carried_out_of_the_decorated_talk_turns_the_residue_cage_red` | −164（40 のはずが −124。確保 1,863 回、解放 1,867 回） |
| `shiori-error-level-keep-value` | `a_long_box_talk_leaves_nothing_beyond_a_short_one` | 長い → 短いに +768、短い → 短いに −604（回数の差は 14 と −9） |
| `shiori-error-level-keep-value` | `a_second_decorated_talk_through_shiori_leaves_no_live_bytes` | +768（確保 1,834 回、解放 1,820 回） |
| `shiori-error-level-keep-value` | `one_allocation_carried_out_of_the_decorated_talk_turns_the_residue_cage_red` | −768（40 のはずが −728。確保 1,841 回、解放 1,854 回） |
| `nicxlive-rs` | `a_second_identical_talk_through_the_counting_shiori_leaves_no_live_bytes` | +164（確保 2,322 回、解放 2,317 回）。組だけの回し直しでは −164 |
| `nicxlive-rs` | `a_second_emo2_talk_through_shiori_leaves_no_live_bytes` | +112（確保と解放の回数は同じ） |
| `shell-surfaces-split-files` | `a_long_choice_talk_leaves_nothing_beyond_a_short_one` | 長い → 短いに +132、短い → 短いに −164（回数の差は 5 と −5）。同じ実行ファイルの回し直しは、1 本だけも組の 12 本も緑 |
| `flele-music-formats` | `a_second_emo2_talk_through_shiori_leaves_no_live_bytes` | +832（確保 3,818 回、解放 3,809 回）。1 本だけの回し直しは緑 |
| `start-menu-entry` | `a_second_emo2_talk_through_shiori_leaves_no_live_bytes` | −56（確保と解放の回数は同じ）。1 本だけの回し直しは 3 回とも緑 |
| `start-menu-entry` | `a_long_decorated_talk_leaves_nothing_beyond_a_short_one` | 長い → 短いに +768、短い → 短いに −768（回数の差は 14 と −14）。1 本だけの回し直しは 3 回とも緑 |
| `font-size-keywords` | `a_second_emo2_talk_through_shiori_leaves_no_live_bytes` | −144（確保と解放の回数は同じ）。組だけの回し直しは 25 本とも緑 |
| `font-size-keywords` | `a_second_balloon_timeout_through_shiori_leaves_no_live_bytes` | −164（確保 10,168 回、解放 10,173 回）。同上 |
| `font-size-keywords` | `one_allocation_carried_out_of_the_decorated_talk_turns_the_residue_cage_red` | +164（40 のはずが 204。確保 1,834 回、解放 1,828 回）。同上 |
| `makoto-dll-host` | `a_second_emo2_talk_through_shiori_leaves_no_live_bytes` | −688（確保 3,825 回、解放 3,834 回）。`areka` の残りのテストと 3 つの組を並べた走りで出た。同じ実行ファイルで 1 本だけを回し直すと 6 回とも緑 |
| `makoto-dll-host` | `one_allocation_carried_out_of_the_second_talk_through_shiori_turns_its_cage_red` | +164（40 のはずが 204。確保 885 回、解放 879 回）。同上 |
| `double-boot-guard` | `one_allocation_carried_out_of_the_second_change_round_trip_turns_its_cage_red` | −1,132（40 のはずが −1,092。確保 57 回、解放 73 回） |
| `double-boot-guard` | `one_allocation_carried_out_of_the_second_emo2_talk_turns_its_cage_red` | −56（40 のはずが −16。確保 3,837 回、解放 3,836 回） |
| `double-boot-guard` | `a_long_decorated_talk_leaves_nothing_beyond_a_short_one` | 長い → 短いに +164、短い → 短いに −164（回数の差は 5 と −5） |

`audit-app-leftovers` では、値を記していない赤が、ほかに 4 本在る（`areka-test-parallel-flakes/brief.md` の「申し送り（audit-app-leftovers より）」）。

- 同じ大きさ（164・768・1,168）が、正と負の両方で、別の試験にも出る。
- 1 本だけで回し直した記録は、すべて緑である。`alloc_talk_tests` の 5 本だけを並べた走りでは、2 回赤が出た（`audit-app-leftovers`・`nicxlive-rs`）。
- **見立て（確かめていない）**: トークが残した物ではなく、別のスレッドの確保か解放が、数える区間の境をまたいでいる。
- 前に、よく似た赤を 1 つ直している。`settle_kanade` が答えを受けてすぐ受け口を捨てたので、受け口の通り道が kanade のスレッドで、区間の外に解放されていた。返信端が落ちるのを待つ形に直した（`completed/windows-rs-migration/tasks.md` の Implementation Notes の 5.5）。
- `settle_actors` は dispatcher と kanade の 2 つを待つ。数えるのは、印の付いたすべてのスレッドの確保と解放である。ほかに印の付くスレッドが在るかは、調べていない。
- `AllocSession::window_with_sites` は確保の場所を採れる。解放の場所を採る口は無い。

## Desired Outcome

- 揺れの原因の確保と解放が、どのスレッドのどの場所の物かまで分かっている。
- 3 つの組が、全体テストと同じ並べ方で繰り返し回しても赤にならない。
- 本当の残り（1 個の確保を持ち越す試験）は、今までどおり捕まえる。

## Approach

1. 赤を再現する。組だけを、全体テストと同じ形で並べて回す。1 回は 5〜9 分かかる。
2. 確保と解放の場所を採り、164・768・1,168 バイトの正体を突き止める。
3. 原因の物が手放されるのを見届けてから区間を閉じる形に直す。製品の側の誤りと分かったら、製品を直す。

取らない直し方: 期待の値を緩める、赤なら回し直して通す、`#[ignore]` を付ける。

## Scope

- **In**: 3 つの組の揺れの原因の特定と直し。要るなら `alloc-count-kit` に解放の場所を採る口を足す。
- **Out**: `areka-test-parallel-flakes` のほかの件。メモリの増えの調べ（`text-record-heap-growth`・`reactor-window-reopen-growth`）。試験の所要時間の短縮。

## Boundary Candidates

- 確保と解放を数える仕掛け（`alloc-count-kit`）
- 区間の境で相手のスレッドを待つ足場（`alloc_talk_test_support.rs`）
- 原因が製品の側に在ったときの、その直し

## Out of Boundary

- 全体テストの段の分け方（`tools/test-all.ps1`）

## Upstream / Downstream

- **Upstream**: なし。
- **Downstream**: 全体テストを回すすべての spec の完了。

## Existing Spec Touchpoints

- **Extends**: なし。
- **Adjacent**: `areka-test-parallel-flakes`（件 13 の元の持ち主）・`areka-test-wait-wording`（同じ `crates/areka` のテストの待ちを触る。同じウェーブに置かない）・`text-record-heap-growth`

## Constraints

- 数える試験は 1 プロセスに 1 本ずつしか走らない。
- 組だけの走りは窓を出さないので、机は要らない。わざと CPU に負荷を掛けて再現するときは、負荷テストの机を取る（`doc/impl-watch.md`）。
- 原因を決めるまで、直し方と規模は決めない。
- 規模の見込み: S。要件定義のモデル: Opus。Windows で赤を再現するので、クラウドでは進めない。
- 版に縛らない。

## 優先度の区分

A（開発者が起票を頼んだ）。

## 申し送り（script-impact-tiers より）

- 上の表の 24・56 バイトの赤は、ほかのビルドと並べた走りで 1 回だけ出た。単独の 18 回は緑。回数が同じで量だけが違うので、ほかの行（164・768・1,168）と同じ原因とは限らない。
- 足場 `alloc_talk_test_support.rs` の `extra_sinks` に、インストールと更新の本物の受け口が増えた。どちらもトークの始めに、出どころの控え（文字列 2 つ）を確保する。
- 参照先: `.kiro/specs/completed/script-impact-tiers/tasks.md` の Implementation Notes の W4 と 5.3。

## 申し送り（menu-thumbnail-preview より・2026-12-27）

- 3 つの組は、1 プロセスに 1 本ずつしか走らない。待つ側の試験がテストのスレッドを塞ぐので、`cargo test -p areka` をそのまま走らせると、ほかの試験も進まなくなる。今は 3 組を `--skip` で外して走らせている。
- 論点: 待つ側がスレッドを塞がない形にするか、ふだんの走りから外す形にするか。
- 組の足場 `alloc_talk_test_support.rs` は `SpineHarness` を使う。`SpineHarness` は捨てた後も GPU の装置を残す（`spine-gpu-device-release`）。

## 2026-12-31 棚卸69の再測定（main 137efa233）

- 前提の変化: 赤が `crate-tangle-interface` で 4 件増えた（表に在る）。原因はまだ分からない。
- 着地の順: `crate-tangle-tests-home` が `crates/areka/src/runtime_tests/` を引っ越すので、直しはその後にする。原因の調べは、その前に今の `main` で始められる。
- `tools/test-all.ps1` は 3 つの組を `areka` の実行ファイルから名前で起こす。組が別のクレートへ移ったら、起こす相手も変わる。
- `sakura-time-directives` は、3 つの組の台本から `\_q` を外す。同じファイルなので、続けて実装する。後の側が、残りの数を取り直す。
- 触るファイル: `alloc_talk_*` の 5 ファイル、`crates/alloc-count-kit/src/lib.rs`（301 行）と、原因が製品に在ったときの直し。
- 規模: 4〜7 タスク。優先度の区分: A。要件定義のモデル: Opus。Windows で赤を再現するので、クラウドでは進めない。

## 申し送り（crate-tangle-tests-home より・2027-01-01）

- 置き場が変わった。3 つの組と足場は `crates/areka/src/talk_alloc_tests/` に在る（前は `crates/areka/src/runtime_tests/`）。実行ファイルは本体の `areka` のまま、組の名前も変わらない。
- `tools/test-all.ps1` の 3 つの組の段は、テストが 1 本も走らないと `no tests ran: <組の名前>` を出して赤になる。
- `alloc_talk_shiori_tests` の赤は、引っ越しの前のコードでも後のコードでも出る。同じ条件で並べて走らせると、赤の出た走りは前が 24 回中 4 回、後が 24 回中 8 回だった。差の値（±164・±768・−1,092 など）と、赤になるテストは両方で重なる。頻度が変わったかどうかは、この回数では言えない。
- 再現のしかた: 8 本の組を 6 本ずつ並べて走らせると、約 5 分に 1〜3 回赤が出る。
- 参照先: `.kiro/specs/completed/crate-tangle-tests-home/tasks.md` の Implementation Notes の 6.1・6.3。

## 申し送り（spine-gpu-device-release より・2027-01-01）

- **赤が 1 件増えた**: `alloc_talk_shiori_tests::a_long_talk_through_shiori_leaves_nothing_beyond_a_short_one` が、`cargo test -p areka` を通しで走らせたときに 1 回赤になった（+768・−604 バイト）。3 つの組だけの走り 3 回と、完了の前の 25 本の走りでは緑だった。数える区間に足場の片付けは入らないので、この spec の直しとは関係が無い。
- **変わった事実**: `SpineHarness` は、片付けで文字の受け取りの仕事を終わらせ、GPU の装置を放すようになった。上の「捨てた後も GPU の装置を残す」は、もう当たらない。
- **参照先**: `completed/spine-gpu-device-release/verification/red-before-fix.md` と `tasks.md` の Implementation Notes の 3.2。
