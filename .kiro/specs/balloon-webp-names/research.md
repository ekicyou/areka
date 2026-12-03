# ギャップ分析: balloon-webp-names

- 日付: 2026-12-03（基準 `582255eb`＝main `85f5cd9c` の上の spec 初期化）
- 入力: `requirements.md`（要件 1〜7・未決 1〜7）、`brief.md`（末尾「2026-12-03 棚卸㊼の再測定」）、steering（`tech.md`・`structure.md`・`roadmap.md` の C31 の約束）
- やり方: コードを Grep/Read で読み、リポジトリが持つ全ファイル（`git ls-files` の 7,459 件と `.nar` 11 本の中身）を**先頭のバイトで**見分けた。外の資料は `image` 0.25.10・`image-webp` 0.2.5 の手元のソース（cargo の registry）だけを読んだ。

## 1. 分析の要約

- 名前の判定は `crates/areka-emo-present/src/balloon.rs` の `face_digits_of`（拡張子は定数 `FRAME_SUFFIX = ".png"` 1 つ）に 1 本化されていて、呼び手は 3 つ（バルーンの面 `select_faces`、印の `select_marker_names`、シェルの面 `select_surface_images`）。ほかに `balloon_marker.rs` に `format!("{}.png", …)` の手書きが 2 か所ある（番号の無い行の中の印）。拡張子の並びを呼び手から渡す形に変えれば、要件 1・2・3 は既存の形の延長で済む。
- 同じ面に `.png` と `.webp` があるときの勝ち負けは、今の「ファイル名の辞書順で最小」では決まらない（`BALLOONS0.WEBP` は大文字なので `balloons0.png` より辞書順で前）。選びの鍵へ**拡張子の順位**を足す必要がある（要件 2.2 の例がちょうど今の規則で外れる）。
- 動かない WebP は、本番の読み手 `WicDecoderArm::decode`／`decode_unmultiplied`（`decode/wic_arm.rs`）が全部 WIC へ渡している。署名が WebP なら `image_arm` の新しい 1 枚読みへ振り分ければ、バルーン・印・シェル・当たり判定の絵・採寸の読みのどれにも一度に効く（要件 4.2）。ただし振り分けの場所は `wic_arm.rs` で、ロードマップの C31 の「触るファイル」の列（`decode.rs`・`image_arm.rs`・`sniff.rs`）には無い。C31 の他の 5 本は `wic_arm.rs` に触らないので並走の衝突は 0。後の版の `windows-rs-migration` とは同じファイルに 2 行ほど重なる。
- 今のリポジトリ（`.nar` の中身を含む）に、**名前が `.png` で中身が動かない WebP の絵は 0 枚**、透明度の旗を持たない動かない WebP も 0 枚。読み手を替えても既存の検体の見え方が変わる絵は 0 枚（下の 3 節）。
- 未決 6 の前提に食い違いがある: 要件は「クリック待ち（`clickwait*`）も今の areka が絵を読んでいる印の族」と書くが、`CLICKWAIT_FAMILY` は表と決定論のテストだけで、絵を読む呼び手は 0（台帳の `clickwaitmarker.filename` も `absent`）。読んでいるのは矢印（バルーンのフォルダとシェルのフォルダの 2 か所）と行の中の印だけ。

## 2. 今の姿（要件ごとの資産の地図）

