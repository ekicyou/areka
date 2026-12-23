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
