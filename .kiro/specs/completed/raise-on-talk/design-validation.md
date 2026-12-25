# 設計の検証: raise-on-talk

- 検証した日: 2026-12-25
- 対象: `requirements.md`・`design.md`・`research.md` と、設計が触るソース
- 方法: ソースを読んで設計の記述と照らした。ビルド・テスト・実機の確かめはしていない。

## 要約

設計は今の構造に合い、フレームごとに追った範囲では「1 本の台本に 1 回だけ、最初の字と同じフレームで出す」が成り立つ。重大な指摘は 2 件ある。1 件は相のテストが書かれたとおりには組めないこと、もう 1 件は所有された窓の全画面を見落とすことである。どちらも設計の一部を直せば済み、構造は変わらないので **GO** とする。

## 重大な指摘

🔴 **Critical Issue 1**: 相の統合テストを GPU なしで動かす口が設計に無い

- **Concern**: `run_raise_on_talk_phase` は `RuntimeWiring` の中の `EmoPresenter` から `target_visible` を直に読む。GPU なしで装着したバルーンは `Some(false)` から始まり、`show_target` は一度も絵を出していない対象に `NotShown` を返す。そのため、テストで「バルーンが見えていて字が在る」を作れない。設計が値を渡して確かめると書いているのは、シェル内バルーンの場合だけである。
- **Impact**: Integration Tests の表のうち、相の行（出す・出さない・`WindowHidden`・途中の設定の変更・記録の件数）が書けない。実装の段で口の形を決め直すことになる。
- **Suggestion**: 相を 2 つに分ける。前半は観測（回数・直前に見えていたか・字が見えているか・見えている窓の列）を集める。後半は、その観測と World と `RaiseOnTalkState` を受け取り、判定・帯の指令・記録を行う。統合テストは後半へ観測を渡す。`status_report.rs` の `report_observed` が同じ分け方をしている。字が見えているかの条件も、値を受け取る関数にして単体で確かめる。
- **Traceability**: 1.1, 1.2, 1.3, 1.5, 1.9, 2.3, 3.4, 5.1, 5.2, 5.3
- **Evidence**: design.md「RaiseOnTalkPhase」「Integration Tests」。`crates/areka-runtime/src/balloon_visibility_phase_test_support.rs:17-36`、`crates/areka-emo-present/src/presenter/visibility.rs:83-89`。

🔴 **Critical Issue 2**: 所有された窓が全画面でも、記録なしで「全画面ではない」と答える

- **Concern**: `judge` は所有された窓を `Ok(false)` にする。`read_facts` も所有された窓の枠を読まない。要件の「全画面のアプリ」は、入力先の窓がモニタの全体を覆っていることだけを条件とし、所有された窓を除いていない。
- **Impact**: 全画面の表示に、親の窓に所有された別の窓を使うアプリでは、ゴーストが動画や発表の上に出る。記録は `raise_on_talk` になり、見落としたことが後から分からない。該当するアプリが在るかは調べていない。
- **Suggestion**: 見えていて最小化も隠れもしていない窓なら、所有されていても `frame` を読む。`judge` の除外からは所有された窓を外す。お座りの `unsittable` は枠より先に `owned` を見るので、答えは変わらない。`an_owned_window_has_no_frame` は、枠を読む形へ直す。除いたままにするなら、要件の用語に例外を書き、既知の限界として残す。
- **Traceability**: 2.2, 2.4
- **Evidence**: design.md「FullScreenJudge」の条件の表。`crates/wintf/src/ecs/window/other_window.rs:200-205`、`crates/wintf/src/ecs/window/other_window_tests.rs:145-154`、`crates/areka-placement/src/follow/osuwari_target.rs:164`。

## 小さな指摘

1. **変更するファイルの一覧の漏れ**: `PreparedStages` に `raise_on_talk` を足すと、`crates/areka-placement/src/placement_prepare_tests.rs:588` と `crates/areka-placement/src/scope_add_scaling_tests.rs:101` も直さないとコンパイルできない。
2. **読めない値の警告にゴーストの名前を出せない**: `load_raise_on_talk(ghost_root)` は名前を受け取らない。また、表示倍率の読み（`crates/areka-placement/src/display_scaling.rs:106`）と同じ記憶をもう一度読むので、読めないゴーストでは同じ警告が 2 回出うる（`persist.rs:288`）。読んだ記憶とゴーストの名前を渡す形にする。
3. **キーの数のテスト**: `crates/areka-sylphya/src/keytable_tests.rs:91,98` はファイルの行を 23 と数えている。テストの名前と数を 24 に直すと設計に書く。
4. **`WindowFacts` の `Debug`**: 手書きなので（`other_window.rs:42-56`）、`captioned` も足す。
5. **時刻が取れないフレーム**: `balloon_shown_glyphs` は今の時刻を要る。取れないフレームでは `armed` を残して何もしない、と設計に書く。
6. **交代モードの書き方**: `armed` は台本が終わっても残る。設計は「台本の途中で画面に出れば」と書くが、台本の後でも字の残ったバルーンと一緒に現れれば手前に出る。設計の文を実際の動きに合わせる。
7. **既知の限界**: タスクバーの無いモニタでは、題名バーを自分で描くアプリの最大化した窓も全画面と読まれうる。実機の確かめの 3 に、タスクバーの無い副モニタの場合を足す。

## 良い点

1. **話し始めの数え方**: 台本の頭と追記を字と同じ列で数え、文字の提示の後に判定する。割り込み・追記・利用者によるバルーンの消去・交代を追ったが、二重に出る場面も 1 フレーム遅れる場面も見つからなかった。発言で足されるスコープの窓も、`Update` で足した窓の HWND が同じ刻みの `UISetup` で作られ、帯の指令は `FrameFinalize` で当たるので間に合う（`crates/wintf/src/ecs/world/mod.rs:627-649`）。
2. **今ある仕組みの使い回し**: `\v` と同じ帯の指令と `request_check` を使うので、常に手前の印とお座りの重なりの決まりがそのまま効く。相の位置も、今の `frame.rs` と `phase_cost_tests.rs` の決まりに合う。

## 判定

- **Decision**: **GO**（設計の議論で重大な指摘 2 件を反映することを前提とする）
- **Rationale**: 確かめたクレートの依存の向き・可視性・相の順・帯の指令の順に、設計を妨げるものは無かった。指摘 1 は相の関数の分け方、指摘 2 は枠の読みと条件の表 1 行の直しで解ける。
- **Next Steps**: 設計の議論で指摘を決めて `design.md` へ反映し、`/kiro-spec-tasks raise-on-talk` へ進む。