| 要件 | 今ある資産 | 差（Missing／Unknown／Constraint） |
|---|---|---|
| 1.1〜1.4 `.webp` の名前の面 | `face_digits_of`（`balloon.rs` 239 行・3 段の判定）→ `face_id_of` → `select_faces`。面の設定は `ResolvedFace::override_file_name`＝`{prefix}{id}s.txt`（拡張子に依らない） | **Missing**: 拡張子が `.png` だけ。`.webp` を足せば 1.1〜1.4 は同じ判定で満たす |
| 1.5 面 0 必在 | `resolve_balloon_faces_with` の `NoFace0` は `select_faces` の答えを見るだけ | 差なし（判定が `.webp` を拾えば自動で満たす） |
| 1.6 `.webp` の名前の動く面 | 動く絵の見分けは中身の署名（`sniff.rs`）。名前は見ない。検体 `animated-playback/balloon/balloons1.png` は中身が動く WebP で、本物の読み手から合成まで通るテスト（`areka-runtime/src/film_playback_e2e_tests.rs`）がある | **Missing**: `.webp` の名前の検体とテストだけ |
| 1.7 他の拡張子を採らない | 今は `.png` 以外 0 | 差なし（並びを 2 つで止めれば満たす） |
| 1.8 署名で見分ける | `sniff::format_of`・`image_arm::open` とも署名。`probe_pna` は `with_extension("pna")`（`balloons0.webp` なら `balloons0.pna` を見るだけ・表示に使わない） | 差なし |
| 2.1〜2.4 勝ち負け | `select_faces` の `BTreeMap<(面 ID, 連鎖の位置), 名前>` と `name < adopted`（辞書順最小） | **Missing**: 拡張子の順位を鍵に足す（`(ID, 連鎖の位置, 拡張子の順位)`、同じ順位の中で辞書順最小）。連鎖の位置が拡張子より先（2.3）は鍵の並びで自然に満たす |
| 2.5 決定論のテスト | `balloon_target_tests.rs`（424 行・純核 `select_faces` を名前の列で試す型が既にある） | テストを足すだけ |
| 3.1 判定の一本化 | 3 つの呼び手が `face_digits_of` を共有済み。`balloon_marker.rs` の `select_single_marker_name`（288 行）と `explicit_missing`（326 行）だけが `format!("{}.png")` の手書き | **Missing**: 拡張子を引数にし、手書き 2 か所を同じ規則へ寄せる |
| 3.2 シェルは `.png` のまま | `shell_target.rs` 90 行が `face_digits_of(SURFACE_PREFIX, name)` | **Constraint**: `FRAME_SUFFIX` に足すだけだと `surface0.webp` も拾う。呼び手ごとに並びを渡せば `[".png"]` のまま |
| 3.3〜3.5 印の族 | 矢印: `resolve_marker_pair`（バルーンの面の定義 `balloon_definitions.rs` 113 行と、**シェルのフォルダの箱の矢印** `areka-runtime/src/shell_box_assets.rs` 104 行の 2 か所から呼ばれる）。行の中の印: `resolve_single_marker_listed`。クリック待ち: 表 `CLICKWAIT_FAMILY` とテストだけ（絵を読む呼び手 0）。印の絵は `decoder.decode`（1 枚読み）なので動く WebP は WIC の 1 枚目（3.5） | **Constraint**: 印の並びを `.webp` へ広げると、シェルのフォルダに置いた箱の矢印も `.webp` を拾う（3.2 のシェルの面とは別物）。**Unknown**: 要件の「クリック待ちを読んでいる」の前提は事実と違う |
| 4.1〜4.2 動かない WebP を WIC に頼らない | `WicDecoderArm::decode`／`decode_unmultiplied` が全部 WIC。動く絵の全コマ・1 枚目は既に `image_arm`。呼び手は `animated::still`（焼き）・`balloon_marker::load_marker_image`・`emo-compose/hit_mask.rs`（当たり判定の絵・乗算しない読み）・`areka-placement/measure_first_frame.rs`（採寸） | **Missing**: `image_arm` に「動かない絵を 1 枚読む」関数（`ImageDecoder::read_image` を使う。`image` の `into_frames` は動かない WebP では 0 コマになるので流用できない）と、`wic_arm.rs` の 2 か所の振り分け |
| 4.3 α 付き可逆の一致 | `image_arm::premultiply` は「WIC と全 65,536 通りで一致する式」。乗算しない読みも `to_bgra` が持つ | 可逆なら式の上では一致。テストで固定するだけ |
| 4.4 旗の無い動かない WebP | `normalize.rs` の `AlphaRule`: `has_alpha` を見るのは `On`（`use_self_alpha=1`）と `Full` | 下の 4 節（効くのは実質 `On` だけ） |
| 4.5 壊れた WebP | `animated::still` は `Loaded::Failed` を返す。シェルはその絵だけ落ちる。**バルーンの面は 1 枚でも落ちると `BalloonLoadError::Bake` でバルーン全体が読み込みの失敗**（`balloon.rs` 821 行・PNG でも同じ今の決まり）。印は `warn!` してその番号だけ `None` | **Constraint**: 要件 4.5 の「その絵だけを読めない絵として扱い（他の面は今までどおり読む）」はバルーンの面の今の決まりと合わない |
| 4.6 element定義の `.webp` | パーサーは名前を加工しない。`animated-playback/shell/surfaces.txt` が既に `element3,overlay,alpha.webp`・`element1,overlay,rgb.webp` を名指し、本物の読み手で焼いて動かしている | 差なし（動く `.webp` は通っている）。動かない `.webp` の element をテストで固定するだけ |
| 5.1〜5.4 今の見え方 | 下の 3 節 | 既存の検体で変わる絵は 0 |
| 6.1〜6.6 検体 | 検体を作る道具 `crates/areka-emo-atlas/examples/gen_animated_samples.rs`（`image` の可逆の書き手で WebP を作り、同じ版なら同じバイト列）。`samples_e2e_tests.rs` は「WIC の WebP の読み手が要る `single.webp` はここに入れない」と書いている | **Missing**: `.webp` の名前のバルーンの検体（動かない α 付き・動く）。読み手を替えれば `single.webp` も拡張機能に依らない結合テストへ入れられる。非可逆（`VP8 `）の検体は `image-webp` の書き手が作れない（下の研究の項） |
| 7.1〜7.4 文書 | `dist/README.txt` に「■ 動く絵の上限」節（中に「前の版から変わる所」の段落・370 行）。`doc/COMPAT_ARCHITECTURE.md` §8 の表（124 行〜）と、§8 の下の節「動く絵（APNG・動く WebP）の読み込み」（522 行〜） | 下の 5 節 |

