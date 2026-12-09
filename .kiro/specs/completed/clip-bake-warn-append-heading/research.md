# ギャップ分析: clip-bake-warn-append-heading

> 2026-12-04・`/kiro-validate-gap`（`/kiro-start` の中の段）。基準は worktree の HEAD（`a88ef8cf`＝main `d16eee65` ＋ spec の初期化）。要件は未承認（起草の前提＝案 A または B）。本書は分析と選べる形だけを示し、決めは要件の討議に回す。

## 1. 分析の要約

- **ずれの根はただ 1 か所**: 焼く段の見出しは `crates/areka-emo-atlas/src/clip.rs` の `heading(&surface.targets)` が `format!("surface{}", …)` で組む。atlas に届く `SurfaceSet.surfaces` は、emo-present の `shell_target.rs` の `build_core`（608〜625 行）が `shell.surfaces` ＋ `shell.appends`（素の `Surface` に写す）＋ 土台に使う画像の面（`base_image_surface`）を 1 本につないだもので、append を見分ける情報が atlas に届かない。
- **読み込みの段は正しい**: `areka-parsers` の `decode.rs` は `ShellIssue::ElementOption { heading: self.heading.clone(), … }` を出し、`heading` は `lexer.rs` の `heading_text(header)`（見出しの欄を `,` でつないだ原文・64 字で切る）なので `surface.append5` と出る。読み込みの段は本 spec の範囲外で、触る所は無い。
- **案 A の機械的な直しは 18 ファイル・22 か所**（atlas 4・compose 4・present 7・text 1・placement 1・runtime 1）。そのうち製品のコードは 2 か所（present の `shell_target.rs:627`・`balloon.rs:786`）で、残りはテスト。`multi-ghost-runtime` の触るファイルとの重なりは 0（§5）。
- **案 B は記録の出どころと黙らせ方が present へ移る**: `BakeResult {` を組むのは atlas の `lib.rs:315` の 1 か所だけで型の直しは小さいが、`warn!` の target が `areka_emo_atlas` から変わり（要件 2.4 と衝突）、記録を出すのは焼く一覧を組んだ呼び手（今は `shell_target.rs` だけ）の責めになる。`shell_target.rs` は 983 行で 1,000 行の上限に近い。
- **調べが要る外の依存は無い**（外のクレートを足さない・`Cargo.lock` に触らない）。

## 2. 今の作り（調べた事実）

### 2.1 焼く段の記録（`crates/areka-emo-atlas/src/clip.rs` 229 行）

- `clip_uses(sets)`（21 行）: 全部の組の面の element定義のうち空でない `--clipping` を持つ行を、組・面・element の順に `ClipUse { set, rel_path, clip, heading, element }` にする。`heading` はここで `heading(&surface.targets)` が組む。
- `heading(targets)`（42〜54 行）: `AppendTarget` の `Single`・`Range`・`Exclude`・`ExcludeRange` を `N`・`N-M`・`!N`・`!N-M` に綴り、`,` でつないで頭に `surface` を付ける。`AppendTarget` は `#[non_exhaustive]` なので `other => format!("{other:?}")` の腕がある。
- `append_views(...)`（69〜148 行）: 親のエントリと矩形が重ならないとき（`view_entry` が `None`）、`records.emits()` のときだけ `tracing::warn!(target: "areka_emo_atlas", dir, heading, element, clip, image_w, image_h, "bake: surfaces.txt の element定義の --clipping の矩形が画像と重ならないので描きません")` を 1 件出す。親が焼けていない使い場所は何もしない。
- 呼び手は `lib.rs:300` の `bake_core` だけ（`clip::append_views(sets, &clip::clip_uses(sets), …, records)`）。`records` は入口 `bake`・`bake_with_limits`（`Records::Emit`）と `bake_quiet`（`Records::Quiet`）で決まる＝要件 2.3 の「黙らせた焼き直し」は今の `Records` がそのまま担う。

### 2.2 焼く一覧の組み立て（`crates/areka-emo-present/src/shell_target.rs` 983 行）

```text
surfaces = shell.surfaces.clone()            // [0, n)
         + shell.appends → Surface に写す      // [n, n+m)
         (+ element の種類が画像のものだけ残す retain・面の数は変わらない)
         + base_images.used → base_image_surface  // [n+m, …)
```

