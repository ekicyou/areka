# 設計の検証レポート: shell-companion-balloon

> 2026-12-23。`/kiro-validate-design` を対話なしで行った。
> 入力は `spec.json`・`requirements.md`（8 要件・55 基準）・`design.md`・`research.md`・steering の `product.md`・`tech.md`・`structure.md`・`logging.md` と、`origin/main` の `c6c0782` までの設計文書である。このブランチより新しい 8 本も `git show` で読んだ。
> コードはこのブランチのものを Linux で読んだだけで、ビルドとテストは回していない。「見込み」と書いた所は、読んだ上での判断である。

## 検証のまとめ

段の一覧を 1 つにまとめて着替えと起動で共用する形と、シェルの段の後にバルーンの段を続ける形は、今のコードに無理なく載る。55 基準は全部、対応表に載っている。
直す所は 2 つある。要件 5.7 を満たさない場合が 2 つ残っていることと、新しく `main` に入った 2 本の設計との約束が無いことである。どちらも、作りの向きを変えずに直せる。

## 判定

**GO（条件つき）**。下の 2 件を設計の話し合いで `design.md` に書き足してから、タスク分解へ進む。

## 重大な指摘（2 件）

### 🔴 指摘 1: 要件 5.7 を満たさない場合が 2 つ残っている（どちらも小さく直せる）

- **懸念**: 要件 5.7 は「バルーンだけを替えられなかったら、着替えを成功とし、使用中のバルーンを続ける」と定め、例外を認めていない。設計は次の 2 つを例外として残している。
  - バルーンの資産を作る途中でスレッドが panic すると、着替え全体を失敗にする。
  - スコープが 2 つ以上あり、片方の置き換えだけが失敗すると、新しい絵と古い絵のバルーンが混ざる。
- **影響**: 壊れたバルーンの絵で panic が起きると、シェルの着替えもできなくなる。混ざった場合は、絵が新しいのに、文字の場所・印・記憶は古いバルーンのままになる。
- **提案**:
  - panic: `build_swap` の中のバルーンを作る所だけを `catch_unwind(AssertUnwindSafe(…))` で包み、panic を `SwitchBuildError` の新しい腕（例 `Panicked`）に写して `Some(Err)` に入れる。シェルを作る所は包まない。シェルの panic は今と同じ失敗になり、要件 5.6 に合う。
  - 片方だけの失敗: `begin_balloon_stage` が依頼を送る前に、荷物の全スコープについて `wiring.presenter.target_visible(balloon_target(scope))` が `Some` かを見る。1 つでも `None` なら何も送らず、`error!` を 1 件残し、`balloon=failed` で `close_dress_up` へ進む。
  - 「2 段の状態」の節の最後の段落と、SwapBuild の「スレッドが倒れたとき」の文を直す。テストを 2 つ足す: バルーンの側の panic が `Some(Err)` になること。バルーンの対象が 1 つ欠けた席で、どのスコープのバルーンも替わらず、`OnShellChanged` だけが送られること。
- **要件**: 5.7・5.6・8.4
- **根拠**: design.md「2 段の状態」の最後の段落・「SwapBuild」の 3 つ目の箇条。コードの確かめは「要件 5.7 の 2 つの場合」の節に書いた。

### 🔴 指摘 2: 新しく `main` に入った 2 本の設計と同じ所を変えるのに、約束が無い

- **懸念**: 「重なりの約束」の表に `balloon-canon-residue` と `network-update-canon-order` が無い。どちらの設計も、この spec を名指しで見直しの相手に挙げている。
  - `balloon-canon-residue` は、`SerikoReplace::Balloon` にバルーンの面を選ぶ材料 `policies` を足し、「シェルとバルーンを一度に替えるなら、新しいシェルの既定の面と側で組む」と書いている。
    - 同じ設計で、`finish_shell` は全スコープを配り直しの対象にし、同じフレームの後の相が材料を seriko へ送る。この spec の 2 段目は同じフレームで先に依頼を送るので、**着替えのたびに、古いバルーンの語で組んだ材料が後から届く**。`finish_balloon` が配り直すまで、違う向きの面が出うる。
    - 遅れて届いた面を捨てる判定は「バルーンの切り替えの `commit` から `finish_balloon` までは捨てない」と決まっている。2 段目の間も `kind` はシェルのままなので、`kind == Balloon` で見分けると、新しい面を捨てる。
  - `network-update-canon-order` は、`resolve_balloon` の段 3・4 を関数 `declared_balloon` に切り出し、「ゴーストに紐づくバルーン」を更新の対象にするためにも呼ぶ。この spec は同じ段 3・4 を消して `pick_named` に替え、`BalloonInputs` の 3 欄も消す。さらに、入口が受理を決めた所に、断ることのある問い `update_yield` を足す。