## 3. リポジトリの中の WebP（項目 a・バイトで見分けた結果）

全 7,459 ファイルと `.nar` 11 本の中身を、先頭 12 バイトの `RIFF....WEBP` で見分け、チャンクをたどった（名前は信用していない）。

| ファイル | 種類 | 中身 | 透明度 |
|---|---|---|---|
| `crates/areka-emo-atlas/src/testdata/animated/alpha.webp` | 動く（3 コマ） | `VP8X/ANIM/ANMF` | 旗あり |
| `crates/areka-emo-atlas/src/testdata/animated/rgb.webp` | 動く（2 コマ） | 同上 | 旗なし |
| `crates/areka-emo-atlas/src/testdata/animated/single.webp` | **動かない扱い**（動きの旗は立つが `ANMF` が 1 つ＝`sniff` は動く絵と見ない） | 同上 | 旗あり |
| `crates/areka-emo-atlas/src/testdata/animated/webp_named.png` | 動く（3 コマ） | 同上 | 旗あり |
| `crates/areka-emo-compose/tests/fixtures/animated-playback/balloon/balloons1.png` | 動く（3 コマ） | 同上 | 旗あり |
| `crates/areka-emo-compose/tests/fixtures/animated-playback/shell/alpha.webp`・`rgb.webp` | 動く | 同上 | あり・なし |
| `crates/wintf/tests/assets/seikatu_0_0.webp` | 動かない | `VP8L` 単体 | `VP8L` の α の印あり |
| `vendors/sample_ghost/areka-balloon.nar` の `online0.webp` | 動く（3 コマ） | `VP8X/ANIM/ANMF` | 旗あり |