- append の範囲は `n = shell.surfaces.len()`、`m = shell.appends.len()` で present の中では一意に決まる。土台に使う画像の面は append の**後ろ**に足されるので、範囲は「始まり」だけでは決まらず `n..n+m` が要る（並びを入れ替えれば「始まり」だけで済むが、§4 の注意）。
- 土台に使う画像の面は `--clipping` を持たない（`ElementOptions::new(String::new())`）ので、今は見出しの誤りを生まない。
- `SurfaceSet` を組むのは 627 行の 1 か所、焼くのは 633〜637 行（`LoadRecords` で `bake_with_limits` か `bake_quiet`）。

### 2.3 読み込みの段の記録（範囲外・参照のみ）

- `crates/areka-parsers/src/shell/decode.rs:83〜107` の `element_options` が `ShellIssue::ElementOption` を積み、`model.rs:480〜510` の `message_in` が「ブレス `{heading}` の element{element} …」の文言を作る。見出しは原文の欄を `,` でつないだもの（`lexer.rs:137` `heading_text`）。
- 焼く段の見出しは原文ではなく `AppendTarget` から組み直すので、`surface.append` の頭のほかにも原文と綴りが違いうる（例: 原文の空白・64 字の切り詰め・`surface10,surface11` のような書き方の扱い）。これは要件の Boundary Context で範囲外とした「見出しの記述子の組み方そのもの（未決の問い 2）」に当たる。

### 2.4 `SurfaceSet` と `BakeResult`（公開の型）

- `SurfaceSet<'a>`（`manifest.rs:18`）: `pub surfaces: &'a [Surface]`・`pub base_dir: &'a Path`・`pub alpha_params: AlphaParams` の 3 項。すべて `pub` で、呼び手は構造体の字面で組む（`..` での補いは使っていない。参照の項があるので `Default` も無い）。項を足すと字面の 22 か所すべてが直しを要する。
- `BakeResult`（`lib.rs:40`）: `table`・`errors`・`ignored_pna` の 3 項。組むのは `lib.rs:315` の 1 か所だけ。

### 2.5 `SurfaceSet {` を組む所（定義を除く・22 か所・18 ファイル）

| crate | ファイル | か所 | 種別 |
|---|---|---|---|
| areka-emo-atlas | `src/test_support.rs:77`（`set()` の助け手＝`clip_tests.rs`・`emo2_golden.rs` ほかはこれを通る） | 1 | テスト |
| | `src/animated_tests.rs:108`・`src/asis_tests.rs:122`・`src/unmultiplied_bake_tests.rs:51` | 3 | テスト |
| areka-emo-compose | `src/atlas_bind_clip_film_tests.rs:55`・`src/import_tests.rs:84`・`src/plan_extent_import_tests.rs:47`・`src/plan_test_support.rs:562` | 4 | テスト |
| areka-emo-present | `src/shell_target.rs:627` | 1 | **製品** |
| | `src/balloon.rs:786`（バルーンの面を合成した `surfaces.txt` から組む＝`--clipping` も append も無い） | 1 | **製品** |
| | `src/clip_warp_tests.rs:338`・`src/draw_methods_warp_tests.rs:190`・`src/offscreen_emo2_tests.rs:27`・`src/presenter_surface_alpha_hit_tests.rs:50`・`src/presenter_test_support.rs:382,721` | 6 | テスト |
| areka-emo-text | `tests/support/mod.rs:235` | 1 | テスト（既存のファイル・新しいソースファイルは足さない） |
| areka-placement | `src/measure_first_frame_tests.rs:189,313`（`measure.rs` の兄弟） | 2 | テスト |
| areka-runtime | `src/balloon_background_tests.rs:103,258`（`balloon_background.rs` の兄弟） | 2 | テスト |

`crates/` の外（`tools/` など）に `SurfaceSet {` は無い（`.kiro` の文書の中の字面だけ）。

### 2.6 テストの今

