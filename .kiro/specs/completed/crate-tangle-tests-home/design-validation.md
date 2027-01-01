# 設計の検証: crate-tangle-tests-home

対象は `design.md`（コミット `3ebb0e4fa`）と、`research.md` 13〜14 章の対応表である。ソースと突き合わせて確かめた。ビルドとテストは走らせていない。

## Summary

`SpineKit` で検体と記録の読み取りを渡す形は、テストの本体を変えずに足場を areka-session へ移せる。対応表の行き先と本数は、ソースから数え直した値と合った。判定は GO で、タスクを作る前に見張り 2 本の扱いを 1 つ決める必要がある。

## Critical Issues

### 1. テストのファイルも読む見張り 2 本は、要件 3.1 と 6.2 を同時に満たせない

- **Concern**: 設計は「テストのファイルも調べる見張りなら、歩く範囲に移した先のクレートを足す」とするが、当たる見張りの名前を書いていない。調べると次の 2 本が当たる。どちらも 4 つの木の中のテストで、歩く範囲は関数の本体に書かれている。範囲を足すと、要件 3.1 が挙げる変えてよい物の外に出る。

  | 見張り | 今の範囲 | 範囲から出る物 |
  |---|---|---|
  | `session_tests/readonly_body_tests.rs` の `engage_is_called_only_from_main_and_the_offline_dump` | areka・areka-session | 本体から areka-runtime へ移すテストと、areka-placement へ移す `seat_alloc_tests.rs` |
  | `session_tests/readme_body_tests.rs` の `only_the_os_port_spells_shell_execute` | areka・areka-runtime・areka-input・areka-session | areka-placement へ移す `seat_alloc_tests.rs` |

  `log-capture-kit` と `sample-ghost-kit` へ移す支えも、2 本の範囲から出る。
- **Impact**: 範囲を足さなければ、テストは緑のまま調べるファイルが減る。足せば 3.1 に反する。決めずに進むと、実装係とレビュー係の判断が分かれる。
- **Suggestion**: 範囲を足すことを推す。見張りの節に 2 本の名前と足すクレートを書き、「見張りの歩く範囲にクレートを足す変更は、3.1 の『名指す道』に含める」と定める。確認の条件と期待する値は変えない。要件 3.1 の文にも同じ例外を足すと、読み違いが残らない。
- **Traceability**: 3.1、6.2
- **Evidence**: `design.md`「見張りと確保の組の段」の 476 行

## 小さな指摘

1. **検体の渡し口が 2 か所にある（4.5）**: `Emo2` の実装と別名 `SpineHarness` を、areka-session の `spine_tests/mod.rs` と本体の `sample_test_support.rs` の両方に書く。中身は渡すだけで、向きの決まり（4.9）から避けにくい。4.5 の「写さない」に当たらない理由を設計に 1 文で書く。
2. **`menu/mod_four_scope_tests.rs` の名前（2.5）**: `structure.md` の決まりでは、`mod.rs` の stem は親のフォルダの名前になる。`menu_four_scope_tests.rs` が決まりに合う。ただし隣の `mod_registry_tests.rs` と `mod_wiring_tests.rs` は `mod_` で始まる。どちらに揃えるかを書く。
3. **`alloc_idle_tests.rs` の `site_line`**: `"areka::_"` で始まる呼び出し元を落として読みやすくしている。areka-session へ移すと名前が `areka_session::_` に変わり、落ちたときの文に確保器の行が混ざる。合否は変わらない。直すか残すかを決める。
4. **1,000 行の上限（6.3）**: `transition_judge_tests.rs` は 999 行、`switch_finish_tests.rs` は 986 行、`transition_judge.rs` は 982 行ある。`use` の行と道の書き換えで上限を超えないかを、移す段で数える。
5. **文字列に書いた道**: `transition_signoff_procedure_tests.rs` は `src/placement_tests/transition_judge_offset_signoff_tests.rs` を文字列で持つ。段 2 で一緒に替えないと、その段のテストが落ちる。タスクに名前を書く。
6. **試していない組み方**: `seated_frame_tests/`、`session_tests/` から移すテスト、分けるファイル、areka-placement の確保器は、設計も「組んでいない」と書いている。段 4〜6 の最初のタスクで 1 組ずつ組み、合わなければ残りを移す前に直す。

## Design Strengths

- `SpineKit` と型の別名の組は、呼ぶ側のテストの本体を変えない。`impl SpineHarness` は足場のファイルの外に無く、別のクレートから型へ実装を足す問題も起きない。
- 対応表が 1 本ずつの行き先と理由を持つので、機械で突き合わせられる。数え直した合計は本体 155・areka-session 208・areka-runtime 223・areka-placement 2 の 588 本で、表と同じだった。同じ行き先は `frame/switch_split_tests.rs` だけで、2 つのファイルから 1 本ずつ集める意図どおりの行である。

## 突き合わせた行

| 元の木 | 確かめた行 | 結果 |
|---|---|---|
| 本体 `runtime_tests/` | `alloc_idle`・`alloc_talk` の組・`script_impact`・`strict_judges`・`assets`・`zorder_wiring`・`frame/switch`・`frame/switch_finish`・`frame_visibility_integration`・`consumer_ledger_parallel` | 行き先は 1.2〜1.7 に合う |
| 本体 `session_tests/` | `ghost_session_restart`・`reload`・`shell_balloon_switch`・`boot_config_*`・`readonly_body`・`readme_body` | 行き先は合う。後の 2 つは範囲の問題がある（Critical Issues の 1） |
| 本体 `placement_tests/` | `measure_template`・`measure_bake_count`・`zorder_*_branch_coverage` | 行き先は合う |
| areka-runtime `placement_tests/` | `transition_judge` の組・`transition_signoff_procedure` | 行き先は合う。文字列の道に注意（小さな指摘の 5） |

このほかに次を確かめた。

- `ghost_session_restart` が使う `CoInitializeEx` の束縛は areka-session にも在り、本番のコードを変えずに済む。
- 名前の末尾でテストを除く見張りは、移した後も同じファイルを除く。
- `tools/test-all.ps1` の確保のテストの絞り込みは、`talk_alloc_tests/` でも同じテストに当たる。
- 新しいフォルダの名前は、どれも `crate-survey` の `test_trees` に数えられない。

## Final Assessment

- **Decision**: GO
- **Rationale**: 構造と行き先はソースと合い、本番のコードを変えずに組める見込みがある。残る問題は見張り 2 本の扱いで、設計に数行を足せば済む。
- **Next Steps**: 設計の議論で Critical Issues の 1 と小さな指摘の 1〜3 を決め、4〜6 をタスクの条件に入れる。

## 確かめていないこと

- ビルド、テスト、`crate-survey` の実行。段 0〜8 が 1 段ずつ組めることは、読んで見込んだだけである。
- `Cargo.toml` の機能と依存の表が過不足なく足りること。
- `doc/` の台帳の行を 1 行ずつ直す作業の漏れ。
- 対応表のうち、上に挙げていない行の理由の欄。
