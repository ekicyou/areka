# Brief: reactor-compact-text

> 起票: 2026-12-22 `/kiro-discovery`。区分 A・windows-reactor の列（版に縛らない）。コンパクト化の 2 本目で、文章の窓を持つ。1 本目は `reactor-compact-settings`。

## Problem
WinUI3 で作った文章の窓も、設定の窓と同じ余白の取り方をしている。設定の窓だけを詰めると、同じ areka の窓なのに見た目がそろわない。

文章の窓は 1 つの部品で、2 つの用途がある。

| 用途 | 状態（2026-12-22） |
|---|---|
| バージョン情報（版・ライセンス） | 着地済み（`version-info-menu`） |
| 説明書（`readme.txt`・`readme.md`） | `readme-viewer` が作り替えている最中 |

## Current State
どちらも `crates/areka-reactor/src/reactor_thread/window/text.rs`。長さの単位は、拡大率 100% の画素。

- 余白は `PADDING`＝12 の直書き。タブの中身の外側・行の間・ボタンと文の間のすべてに使う。
- 窓の大きさは 720×640 の固定。
- タブは `TabView`。項目の高さの標準は 32 で、公式の密度の辞書（`Compact.xaml`）に `TabView` の鍵は無い。
- 「コピー」のボタンが、文章の上に 1 行を取る。
- `readme-viewer` の枝では、次の物が足されている。
  - 窓の下の端の表示（拡大率の選択欄を含む）
  - 見出し・箇条書き・表・画像の並び
  - 本文の文字は 14、見出しは 28〜16 で、拡大率を掛ける
- `readme-viewer` のタスクは 2 つ目の大タスク（文章の窓）まで済み、残りは Markdown の読み取りとつなぎ込み。今から余白の要件を足すと、済んだ所のやり直しになる。

## Desired Outcome
- タブ・ボタン・下の端の表示など、操作する所が設定の窓と同じ寸法で詰まる。
- 同じ大きさの窓で、文章が今より多く見える。
- 文章そのものの読みやすさは落ちない。
- 今できる操作（タブの切り替え・文字の選択・コピー・拡大率・リンク・Esc で閉じる）は 1 つも減らない。

## Approach
**提案（未決・要件の討議で決める）**: `reactor-compact-settings` の寸法の表を使い、操作する所だけを詰める。

1. `text.rs` の余白の直書きを、共通の寸法の表に替える。
2. 下の端の表示とボタンの行を、設定の窓の 1 行と同じ高さにする。
3. 文章の行の間・段落の間・見出しの大きさは変えない。

採らなかった案:
- **`readme-viewer` の要件に足す**: 実装の途中で、文章の窓のタスクは済んでいる。土台（寸法の表）もまだ無い。
- **`reactor-compact-settings` に含める**: `text.rs` の着地を待つことになり、設定の窓を詰めるのが遅れる。
- **文章の行の間も詰める**: 長い説明書やライセンスが読みにくくなる。

## Scope
- **In**: タブの中身の外側の余白・ボタンの行・下の端の表示・タブの見出しの高さ・窓の大きさ。バージョン情報と説明書の両方。
- **Out**: Markdown の描き方・本文と見出しの文字の大きさ・拡大率の段・設定の窓・メニュー。

## 要件の段で決めること
**レイアウト（決め・開発者の承認済み）**: 正本は `reactor-compact-settings` の `layout.md`（文章の窓は 6 節、下の問いの答えは 11 節）、絵は `layout-mock.html`。下に書いた「案」と違う所は `layout.md` に従う。

1. **タブの見出しの高さ**: 標準の 32 のままか、もっと詰めるか。案は 32 のまま。公式の小さい版に鍵が無く、設定の窓の 1 行とも同じ高さになる。
2. **「コピー」のボタンの置き場所**: 文章の上のままか、下の端の表示へ移すか。案は、`readme-viewer` の着地した形を見て決める。
3. **窓の大きさ**: 案は今のまま。詰めた分は、文章を多く見せるのに使う。

## Boundary Candidates
- 文章の窓の枠（タブ・ボタン・下の端）＝この spec。
- 文章の中身の描き方＝`readme-viewer`。
- 寸法の表・行の部品・密度の辞書＝`reactor-compact-settings`。足りない寸法があれば、表に足すところまではこの spec でしてよい。

## Out of Boundary
- 説明書の読み込み・リンクを開く処理・画像の読み込み。

## Upstream / Downstream
- **Upstream**: `readme-viewer`・`reactor-compact-settings`（どちらも着地してから始める）。✅ `version-info-menu`。
- **Downstream**: `backlog-viewer`（長い文章を並べる窓の先例になる）。

## Existing Spec Touchpoints
- **Extends**: 完了 `version-info-menu`、`readme-viewer`（着地の後）
- **Adjacent**: `popup-menu-redesign`

## Constraints
- `readme-viewer` の着地の後に Current State を読み直す。上の記述は、2026-12-22 の途中の枝を読んだもの。
- 寸法は `text.rs` に直書きしない。
- 押せる所の高さは 24 を下回らない。Windows の「テキストのサイズ」を大きくしても、文字が切れない。
- 部品の数の上限など、`readme-viewer` の設計が決めた制約を変えない。
- 新しい依存は足さない。

## 起票の見積もり（main `bd05caa76`）
4〜7 タスク（S）。要件定義は Opus で足りる。

## 申し送り（readme-viewer より）