- atlas の `clip_tests.rs`（583 行）: `uses_list_every_nonempty_rectangle_with_its_heading`（`clip_uses` の見出し `surface0,1`・`surface3-5,!4,!8-9`）と `each_use_outside_the_image_warns_once_on_loads_that_record`（`crate::log_capture::capture_logs` で `level=WARN target=areka_emo_atlas`・`heading="surface0"`・`heading="surface5"`・件数・`bake_quiet` で 0 件）が今の決めを固めている。要件 5.1 の 1.2・2.1・2.3 はこの 2 本を広げれば足り、1.1・1.3 は `surface.append*` の面を持つ組を足して同じ形で固められる。
- present の `shell_target_append_bake_tests.rs`（183 行）: `parse(text)` → `build_shell_target` → 焼く・描くまでを通す `surface.append*` の檻。記録は見ていない。present の dev-dependencies には `log-capture-kit` があり（`asset_space_tests.rs` などが `log_capture_kit::capture` を使う）、`parse` から記録までの通しのテストもここで書ける。
- 要件 5.2（焼く結果が変わらない）: `clip_tests.rs` の `no_overlapping_use_leaves_the_table_as_without_clipping`・`clipped_views_follow_…`、present の `shell_target_append_bake_tests.rs`、`emo2_golden.rs` が今の緑のまま残ることで示せる。

## 3. 要件と資産の対応（ギャップ）

| 要件 | 今の資産 | ギャップ |
|---|---|---|
| 1.1 append の行は `surface.append…` | `clip.rs::heading`（`surface` 固定） | **Missing**: 面が append か否かを atlas が知る手段（案 A）か、見出しを組む所を present へ移す手段（案 B） |
| 1.2 `surface*` の行は今のまま | 同上 | 無し（今の振る舞い） |
| 1.3 同じ記述子の両方に 2 件・別々の見出し | `clip_uses` は面ごとに 1 件ずつ積む | 1.1 が解ければ無し。面の並び（surface → append）で行の順も決まる |
| 1.4 1 つの append に複数 | 同上 | 1.1 が解ければ無し |
| 2.1 `warn!`・1 件 1 行・読み込み 1 回に 1 件 | `append_views` の `warn!` | 案 A は無し。案 B は呼び手が出すことになり、呼び手ごとの約束になる |
| 2.2 項目と文言は見出しの値のほか同じ | 同上 | 案 A は無し。案 B は文言と項目を present へ写す（同じ文言を 2 か所に持たないよう atlas から渡す形の検討が要る） |
| 2.3 黙らせた焼き直しで出さない | `Records`（atlas）・`LoadRecords`（present） | 案 A は無し。案 B は present の `records.emits()` で切り替える |
| 2.4 target `areka_emo_atlas` | 同上 | 案 A は無し。**案 B は Constraint**（target が変わるか、present から `target: "areka_emo_atlas"` を名乗る不自然な形になる）＝未決の問い 3 |
| 3.1・3.2 描画を変えない | `view_entry`・`append_views` の切り抜き | 無し（見出しだけを変える案なら描画の道に触れない） |
| 4.1 決めを spec 文書に残す | — | 設計・研究の文書で足りる |
| 4.2（案 C のとき）§8 に書き足す | `doc/COMPAT_ARCHITECTURE.md` 605〜619 行の「element定義の `--clipping`」の節（618 行に `surface.append*` の焼きの項がある） | 案 C のときだけ 1 項を足す |
| 5.1・5.2 決定論のテスト | `clip_tests.rs`・`shell_target_append_bake_tests.rs`・`log_capture` | 1.1・1.3 の新しい場合のテストを足す |

## 4. 実装の選択肢

### 案 A: `SurfaceSet` に append の範囲を持たせ、atlas が見出しを組む（既存の部品を広げる）

- **直す所**: `manifest.rs` の `SurfaceSet` に項を 1 つ足す。`clip.rs` の `clip_uses` が面の番号をその範囲と比べ、`heading` に頭（`surface` か `surface.append`）を渡す。`shell_target.rs:627` は `n..n+m` を入れる。残りの 21 か所は「append 無し」を入れる機械的な直し。
- **項の形の候補**（設計で選ぶ）:
  - A-1 `appends: std::ops::Range<usize>`（append の面の番号の範囲・無しは `0..0`）。土台の画像の面が append の後ろにある今の並びのまま正しく、端の場合（append が 0 本・`surface*` が 0 本）でも素直。
  - A-2 `appends_from: Option<usize>`（append の始まり）。present で土台の画像の面を append の**前**へ移す並べ替えが要る。マニフェストの採番は `(SetId, rel_path)` の並べ替えで決まるので番号は変わらないはずだが、`clip_uses` の順・`bind_only_paths` など面の並びを読む所の確かめが要り、触る理由の無い製品の道を動かす。
  - A-3 append の面を別の切れ（`appends: &'a [Surface]`）で渡す。atlas の中で面を数える所（`ManifestDeriver::derive`・`bind_only_paths`・`clip_uses` ほか）がすべて 2 本を読むことになり、直しが広い。
