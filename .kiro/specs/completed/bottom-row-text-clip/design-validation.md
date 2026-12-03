# 設計の検証: bottom-row-text-clip

- 対象: `design.md`（2026-12-03 生成）・`requirements.md`（承認済み）・`research.md`
- 進め方: `kiro-validate-design`（分析 → 重大な問題 → 良い所 → GO／NO-GO）。対話なしで判定した。
- コードで確かめた主張:
  - `DWriteMetrics` は「計測鍵と字」ごとに 1 度だけ、行と同じ生成口 `create_line_layout`（横書きは行内軸 `PROBE_MAX_EXTENT`・行送りの軸＝`GetFontSize()`）で試しの TextLayout を作り、送り幅だけを覚えている（`draw_metrics.rs:319-347`）。同じ TextLayout から `GetLineMetrics`・`GetOverhangMetrics` を読めば、新しい TextLayout を作らずに基線とインクの下端が取れる。主張どおり。
  - `PositionedLine` を字面で組む所は `layout_scan.rs:510`・`canvas.rs:540,554`・`choice_test_support.rs:37` の 4 か所だけ。`GlyphMetrics` の実装は本番 1（`DWriteMetrics`）・`FixedMetrics`・試験の偽 7 で、本番に包みは無い（既定の実装のインク 0 で本番の数えが黙って消える道は無い）。
  - `visible_window` は最後の行の `far` だけで数える（`layout.rs:410-455`）。`far` は捕まえの無い閉包（`fn` ポインタ）なので、`rect.bottom + ink_overhang` に替えても形は変わらない。
  - 文字の面の位置と面の中の座標は、全部 `TextRegion::left()`・`top()` を引く（`actor_present.rs:230-250`・`canvas.rs:336-347`・`choice.rs:308,383,425,527`・`cursor_tag.rs:69`・`actor_decoration.rs:121`）。`TextRegion` は既に `ignored_origin` を運んでおり、`clipped_near` は同じ型の前例に乗る。
  - 件 2 の守りを置く「付けた区画は位置と寸だけを合わせる」枝（`actor_present.rs:255-264`）は装着の枝（`:266-`）より前にあり、合成の色空間が違うときの `discard` の前例もある。同じフレームで作り直せる。
  - 件 4 の `dispatch_selection`（`areka-input/src/balloon.rs:113-`）は `runtime` が `None` のとき何も記録しない。主張どおり。
  - 行数: `actor_region_warn_tests.rs` 887・`viewbox_draw_decoration_tests.rs` 973・`viewbox_draw_underline_tests.rs` 703・`viewbox_draw_line_gap_band_tests.rs` 527・`actor_present.rs` 831・`actor_underline_present_tests.rs` 771。

## 設計の検証のまとめ

設計は、インクを配置の結果（行の欄）に載せ、見える窓の口と呼び手を変えないという筋のよい形で、件 1〜6 をそれぞれ 1 か所の直しと檻に落としている。コードとの突き合わせでも主要な主張は成り立つ。ただし、Yu Gothic UI 28 画素では基線（約 30.2）が em の箱の下端（28）より下にあるため、**`g`・`y` に限らずすべての字のインクが行の矩形の下端より下に出る**。この事実が件 1 の「下がりを持つ字のときだけ送る」という前提の余白と、期待値の変わる檻の見立てに効いており、設計の討議で決めておく点が 3 つある。

## 重大な問題

🔴 **重大な問題 1**: 本体側の「仮名・漢字の最下行は送らない」が約 1 画素の見込みに頼っていて、測りと止まる条件が無い
**懸念**: 本体側（面 0・文字の領域の高さ 122・4 行目の行の上端 90）では、仮名のインクの下端は「約 121（境界 122 の 1 画素内側）」という推定しかない（research.md 30 行目）。漢字・句読点・数字は見込みすら無く、檻（試験の 6・8）は「仮名だけ」と「`g`・`y`」しか測らない。止まる条件は相方側のメニュー（OPEN QUESTION 2）にしか無い。
**影響**: 漢字の最下行のインクが 122 を越えると、同梱のバルーンの本体側で日本語の台詞のほとんどが 4→3 行になる。これは要件の討議 1 で descent 案を退けた理由（本体側 4→3）と同じ見え方で、Requirement 2.8 にも反する。
**提案**: 試験の 6（`kero_menu_capacity_test.rs`）と 8（BottomRowInkCage）に、最下行が漢字だけ・句読点（`。」`）を含む・数字と英大文字だけの台詞を本体側と相方側の両方で足し、`DWriteMetrics::horizontal_ink` の実測値と境界との差を失敗の文に出す。OPEN QUESTION 2 の止まる条件を「本体側の 4 行か相方側の 3 行が、下がりを持つ字の無い日本語の最下行で送られたら、期待値を書き換えずに止めて開発者へ返す」に広げ、タスクの最初の段（直す前の測り・Requirement 1.1〜1.3）に置く。
**追跡**: Requirement 1.1・1.3・2.1・2.8／討議で決めたこと 1・3
**根拠**: design.md「Open Questions / Risks」2・「Testing Strategy」6・8