結論:
- **名前が `.png` で中身が動かない WebP の絵は 0 枚**。`.png` の名前の WebP は 2 枚あるが、どちらも動く絵（今も `image` で読む）。
- **透明度の旗を持たない動かない WebP は 0 枚**（非可逆 `VP8 `・α の印の無い `VP8L`・旗の無い `VP8X` のどれも 0）。要件 4.4 の見え方の変化が既存の検体に当たる数は 0。
- 動かない WebP として emo-atlas の読み手を通るのは `single.webp`（α の旗あり・兄弟のテストは偽の読み手）だけ。`seikatu_0_0.webp` は wintf の例とテストが wintf 自身の WIC で読む絵で、emo-atlas を通らない（この spec の範囲外・影響なし）。
- リポジトリ内のバルーンの検体（`animated-playback/balloon` と `.nar` の中のバルーン）に、新しく拾われる名前（`balloon*.webp`・`arrow*.webp`・`marker*.webp`・`surface*.webp`）は 0。名前の側の変更で採る面が変わる検体も 0。

## 4. 動かない WebP の α の扱い（項目 b）

- **今（WIC）**: `open_source` が変換前の画素形式から `has_alpha` を取る。COMPAT の 538 行は、動く WebP を WIC が 1 枚読みしたとき「透明度の旗を持たない絵も透明度ありとして返していた（実測）」と記録している。動かない WebP で同じかは記録が無い（同じ WIC の WebP の読み手なので同じと見込むが、**実測は無い**）。Windows に WebP の拡張機能が無い機械では読めない（`Loaded::Failed`）。
- **`image`／`image-webp` 0.2.5**: `has_alpha` は、`VP8X` なら α の旗、単体の `VP8L` なら見出しの α の印（`(header >> 28) & 1`）、単体の `VP8 `（非可逆）なら常に偽（`image-webp` `decoder.rs` 426・542 行）。`image` の `color_type()` はそれを `Rgba8`／`Rgb8` に写す。`read_image` は動く WebP なら 1 枚目のコマを返す（`single.webp` もこれで読める）。乗算は `image_arm::premultiply`（WIC と全通り一致）、乗算しない読みも `to_bgra` の旗で出せる。
- **正規化の決まりとの組み合わせ**（`normalize.rs` の `AlphaRule`・旗なしの動かない WebP を WIC から `image` へ替えたとき）:

| `use_self_alpha` | WIC（has_alpha＝真の見込み） | `image`（has_alpha＝偽） | 見え方 |
|---|---|---|---|
| `1`／`true`（`On`） | 抜き色なし | 左上の色を抜く | **変わる**（不透明の四角 → 抜き色が効く） |
| `full`（`Full`） | 不透明にしない | 不透明にする | 画素の α はどちらも 255 なので同じ |
| `0`（`Off`） | 不透明＋左上を抜く | 同じ | 同じ |
| 宣言なし（`Undeclared`） | 画素に α<255 が無ければ左上を抜く | 同じ | 同じ |

  変わるのは `use_self_alpha=1` で旗なしの動かない WebP を使う絵だけで、動く WebP のときに COMPAT が記録した変化と同じ向き（当たり判定も抜き色に従う）。リポジトリ内の該当は 0 枚。
- **非可逆の画素**: `image-webp` の既定の色差の引き伸ばしは `UpsamplingMethod::Bilinear`（libwebp の fancy に当たる）。Windows の WebP の読み手との画素の一致は確かめられていない（**研究の項**）。要件 4.3・6.5 は可逆だけを一致の対象にしているので要件とは衝突しないが、名前が `.png` で中身が非可逆の WebP（リポジトリ内は 0 枚）は色が 1〜数段ずれ得る。要件 5.1 の「1 画素も変えない」の例外に非可逆を書くかは議題。
- **COMPAT の既存の記述**: 522〜545 行の節は「動かない絵は WIC」「残る場合: 新しい読み手が 1 枚目も読めない絵は WIC の 1 枚読みへ落ちる……WebP は Windows の拡張機能が無ければ読めない」と書く。`still()` の 1 枚読みが WebP を `image` へ回すと、残る場合の WebP の 2 段目も `image` になり、この記述が古くなる（§8 の表の行ではなく下の節の文。要件 7.2 の「他の spec の行を書き換えない」との兼ね合いが議題）。