- **互換**: 公開の型の項が増えるので、字面で組む 22 か所が一度に直る必要がある（コンパイルが全部を教える＝漏れは出ない）。記録の持ち主・target・文言・黙らせ方は変わらない。
- **トレードオフ**:
  - ✅ 要件 2.1〜2.4 を今のまま満たす（記録の道を動かさない）。
  - ✅ 直しが機械的で、テストは atlas の `clip_tests.rs` に寄せられる。
  - ❌ 6 crate・18 ファイルに触る（ほとんどがテストの 1 行）。製品で append を持つのは `shell_target.rs` だけなので、他の 21 か所は「無し」を書くだけの直しになる。
  - ❌ 公開の型に、記録の見出しのためだけの項が入る（ドキュメントコメントで目的を書く）。

### 案 B: atlas は重ならない使い場所を返し、present が記録を出す（記録の持ち主を移す）

- **直す所**: `BakeResult` に重ならない使い場所の一覧（組・面の番号・element・矩形・画像の大きさ）を足し、`clip.rs` の `warn!` を外す。`shell_target.rs` の `build_core` が一覧を読み、面の番号を `n..n+m` と比べて見出しを組み、`records.emits()` のときだけ `warn!` を出す。
- **互換**: `BakeResult {` は 1 か所なので型の直しは小さい。`SurfaceSet` は変わらない。
- **トレードオフ**:
  - ✅ 触る crate は atlas と present の 2 つ。
  - ❌ 記録の target が `areka_emo_atlas` から変わる（要件 2.4 を改める要がある＝未決の問い 3）。
  - ❌ 他の呼び手（`balloon.rs` の製品の道・テスト）は記録を出さなくなる。今は `--clipping` を持つのが `shell_target.rs` の道だけなので実害は無いが、「呼び手が出す」約束が増え、将来の呼び手が出し忘れうる。
  - ❌ 見出しの組み方（`heading`）を present 側にも持つか、atlas から公開するかの決めが要る。文言を 2 か所に持たない工夫が要る。
  - ❌ `shell_target.rs` は 983 行で、記録の繰り返しと見出しを足すと 1,000 行の上限（`log-capture-kit/tests/file_length_guard_test.rs`）に届きうる＝兄弟のファイルへ出す直しが前提になる。

### 案 C: 今の形を受け入れ、§8 に書き足す（コードの変更 0）

- **直す所**: `doc/COMPAT_ARCHITECTURE.md` の「element定義の `--clipping`」の節（605〜619 行）に 1 項（要件 4.2 の中身）。
- **トレードオフ**:
  - ✅ 変更が最小・どの spec ともぶつからない（§8 の別の行は許す重なり）。
  - ❌ ゴーストの作者が `surface5` のブレスを探して行が無い、という問題（brief の Problem）が残る。互換の記録を読む作者は少ない。

### （参考）混ぜる形

案 A の範囲を「present の製品の 2 か所＋atlas の助け手」に限る形（例: `SurfaceSet` の項を足さずに、新しい入口 `bake_*` に範囲を渡す）は、入口が 3 つ（`bake`・`bake_with_limits`・`bake_quiet`）ある今の形にさらに入口を増やすことになり、`bake_core` の引数も増える。直しの数は減るが、公開の入口の数が増える。

## 5. 同じウェーブ（C32）の約束との突き合わせ

`roadmap.md` の「ウェーブ編成（2026-12-04 棚卸㊽）」C32 の約束 ⑶ は、案 A を選ぶなら `SurfaceSet {` を組むファイルが `multi-ghost-runtime` のファイルと重ならないことを設計で確かめる、とする。今の測り:

