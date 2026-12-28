# Brief: reactor-window-reopen-growth

> 起票: 2026-12-23 `readme-viewer` の完了時の棚卸で `/kiro-discovery`。区分 B・版に縛らない（メモリリークの調べ）。

## Problem
WinUI3 で描く文章の窓（説明書・バージョン情報）を開いて閉じるたびに、areka のプロセスのメモリが約 1 MB 増えて戻らない。areka は何日も動かし続けるので、窓を開くほど積もる。

## Current State
- `readme-viewer` の実機の測り（2026-12-23・release・プロセスの private・MB）。開いて閉じるのをくり返した。

| 条件 | 回数 | 開く前 | 1 回目の後 | 最後 |
|---|---|---|---|---|
| 窓を開かずに同じ時間待つ | 14（待つだけ） | 253 | 253 | 280 |
| Markdown の説明書 | 110 | 253 | 286 | 432 |
| `readme-viewer` の前のビルド・字のままの説明書 | 110 | 257 | 270 | 396 |
| 字のままの説明書 | 14 | 254 | 281 | 297 |
| 画像を抜いた Markdown の説明書 | 14 | 257 | 284 | 332 |

- 21 回目から 110 回目までの傾きは、1 回あたり 0.9 MB（`readme-viewer` の前のビルドは 1.2 MB）。約 2 MB ずつ増え、20 回ほどごとに 10〜20 MB 戻る。
- `readme-viewer` の前から在り、Markdown の塊や画像が元ではない。areka の窓の土台（`crates/areka-reactor/src/reactor_thread/`）・`windows-reactor`・WinUI のどれが持っているかは分けていない。
- どの条件にも、26〜28 MB 増える段が 1 回ずつ在る。窓を開かない条件にも在るので、別の増え方と見ている。
- 測っていない物: 設定の窓とメニューで同じ増え方をするか。
- 窓を閉じた後も、最後に見せた記述（画像のバイト列を含めて最大 64 MiB × 3 タブ）が `crates/areka-reactor/src/reactor_thread/app.rs` の `texts` に残る。次の説明書で入れ替わるので積もらない。閉じたときに外すと、閉じている途中に届いた「窓を出す」頼みを `windows-reactor` 0.101.0 が捨てる（`native/app/application.rs` の `render()`）ため、`readme-viewer` では外さなかった。

## Desired Outcome
- 1 回ごとの増えを持っている部品が分かる。
- 解放か使い回しの仕組みが areka の側に無いのなら、足して増えを止める。上流か WinUI の側なら、最小の再現と、areka でできる手当て（窓を使い回すなど）の可否を示す。
- 閉じた窓の記述を、窓を出す頼みを失わずに手放せるかが分かる。

## Approach
**提案（未決・要件の討議で決める）**: 部品を順に外して切り分ける。

1. 10 分くらいで結果の出る仕掛けを先に作る（中身の無い窓 → 文だけ → 今の文章の窓）。
2. `windows-reactor` だけの小さいプログラムで同じ増え方をするかを見て、areka の側かを分ける。
3. 増えの持ち主を、経路つきのヒープの記録で確かめてから直す。

採らなかった案:
- **`readme-viewer` で直す**: 前から在る増えで、持ち主を分けるのに実機の測りを何度も重ねる。
- **`emo-text-color-glyph-reuse` に足す**: 触るクレートも、増えを持つ部品も違う。

## Scope
- **In**: 文章の窓の開閉ごとの増えの切り分けと直し・設定の窓とメニューで同じ増えが在るかの測り・閉じた窓の記述の手放し方。
- **Out**: 待機中の増え・トークごとの増え（`emo-text-color-glyph-reuse`）・Windows App Runtime そのものの直し・見た目の変更。

## Boundary Candidates
- 測る仕掛け（小さいプログラムと数え方）
- 窓の寿命（`areka-reactor` の `app.rs`・`window/`）

## Out of Boundary
- 説明書の読み取り・Markdown の描き方（完了 `readme-viewer`）。

## Upstream / Downstream
- **Upstream**: 完了 `readme-viewer`・`reactor-foundation`。
- **Downstream**: WinUI3 の窓を足す spec（`backlog-viewer`・`balloon-communicatebox` など）。

## Existing Spec Touchpoints
- **Extends**: 完了 `reactor-foundation` の窓の土台。
- **Adjacent**: `popup-menu-redesign`・`reactor-compact-settings`・`reactor-compact-text`（`areka-reactor` の同じファイルを触る＝同じウェーブに置かない）。

## Constraints
- メモリの調べなので、原則として `/release` の直前のウェーブに 1 本だけ置く。着手の席は次の棚卸で決める。
- 外部クレートはフォークも `[patch]` もしない。窓は上流の口（`ApplicationView::window`）で作る。
- 上限まで伸びて使い回される控えは、リークとして扱わない。

