# 確かめの記録

## 測る検体のシェル（`shells/`）

5 つのシェルは `shells/generate.py` が作る（`python generate.py`。Pillow が要る）。絵と `surfaces.txt` は手で直さず、生成の台本を直して作り直す。

| シェル | 中身 | 場面 |
|---|---|---|
| `still` | 動きの無い物。ほかの 4 つと比べる元 | 比べる元 |
| `breath` | サーフェス自身の呼吸が 1 つ（`scaling-y`・4 秒） | W1 |
| `parts` | `breath` に、element の上下の揺れ（`translate-y` ±4 px）と、まとまりの傾き（`rotate` ±3 度）を足した物 | W2 |
| `dither` | `breath` の肩掛けの element を `blend-dither` にした物。呼吸で描き直しが続く | W3 |
| `wide` | `breath` に、4 辺へ 274 px（外形の長い辺 547 px の半分）まで届く `translate` を足した物 | W4 |

### 揃えた条件

- 絵は 3 枚（`body.png`・`arm.png`・`ribbon.png`）で、どれも 382×547（道具が既定で出す emo2 の立ち絵と同じ大きさ）。5 つで同じバイト列。
- 面の作りも同じ。サーフェス 0 は体の element と半透明（透過度 50%）の肩掛けの element を持ち、着せ替え `animation10` がサーフェス 10 のリボンを出す。5 つとも `--binds 10` で同じ絵になる。
- 5 つの `descript.txt` に `sakura.bindgroup10.default,1` が在るので、本番の areka ではリボンが初めから出る。

### 揃えられない条件

- `dither` の肩掛けは描き方が違う（それを測るため）。肩掛けは、点が散るように 5 つとも半透明にした。
- `wide` の `遠出` は `delay,3600s` を持ち、始まるのは 1 時間後。測る 7 分の間の動きは `breath` と同じで、違いは余白の広さだけになる。1 時間を超えて出し続ける測りには使えない。
- `overflow-probe` は `keyframe` を読んでも動かさない。`loop:` の正弦（周期 4 秒）と `keyframe` の値は幅と周期を合わせたが、点の間の形は一致しない。余白も `margin:` で手で渡す。
- `parts` には、左 15・上 10・右 15・下 10 px の余白が要る。リボンの絵（382×547）が真ん中を中心に ±3 度傾くと、絵の四隅が外形から左右へ 14.1 px、上下へ 9.6 px 出るため（小数は切り上げ。絵の透明な所も数える）。element の揺れ（±4 px）は下へ 4 px までで、この中に収まる。呼吸は縮む向きだけなので広げない。余白の分だけ、`parts` の窓は `breath` より大きい。

### 道具で同じ動きを出すコマンド

リポジトリの根で走らせる。`<名前>` はシェルの名前、`<台本>` は下の表の文字列。

```text
cargo run --release -p areka-runtime --example overflow-probe -- --shell .kiro/specs/element-keyframe-motion/verification/shells/<名前> --binds 10 --script "<台本>"
```

| シェル | 台本（`wait` は測る長さに替える） |
|---|---|
| `still` | `wait:420000` |
| `breath` | `loop:surface;wait:420000` |
| `parts` | `margin:15,10,15,10;loop:surface,element1,animation10;wait:420000` |
| `dither` | `loop:surface;wait:420000` |
| `wide` | `margin:274,274,274,274;loop:surface;wait:420000` |

### 窓を出さない読み取りの確かめ

無い番号を `--surface 99999` で指すと、道具はシェルを読み込んだ後、窓を作る前に終了コード 1 で終わる。`keyframe` の行の書き間違いは `WARN areka_emo_present::shell_target` の行になる。