## 5. 網羅台帳と互換の記録（項目 c）

台帳（`doc/ukadoc-coverage/ledger/assets.toml`）は ukadoc の項目ごとの行で、**バルーンの面の絵の名前（`balloons*.png` 等）そのものの行は無い**。備考を足す先の候補:

| 行 | 今の状態 | 関わり |
|---|---|---|
| `ukadoc:manual_balloon`（バルーンのフォルダに置くファイル一式のページ・`absent`・担当空） | ページ全体を指す粗い行 | 面の絵の名前の受け付けを書くなら最も素直な行（状態は動かさない） |
| `ukadoc:descript_balloon:arrow.filename…`（713 行） | `implemented`・担当 `balloon-scroll-arrows` | 備考に「拡張子 .png だけを探す（.webp などを受けるのは balloon-webp-names の持ち分）」と**この spec を名指し**している。印に `.webp` を広げるならここを直す必要があり、広げないなら残る |
| `ukadoc:descript_balloon:marker.filename…`（1781 行） | `implemented`・担当 `script-small-tags` | 備考に「番号の無い .png を大小を区別せずに照らす」 |
| `ukadoc:descript_shell_surfaces:element*…`（7046 行） | 動く GIF・APNG・動く WebP の注記あり | 4.6（element定義の `.webp`）を書くならここ |

`dist/README.txt` には「バルーンの絵の名前」を説明する節が無い。7.1 の 1 行の置き場は「■ 動く絵の上限」（345 行）か「■ 同梱しているバルーンについて」（397 行）、または新しい節が候補。7.4 の「前の版から変わる所」は独立の節ではなく「■ 動く絵の上限」の中の段落（370 行）。

## 6. 呼び手ごとの拡張子の渡し方（項目 e）

今の呼び手と手書きの箇所:
- `balloon.rs` `select_faces` → `face_id_of` → `face_digits_of`（`FRAME_SUFFIX`）
- `balloon_marker.rs` 90 行 `select_marker_names` → `face_digits_of`
- `balloon_marker.rs` 288 行 `select_single_marker_name`（`format!("{}.png")`）・326 行 `explicit_missing`（同）
- `shell_target.rs` 90 行 `select_surface_images` → `face_digits_of(SURFACE_PREFIX, …)`
- テスト: `balloon_target_tests.rs` 238 行が `FRAME_SUFFIX` を直に使う。`lib.rs` 69 行と `shell_target.rs` の文書の注釈が「`.png`」と書く。

形の案（どれも emo-present の 3 ファイルとテストだけで閉じ、`draw_nodes.rs`・`gpu_atlas.rs`・emo-atlas の `lib.rs`・`table.rs` には触らない）:

- **案 E1（引数で渡す・推す）**: `face_digits_of(prefix, name, exts: &[&str]) -> Option<(String, usize)>`（数字列と、並びの中の拡張子の順位）。定数は `BALLOON_IMAGE_EXTS = [".png", ".webp"]`・`SHELL_SURFACE_EXTS = [".png"]`。`select_faces`・`select_marker_names` は鍵を `(番号, 候補の位置, 拡張子の順位)` にし、同じ鍵の中は辞書順最小。番号の無い印は同じ「接頭辞＋拡張子」の照らしを小さな関数に寄せ、手書き 2 か所を置き換える。シェルは順位を捨てて今の `BTreeSet` のまま。
- **案 E2（族の表に持たせる）**: `SeriesFamily` に `exts` の欄を足し、族ごとに並びを持つ。`balloon-markers` が足す族の行（オンライン・SSTP）も表だけで決まる。ただし `SeriesFamily` は `pub` の構造体で欄が公開なので、外の crate（`areka-runtime` は定数を使うだけ）への波及を確かめる要る。シェルの面は族を使わないので別に渡す必要は残る。
- **案 E3（判定を 2 つに分ける）**: `face_digits_of` は据え置きで、拡張子の順位を返す別の関数を足す。差分は小さいが「判定を 1 か所」（要件 3.1）から外れる。

