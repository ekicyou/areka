# 設計の検証 — defaultx-canon

- 対象: `.kiro/specs/defaultx-canon/design.md`（735 行）・`requirements.md`・`research.md`
- 手順: `kiro-validate-design`（分析 → 重大な問題 → 良い所 → GO／NO-GO）。対話なしで判定した。
- 日付: 2026-12-10

## 設計の検証のまとめ

要件 1〜13 の受け入れ条件は、追跡の表で全部が部品と口に対応している。読みと解きを純粋な `default_pos` に集め、鎖の隙間（`chain_gap`・`JoinLeftOffset`）を消して今の Free の x あり（`Keep(FreePosition)`）を広げる形は、要件より大きくなく、正しい向きに減らしている。SHIORI の層の運び（起動の先読み → 通知 → 最初に見せる前の置き直し・初期化の前の照会）は、コードで確かめた起動の順と預かりの仕組みに合っている。下の 3 件は設計の討議で直せる大きさで、作り直しは要らない。

## コードで確かめたこと

| 設計の主張 | 確かめ | 結果 |
|---|---|---|
| 先読みの通知が最初の `ShowSurface` より先に預かりへ入る | `crates/areka-session/src/ghost_quit.rs:116` が `ghost_quit_system.before(frame_system)`。`run_ghost_quit_phase` は `Stopped` 以外を `on_notice` へ渡す。`crates/areka-kanade/src/schedule/boot.rs:178` で行動の列は順に実行される（sink が要求より先） | 合う。設計が書いた残りの競り（同じフレームの中の隙間）も 8.3 の帰結で吸収される |
| `KanadeNotice` の変種を足す所 | 網羅の `match` は `ghost_switch_notice.rs:144` と `ghost_session_handle.rs:271` の 2 か所だけ。ほかは `let ... else` | 合う。兄弟の持ち物（`ghost_session*.rs`・`areka-session/src/lib.rs`）に触らずに済む |
| 並べ直しの預かり（`release_ready`） | 呼び手は `drain_resnap.rs:296` と `scope_remove_tests.rs` だけ。もう `#[allow(clippy::too_many_arguments)]` が付いている | 合う。引数を 1 つ足す形で閉じる |
| 1,000 行の番人 | `drain_resnap.rs` 890（+3）・`kanade/actor.rs` 888・`frame/switch.rs` 873・`config.rs` 694・`chain_finalize.rs` 684・`persist.rs` 679 | 足す量の見立てでは越えない。中身は新しい兄弟のファイルへ置く設計で、守れている |
| 触らない約束（`ghost_session.rs`・`ghost_session_runtime.rs`・`ghost_session_scope_rect.rs`・`areka-session/src/lib.rs`・`main.rs`・`thread_roles.rs`・`vocab/dotted.rs`・`Cargo.toml`・`Cargo.lock`） | File Structure Plan のどこにも無い | 合う（ただし重大な問題 1 の試験の偽 SHIORI に注意） |
| 消す記号の呼び手 | `chain_gap`・`JoinLeftOffset`・`judge_chain_adjacency`・`FreePosition` は `areka-placement` と `frame_chain_rule_tests.rs`・`frame_shared_test_support.rs` だけ。`drain_resnap*.rs` の `default_x` は窓の状態の別の欄。`tools/` に記録の語を字面で読む所は無い | 合う |
| 書き間違い | `crates/areka-kanade/src/types.rs` は無い（`Action` は `crates/areka-kanade/src/schedule/types.rs:385`）。`ResourceOutcome::Ok` は無い（`Value`・`NoContent`・`Failed`） | 直す（重大な問題 1 に含める） |

## 重大な問題（3 件）

### 重大な問題 1: 起動の先読みの 16 件で、厳しい偽 SHIORI を使う試験が軒並み落ちる

- **問題**: `crates/areka-runtime/src/spine.rs` の `ScriptedShioriBackend` は、台本に無い GET で panic する（自動で補うのは `username`・`homeurl`・`OnTranslate` だけ）。`crates/areka-ghost/tests/ghost/spine_e2e_test.rs` の偽 SHIORI は `OnTranslate` だけを補う。この偽 SHIORI を組む所は 33 か所あり、`areka-session` の試験（`ghost_switch_test_support.rs`・`runtime_boot_tests.rs` ほか）や、`idle-talk-growth` の持ち物の `crates/areka/src/runtime_tests/spine.rs` も含む。設計は「起動の順の檻（12 ファイルほど）の期待の列」だけを挙げ、偽 SHIORI の補いを File Structure Plan に載せていない。
- **影響**: 先読みに 16 件を足した時点で、起動する試験の多くが panic する。直し方を試験ごとに選ぶと、兄弟の持ち物（⑤ の `spine.rs`・② の隣の `areka-session` の試験）に手が伸び、要件 13.5 の約束を破るおそれがある。タスクの見立て（22〜26）もずれる。
- **推奨**: 2 つの偽 SHIORI の `build()` に、`username` と同じ形で `BOOT_DEFAULT_POSITION_IDS` の 16 件を `NoContent` で補う規則を足し、この 2 ファイルを Modified Files に載せる。そうすれば GET の列を字面で比べる檻だけを直せばよく、⑤ と ② の隣のファイルには触らない。あわせて `crates/areka-kanade/src/types.rs` を `crates/areka-kanade/src/schedule/types.rs` に、`ResourceOutcome::Ok` を `ResourceOutcome::Value` に直す。
- **追跡**: 8.1・8.2・13.3・13.5
- **根拠**: design.md「File Structure Plan / Modified Files」の kanade と起動の順の檻の行・「Open Questions / Risks」の Risk の 1 行目・「DefaultPosQuery」の `poll` の行