Current State の「作り替えている最中」は終わり、`readme-viewer` は着地した。変わった事実:

- 窓の中身は、題の帯ごと `window/mod.rs` の `whole_window` で包む。外すと、題の帯や空いた所を押した後に Esc が届かない（設定の窓も同じ）。
- 本文は、題を鍵にした `ScrollViewer`（`text.rs` の `scroller`）。開いたときと中身が替わったときに本文へ焦点を頼み、↓ や Page Down がすぐ効く。タブの見出しで切り替えたときは頼まない。焦点を頼むことを固定する単体テストは無いので、作り替えたら実機で見る。
- 下の端の行は `text.rs` の `footer`（ファイルの名前と文字コード・拡大率の選択欄）。塊の並びは `blocks.rs` で、字の大きさは `zoomed(size, zoom)` を通す。引用の線・記号と文の間・塊の上下・コードの内側の余白の 4 つは `blocks.rs` に在る。
- 部品の数は、塊 1 つにつき最大 9（`one_block_never_takes_more_than_nine_parts`）。塊と押せるリンクは合わせて 1,000 個まで。タブや塊に部品を足すと、上限いっぱいの説明書で窓の応えない時間（今は最長 1.35 秒）が延びる。
- 論点: 余白の数を寸法の表へ移すとき、`blocks.rs` の 4 つも移すか。
- 参照先: `.kiro/specs/completed/readme-viewer/design.md`（TextWindow・BlockView）と `research.md` 15 章。

## 申し送り（reactor-compact-settings より）

`reactor-compact-settings` は着地した。変わった事実:

- 寸法の表は `crates/areka-reactor/src/reactor_thread/metrics.rs`。小さい部品の寸法（`COMPACT_SIZES`）はアプリの資源へ足すので、文章の窓の選択欄・タブ・ボタンにもすでに効いている。
- 行・見出し・注の部品は `window/rows.rs`。
- `text.rs` の `scroller` は、設定の窓も使う共用の部品になった（`pub(super) fn scroller(key, content)`）。鍵が替わると作り直し、先頭から見せる。文章の窓は題、設定の窓はページの番号を鍵に渡す。引数や包み方を変えるときは、設定の窓でページを替えた後の位置と焦点も見る。
- 開いた窓を作業域に収める計算（`fit_to_work_area`）と、最小の大きさの計算（`minimum_size`）も `metrics.rs` に在る。

**件 1（設定の窓・区分 B）**: 開いた後に拡大率の違う画面へ移すと、窓の最小の大きさが、開いた画面の画素のまま残る。
- 200% の画面で開いて 100% へ移すと、970×485 画素より小さくできない（100% で開いたときの約 2 倍）。200% から 150% へ移すと、約 643×321 に広がり、それより小さくできない。
- 上流は同じ値の最小を当て直さない。直すなら、`WM_GETMINMAXINFO` を自分で受ける形になる見込み。
- 拡大率を替えた実機の確かめを何度も要するため、`reactor-compact-settings` では直していない。
- 論点: 文章の窓にも最小の大きさを渡すか。渡すなら、同じ直しを 2 つの窓に当てる。

実機の確かめの注意: UI オートメーションの `SetScrollPercent` は、焦点が最初の欄へ移って位置も戻る。スクロールはマウスのホイールで行う。

参照先: `.kiro/specs/completed/reactor-compact-settings/design.md`・`tasks.md` の Implementation Notes・`real-machine-check.md`。

## 2026-12-25 棚卸62の再測定（main 126e0f177）

- 前提の変化: 先に要る `readme-viewer`・`reactor-compact-settings` はどちらも着地した。余白・下の端の行・最小の大きさは `completed/reactor-compact-settings/layout.md` の 6 節と 11 節で決まっている＝`text.rs` の `PADDING` を寸法の表の名前に替え、ボタンを下の端の行へ移し、行を 32 にし、最小 480×320 を足す。`blocks.rs` の 4 つの数は移さない。
- 触るファイル: `crates/areka-reactor/src/reactor_thread/window/text.rs`（514）・`text_tests.rs`（291）・`metrics.rs`（210）・`metrics_tests.rs`。`Cargo.lock`・`reactor_thread/mod.rs`・`app.rs`・本体のファイルは触らない。マニュアルの文（`book/src/usage-menu.md` のバージョン情報の窓）は、ボタンの場所を書いていないので直さずに済む見込み。
- 件 1 を一緒に直すとき: `window/settings.rs`（911）・`bindings.rs`・`crates/tool-bindings/src/areka-reactor.txt` が加わる。窓の知らせを受ける部品は `window/` の新しいファイルに置き、`reactor_thread/mod.rs` を触らない。
- `api.rs` の 281 行目の説明「文章の上に出す写すボタン。」が、ボタンを移すと合わなくなる。`api.rs` は `msix-app-identity` も触る。同じウェーブに置くときは、この 1 行を後に着地する側が直す。別のウェーブならこの spec が直す。
- 規模: 4〜7 タスク。件 1 を入れると 7〜10。
- 先に要るもの: 無し。
- 並べられる相手: `crate-tangle-*` の 5 本のどれとも、触るソースファイルが重ならない。`tasktray-ghost-icon` とも重ならない。並べられないのは `reactor-window-reopen-growth`（`text.rs`）。
- 優先度の区分: A（件 1 は B）。要件定義のモデル: Opus。
- 古くなった記述: Current State の「作り替えている最中」と、Approach の「未決」。決まった中身は `layout.md` に在る。