## 7. 実装の道の案

### 案 A: 既存の部品を延ばす（推す）
- 名前: 案 E1 で `balloon.rs`・`balloon_marker.rs`・`shell_target.rs` を直す。
- 読み手: `image_arm.rs` に `read_still(path, premultiplied)`（`WebPDecoder` の `read_image`→`to_bgra`・寸法は `pixel_len` で先に断る）を足し、`wic_arm.rs` の `decode`／`decode_unmultiplied` の先頭で `sniff::format_of` が WebP なら回す（約 2〜6 行）。`sniff.rs` は今の `format_of`（`pub(super)`）で足りる見込み。
- 検体: `gen_animated_samples.rs` に `.webp` の名前のバルーンの検体（動かない α 付き可逆・動く・旗なし可逆）を足すか、新しい検体のフォルダを作る（`animated-playback/balloon` に足すと `film_playback_e2e_tests` の面の数が変わる）。
- 良い点: 新しいファイル 0〜1、今の形（純核＋兄弟のテスト・署名で選ぶ読み手）のまま。全部の動かない WebP に 1 か所で効く。
- 悪い点: `wic_arm.rs` を触る（C31 の列には無い・並走の衝突は 0・後の `windows-rs-migration` と小さく重なる）。`balloon.rs` は 867 行で、足す分が多ければテストは兄弟へ。

### 案 B: 新しい部品を作る
- 「名前から絵のファイルを探す」新しいモジュール（例 `emo-present/src/image_name.rs`）に判定・拡張子の並び・順位を移し、3 つの呼び手がそこを呼ぶ。読み手は案 A と同じ。
- 良い点: `balloon-markers`・`balloon-canon-residue` が触る `balloon.rs` から判定が外れ、後続との衝突の面が減る。`balloon.rs` の行数も下がる。
- 悪い点: 移すだけの差分が増える。`balloon-markers` が同じ所を触る順序（こちらが先）は変わらない。

### 案 C: 混ぜる
- 名前は案 A（`balloon.rs` の中）、読み手の振り分けだけを `wic_arm.rs` でなく `animated.rs` の `still()` に置く。
- 良い点: `wic_arm.rs` に触らない。
- 悪い点: `still()` を通らない呼び手（印の `load_marker_image`・当たり判定の `hit_mask.rs`・採寸の `measure_first_frame.rs`）は WIC のままになり、要件 4.2（印にも効かせる）を満たさない。満たすには呼び手ごとに直すことになり、案 A より広い。

## 8. 規模と危うさ

- 規模: **S（4〜7 タスク）**。名前の判定の引数化と勝ち負け（1）、印の手書きの寄せ（1）、動かない WebP の読み手（1）、検体と結合テスト（1〜2）、文書と台帳（1）。brief の見立てと同じ。
- 危うさ: **低**。既存の形の延長で、新しい依存 0、既存の検体で見え方の変わる絵 0。残る不確かさは非可逆の画素の一致と、旗なしの動かない WebP を WIC がどう返すかの実測が無いことだけ（どちらもリポジトリ内の該当 0）。

## 9. 設計の段への申し送り

### 決める項目（要件討議の議題の種）

> 2026-12-03 の要件討議で 1〜4 と 7 の印の行の扱いは決着した（印は矢印＝シェルのフォルダの箱を含む・行の中の印で `.webp` を受ける・壊れた動かない WebP は Windows の読み手へ回さず今の読めない PNG と同じ扱い・非可逆と旗なしの変化は説明書と互換の記録に書く。`requirements.md` 末尾の「要件討議の決定」）。設計の段に残るのは 5・6・7（置き先）・8・9 と研究の項。

