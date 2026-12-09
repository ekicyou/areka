# 設計の検証: dwrite-metrics-cache-cap

> 調べた時点: ブランチ `claude/kiro-start-dwrite-metrics-cache-cap-3710a7`（`ca233026b`・2026-12-07）。対象は `design.md`（529 行）・`requirements.md`・`research.md`・steering（`structure.md`・`logging.md`・`tech.md`）。設計の主張のうち重いものは `crates/areka-emo-text` の今のコードで引き直した。

## 設計の検証の要約

2 段の控え（台詞をまたいで残す字だけを全部の場所で 1 つの表へ・台詞の寿命の字は場所ごと）を 1 つのバイトの重みの帳簿で数える形は、要件 1〜7 を一通り覆い、今のコードの境界（`TextLayerRuntime` → `build_actor_render` → `DWriteMetrics::new_shared`）に素直に乗る。重みの式は実の型の大きさと合い、上限での最大（約 6.1 MB）は 10 % の決まり（24.64 MB）に 4 倍の余裕がある。ただし、描画の値が変わる唯一の道の範囲の主張が実際より狭いこと、`draw_metrics.rs` の 1,000 行の見込みが甘く逃げ道が無いこと、`keep` と `admit` の重みの数え方に不変条件の穴があることの 3 点を、議論の段で決めてから実装へ進むべきである。

## コードで引き直した主張

| 主張（design.md） | 結果 | 根拠 |
|---|---|---|
| 字の大きさ `ResolvedFont::height` は拡大率に依らない | 正しい | `draw.rs:193` の `ResolvedFont::resolve_with_background(model, background)` は拡大率を受け取らない。`actor_decoration.rs:229-246` も同じ |
| 値は `try_create_format` の引数 ＋ `DirectionRecipe::for_mode(mode)` と字だけで決まる | 正しい | `draw.rs:342-386`（コレクションは `None`・locale は定数 `ja-JP`）、`draw_metrics.rs:340-356`（`probe` は書式の大きさと `self.mode` だけを読む）。`ProbeCond` の 6 欄で足りる |
| 重みの式の型の大きさ（24・40・80・56） | 正しい | `GlyphProbe`＝f32×4＝16、`Option<GlyphProbe>`＝20（f32 に隙間が無い）、`(Arc<str>, Option<GlyphProbe>)`＝40、`FontKey`＝`FontNames`（`Arc<[String]>`＋u64＝24）＋4＋1＋1→32、`ProbesByText`＝48 で外の枠 80、`CondSlot`＝`Option<ProbeCond>`（String の隙間で 48）＋u32＋bool→56 |
| 上限での実の最大 4,194,304 × 1.45 ≒ 6.08 MB | 妥当（保守的） | 伸びの瞬間の古い枠は残す段で 25 × 8/7 ≒ 28.6 B/件（重み 64 に対し 0.45 倍）。小さい表の最小の確保・hashbrown の制御バイトの端数は定数で、4 倍の余裕の中に収まる |
| 空け方の決定論（表を丸ごと手放すだけ・`RandomState` の並びに頼らない） | 正しい | 捨てる字の集合は呼び出しの順と重みの式だけで決まる |
| `new_shared` の crate の外の呼び手は 0・`new` の形を変えなければ `tests/`・`examples/` は触らない | 正しい | 外の呼び手は `tests/support/fixture.rs:205`・`examples/emo-text-layer/drive.rs:158` の `DWriteMetrics::new` だけ。本番の `new_shared` は `actor_decoration.rs:65` の 1 か所 |
| `draw_format_metrics_tests.rs` の字面の檻 | 設計どおりなら緑 | 檻は `draw_metrics.rs` の `try_create_format(` の出現数 1・`fn probe_format_for(&self, key: &FontKey)`・顔の導出の字面・`.create_text_format(` 0 を読む（`draw_format_metrics_tests.rs:800-827`）。**doc に `try_create_format(` と括弧つきで書くと数が 2 になって赤**になる点は実装で注意 |
| smoke の自動終了で `TextLayerRuntime` が捨てられる（Open Questions 6） | 未確定 | 本番の `TextLayerRuntime` は `areka-runtime/src/lib.rs:501` で `Rc<RefCell<…>>` に作られ、`spawn_emo_text` と `RuntimeWiring`（席の表）に写しが渡る。自動終了は `quit_app` → `run()` が戻る → 席を降ろす、の順（`areka/src/main.rs:244-330`）だが、最後の写しがいつ落ちるか、そのとき記録の流しが生きているかはコードを読むだけでは決まらない（下の補足 2） |
| 1 ファイル 1,000 行 | 番人が赤にする | `crates/log-capture-kit/tests/file_length_guard_test.rs` が `LINE_LIMIT` 1000 を超えたファイルを赤にする（例外表は 1 件で固定）。目安ではなく硬い線 |

