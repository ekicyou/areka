# Brief: balloon-image-layer

> 起票: 2026-12-23（`balloon-inline-image` の要件の討議・議題 1 と 5 から切り出した。開発者が承認）。
> 台帳への登記は次の棚卸で行う。版の段と区分は棚卸で決める（切り出し元は「いつか」・区分 C）。

## Problem

- ゴーストの作者が、`\_b[ファイルパス,x,y]` で、バルーンの決まった座標に画像を置けない。areka は知らないタグとして読み捨てるので、文字の下に敷く背景の絵も、文字の上に重ねる絵も出ない。
- 画像の指し方のうち、exe/dll のリソース（アイコン）を使えない。

## Current State

- **正典（ukadoc・2026-12-23 に MCP で引いた）**:
  - `\_b[ファイルパス,x,y]`: 「画像をバルーンのXY座標に貼り付ける。画像は文字の下に表示される。」「左上ピクセルの色が透過色となる。」（Materia / SSP / CROW / Ninix）
  - `\_b[ファイルパス,x,y,opaque]`・`\_b[ファイルパス,x,y,オプション,オプション...]`（SSP）
  - 座標の形だけに効くオプション: `--option=fixed`（スクロールしても動かさない）・`--option=background`（文字の下・既定）・`--option=foreground`（文字の上）。
  - リソースの例は引用符なしの `D:\hogehoge.exe,20`（番号）と `D:\hogehoge.exe,-10`（リソース ID）。カンマで欄が分かれるので、座標の形との見分け方を決める必要がある。
- **areka**: 網羅台帳 `doc/ukadoc-coverage/ledger/sakura-script.toml` の座標の 3 行（2026-12-23 の時点で 4202・4217・4232 行目）は持ち主なし。`crates/areka-emo-text/src/canvas.rs` に、`\_b` の画像のために空けてある住人の型 `ImageSeam` がある。

## Desired Outcome

- 座標の 3 つの形で、画像がバルーンの指定の座標に出る。文字の下と上（`foreground`）、スクロールに付いて動くか動かないか（`fixed`）を選べる。
- exe/dll のリソースを、座標の形と `inline` の両方で画像として使える。
- `\c` と新しいトークで、文字と一緒に消える。`dump_balloon` の絵にも写る。

## Scope

- **In**: 座標の 3 つの形・`fixed`・`background`・`foreground`・exe/dll のリソース・台本の確かめ・台帳の 3 行・決定論のテスト。
- **Out**: `inline` の並び（`balloon-inline-image`）・URL・プラグインのフォルダの探索・動く画像の再生。

## Upstream / Downstream

- **Upstream**: `balloon-inline-image` の実装。画像を読む道・透過・`--clipping`・`--scaling`・base64・大きさの上限・ネットワークのパスの決まりを、そのまま使う。
- **Downstream**: なし。

## Constraints

- 透過は 2026-10-05 の決め（透過情報があれば使い、無ければ左上の色を抜く）に従う。
- 1 ファイル 1,000 行。emo-text に新しいファイルを足すときは「1 本だけの席」を使う。
- 決定論のテストは必達。

## 議題の候補

1. x,y の原点と、`centerx`・`-10` などの特別な書き方が在るか（SSP で測る）。
2. `background` のとき「画像よりもバルーンの透明度を優先して合成表示される」をどう描くか。
3. 引用符なしのリソース（`D:\a.exe,20,10,20`）と座標の見分け方。
4. リソースを読む exe/dll を、ゴーストのフォルダの中だけに限るか。

## 申し送り（`emo-text-color-glyph-reuse` より・2026-12-25）

- `actor_present.rs` は 987 行で、1,000 行の上限に近い。増やす行数の見込みと置き場を見直す。
- 参照: `.kiro/specs/completed/emo-text-color-glyph-reuse/design.md` の「Revalidation Triggers」。

## 申し送り（`script-impact-tiers` より）

- `script-impact-tiers` が先に着地していたら、増えた命令 `Instruction::PlacedImage` を `impact_of`（`crates/areka-runtime/src/impact_table.rs`）に足す（鍵 `_b`）。足さないとコンパイルが止まる。
- 出どころ: `completed/script-impact-tiers/design.md`「設計済みの spec との着地の順」。

## 申し送り（text-typesetting より）

- `text-typesetting` が先に着地し、`arrange_lines` は `crates/areka-emo-text/src/actor_arrange.rs` に移った。本 spec の `design.md`「ほかの設計との合わせ方」の表の「先に着地していたら」の側になる。
- `actor_present.rs` は 932 行である。