1. **未決 6 の前提の直し**: クリック待ちは絵を読んでいない（表だけ）。印の族に `.webp` を広げる範囲を「矢印と行の中の印」に直すか、クリック待ちの名前の判定にも同じ並びを渡して「読むようになったら拾う」形にするか。
2. **シェルのフォルダの箱の矢印**（`shell_box_assets.rs`）: 印の並びを `.webp` に広げると、シェルのフォルダの矢印も `.webp` を拾う。要件 3.2（シェルの面は `.png` のまま）とは別物として許すか、呼び手の場所で並びを分けるか。
3. **壊れた動かない WebP の扱い（要件 4.5）**: バルーンの面は今、1 枚でも読めないとバルーン全体が読み込みの失敗（PNG でも同じ）。4.5 の「その絵だけ」を「今の読めない絵と同じ扱い」に直すか、バルーンの面の決まりまで変えるか（後者はこの spec の範囲を越える）。WIC へ落とさない案（brief）で、COMPAT の「残る場合」の WebP の記述が古くなる点も同じ議題。
4. **非可逆の動かない WebP の画素**: `.png` の名前で中身が非可逆の WebP（リポジトリ内は 0 枚）は、Windows の読み手と色が少しずれ得る。要件 5.1 の例外に書くか、実測してから決めるか。
5. **拡張子の渡し方の形**: 案 E1（引数）／E2（族の表の欄）／E3（別関数）。後続の `balloon-markers` がオンライン・SSTP の族を足すときの手間が違う。
6. **判定を `balloon.rs` に置くか新しいモジュールへ移すか**（案 A／B）。`balloon.rs` は 867 行で、後続 2 本が同じファイルを触る。
7. **台帳の備考の置き先**: 面の絵の名前の行は無い。`manual_balloon`（ページ全体）に書くか、印を広げるなら `arrow.filename`・`marker.filename` の備考（今「.png だけ」「balloon-webp-names の持ち分」と書く）も直すか。
8. **検体の置き場**: 既存の `animated-playback/balloon` に足すか（`film_playback_e2e_tests` の面の数が変わる）、新しい検体のフォルダを作るか。`single.webp` を拡張機能に依らない結合テスト（`samples_e2e_tests.rs`）へ入れ直すか。
9. **`wic_arm.rs` を触ること**: C31 の触るファイルの列に無い。並走の衝突は 0 だが、ロードマップの列を直すか、要件・設計の境界節に書くか。

### 研究の項（設計の段で確かめる）
- Windows の WebP の読み手が、旗なしの**動かない** WebP（`VP8 `・α の印の無い `VP8L`）を `has_alpha` 真で返すか（動く WebP の 1 枚読みでの実測は COMPAT 538 行にある）。
- 非可逆の動かない WebP で、`image-webp` 0.2.5（既定 Bilinear）と Windows の読み手の画素がどこまで一致するか。`image-webp` の書き手は可逆しか書けないので、非可逆の検体を作るなら別の道具（`cwebp` など）か手書きのバイト列が要る。
- `image` の `WebPDecoder::read_image` が `VP8X` の ICC・EXIF の向きを当てないこと（今の動く絵の腕と同じく当てない）の確認。

### 並走の約束の点検（C31）
- どの案も `crates/areka-emo-present/src/draw_nodes.rs`・`gpu_atlas.rs`、`crates/areka-emo-atlas/src/lib.rs`・`table.rs` に触らない（`image_arm` は `decode` の中の `mod` で、`lib.rs` の宣言は要らない）。
- 触る見込み: emo-present の `balloon.rs`・`balloon_marker.rs`・`shell_target.rs`（と兄弟のテスト・`lib.rs` の文書の注釈 1 行は emo-present の `lib.rs` で、emo-atlas の `lib.rs` ではない）、emo-atlas の `decode/image_arm.rs`・`decode/wic_arm.rs`（＋兄弟のテスト・`decode.rs` の文書の注釈）、検体を作る例 `gen_animated_samples.rs`、新しい検体、`dist/README.txt`・`doc/COMPAT_ARCHITECTURE.md`・台帳。
