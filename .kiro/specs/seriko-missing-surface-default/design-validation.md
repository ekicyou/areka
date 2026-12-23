# 設計レビュー: seriko-missing-surface-default

- レビューした日: 2026-12-23
- 対象: `design.md`（コミット 72bbf5e）
- 調べ方: 設計の記述を今のソースと突き合わせた。Linux のセッションなので、ビルドもテストも回していない。

## レビューの要約

代わりの面を選ぶ所を `SurfaceResolver::substitute` の 1 つにする骨組みは、今のソースと合っている。`Absent` の戻りの位置、3 つの使い手の答えの一致、直すファイルの一覧にも、作り直しが要る誤りは無かった。直したいのは、起動で材料を渡し忘れても気づけないこと、範囲の外の `\p[n]` まで動きと差分が広がっていること、要件 1.4 と 1.5 のテストの不足の 3 点である。

## 重要な指摘

### 🔴 指摘 1: 起動の解決器に材料が入っていなくても、設計に書かれたテストでは見つからないおそれがある

- **問題**: `substitute` は、面の集合が空なら `AsIs` を返し、今と同じ動きになる。起動とシェルの切り替えは `build_shell_assets_with_limits` が作る `resolver` を使うので、ここで材料を付け忘れると、機能の全部が記録も無く効かない。腕のテストは解決器をテストの中で組むので、この誤りを見つけない。
- **影響**: 本番の起動を確かめるのは「Windows で確かめる事」の 3（手作業）だけになる。`assets_alias_tests.rs` は `assets.resolver` に `resolve` しか呼ばない。設計の「変わる既存のテスト」の行も、`Answer::Absent` と `resolve_for_text` の引数しか書いていない。
- **提案**: `assets_alias_tests.rs` の直し方に 2 つを書く。
  1. 解決器の列は `assets.resolver.substitute(..)` を呼び、相方の 9 が `FellBack { missing: 9, to: 10 }` になることを確かめる。
  2. 文字の層の解決器は、`from_keys(aliases)` ではなく `assets.boxes.surface_resolver()` で作る。

  あわせて、`switch_tests.rs` の `shell_split_builds_the_seriko_fallback_from_the_same_values_as_the_box_bundle` に `others` の比べを足す。
- **要件**: 1.1・1.2・1.7・5.1
- **設計の場所**: 「設計の決定」の 3、「検体と文書のテスト」、「変わる既存のテスト」
- **ソース**: `crates/areka-runtime/src/assets_alias_tests.rs:53`・`:66`、`crates/areka-runtime/src/assets.rs:448`、`crates/areka/src/runtime_tests/frame/switch_tests.rs:895-934`

### 🔴 指摘 2: `NamingDefaults` の廃止は範囲の外の動きを変え、S の大きさに合わない

- **問題**: 要件は「`\p[n]` の名指しで出す面」を範囲の外（済み）とする。設計は名指しの腕の材料を解決器へ移し、「切り替えの途中」の名指しで選ぶ面も変える。
- **影響**: `naming_defaults` の 1 行を消すだけのテストが 24 ファイルある。直すファイルは、本番のコード 16、テスト 44（新規 2 つを含む）、文書 4 になる。案 C を「40 ファイルを越えて直す」という理由で捨てた判断と合わない。`SerikoLoopConfig` を欄ごとに組む隣の spec とも衝突しやすい。
- **提案**: `NamingDefaults` と名指しの腕を今のまま残し、`ShellSurfaceFallback::others` は `\s` だけに使う。本番の 5 ファイル（`looper.rs`・`looper_stage.rs`・`settle.rs`・`actor_scope.rs`・`areka-runtime/src/lib.rs`）と、テストの 26 ファイルを直さずに済む。「同じ値を 2 つの型で持つと食い違う」という理由は弱い。どちらも同じ `DefaultSurfaces` から組み、その値はゴーストが動いている間は変わらない（`research.md` 83 行目）。まとめたいなら別の spec に分ける。残さずに進めるなら、範囲を広げることを設計の話し合いで承認してもらう。
- **要件**: Boundary Context の Out of scope
- **設計の場所**: 「設計の決定」の 1・4・5、「名指しの腕」、「変わる既存のテスト」
- **ソース**: `crates/areka-seriko/src/actor_scope.rs:20-46`、`crates/areka-seriko/src/looper.rs:134`、`crates/areka-runtime/src/lib.rs:364`・`:608`

### 🔴 指摘 3: 要件 1.4 の着せ替えと、要件 1.5 の読み直しを確かめるテストが無い