### 重大な問題 2: 初期化の照会で「聞かなかった」と「204」を区別できず、SHIORI の層が消える

- **問題**: kanade は `Steady` でないとき、照会を SHIORI へ送らずに全件 `NoContent` を返す（`crates/areka-kanade/src/actor_resources.rs` の `queryable`）。設計の `poll` は答えの `Value` だけで `shiori_kv` を**置き換える**ので、切替の途中や終わりの握手の途中に来た `\![execute,resetwindowpos]` では、起動の先読みで入れた値が全部消える。Open Question 6 はこれを「SHIORI の値を空と読む」と書いており、8.4 の落ち先（SHIORI が答えない・空）と、kanade が聞かなかった場合を同じに扱っている。
- **影響**: 頻度は低いが、その後の会話の途中で初めて出るスコープや次の並べ直しが、SHIORI の値でなく descript の値で解かれる。気付きにくく、決定論のテストも今の設計では固めない。
- **推奨**: いちばん小さい形は、答えが全件 `NoContent` のときは `replace` せず今の `shiori_kv` を使って並べ直すこと（SHIORI が値を全部取り下げた場合だけが次の起動まで古い値のまま残る）。厳密にするなら、`DefaultPosQuery` の側で kanade が聞けない段では照会を送らず、今の値で並べ直す。どちらにするかを設計に書き、`frame_default_pos_query_tests.rs` に 1 行足す。
- **追跡**: 8.4・8.5・9.1
- **根拠**: design.md「DefaultPosQuery」の `poll` の行・「Open Questions / Risks」の 6

### 重大な問題 3: 収める先の選び直しが、キーの無いゴーストの見え方も変える

- **問題**: 設計は P4 の収める先を、全部のスコープについて `DesktopAreas::area_for`（窓の中心を含む作業領域、無ければ最近傍）で選ぶ。要件 5 が求めるのは「既定位置で置いた窓」の収め先で、キーの無い鎖の窓は対象ではない。そのため、主の幅を越える長い鎖は、主の左にモニタがあると、今の「主の左端に重ねる」形から「左のモニタへ並ぶ」形に変わる（Resolver の Risks・Open Question 1）。要件 10.1 の表は主モニタ 1 枚の場合だけで、この変化は承認の表に載っていない。
- **影響**: キーを 1 つも書いていないゴーストの見え方が、要件より広い所で変わる。要件 10.2（変わるなら承認まで `main` へ入れない）の扱いが曖昧になる。
- **推奨**: 要件に合わせていちばん小さく直すなら、`area_for` を当てるのは X か Y の既定位置が効くスコープと、その後ろに続く鎖の窓（前の窓の収め先を引き継ぐ）だけにする。キーの無い鎖の頭から続く窓は、今のとおり主の作業領域へ収める。今の形のままにするなら、その変化を「同梱ゴーストの見え方」の表に 1 行足し、設計の討議で承認を取る。
- **追跡**: 5.1・5.2・5.3・5.4・10.1・10.2
- **根拠**: design.md「Resolver」の 1 スコープの解きの 3・4 と Risks・「同梱ゴーストの見え方（10.1）」・「Open Questions / Risks」の 1

## 良い所

1. **読みと解きを 1 か所の純粋な関数に集めた**: `parse_default_coord`・`cascade`・`resolve_axis`・`area_for` が `default_pos.rs` にあり、書式・候補の順・式・収める先をそれぞれ表の形の決定論のテストで固める。`-0` と `0` を区別できず、読めない値が下の層へ落ちない今の欠点（`cascade2`＋`parse_i32`）を、根本から外している。鎖の側は `chain_gap`・`JoinLeftOffset`・`judge_chain_adjacency` の `offset` を消して、今ある `Keep(FreePosition)` を広げるので、全体として決まりが減る。
2. **今ある継ぎ目に乗せた**: 起動の先読み（`on_prefetch_reply` の行動の列）・`KanadeNotice` の値つきの通知（`BootTalkEnded` の前例）・任意の時点の照会（`actor_resources::answer`）・並べ直しの預かり（`release_ready`）を使い回し、新しいスレッドや依存を足さない。兄弟 5 本の持ち物と `Cargo.toml`・`Cargo.lock` に触らないことも、ファイルの列で確かめられた。

## 最終の判定

- **判定**: GO
- **理由**: 構造の食い違いは無く、要件の全部に実装の道がある。3 件はどれも設計の文を数行直すか、討議で 1 つ選べば閉じ、作り直しは要らない。
- **次の段**:
  1. 設計の討議（`/kiro-design-discussion defaultx-canon`）で、上の 3 件と、設計の Open Questions 1〜7 を議題にする（問題 3 は Open Question 1 と一緒に決める）。
  2. 討議の決めを design.md に入れた後、`/kiro-spec-tasks defaultx-canon` でタスクを作る。