- `multi-ghost-runtime` の触るファイル（brief の「棚卸㊼の分割」＋「棚卸㊽の再測定」）: areka-session の `ghost_session.rs`・`ghost_session_runtime.rs`・`ghost_switch.rs`・`shell_balloon_switch.rs`・`reload.rs`・`boot_config.rs`・`readme/opener`・`runtime_boot.rs`／placement の `spawn.rs`・`persist.rs`・`persist_save`・`lib.rs`／runtime の `frame/wiring.rs`・`shell_carry.rs`／areka-input の `lib.rs`・`balloon.rs`／本体の `main.rs`・`menu/mod.rs`・`mcp/resolve.rs` と `GhostSlot` を読む 13 ファイル・`install/desk.rs`・`update/desk.rs`／kanade の `change.rs`・`msg.rs`。
- 案 A の 18 ファイルのうち同じ crate にあるのは placement の `measure_first_frame_tests.rs`（`measure.rs` の兄弟・`lib.rs` には触らない）と runtime の `balloon_background_tests.rs`（`balloon_background.rs` の兄弟）だけで、**ファイルの重なりは 0**。本体（`crates/areka`）に `SurfaceSet {` は無い。
- 他の割り込み: `film-e2e-overlay-rounding`（runtime の `film_playback_e2e_tests.rs`・emo-atlas の `testdata/animated/README.md`・`decode/image_arm_tests.rs`）・`seriko-stage-face-first-cue`（seriko だけ）とも重なりは 0。emo-atlas の crate は `film-e2e-overlay-rounding` と同じだが、ファイルは別。
- `shiori4-com-retire`（`areka-ghost`・`shiori-abi`・`shiori4-testdll`・文書の §5・`Cargo.lock`）とも 0。
- 席: 案 A・B・C のいずれも `Cargo.lock` に触らず、emo-text に新しいソースファイルを足さない（案 A は `tests/support/mod.rs` の既存の 1 行だけ）。
- 注意: 上の一覧は 2026-12-04 の brief の字面による。並走中に `multi-ghost-runtime` の設計が placement・runtime のテストのファイルへ広がれば重なりうるので、設計の段で相手の触るファイルを測り直す（**Research Needed**）。

## 6. 規模と危うさ

- **案 A**: 規模 **S**（項 1 つ・見出しの分岐 1 つ・機械的な 21 か所・テスト 2〜3 本）。危うさ **Low**（コンパイラが全部の直す所を示し、記録の道も描画の道も動かさない）。
- **案 B**: 規模 **S**（型 1 項・記録の移しと兄弟のファイル・テスト）。危うさ **Medium**（記録の target と持ち主が変わり、要件 2.4 の改めと、1,000 行の上限への対処が要る）。
- **案 C**: 規模 **S**（文書の 1 項）。危うさ **Low**（ただし作者の困りごとは残る）。

## 7. 設計の段への申し送り

- **推しの読み（決めではない）**: 要件 2.1〜2.4 を今のまま満たし、記録の持ち主を変えないのは案 A。項の形は A-1（`Range<usize>`）が今の並び（土台の画像の面が append の後ろ）のまま正しい。
- **Research Needed**:
  1. 設計の時点で `multi-ghost-runtime` の触るファイルを測り直し、placement の `measure_first_frame_tests.rs`・runtime の `balloon_background_tests.rs` と重ならないことを確かめる。
  2. 案 A の項の名前と、append 無しの値（`0..0`）を字面で 21 か所に書くか、`SurfaceSet` に小さな組み立ての関数を足して呼び手を寄せるか（関数を足すと公開の入口が増える）。
  3. `clip_uses` が面の番号と範囲を比べるとき、`sets` が複数の組（shell と balloon）を持つ場合も組ごとの範囲で正しく分かれること（今の製品の道は組 1 つ）。

## 8. 討議に回す設計の決め（要件の討議の議題の候補）

1. 直し方（案 A・B・C）。起草の前提は A。
2. 案 A のとき、`SurfaceSet` の項の形（A-1 範囲・A-2 始まり＋並べ替え・A-3 別の切れ）。
3. 案 B を選ぶとき、記録の出どころ（target）を変えてよいか＝要件 2.4 を改めるか（要件の未決の問い 3）。
4. 見出しの記述子の綴り（原文の見出しとの違い・`surface10,surface11` のような書き方・64 字の切り詰め）を本 spec で揃えるか、範囲外のままにするか（要件の未決の問い 2）。
5. テストの置き場: atlas の `clip_tests.rs` だけで固めるか、present の `shell_target_append_bake_tests.rs` に `parse` からの通し（`surface5` と `surface.append5` が同じシェルにある場合）を 1 本足すか。

## 9. 要件の討議の決め（2026-12-04・推奨どおり一括承認）