## 決めるべき点（3 件）

### 🔴 決めるべき点 1: 描画の値が変わる唯一の道は、設計が書くより広い

- **懸念**: Error Handling は、上限で失敗を覚えられず見た目ごと `suppressed` に入る（測れば成功した字まで縮退値になる）状態を「同じ台詞のうちに DirectWrite が上限ぶん（約 3 万件）の別々の字の測りに失敗したときだけ」と書く。だが `admit` はほかの場所の台詞の段に手を伸ばさず（Open Questions 4）、台詞の段を空にする `sync_talk` は**その場所が次に字を測るときにしか走らない**（`draw_metrics.rs:260-272` の遅い揃え）。よって、前の台詞で多くの字（既定でない見た目・クラスタの**成功**）を測って黙った場所の台詞の段が上限を埋めたままになり、別の場所で 1 字の失敗が起きれば、その見た目の後の字が全部縮退値になる。同じ状態では、その別の場所の残す段の字も断られ、配置をやり直すたびに測り直す。
- **影響**: 要件 2.2・2.4（値を変えない）を破る道の条件の説明が誤っている。議論の段で Open Questions 3 と 4 を別々に決めると、この重なりを見落とす。
- **提案**: Error Handling の条件を「ほかの場所の古い台詞の段（成功を含む）と自分の失敗で上限が埋まったとき」に直し、Open Questions 3 と 4 を 1 つの議題として決める。両方を閉じる形は Open Questions 4 の代わり（全部の場所の台詞の段を控えが見られるようにし、台詞の番号が進んだ場所の古い表を上限で捨てる）。今のままを採るなら、その道に入る条件と、そこで値が変わることを design に正しく書いて受け入れる。
- **追跡**: 要件 1.4・2.2・2.4・4.1
- **根拠**: design.md「Error Handling」・「Open Questions / Risks」3・4、「System Flows / 入れるときの許し」

### 🔴 決めるべき点 2: `draw_metrics.rs` の 1,000 行の見込みが甘く、溢れたときの逃げ道が無い

- **懸念**: 見込みは 644 → 880〜920 行（＋236〜276 行）。足すのは `ProbeCache`（欄 9 つ・関数 10 本超・`admit` の 3 段の空け方）・`TalkProbes`（関数 5 本）・`ProbeCond`／`CondSlot`／`CondId`・重みの定数 4 つとその式の doc・`Drop` 2 つ・`measure` の 2 段の書き直し。このファイルの doc の密度（`DWriteMetrics` の欄 14 で約 65 行）で数えると ＋400〜450 行、1,050〜1,100 行になりうる。番人（`file_length_guard_test.rs`）は 1,000 行を超えると赤で、例外表は増やせない。設計の逃げ道は「試験の観測口の doc を縮める」だけで、型を分けない・新しいファイルを足さない（要件 7.2）と決めているので、溢れたら実装の途中で詰まる。
- **影響**: 要件 7.2 と 7.4 が実装の途中でぶつかり、そこで設計を直すことになる。
- **提案**: 実装の前に、溢れたときの置き場を設計で決めておく。案 A＝要件 7.2 を緩め、ファサードの本番の子を 1 つ足す（例 `draw_probe_cache.rs` に `ProbeCache`・`TalkProbes`・`ProbeCond` と重みの定数を置く。`draw_format_metrics_tests.rs` の `DRAW_FACADE_SOURCES` と母数 4、`lib.rs` の走査の一覧を同じ変更で直す）。案 B＝既存の子（`draw_catalog.rs`・370 行）へ控えの型を置く（まとまりは崩れる）。7.2 は並走の衝突を避けるための約束なので、次のウェーブの `windows-rs-migration` に知らせる前提で案 A を推す。
- **追跡**: 要件 7.2・7.4
- **根拠**: design.md「File Structure Plan / Modified Files」・「Open Questions / Risks」の危険の 1 つ目

### 🔴 決めるべき点 3: `keep` が残す段を空けさせると、条件の重みを数え漏らす