- **影響**: 後に着地する側が、消えた関数や欄を前提に実装を始める。`pick_named` に全部の段を渡して合わせると、更新の対象に推奨バルーンやシェルのバルーンが混ざり、あちらの要件 6.4 に反する。`balloon-canon-residue` の側は、約束が無いと絵の乱れとして実機で初めて見つかる。
- **提案**: 「重なりの約束」に次の 2 行を足す。
  - `balloon-canon-residue`: `begin_balloon_stage` は `finish_shell` の後に呼ぶので、`policies` は新しいシェルの既定の面で組める。この順を守る。2 段の間（`Committed`）は、材料を配る相は seriko へ送らずに `dirty` のまま残す。面を捨てない判定は `kind` でなく `Committed` かどうかで見る。
  - `network-update-canon-order`: `BalloonWishes` に、ゴーストの標準バルーンだけを返す口（例 `ghost_steps`）を分けて置き、`steps` もそれを使う。`declared_balloon` は「`ghost_steps` を `pick_named` に渡す」形にする。入口の順は「切り替え先を決める → `update_yield` → `decide_dress_up` → `accept_skin_with`」とする。断られた着替えで `dress_up_balloon_decided` を残さず、履歴の読みも待たないためである。
- **要件**: 5.2・2.6・6.4・1.2
- **根拠**: design.md「重なりの約束」・「NamedSteps」・「SwitchEntry」。`origin/main` の `balloon-canon-residue/design.md` の 54・274・288・292 行と `replace_defaults` の箇条、`network-update-canon-order/design.md` の 187・191・900 行。

3 件目に挙げるほどの問題は見つからなかった。

## 要件 5.7 の 2 つの場合

| 場合 | 小さく直せるか | 確かめたコード |
|---|---|---|
| 資産を作るスレッドの panic | **直せる** | リリースの設定は `panic = 'unwind'`（`Cargo.toml:67`）で、ほかに `panic` の設定は無い。今の `spawn_build_worker` は `build()` を包まずに呼ぶので、panic で送り手が落ち、UI は `worker_gone` とする（`crates/areka-runtime/src/switch_assets.rs:180`・`frame/switch.rs` の `step_waiting`）。背景の仕事を包む例は `crates/areka-session/src/seat_reaper.rs:144` と `crates/areka/src/menu/readme_load.rs:350` にある。panic の知らせ（`crates/areka/src/panic_report.rs`）は受け手（hook）が書くので、包んでも残る。WIC のデコーダは `build_balloon` の中で作られて中で落ちるので、`CoUninitialize` より先に片づく |
| 片方のスコープだけの失敗 | **直せる** | 置き換えの失敗は、表示の対象が登録されていないときだけである（`crates/areka-emo-present/src/presenter/replace.rs:111`）。登録の有無は `target_visible` が `None` かで分かる（同 `presenter/read.rs:285`）。登録を外すのは、置き換え自身と `RuntimeWiring::remove_scope`（`crates/areka-runtime/src/frame/scope_add.rs:178`）だけで、どちらも UI のスレッドで動く。2 段目を頼んでから置き換えが当たるまでに `remove_scope` を呼ぶ道は無い。だから、送る前に全部在れば、後から 1 つだけ欠けることは無い見込みである |

直した後に残るのは、seriko のスレッドが荷物を送る途中で倒れる場合だけである。このときは表示の全体が止まるので、5.7 の範囲の外と書けばよい。

## 確かめて問題が無かった所