1. 直し方は **案 A**。記録の持ち主（atlas）・target・文言・黙らせ方を変えない。§8 の 2・5 と §7 の Research Needed は設計の段で決める。
2. 見出しは頭の `surface` と `surface.append` の別だけを直す。記述子の綴り（原文との違い・`surface10,surface11`・64 字）は範囲外。
3. 決めは spec の文書にだけ残し、`doc/COMPAT_ARCHITECTURE.md` §8 には書かない（見出しの形は正典に関わらない）。

## 10. 設計の段の調べと決め（2026-12-04・`/kiro-spec-design -y`）

- **発見の種別**: light（既存の部品の拡張・外の依存なし）。使ったスキル・規則: `kiro-spec-design` の `design-principles.md`・`design-discovery-light.md`・`design-synthesis.md`・`design-review-gate.md`、steering の `structure.md`（兄弟のテストファイル・1 ファイル 1,000 行以下）、CLAUDE.md の `## Comments`（公開の項の `///` は日本語の 1 行目）。
- **コードの確かめ（HEAD `c759232e`）**: §2 の事実はそのまま。`SurfaceSet {` の字面は 22 か所・18 ファイルで変わらず。`build_shell_target`（テストの核）は `LoadRecords::Emit` で記録を出すので、present の通しのテストで焼く段の記録を捕まえられる（present の dev-dependencies に `log-capture-kit` がある）。
- **§7 Research Needed 1（同じウェーブ）**: `multi-ghost-runtime` のブランチ `claude/kiro-start-multi-ghost-runtime-b18f57`（`d85f3a97`・brief・requirements・research まで・design は無い）の文書に出る `.rs` を全部挙げ、本 spec の触る 22 ファイル（製品 4・空の範囲の書き足し 16・新しいテスト 2）と突き合わせた。**重なりは 0**（相手に emo 系の crate・`measure_first_frame_tests.rs`・`balloon_background_tests.rs` は無い。相手の `balloon.rs` は areka-input のもの）。並走中に相手が広がりうるので、タスクの段と実装の前に測り直す。
- **§7 Research Needed 2（空の範囲の書き方）**: 字面に `appends: 0..0` を書く。組み立ての関数は公開の入口を増やし、既存のテストの助け手（atlas の `set()` ほか）と役が重なるので足さない（討議の OQ2）。
- **§7 Research Needed 3（複数の組）**: 範囲は組ごとの項なので、`clip_uses` は組 `set` の面の番号をその組の `appends` とだけ比べる。テストで固める（設計の Testing Strategy 2）。
- **§8 の 2（項の形）**: A-1 `appends: Range<usize>`。A-2 は「append の後ろに面を置かない」という並びの隠れた約束を呼び手に課し、今の並び（土台の画像の面が append の後ろ）と合わない。A-3 は見出しのためだけの区別を、面を数える全部の部品へ広げる（append の面は焼き方・採番・束縛で `surface*` の面と違わない）。`areka-parsers` の `Surface` に印を足す形は、読み込みの段が `Surface` と `SurfaceAppend` を型で分けているので重複になり、範囲外でもある。
- **§8 の 5（テストの置き場）**: atlas の `clip_tests.rs` に 3 本（見出しの頭・組ごとの範囲・記録）、present の `shell_target_append_bake_tests.rs` に `parse` からの通し 1 本。present の 1 本は `build_core` が入れる範囲の値を固める唯一の檻。

### 合成（synthesis）

- **一般化**: 見出しの頭の選びは「面がどのブレスの種類から来たか」の一般の問いだが、今の要件が要るのは `surface` と `surface.append` の 2 つだけ。範囲の項はこの 2 つを表すのに足り、種類を列挙する型は作らない。
- **作るか採るか**: 標準の `std::ops::Range<usize>` を使う。新しい型・外のクレートは足さない。
- **簡単にする**: 新しい部品・入口・関数は作らない。`heading` に頭の引数を 1 つ足し、`clip_uses` に比べを 1 つ足すだけ。`append_views`・`Records`・`BakeResult`・入口 3 つは触らない。

## 11. 設計の討議の決め（2026-12-04・推奨どおり一括承認）

- 自明な修正 3 件: 範囲は `extend` の前後の `surfaces.len()` から取る・記録のテストは `(heading, element)` の組で照らす・字面の件数は build_core のほか 20 か所（製品 1・テスト 19）。
- 項は `appends: std::ops::Range<usize>`・空は字面の `0..0`（組み立ての関数は足さない）・テストは atlas 3 本＋present の通し 1 本。
