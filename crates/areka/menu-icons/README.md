# メニューのアイコンの原本と作り方

20 個の図柄は、開発者が見本を見て選んだ（2026-12-23）。

## 作り方

- モデル: fal の Recraft V4（`fal-ai/recraft/v4/text-to-vector`・1 枚 $0.08）。引数はどれも `image_size: landscape_4_3`・`colors: [黒]`・`background_color: 白`。
- 利用条件: <https://fal.ai/legal/terms-of-service>・<https://www.recraft.ai/legal/developer-terms>（2026-12-22 に確かめた）。fal との契約の範囲で問題ないと開発者が判断した（2026-12-23）。配布物に表示は載せない。
- `check.svg`・`bell.svg`・`start-menu.svg` を除く `*.svg` は生成したままの絵で、手を加えていない。
- ほかのモデルに替えるときは、使う前にそのモデルの利用条件を開発者に示して了承を得る。

| 原本 | 生成した日 | request の番号 | 指示の文 |
|---|---|---|---|
| `a1.svg` | 2026-12-22 | `01a29db0-b5e3-74b3-8a66-cf4ec5e9fa46` | Icon set sheet, 8 separate small UI menu icons in a clean 4x2 grid with generous spacing, monochrome black on pure white. Style: thin uniform outline, 1.5px-equivalent stroke, rounded line caps and corners, no fill, very simple geometry readable at 16x16 pixels, like modern desktop operating system icons. Icons in order: 1 cute ghost, 2 two overlapping ghosts, 3 t-shirt, 4 speech balloon, 5 circular refresh arrows, 6 box with down arrow, 7 folder, 8 gear. No text, no labels, no frames, no shading. |
| `d1.svg` | 2026-12-23 | `01a29f0a-13e9-7b01-85ad-ed2c4a406f34` | Icon set sheet, 6 separate small UI menu icons in a clean 3x2 grid with generous spacing, monochrome black on pure white. Style: thin uniform outline, 1.5px-equivalent stroke, rounded line caps and corners, no fill, very simple geometry readable at 16x16 pixels, like modern desktop operating system icons. Icons in order: 1 two horizontal arrows pointing in opposite directions (swap), 2 map location pin with a small counterclockwise return arrow, 3 t-shirt with a small counterclockwise return arrow at its lower right, 4 speech balloon with a small counterclockwise return arrow inside, 5 letter i inside a circle (information), 6 open book. No text, no labels, no frames, no shading. |
| `e1.svg` | 2026-12-23 | `01a29f0a-1468-7b71-ab24-22632e84292d` | Icon set sheet, 6 separate small UI menu icons in a clean 3x2 grid with generous spacing, monochrome black on pure white. Style: thin uniform outline, 1.5px-equivalent stroke, rounded line caps and corners, no fill, very simple geometry readable at 16x16 pixels, like modern desktop operating system icons. Icons in order: 1 folder with a plus sign inside, 2 folder with an up arrow inside, 3 folder with a minus sign inside, 4 price tag with one small hole, 5 open door with an arrow pointing out to the right (exit), 6 power button symbol. No text, no labels, no frames, no shading. |
| `f2.svg` | 2026-12-23 | `01a29f0b-0996-7291-8c31-e7b5fbdec3f9` | Icon set sheet, 6 separate small UI menu icons in a clean 3x2 grid with generous spacing, monochrome black on pure white. Style: uniform medium outline, 1.5px-equivalent stroke, rounded line caps and corners, no fill, very simple geometry readable at 16x16 pixels, like modern desktop operating system icons. Icons in order: 1 exit symbol: door frame on the left with an arrow going out of it, arrowhead at the far right, 2 speech balloon with a large undo arrow at the bottom right corner, 3 t-shirt with a large undo arrow at the bottom right corner, 4 map pin with a large undo arrow at the bottom right corner, 5 letter i inside a circle (information), 6 swap symbol, two horizontal arrows in opposite directions. No text, no labels, no frames, no shading. |

## 絵の割り当て

番号は、原本の絵を左上から右下へ数えた順（0 から）。

| 項目・見出し | 原本 | 番号 |
|---|---|---|
| ゴースト | `a1.svg` | 0 |
| 他のゴーストを呼ぶ | `a1.svg` | 1 |
| 交代モード | `d1.svg` | 0 |
| シェル | `a1.svg` | 2 |
| バルーン | `a1.svg` | 3 |
| 位置を戻す | `f2.svg` | 3 |
| シェル位置初期化 | `f2.svg` | 2 |
| バルーン位置初期化 | `f2.svg` | 1 |
| ネットワーク更新 | `a1.svg` | 4 |
| インストール… | `a1.svg` | 5 |
| 置き場 | `a1.svg` | 6 |
| 置き場を追加… | `e1.svg` | 0 |
| 置き場を先頭へ | `e1.svg` | 1 |
| 置き場を外す | `e1.svg` | 2 |
| 通知を受け取る | `bell.svg` | 0 |
| スタートメニューに登録 | `start-menu.svg` | 0 |
| 設定… | `a1.svg` | 7 |
| 情報 | `d1.svg` | 4 |
| 説明書 | `d1.svg` | 5 |
| バージョン情報 | `e1.svg` | 3 |
| 終了 | `f2.svg` | 0 |
| すべて終了 | `e1.svg` | 5 |

## チェックの付いた固定の項目に出す ✓

`check.svg` は手で描いた（生成していない・2026-12-23）。点 (2.5, 8.6)・(6.3, 12.3)・(13.5, 4.2) を結ぶ太さ 1.1 の線（端と角は丸い）の輪郭で、そのまま図形の文字列に使える。

## 「通知を受け取る」のベル

`bell.svg` は手で描いた（生成していない）。つまみ付きのベルの輪郭（太さ 1.0）と下の舌の 3 つの輪郭からなり、偶奇の規則でそのまま図形の文字列に使える（`convert.py` は通さない）。

## 「スタートメニューに登録」の四角と「＋」

`start-menu.svg` は手で描いた（生成していない）。角の丸い四角の輪郭 3 つ（左上・右上・左下）と右下の「＋」からなり、偶奇の規則でそのまま図形の文字列に使える（`convert.py` は通さない）。

## 1 色の図形への直し方

`convert.py` が、1 枚の絵から 1 個ずつを切り出し、長い方の辺を 15 にして 16×16 の中央に置き、全部の輪郭を 1 つの図形につなぐ。

- 原本は、黒の上に白、その上に黒と塗り重ねて抜きを表す。つないだ図形を偶奇の規則（`evenodd`・XAML の `F0`）で塗ると、重なりの数で塗りと抜きが決まり、同じ絵になる。
- 128×128 に描いて元の重ね塗りと比べた。割り当てた 20 個は、差のある画素（明るさの差 64 以上）が 1 個あたり最大 5 画素だった。
- 線の太さは 16×16 の中で約 0.9〜1.2。

## 画風の決まり（後から絵を足すとき）

- 16×16 の範囲に収め、長い方の辺を 15 にする。線の太さは 0.9〜1.2、線の端と角は丸める。
- 1 色の塗りだけで表す。色は決めず、メニューの文字の色に従わせる。
- 指示の文は、上の表の「Style:」の段をそのまま使う。