## 根拠
- `.kiro/specs/completed/readme-viewer/research.md` 15 章の 6 節（測りの表とやり方）。

## 起票の見積もり
5〜9 タスク（S〜M）。直しが上流の側と分かれば、切り分けの記録で終わる。

## `reactor-compact-text` からの申し送り（2026-12-25）

- 上の「触るファイル」の行数は古い。今は `window/text.rs` が 567、`window/settings.rs` が 859 で、`window/bounds.rs` が加わった。
- 設定の窓と文章の窓は、開いたときに窓の処理（ウィンドウプロシージャ）を `bounds.rs` の処理へ差し替え、小さくできる限りを窓ごとに控える。控えは `WM_NCDESTROY` で消す。
- 控えを消すたびに、記録へ `reactor_window_minimum_released` が 1 行出る。閉じた窓の数と合うかで、消し忘れが無いことを見られる。
- `Message::Opened` は、小さくできる限り（`minimum`）も運ぶ。

## `reactor-list-wait-cursor` からの申し送り

- 選択欄 3 つは、`window/mod.rs` の `arrow_list` が返す `Border` の中に入った。`Border` は、マウスが入ったときの処理を 1 つ持つ。窓を開くたびに、説明書の窓では 1 組、設定の窓では 2 組の `Border` と処理が増える。
- 今の行数は、`window/mod.rs` が 74、`window/text.rs` が 567、`window/settings.rs` が 859。
- 閉じた窓でこの `Border` と処理が解放されるかは、測っていない。増え方の切り分けで見る論点になる。

## 2026-12-28 棚卸67の再測定（main 13ced3d8c）

- 前提の変化: `menu-thumbnail-preview` の着地で、右クリックメニューは開くたびに、行ごとの受け手（指した・離れたの知らせ）を登録するようになった。受け手は `reactor_thread/pointed.rs` の `Registrations` が持ち、メニューを落とすと取り消す作り。サムネイルの窓も開く。メニューの増えを測るときは、サムネイルが出る場合と出ない場合を分ける。
- 文章の窓と設定の窓のファイルは変わっていない。上の表の数は小さい寸法の辞書を足す前のもので、増えが直ったかも、設定の窓の開閉も測っていない。着手のときに、今の `main` で開く前と 10 分の走りを採り直す。
- 窓の記述を `app.rs` の `texts` に持ち続ける形は同じ。小さくできる限りの控えは `WM_NCDESTROY` で消すので、積もる形ではない。
- 触るファイル（直しが areka の側のとき）: `crates/areka-reactor/src/reactor_thread/app.rs`（273）・`window/text.rs`（567）・`window/settings.rs`（859）・`window/bounds.rs`（224）・`window/mod.rs`（74）と隣の試験。メニューの増えまで直すなら `reactor_thread/menu.rs`（749）・`pointed.rs`（336）も。
- 切り分けの小さいプログラムは `crates/areka-reactor/examples/`（新しいフォルダ）に置く。`crates/pilot/Cargo.toml` に `windows-reactor` や `areka-reactor` を足すと、依存を見る試験（`crates/areka-reactor/src/lib_tests.rs`）が赤になる。`crates/pilot/` を使うなら、`examples/` の下に自分の `Cargo.toml` と `Cargo.lock` を持つプログラムとして置く。
- 根の `Cargo.lock` は触らない見込み。`composite-shell` との重なりは 0。
- 先に要るもの: なし。席は `/release` の直前のウェーブ。
- 並べられる相手: `msix-notification-listener` と `msix-store-release`（重なり 0）。
- 同じウェーブに置かない相手: `areka-reactor` の `window/` か `app.rs` を触る spec。`shell-tooltip` は `reactor_thread/{mod,menu}.rs` と `bindings.rs` を触るので、並べない方がよい。
- 規模: 5〜9 タスク。上流の側と分かれば記録で終わる。優先度の区分: B。要件定義のモデル: Opus。クラウドは不可（実機でメモリを測る）。分割はしない。

## C53 の進め方（2026-12-28 開発者の指示）

- 要件・設計・タスク分解は、`composite-shell` の着地を待たずに進める。
- **実装は、`composite-shell` が `main` に着地してから始める**。`origin/main` に `.kiro/specs/completed/composite-shell/` が在れば着地している。無ければ、タスク分解の承認の後で止まって待つ。
- 着地の後、`main` を取り込んでから `/kiro-impl` に入る。着地した中身が設計と違えば、`design.md` と `tasks.md` を先に直す。
- `shell-tooltip` が同じウェーブで `reactor_thread/{mod,menu}.rs` と `bindings.rs` を触る。この spec はこの 3 つと `pointed.rs` に触らない。メニューの増えは測って記録し、直すなら `shell-tooltip` の着地の後にする。上の「並べない方がよい」は、この約束で解く。
- 要件と設計に要る調べ（今の `main` での採り直しと切り分け）は、着地の前に行ってよい。製品のコードの直しは着地の後。
