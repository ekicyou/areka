# `.webp` の名前のバルーンの検体

spec `balloon-webp-names` の試験用のバルーン。第三者の著作物は 0 件。descript は置かない。

## 絵の出どころ

全部、読み込みの側の検体 `crates/areka-emo-atlas/src/testdata/animated/`（作り手 `crates/areka-emo-atlas/examples/gen_animated_samples.rs`・単色の矩形だけ）のバイト列をそのまま写した。画素・コマ・待ち時間はあちらの `README.md` が正本。

| ファイル | 写し元 | 中身 | 役 |
|---|---|---|---|
| `balloons0.webp` | `still_alpha.webp` | 動かない WebP・可逆・α 付き・8×8 | 面 0 が `.webp` の名前だけでも面になる。焼いた絵が同じ画素の `balloons2.png` と同じ |
| `balloons1.webp` | `alpha.webp` | 動く WebP・3 コマ・待ち時間 100・0・70 ms・合計 3 回 | `.webp` の名前の動く面が動く |
| `balloons2.png` | `still_alpha.png` | PNG・`still_alpha.webp` と同じ画素 | 同じ面に `.png` と `.webp` が両方在れば `.png` を採る |
| `BALLOONS2.WEBP` | `still_rgb.webp` | 動かない WebP・α の印なし | 大文字の `.WEBP` でも `balloons2.png` に負ける（採られない） |
| `balloons3.webp` | `still_alpha.png` | PNG | 名前が `.webp` でも中身の署名で PNG として読む |