- **懸念**: `keep` は「条件の最初の字なら条件の重みも一緒に `admit` へ通す」。だが `admit` が上限で残す段を丸ごと空けると「全部の条件の `charged` を下ろして重みを返す」。`keep` を呼ぶ前に `charged` だった条件は件の重みだけで `admit` を通し、空けた後の残す段へ入るので、その件の条件は `charged` でないまま字を持つ。不変条件「残す段のどの鍵の `CondId` も `charged` の条件を指す」が破れ、帳簿は条件 1 つぶん（`cond_bytes`＝144＋名前）少なく数える。同じ条件の次の `keep` で埋まるが、来なければ少ないまま残る。
- **影響**: 量は小さいが、帳簿と実の大きさが合う前提（要件 1.2・1.6）と、試験が重みの式で確かめる不変条件（要件 6.1・6.5）が字面どおりに実装すると成り立たない。
- **提案**: `admit` の契約を「空けた後に、入れる件の条件がまだ `charged` か見て、足りなければ条件の重みも足してから収まるか確かめる」に直す（例: `admit` に `CondId` を渡す、または `keep` が `admit` の後に `charged` を見直して足りない分をもう 1 度 `admit` に通す）。試験 1 に「残す段の各件の条件が `charged`」の確かめを 1 行足す。
- **追跡**: 要件 1.2・1.6・6.1
- **根拠**: design.md「ProbeCache / Service Interface」の `keep`・`admit`、「Invariants」

## 設計の良い点

1. **重みの式が実の型と合い、余裕が大きい。** 4 つの重みの元の大きさ（24・40・80・56）は今の型でそのまま成り立ち、上限での最大 約 6.1 MB は 10 % の決まりの約 4 分の 1。空け方を「表を丸ごと手放す」にしたので、引きに書き込みが無く、捨てる字が `RandomState` の並びに依らず決まる（要件 3.3・5.1）。
2. **場所の間で値を共有する鍵が、値を決める入力そのもの。** `ProbeCond` は `try_create_format` の引数と書字方向で、`FontKey`（候補列の名前）では足りない理由も正しい。字の大きさが拡大率に依らないことも確かめられ、再追従で作り直した場所が残す段をそのまま引ける。`DWriteMetrics::new` の形を残したので、字面の檻・`tests/`・`examples/` に触らずに済む。

## 補足（決めるべき点ではないが、実装で拾う）

1. **`ProbeCond` を作るところで `FontFace` の欄を全部ほどく。** 同じファイルの `is_default_look`（`draw_metrics.rs:238-250`）と同じ形で `let FontFace { family, weight, stretch, style } = &picked.face;` と書けば、後で `FontFace` に欄が増えたとき（書体のコレクションなど）に `ProbeCond` へ足し忘れるとコンパイルが通らない。次のウェーブの `windows-rs-migration` がこのファイルを書き換えるので、Revalidation Triggers の文だけで守るより確か。
2. **控えを閉じる記録の前提（Open Questions 6）は走りで確かめる。** 本番の `TextLayerRuntime` は `Rc` の写しが席の表と `spawn_emo_text` にあり、最後の写しが記録の流しより先に落ちるかはコードを読むだけでは決まらない。短い smoke の走り 1 本でその行が出るかを先に見る。出ないときの代わり（debug を台詞の切れ目ごと）は、`invoke-perf-run.ps1` の RUST_LOG の追加の指定（既定の値の末尾へ連結する口）で `areka_emo_text::draw::metrics=debug` を足せば走りの記録に載る。代わりを採るときは、検証の手順にその指定を書く。
3. **字面の檻との当たり。** `draw_metrics.rs` の doc に `try_create_format(` と括弧つきで書くと、檻（出現数 1）が赤になる。`ProbeCond` の doc では括弧を付けずに書く。

## 最終判定

- **判定: GO**
- **理由**: 層の向き・境界・依存はどれも今の構造に沿い、要件 1〜7 は全部に担い手と試験がある。上の 3 点は設計の形を変えずに、議論の段の決めと契約の直しで閉じられる。
- **次の手順**:
  1. 設計の議論（`/kiro-design-discussion dwrite-metrics-cache-cap`）で、決めるべき点 1（Open Questions 3・4 を 1 つの議題に）・2（溢れたときの置き場と要件 7.2）・3（`admit` の契約）を、残りの Open Questions 1・2・5・6 と一緒に決める。
  2. 決めを design.md（と要件 7.2 を緩めるなら requirements.md）へ写す。
  3. `/kiro-spec-tasks dwrite-metrics-cache-cap` でタスクを作る。