- **履歴の鍵**: `PersistKey` は `Copy` で、`u64` の欄を持てる。鍵の文法は `s` で始まる括弧の中を名前として読み（`crates/areka-sylphya/src/key.rs` の `parse_seg`）、形の表は `(*)` の 1 行で受ける（`pull.rs` の `PullShape::of`）。`file(…)` の行なので、名前での書きは断られる。起動の前の読み `read_last` は `from_canonical_key` を通るので、腕を足せば引ける。`sylphya.toml` の取り込みは決まった欄だけを写すので、新しい鍵とは関わらない。前の版は、型に戻らない名前を読み飛ばす。
- **2 段の進み方**: `cancel_pending` を呼ぶのは待ちの段から確定へ進んだときだけなので（`run_switch_phase`）、2 段目で預かりの指令は消えない。名指しと指令の預かりは `Committed` かだけを見るので、2 段目も続く。印を外す道（完了・失敗・終了の `discard_for_exit`・席の片付けの `switch_seat.rs:113`）は 2 段目でもそのまま通る。
- **結線の入れ替わり**: `Weak` を持つ間は同じ番地が使い回されないので、`Weak::ptr_eq` の判定は正しい。
- **依存の向き**: `areka-runtime` に置く型は、`areka-runtime` より下の型だけを使う。`areka-session` の型を引くものは無い。
- **ゴーストの読み直しと最後の手段**: `boot_into` は引き継ぐシェルを引数で受けており、バルーンを決める所へ渡せる。引き継ぐシェルが消えていたときの決め直しも、窓の準備と同じ答えになる。最後の手段に入る条件は、候補が 0 のときだけのままである。
- **4 本の設計**: `master-folder-resolve`・`ghost-uuid`・`composite-shell`・`balloon-font-file` との約束は、あちらの設計と合っている。`shell-tooltip` は「`kind` がシェルの間は吹き出しを出さない」と決めており、2 段目も `kind` がシェルなので合う。

## 軽い指摘

1. **待ちの持ち主**: 履歴を読む前の `barrier_within(1 秒)` を誰が呼ぶかが書かれていない。`decide_dress_up` の引数にも `SwitchContext` にも書き手が無い。入口が `GhostSession::memory_publisher` で呼ぶ、と書く。
2. **替える先が 2 か所にある**: `SwitchChain::ThenBalloon` と `SwapFinish::Shell::next_balloon` の片方だけが在る場合の扱いが無い。起きない組なら、どちらを見て進むかを 1 行で決める。
3. **変えるファイルの漏れ**: `resolve_balloon_for_ghost` と `resolve_balloon_or_last_resort` の引数が変わるので、今のテスト 5 つも直す（`boot_config_balloon_tests.rs`・`boot_config_roots_tests.rs`・`boot_config_last_resort_tests.rs`・`ghost_switch_balloon_tests.rs`・`crates/areka/src/session_tests/boot_config_input_tests.rs`）。席の片付けの記録（`switch_seat.rs:113`）にも、終了の片付けと同じ段の語を足すかを決める。
4. **`shell_key` の安定**: `fold_key` は標準の `to_uppercase` を使うので、Rust の版が上がると、まれな文字で値が変わりうる。今の `memory_folder` にも同じ性質があり、受け入れてよい。値を固定するテストに、日本語と全角の英字の名前を入れる。
5. **表の説明**: `ghost-material-metadata` の行は `catalog.rs` だけを挙げるが、あちらは `persist/mod.rs`・`keytable.rs`・`alert.rs` にも鍵を足す。`network-update-canon-order` も同じ 3 ファイルに足す。行を足すだけの重なりである。
6. **`shell-tooltip` の行**: あちらは `SwapFinish::Shell` に `tooltips` の欄を足し、`accept_skin_with` と `finish_shell` を変える。欄は互いに独立なので、表に 1 行足せば足りる。

## 設計の良い点

- **決める順を `BalloonWishes::steps` の 1 か所で作り、着替えと起動が同じ `pick_named` を通る**。SSP の測定で順が違っても、直すのは並びの 1 か所で済む。警告も同じ所から出るので、要件 6.3 の「指定ごとに 1 件」が両方で同じに成り立つ。
- **履歴をシェルごとの別の鍵にし、前回のバルーンと 1 回で書く**。読んでから書き直す必要が無く、続けて選んだときに前の 1 件を失わない。書けないときの扱いも今の道に乗る。

## 最終の判定

- **判定**: GO（条件つき）
- **理由**: 層の向きと今の切り替えの仕組みに合い、全部の基準に受け持ちとテストがある。指摘の 2 件は、判定の追加と約束の追記で直せ、型とファイルの分け方は変わらない。
- **次にすること**:
  1. 設計の話し合いで指摘 1・2 を決め、`design.md` の「2 段の状態」「SwapBuild」「FrameSwitch・SwitchChain」「重なりの約束」「Testing Strategy」に書き足す。
  2. 軽い指摘のうち、1〜3 を同じ機会に書き足す。
  3. その後で `/kiro-spec-tasks shell-companion-balloon` へ進む。