- **問題**: 要件 1.4 のテストは「動く絵の表を持つ統括器」の指令を比べるが、着せ替えを組むと書いていない。要件 1.5 のテストは `Replace` の後の `Rebased` だけで、ゴーストの読み直しを通らない。
- **影響**: 読み直しは別の道である。`capture_for_reload` は seriko の状態ではなく、表示の層の `current_surface_id` を控える。要件 5.1 は、要件 1〜4 をテストで確かめるよう求めている。
- **提案**:
  - 着せ替え: 要件 1.4 の比べのテストを `ActorRig::configured` で組み、`\![bind]` を先に送って、`Show` の `binds` も比べる。
  - 読み直し: 「無い番号の `Show` を出さない」テスト（要件 4.4）と、`shell_carry_tests.rs` の今のテストの組で確かめると、対応表に書く。加えて「Windows で確かめる事」の 3 に、代わりの面を出した後の読み直しを足す。
- **要件**: 1.4・1.5・5.1
- **設計の場所**: 「Requirements Traceability」の 1.4・1.5、「腕のテスト」
- **ソース**: `crates/areka-runtime/src/shell_carry.rs` の `capture_for_reload`、`crates/areka-seriko/src/actor_test_support.rs` の `ActorRig::configured`

## 小さな指摘

判定には影響しない。設計の話し合いか実装のときに直せばよい。

1. **網羅台帳の `\s[ID番号]` の行**: 今の `note` は「ログ: 出る（綴りが解けなかったときだけ消費側の記録）」と書く。実装の後は無い面でも警告が残るので、書き足すだけでなく、この文も直す。
2. **`strict_tests.rs` の説明**: 「文面の定数 11 個」の数を 12 に直す。
3. **同じ材料の重なり**: `SerikoReplace::Shell` は、`resolver` の中と `fallback` の両方に同じ材料を持つ。「設計の決定」の 4 の理由（同じ値を 2 つ持つと食い違う）はここにも当たる。残すなら、`split` が両方を同じ `boxes` から作ると書く。
4. **切り替えの後の文字の層**: `hand_to` の後に無い番号の `\s` を送り、新しいシェルの代わりの面の箱へ字が入るテストが無い。`switch_finish_box_tests.rs` の戻り先のテストに続けて足せる。

## 確かめて問題が無かった事

- **`\s` の腕の順**: `Absent` の戻りは `note_text_surface`・`catch_up`・`apply` より前に在り、`\b` の `refuse_missing_balloon` と同じ置き方である。先に走る `observe_cue` は、`Unresolved` では行き先を変えない（`actor.rs:475`・`:592-598`・`:652-657`）。
- **3 つの使い手の答え**: 切り替えの途中を除き、seriko の腕・字の列・文字の層は同じ集合と並びを使う。文字の層の本番の適用と先渡しの空回しは同じ閉包を呼ぶ（`lookahead.rs:36-53`、`areka-emo-text/src/actor.rs` の `preview_talk`）。
- **`ShowSurface`**: 本番の送り手は `shell_carry.rs:391` の 1 か所で、在る面だけを送る。
- **後から足すスコープ**: 起動の `candidates` に載らないので `others` が要る。設計のとおりで足りる。
- **切り替えの途中の表**: 4 行ともソースと合う。古いシェルに無く新しいシェルに在る番号では、文字の層だけが古いシェルの代わりの面を採る。設計が明記した上で受け入れており、この判断に同意する。
- **直す所の一覧**: `naming_defaults`・`ShellSurfaceFallback`・`ShellBoxAssets`・`MSG_MISSING_SURFACE` を検索した結果と一致した。
- **文書を読むテスト**: `missing_surface` を 2 行に分けると `case_of` の 6・7 行目が要る。設計に書かれている。7 行目の「表に在る名前」を残す注意も正しい。
- **検体**: `dot_sakura` の既定のシェルには面 10 の絵が在り、相方の 9 は面 10 になる見込みである。

## 良い点

- 選ぶ所を純関数 1 つに集め、記録は seriko の腕だけに置いた。2 つのスレッドの間で知らせ合わずに答えがそろい、警告も `\s` ごとに 1 件で済む。
- `Absent` を動く絵と字の控えに触れる前に戻し、「無い番号を受けない統括器」との比べで確かめる。要件 2.1 の「動く絵も止めない」を直接に確かめられる。

## 判定

**GO（条件つき）**

- **理由**: 骨組みは今の作りに合い、全部の要件に実装の道がある。3 つの指摘は、テストの書き足しと範囲の絞り込みで直せる。
- **次の手順**: 設計の話し合いで指摘 2（`NamingDefaults` を残すか）を決め、指摘 1 と 3 のテストを `design.md` に足す。その後に `/kiro-spec-tasks seriko-missing-surface-default` へ進む。