🔴 **重大な問題 2**: インクだけで数えると送りが減る向きにも変わり、Requirement 2.8 と食い違う（OPEN QUESTION 1）
**懸念**: `ink_overhang` は負になりうる。インクが em の箱の中に収まる書体（既定の書体のＭＳ ゴシックは比 1.0 でこちら側）では、今は送っていた「行の矩形は境界を越えるがインクは内側」の最下行を送らなくなる。設計はこれを「仮置き」にしたまま採っている。
**影響**: 既定の書体を使う多くの外部のバルーンで見える行が増える。Requirement 2.8 の「直しの前と同じ行の数」に反する。行の矩形から作る選択肢の帯と当たりの行が、面の外へ出たまま見える形も新しく生じる。
**提案**: `far = max(rect.bottom, rect.top + インクの下端)`（`ink_overhang` を 0 以上に切る）を推奨案として討議に出す。こうすると変化は「送りが増える」向きだけになり、Requirement 2.2・2.8 を両方満たし、既定の書体のバルーンでは 1 ビットも変わらない。インクだけで数える案を採るなら、Requirement 2.1・2.8 の文言を討議で直す。
**追跡**: Requirement 2.1・2.6・2.8
**根拠**: design.md「LineInkCount」Service Interface（`ink_overhang` は符号つき）・「Open Questions / Risks」1

🔴 **重大な問題 3**: 期待値の変わる檻の見立てが外れていて、下線を内側へ寄せる檻を作り直す方法が決まっていない
**懸念**: `actor_underline_present_tests.rs` の台詞（`LINES`）は既に仮名だけなので、設計の「最下行の字を仮名だけにする」は手立てにならない。しかも「収まらない形」（面の高さ 119）は、Yu Gothic UI 28 の基線（4 行目で約 120.2）より上にある。どの字を置いてもインクで数えれば送られ、「行は入るが線だけ出る」場面がこの寸では作れなくなる（普通のバルーンと箱・拡大率 3 つ）。
**影響**: `balloon-text-bugs` で置いた「収まらない線は面の内側に寄る」の檻が、本質を失った書き換え（送った後の位置で期待を書き直す）に流れやすい。本質を保つ寸を見つける作業も、実装の段に丸ごと残る。
**提案**: 設計で作り直し方を決める。たとえば最下行を `H_LINES`（インクの下端＝基線）にし、面の高さを「`H` のインクの下端 ≦ 面の下端 ＜ 線の下端」となる値（実測した基線と線の太さから決め、檻の頭で前提を assert する）にして、寄せの檻の意図を保つ。「実機の形」（122）は問題 1 の測りの結果に従い、送られるなら止めて返す。
**追跡**: Requirement 8.4・2.6
**根拠**: design.md「Testing Strategy」の「期待値の変わる檻（Requirement 8.4・2.6）」

## 設計の良い所

- **数えを純粋層の行の欄に閉じた形**: インクを `PositionedLine::ink_overhang` に載せ、`GlyphMetrics` の新しい口に既定の実装（インク 0）を置いた。これで `visible_window` の口・`scroll_marker.rs`・試験の 30 か所余りの呼び手が変わらず、偽の計測器 7 つもそのまま通る。新しい TextLayout も 1 フレームの遅れも要らない（今の試しの TextLayout を使い回す）。
- **件 2・件 6 を今の前例に乗せた**: 件 6 は `ignored_origin` と `warn_ignored_origin` の型をそのまま写し、読み手が全部 `left()`・`top()` を通るので、解く所の 1 か所で全部の座標がそろう。件 2 の守りは装着の枝の前の既存の `discard` の枝に置くので、同じフレームで作り直せる。

## 最終判定

**判定: GO**（条件つき）

**理由**: 層の境界・依存の向き・ログが先の決まり・実 GPU の檻・新しいソースを足さない約束のどれにも外れは無く、実装の道は明確。3 つの問題は構造を作り直すものではなく、数えの境界の値（0 で切るか）・測りと止まる条件・檻の作り直し方を設計の討議で決めれば閉じる。

**次の手順**:
1. 設計の討議（`kiro-design-discussion`）で問題 1〜3 を議題にし、決めた内容を design.md に反映する（問題 2 は Requirement 2.1・2.8 の文言にも及ぶ可能性がある）。
2. 反映した後に `/kiro-spec-tasks bottom-row-text-clip` へ進む。直す前の測り（Requirement 1.1〜1.3・問題 1 の止まる条件）を最初のタスクにする。

### 重大でない注記（タスク生成で拾う）

- `viewbox_draw_underline_tests.rs`（703 行）に右から左の実 GPU の檻を 2 通り足し、`viewbox_draw_line_gap_band_tests.rs`（527 行）に欠けの檻・字ごとのインクの実測・下線の有無の不変を足す。どちらも 1,000 行の番人（`file_length_guard_test.rs`）に近づくので、行数の見積りをタスクに書く。
- 件 6 の警告は `warn_ignored_origin` の前例どおり「前の解決値と違えば書く」。面を 0→1→0 と行き来すると再び出るが、Requirement 7.2 の「同じ面で 1 回」の読み方はこの前例に合わせてよいか、討議で一言確かめる。
- インクは全行に埋めるが、見える窓が使うのは最後の行だけ。値は記憶に乗るので費用は小さく、欄の意味をそろえる今の形でよい。

## 対話の論点（討議への申し送り）

- 問題 2 の推奨は「0 で切る」。インクだけで数える（送りが減る向きも許す）を採る場合は、Requirement 2.8 の改訂が要る。
- 問題 1 で、本体側の漢字の最下行が送られると分かった場合は、件 1 の直し方そのもの（討議 1）に戻る。
