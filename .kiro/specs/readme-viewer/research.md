# Gap Analysis: readme-viewer

> 作成: 2026-12-20（`/kiro-start` のギャップ分析）。基準は枝 `claude/kiro-start-readme-viewer-11c1fd` の `a5ab7d822`。
>
> 調べ方: areka のソース・`windows-reactor` 0.101.0 のソース・`pulldown-cmark` v0.13.6 のソースを読み、検体の `.nar` の中身を読んだ。ビルド・テスト・areka と SSP の起動はしていない。画面の見え方と時間は、読んだだけでは分からないので「要調査」と書く。
>
> 要件はまだ承認されていない。この分析は要件の討議の材料にする。

## 1. 要点

- **必要な道はほとんど在る**。窓・タブ・読み込みのスレッド・文字コードの読み・窓から主スレッドへの知らせ・URL を開く処理は、どれも着地済みのものを使える。足りないのは、Markdown を塊へ直す処理、塊を描く部品、画像の絞り、リンクの知らせ、拡大率と下の表示の 5 つ。
- **触らない約束のファイルに触らなくても、全部の要件を満たせる**。ただし、既存の実機の試験 1 本が `readme.md` を先にすることで赤になり、その試験は触らない約束のファイル `reactor_real_run.rs` に在る（4.2）。
- **今の要件の上限では、悪意のある説明書で areka ごと落ちる道が残る**。上流の部品の数には 65,536 個の上限があり、超えると panic し、panic はプロセスを止める。要件はリンクの数を数えていない。画像のファイルの大きさの合計にも上限が無い（5.1・5.2）。
- **推す形は、今の文章の窓を広げ、描く部品と Markdown の処理を新しいファイルに置く形（案 C）**。新しい窓を別に作る形は、触らない約束のファイルを変えないと作れない。
- 規模は M（10〜14 タスクの見立てと合う）、リスクは中。

## 2. 今ある物

### 2.1 説明書の窓の流れ

1. メニューの「説明書」か `\![open,readme]` が `show_readme` を呼ぶ（`crates/areka/src/menu/readme_window.rs`）。
2. 土台の状態で道を決める（`decide`: 窓・OS の関連付け・何もしない）。
3. 読み込みのスレッド `areka-readme-load` が、説明書を読んで `TextWindowDescription` を組む（`readme_load.rs` の `load`・`read_one`・`describe`）。
4. 主スレッドが届いた記述を `show_text_window` で土台へ送る（`drain_readme_loads`）。
5. reactor のスレッドの `TextWindow`（`crates/areka-reactor/src/reactor_thread/window/text.rs`）が、タブごとに 1 つの `TextBlock` で出す。

記述を運ぶ型は `TextWindowDescription`・`TextTab`（`crates/areka-reactor/src/api.rs`）で、途中の `bridge.rs`・`foundation.rs`・`reactor_thread/mod.rs`・`app.rs` は中身を見ずに渡す。`bridge.rs` の `Job` が `Eq` を持つので、**`api.rs` に足す型も `Eq` が要る**（`f64` の欄は持てない。拡大率は整数のパーセントで持つ）。

### 2.2 窓から主スレッドへの知らせ

`reactor-settings-window` の道がそのまま使える。

- `api.rs` の `Notice` に腕を足し、窓の部品が `reactor_thread::send_notice` で送り、`crates/areka/src/reactor/icon_actions.rs` の `dispatch` が受ける。
- `Notice` を全部の腕で `match` しているのは `icon_actions.rs` だけ。`reactor_thread/mod.rs` の `send_notice` は `if let` なので、腕を足しても触らずに済む。

### 2.3 行数と置き場

1 ファイル 1,000 行の番人（`crates/log-capture-kit/tests/file_length_guard_test.rs`）に近いファイルは無い。

| ファイル | 今の行数 | 変えること |
|---|---|---|
| `crates/areka-parsers/src/package/readme_names.rs` | 12 | 名前の順 |
| `crates/areka-session/src/readme.rs` | 297 | リンクを開く公開の口・関連付けの道の順 |
| `crates/areka-session/src/readme/opener.rs` | 424 | 「実行するゴースト」を組む所を関数に分ける |
| `crates/areka/src/menu/readme_load.rs` | 208 | Markdown の道・ファイルの名前・文字コード |
| `crates/areka/src/menu/readme_window.rs` | 204 | 今どのゴーストの説明書を出しているかの控え |
| `crates/areka/src/reactor/icon_actions.rs` | 177 | 知らせの腕 |
| `crates/areka-reactor/src/api.rs` | 398 | 塊の型・下の表示・知らせの腕 |
| `crates/areka-reactor/src/lib.rs` | 31 | 公開の名前 |
| `crates/areka-reactor/src/reactor_thread/window/text.rs` | 318 | 塊のタブ・拡大率・下の表示 |
| `crates/areka-ghost/src/catalog_tests.rs` | 783 | 期待値 |
| `crates/areka-session/src/readme_tests.rs` | 667 | 期待値・足すテスト |

`areka-session` の 2 つのファイルは、brief の「触るファイル」では「呼ぶだけ」になっている。実際は変更が要る（3.4）。同じウェーブのほかの 5 本の「触るファイル」には入っていない。

## 3. 要件と今ある物の対応

印: **在る**＝そのまま使える／**足す**＝足りない／**制約**＝上流や約束が形を決める／**要調査**＝設計か実機で確かめる。

### 3.1 Requirement 1（名前の選び方）

| 要件 | 今ある物 | 差 |
|---|---|---|
| 1.1・1.3・1.5 | `readme_candidates`・`resolve_shell.rs` の `points_outside`・`catalog.rs` の `readme_path` | 在る |
| 1.2 | `README_NAMES = ["readme.txt", "readme.md"]` | 足す（並びを替える） |
| 1.6 | 窓と関連付けの道が、同じ候補の列の「最初に在るもの」を使う | 足す（4.1） |
| 1.7 | `is_available` | 在る |

Windows はファイルの名前の大文字と小文字を区別しないので、検体クローディアと紺野ややめの `README.md` も `readme.md` の候補で見つかる。

### 3.2 Requirement 2（見た目）

上流の口で、どの塊も出せる。

| 塊 | 使う部品 | 注意 |
|---|---|---|
| 見出し | `RichTextBlock`（`font_size`・全部の文を太字） | `automation_heading_level` で見出しの段も読み上げに渡せる |
| 段落・箇条書き・引用・表のマス | `RichTextBlock`（`RichTextRun` の太字・斜体・`LineBreak`） | 段落の中の改行は `LineBreak` で出せる |
| コードブロック | 地の色のある `Border`＋`TextBlock`（`font_family`） | 等幅は `TextBlock` だけが持つ |
| 引用 | 左だけの `border_thickness` を持つ `Border` | — |
| 区切り線 | 高さ 1 の `Border` | — |
| 表 | `Grid`（`rows`・`columns`・`grid_row`・`grid_column`） | 列の幅は下の段落 |

- `RichTextBlock` の口は `paragraphs`・`is_text_selection_enabled`・`text_wrapping`・`font_size` だけで、字の形と色は変えられない。行内コードを本文と同じ字で出す仮 A6 は、上流の制約と合っている。
- 表の列を `Auto` にすると、幅の制限なしで測るので折り返さない。要件 2.9 の折り返しには、残りの幅を分け合う列（`GridLength::STAR` など）が要る。列の幅を均等にするか、中身の長さで比を付けるかは設計で決める。
- テーマに合わせて替わる色は `ThemeBrush` の 8 つだけ（`CardBackground`・`CardStroke`・`Accent` など）。明るい画面と暗い画面の両方で見分けられるかは要調査。
- 文字の選択は部品ごとに効く。塊をまたぐ選択はできないので、仮 A15 と合う。

### 3.3 Requirement 3（画像）

| 要件 | 今ある物 | 差 |
|---|---|---|
| 3.1・3.8〜3.10 | `Image::source` に `ImageSource::encoded`（または `Image::image_data`）・`stretch`・`max_width`・`automation_name` | 足す |
| 3.2・3.3 | 符号化された字を戻す関数は無い。`points_outside` は `areka-parsers` の非公開 | 足す |
| 3.4 | 実の場所を比べる先例 `crates/areka/src/reactor/icon_image.rs` の `resolve` | 在る形を写せるが、5.3 の穴がある |
| 3.5・3.6 | 形式と画素数を読む公開の口は無い | 足す（下の表） |
| 3.7 | `Image::on_failed` が在るので、OS が展開に失敗した画像も代わりの文字に替えられる | 足す |

- **元の大きさは、描くためにも要る**。縦に積んだ中の `Image` を比を保って出すと、幅いっぱいまで拡大される。「元の大きさより大きく出さない」（要件 3.8）には、`max_width` に「画素の幅 × 拡大率」を渡す。画素数の確かめで読んだ幅をそのまま使える。
- `EncodedImage` は `Arc<[u8]>` を写さずに受ける。`api.rs` は `windows_reactor` の型を出せないので、`Arc<[u8]>` と幅・高さで運び、窓の部品の中で包む。
- 上流のソースのコメントによると、WinUI は部品が画面に載ってから流し込むと、出す大きさで展開する。窓を広げたときや拡大率を上げたときに展開し直すか（ぼやけないか）は要調査。

**画素数を展開の前に知る方法**

| 方法 | 触る所 | 良い点 | 悪い点 |
|---|---|---|---|
| **(a) 見出しを手で読む** | 新しい関数 1 つ（PNG は `IHDR` の決まった位置、JPEG は印をたどって `SOF` の縦横。30 行ほど） | 依存も COM も要らない。**読んだバイト列そのものを判定して、同じバイト列を描く**ので、判定と描画の間にファイルを差し替えられない。純粋な関数としてテストできる | JPEG の印のたどり方を自分で持つ |
| (b) `WicDecoderArm` | `crates/areka-emo-atlas` に、寸法だけを答える口を足す。今の公開の口は画素まで展開する | OS の読み手と同じ答えになる | 読み込みのスレッドで COM の初期化が要る。ファイルの道で開くので、描くバイト列とは別に読む。同じウェーブの `balloon-append-tags` がこのクレートの `lib.rs` を触る |
| (c) `image` クレートの `jpeg` | `Cargo.toml` の機能 | 実績のある読み手 | `zune-jpeg`・`zune-core` が増え、「足すのは Markdown を読むクレートに限る」に反する |

推すのは (a)。JPEG の回転の情報（EXIF）を WinUI が効かせるかは要調査（効かせるなら縦横が入れ替わり、`max_width` がずれる）。

### 3.4 Requirement 4（リンク）

**上流の `RichTextHyperlink` では要件を満たせない**。上流は、`Hyperlink` を作って `SetNavigateUri` を呼ぶだけで、押した知らせを登録しない（`src/native/winui/mod.rs` の `set_rich_text_blocks`）。押すと WinUI が自分で OS の既定のアプリへ渡すので、areka の開く処理を通らず、記録も残らない（要件 4.5・4.10）。文の中の要素なので、重ねたときの説明も読み上げの名前も付けられない。行き先が URL として読めないと `Uri::CreateUri` が失敗し、上流の中で panic になる見込み（版を上げるときの確かめの手順〔`tech.md`〕に、上流の `drain` の中の失敗がプロセスを止めるとある）。

`HyperlinkButton` は次のとおり満たす。

- `navigate_uri` を渡さず `on_click` だけを付ければ、勝手に開かない。
- `content` に `TextBlock` を入れられるので、折り返しと拡大率が効く。
- `automation_name` と説明（`TooltipExt::tooltip`）を付けられる。
- Tab と Enter の操作は部品が持つ（実機で確かめる）。

**開く処理**: 台本の `\j[URL]` と同じ `Target::Url`・`Target::Mail` が `crates/areka-session/src/readme/destination.rs` に在り、失敗の記録も `execute` が残す。新しい種類は要らない。差は 2 つ。

1. **見える範囲**: `destination` と `opener` は `areka-session` の中だけで見える。本体から呼べる公開の関数を `readme.rs` に 1 つ足す。そこで `http`・`https`・`mailto` だけを通せば、Markdown の側の絞りと 2 重になる。`\j` の判定 `classify` は `file:///` も通すので使わない。
2. **どちらの入口か**: `submit` は押した時点の席のゴーストを引く。ゴーストが終わった後は `no_ghost` で捨て、切り替わった後は新しいゴーストの名前を記録するので、要件 4.5 と 4.11 に反する。`submit_for_talk` は「実行するゴースト」（`TalkRunner`）を受け取るので合う。窓を頼む時点で `TalkRunner` を組んで控えておき、押されたときに渡す。

### 3.5 Requirement 5（拡大率・名前・文字コード）

- 拡大の口は上流に無い（`ScrollViewer`・`ScrollView` とも）。文字の大きさに率を掛ける形なら、要件 5.3 の「幅で折り返し直す」も満たせる。`ScrollViewer` の拡大は折り返しを変えないので、口が在っても要件には合わない。
- 読んだ文字コードの名前は `DecodedReadme::encoding` に在る。
- ファイルの名前は、探した綴り（`readme.md`）と実際の綴り（`README.md`）が違うことがある。実際の綴りを出すなら、実の場所を引いた結果から取る。
- 文章の窓は「バージョン情報」も使う。下の表示と拡大率は、記述に指定があるときだけ出す。
- 設定の窓の実機の確かめ（2026-12-20）で、`ComboBox` の一覧が開いているときの Esc は一覧だけを閉じた。要件 7.7 の後半はこの結果と合う。

### 3.6 Requirement 6・7・8

| 要件 | 差 |
|---|---|
| 6.1・6.2 | 足す。リンクの形の確かめも、画像の確かめも、文字の判定をファイルに触る前に終える（5.3） |
| 6.3・6.4 | `pulldown-cmark` が `Html`・`InlineHtml` を別に届けるので落とせる。`<br>` も落ちる |
| 6.5〜6.7 | 足す。上流の部品の深さの上限は 128 段で、入れ子を 16 段で切れば届かない。塊を入れ子の木でなく「段数を持つ平らな列」で運べば、深さの心配が無くなる |
| 6.9 | 在る形を広げる。`load_or_empty` が panic を受けて空の記述を送る。Markdown の処理だけを同じように包み、失敗したら字のまま出す |
| 7.1 | 読むことと塊への直しは今のスレッドで行う。画像の展開は WinUI が別のスレッドで行う見込み（要調査） |
| 7.3 | 要調査。3 つのタブの中身を開いた時に全部作るので、塊の多い説明書では部品を作る時間が効く。選ばれたタブだけを作る形もある |
| 7.6 | `replaces` が記述を全部比べるので、画像のバイト列を記述に入れれば、画像だけが変わったときも差し替わる |
| 8.4 | `TempPath`（`temp-path-kit`）が在る。ジャンクションを作る先例は `crates/areka-update/src/testkit.rs` |
| 8.6 | 筋書き `AREKA_REACTOR_TRIAL=readme` は在る。起こす前に `readme.md` を置けば、`trial.rs` に触らずに新しいファイルで実機の試験を書ける |
| 8.7 | `tools/test-all.ps1 -License` が `THIRD-PARTY-NOTICES.md` を作り直す |

## 4. 名前の順と、約束のファイル

### 4.1 要件 1.6 の「2 つの順」と「1 つの順」

**今の関連付けの道**: `open_from_world` が候補の最初に在るものを `opener::submit` へ渡す。`os_port.rs` は、実在するファイルなら先に拡張子の関連付けを引き、無ければ 1155 を返す。`execute` が `error!` を 1 行残し、画面には何も出ない。つまり、Windows App Runtime も `.md` の関連付けも無いパソコンで `readme.md` を先にすると、今は開く「えも？？」の説明書が開かなくなる。

| | 2 つの順（今の要件） | 1 つの順 |
|---|---|---|
| 変える本番のファイル | `readme_names.rs`・`areka-session/src/readme.rs` | `readme_names.rs` だけ |
| 変え方 | 候補は窓の順（md → txt）で持ち、`open_from_world` だけが逆から探す。キーがあるときは候補が 1 つなので順は効かない | 並びを替える |
| 期待値が変わるテスト | `readme_names_tests.rs`・`catalog_tests.rs` の 2 本・`readme_tests.rs` の 2 本 | 左に加えて `readme_script_e2e_tests.rs` の 1 本 |
| Runtime も `.md` の関連付けも無いパソコン | 今のとおり `readme.txt` が開く | 両方を置くゴーストの説明書が開かない |
| Runtime は無く `.md` の関連付けは有るパソコン | `readme.txt` が開く | `readme.md` が、関連付けのアプリで開く |

差は本番の数行なので、働きで選べる。推すのは 2 つの順。

`catalog_tests.rs` で変わるのは `sample_root_emo2_lists_one_ghost_one_balloon` のゴーストの行と、`readme_file_follows_the_key_then_txt_then_md` の両方を置く場合。「えも？？」のシェルは `readme.txt` だけなので変わらない。`readme_load_tests.rs` の `load_falls_back_to_readme_md_as_plain_text_and_skips_packages_without_readme` は、字のまま出すことを固定しているので書き直す。

### 4.2 触らない約束のファイルと要件

`foundation.rs`・`bridge.rs`・`reactor_thread/{mod,menu}.rs`・`trial.rs`・`reactor_real_run.rs`・`catalog.rs` に触らないと満たせない要件は**無い**。ただし、次の 3 つは扱いを決める。

1. **`reactor_real_run.rs` の試験 1 本が赤になる**。`present_readme_opens_a_one_megabyte_readme_while_the_character_keeps_drawing` は、検体 `emo2` の写しに約 1MB の `readme.txt` を置き、読んだ大きさが 1MB 以上であることを確かめる。`emo2` は `readme.md` も持つので、変更の後は小さい `readme.md` を読み、この確かめが落ちる。環境変数 `AREKA_REACTOR_REAL_RUN` を設定したときだけ動く試験なので、普段の全体テストでは見えない。直し方は、写しの `readme.md` を消す 1 行を足すこと。選べる形は次のとおり。
   - `reactor-cycle-first-open` の持ち主に、この 1 行を頼む。あちらは同じファイルを触る。`readme.md` を消す 1 行は今の順でも害が無いので、先に着地してよい（推す形）。
   - 先に着地した方が直す。この spec が後なら、この spec が直す。
   - **決まり（2026-12-20）**: `reactor-cycle-first-open` が引き受け、その要件 5 に書いた（直しは実装の段で入る）。この spec は `reactor_real_run.rs` に触らない。この spec が先に着地する見込みになったら知らせる。その間の赤は、引き受け手の居る既知の赤として扱う。
2. **`foundation_tests.rs` は触ることになる**。`TextTab` に欄を足すか `text` の型を替えると、`TextTab { … }` と全部の欄を書いている 8 か所（`foundation_tests.rs`・`window/text_tests.rs`・`version_info.rs` に 2 つずつ、`readme_load.rs`・`readme_window_tests.rs` に 1 つずつ）がコンパイルできなくなる。`foundation_tests.rs` は約束の一覧に無いが、`reactor-cycle-first-open` が `foundation.rs` を変える形を選ぶと、このテストも触る見込みがある。この spec の変更は関数 `text_window` の中の数行に収まる。
3. `catalog.rs` の項目の説明「無ければ `readme.txt`」は古いまま残る。`freeshell-install` の着地の後に直すか、持ち主に頼む。

### 4.3 赤になりうる番人

| 番人 | 守ること |
|---|---|
| `areka-reactor` の `lib_tests.rs`「`windows_reactor_is_spelled_only_in_app_and_window_area`」 | 塊を描くファイルは `reactor_thread/window/` の下に置き、項目は `pub(super)` か `pub(in crate::reactor_thread)` までにする |
| 同じファイル「`dependencies_stay_inside_the_boundary`」 | `areka-reactor` に依存してよいのは本体だけ。**Markdown から `areka-reactor` の型へ直す処理は `crates/areka` に置く** |
| 同じファイル「`api_types_are_send_and_owned`」 | 赤にはならないが、足した型を一覧に載せる |
| `temp_path_guard_test.rs`・`sample_path_guard_test.rs` | 一時フォルダと検体は、決められた窓口から引く |
| `cargo deny` | `pulldown-cmark` は MIT、`unicase` は `MIT OR Apache-2.0` で、どちらも許可の一覧に在る |

新しいスレッドは起こさないので、スレッドの役割の表は変わらない。

## 5. 要件の文に関わる穴

### 5.1 リンクと文の切れ目の数に上限が無い（落ちる道）

- 上流は、1 つの窓の部品の数が 65,536 以上、または深さが 128 段を超えると `assert!` で panic する（`src/ir.rs` の `validate_limits`）。この確かめは画面を更新する呼び戻しの中で走り、呼び戻しの中の panic はプロセスを止める（着地済みの `reactor-foundation` の調べ）。**ゴーストごと落ちる**。
- 要件 6.5 は塊を 2,000 個で切るが、塊の定義にリンクが無い。押せるリンク 1 つは部品 2 つ（`HyperlinkButton` と中の `TextBlock`）になる。`<http://a> ` は 11 バイトなので、1 MiB の 1 段落に約 9 万個書ける。
- 塊だけなら、1 つ 4 部品・3 タブでも約 24,000 個で収まる。
- 部品にならない文の切れ目（太字の切り替わりと改行）も、1 つごとに WinUI の物を作る。`*a*b` の繰り返しなら 1 MiB に約 50 万個書け、窓を描くスレッドが長く止まる見込み。
- **直す案**: 要件 6.5 に「押せるリンクは塊として数える」「1 つのタブの文の切れ目は 20,000 個まで」のような上限を足す。値は実機で測って決める。

### 5.2 画像のファイルの大きさの合計に上限が無い

- 要件 3.6 は 1 枚 16 MiB と、画素の合計 6,400 万で切る。画素が 1 つで 16 MiB ある PNG（余分な情報を詰めたもの）を 2,000 枚指すと、画素の上限にかからずに約 31 GB を読もうとする。同じ 1 枚を 2,000 回指しても起きる。
- **直す案**: 1 つのタブで読む画像のファイルの大きさの合計にも上限を置く（例: 64 MiB）。同じファイルは 1 度だけ読み、画素数は出す回数だけ数える（上流は、出す所ごとに展開する）。

### 5.3 リンクの先がネットワークのとき、確かめるだけで通信する

- 説明書のフォルダの中に、`\\server\share` を指すシンボリックリンクがあると、`canonicalize` がそれをたどって OS がそのサーバーへつなぎに行く。要件 3.4 の「解いた後の場所が中に無ければ読まない」を先例（`icon_image.rs`）の形で作ると、要件 6.1 の「通信をしない」を破る。areka が展開した `.nar` から入る道は見ていない。手で置いたゴーストでは起こりうる。
- **直す案**: 説明書のフォルダより下にリンクかジャンクションが 1 つでもあれば、先をたどらずに断る。要件 3.4 より厳しくなるので、要件の文を替える（推す）。文を替えないなら、下の階層を 1 つずつ見て、リンクの先の綴りがネットワークでないことを確かめてから進む。
- 綴りの判定（`\\` で始まる・ドライブ名・`..`・装置の名前）は、ファイルに触る前に終える。装置の名前の一覧は `crates/areka-nar/src/names.rs` に在るが非公開。

### 5.4 脚注の書き方が消える

- 要件 2.12 は脚注を「書かれた字のまま」出す。ところが CommonMark だけで読むと、`[^1]: 補足の文。` の行は**リンクの参照の定義**として読まれ、画面から消える（間に空白の無い日本語の文はこの形に当たる）。本文の `[^1]` は `^1` という文字のリンクになる。
- **直す案**: `pulldown-cmark` の脚注の読み取りを有効にし、届いた脚注を元の字で出す。要件の文はそのままでよい。打ち消し線とチェックの付く箇条書きは、有効にしなければ字のまま残る。

### 5.5 日本語の太字が効かない書き方

- CommonMark の決まりでは、`**「重要」**です` のように、閉じの `**` の前が記号で後ろが字のとき、太字にならず `**` がそのまま見える。日本語の説明書ではよくある書き方。
- `pulldown-cmark` の開発中の枝には、日本語向けに緩める選択肢 `ENABLE_CJK_FRIENDLY_EMPHASIS` が在る。公開版 0.13.6 には無い。
- 要件 2.1 のとおり CommonMark に従えば、この見え方になる。SSP の見え方を測り、今は受け入れるか決める。

## 6. `pulldown-cmark` の形

- 公開版の最新は 0.13.6（2026-10-30）。`default-features = false` なら、要るのは `bitflags`・`memchr`・`unicase`。前の 2 つは `Cargo.lock` に在るので、**増えるのは `pulldown-cmark` と `unicase` の 2 つ**。`unicase` は `pulldown-cmark` が引くもので、直に書く依存は 1 つのまま。
- 表は `ENABLE_TABLES` で読める。足りないマスは見出しの数まで補われるので、書かれた字より塊が多くなる。塊の上限に達した所で読むのをやめれば、数は増え続けない。
- **そのまま書かれた URL は拾わない**（仮 A11 に要る）。届いた文の中から自分で探す。文は `_` などの所で切れて届くので、隣り合う文をつないでから探す（上流の `TextMergeStream` か同じ形）。
- `<a@b.c>` は種類が `Email` で届き、行き先に `mailto:` が付いていない。補わないと、要件 4.7 でただの字になる。
- 1 つだけの改行は `SoftBreak` として届くので、改行にも空白にもできる（仮 A5 はどちらでも作れる）。
- 行き先の `%20` は戻されずに届く。要件 3.2 は自分で戻す。

## 7. 作り方の候補

### 案 A: 今のファイルだけを広げる

`text.rs` に塊の描画を、`readme_load.rs` に Markdown と画像の処理を書く。

- ✅ ファイルが増えない
- ❌ `text.rs` がタブと塊と拡大率を全部持つ
- ❌ Markdown の処理が説明書のファイルに入り、「説明書に限らない形」（Boundary）に反する

### 案 B: Markdown 用の窓を新しく作る

- ✅ 今の文章の窓に触らない
- ❌ 新しい仕事の種類が要り、`bridge.rs`・`foundation.rs`・`reactor_thread/mod.rs` を変えることになる。**ウェーブの約束で取れない**
- ❌ タブ・Esc・前へ出す処理・窓の取っ手の控えが 2 つになる

### 案 C: 今の窓を広げ、描く部品と Markdown の処理は新しいファイルに置く（推す）

- `api.rs`: 塊の型、`TextTab` の中身（字のまま／塊の列）、下の表示の指定、リンクを押した知らせ
- `reactor_thread/window/` の新しいファイル: 塊の列を部品へ直す関数。`text.rs` はタブ・拡大率・下の表示を持つ
- `crates/areka/src/` の新しいモジュール（`menu/` の外）: Markdown から塊への直し・リンクの絞り・画像の絞り。どれも窓なしでテストできる
- `readme_load.rs`: 名前で道を分け、上のモジュールを呼ぶ
- ✅ 線と土台に触らない。Markdown を知るのは本体だけになる
- ✅ 利用条件の窓が後で同じモジュールを呼べる
- ❌ `TextTab` を書いている 8 か所の直しが要る

Markdown の処理を `areka-parsers` に置く形もある。その場合、`areka-parsers` は `areka-reactor` の型を使えないので、塊の型を 2 つ持って写すことになる。使う側が本体だけの今は、本体に置く方が小さい。

## 8. 規模とリスク

- **規模: M**。窓・線・開く処理・文字コードは在り、新しく書くのは純粋な処理と、部品を並べる所が中心。
- **リスク: 中**。形は先例のとおりだが、上流の部品の見え方と速さは実機でしか分からない。落ちる道（5.1）は上限で塞げる。

設計の前に小さく測ると手戻りが減るのは、塊 2,000 個とリンクを上限まで置いた窓が開くまでの時間と、表の折り返しの 2 つ。

## 9. 要調査として残すもの

**SSP で測るもの**（要件の「SSP を測って決める」に足すもの）

1. 脚注の行 `[^1]: 補足の文。` の出方（5.4）
2. `**「重要」**です` の太字（5.5）
3. 表のマスの中と文の途中の `<br>` の出方。要件 6.3 では落とすので、前後の文がつながる

**実機で測るもの**

4. 塊とリンクの上限いっぱいの説明書を開く時間と、その間のキャラクターの動き。5.1 の値を決める
5. 画像の展開がどのスレッドで走るか。拡大率と窓の幅を変えた後の鮮明さ。EXIF の回転
6. `Grid` の列の幅と折り返し、`ThemeBrush` の色の見分けやすさ（明暗の両方）
7. 塊のタブの中の部品を選んでいるときの Esc と、`HyperlinkButton` の Tab・Enter
8. 拡大率を変えたとき、読んでいた位置が保たれるか（要件に決まりが無い）

## 10. 討議と設計で決めること

**要件の文が変わるもの**

1. 要件 6.5: 押せるリンクと文の切れ目にも上限を置く（5.1）。推す: 置く
2. 要件 3.6: 画像のファイルの大きさの合計に上限を置き、同じ画像の数え方を書く（5.2）。推す: 置く
3. 要件 3.4: リンクとジャンクションを通る画像を、先がどこでも断るか（5.3）。推す: 断る
4. 要件 2.4・2.12: 日本語の太字を CommonMark のまま受け入れるか（5.5）。推す: SSP の結果を見て、今は受け入れる
5. 要件 1.6: 名前の順を 2 つ持つか（4.1）。推す: 2 つ。今の要件のままでよい
6. 要件 5.1: ファイルの名前を実際の綴りで出すか（3.5）。推す: 実際の綴り
7. Adjacent expectations・要件 8.5: `reactor_real_run.rs` の 1MB の試験の直しを誰が受け持つか（4.2）。推す: `reactor-cycle-first-open` に 1 行を頼む

**設計だけで決めるもの**

8. 作り方は案 C でよいか（7 章）
9. 画素数は見出しを手で読む形でよいか（3.3）
10. 塊を平らな列で運ぶか、木で運ぶか（3.6）。平らな列なら上流の深さの上限に届かない
11. リンクを押した知らせに、行き先の字を載せるか番号を載せるか。番号なら、窓の中身が差し替わった直後の押しを見分ける印も要る
12. `TalkRunner` をどこに控えるか（3.4）
13. 3 つのタブを全部作るか、選ばれたタブだけを作るか（3.6）
14. 脚注を元の字で出す作り方（5.4）と、そのまま書かれた URL の探し方（6 章）
15. 表の列の幅の分け方（3.2）

## 11. SSP 2.9.46 の測りと正典の読み直し（2026-12-20）

brief が「要件の議題の前に SSP で測る」とした項目の答え。開発者の SSP とは別に、読み取り専用の SSP（`--option readonly --sstp-listen 9931 --ghost <検体>`）を起こして測った。検体は `target\` の下に作った、descript に `readme` の無いゴースト。候補の順は、全部の名前を 1 つのフォルダに置き、出たファイルを消しては開き直す形で測った。

### 名前の候補と順（実測）

`readme.md` → `read me.md` → `readme.markdown` → `ghost\master\readme.md` → `readme.rtf` → `read me.rtf` → `readme.txt` → `readme.1st` → `read me.txt` → `README`（拡張子なし）→ `お読みください.txt` → `はじめにお読みください.txt` → `ghost\master\readme.txt`

- descript の `readme` が在るときはそのファイルを出す（`doc/my.md` のような下の階層も出る）。**そのファイルが無いときは、上の候補へ落ちる**（`readme,none.txt` と書き、`readme.md` を置いた検体で `readme.md` が出た）。areka は今、キーの指すファイルだけを探す。
- SSP のヘルプ（https://ukatech.shillest.net/ukadoc-ssp/about/information/ ）も「descript.txt の readme で指定したファイルを探し、なければ readme.md・readme.rtf・readme.txt・お読みください.txt などの名前のファイルを探します」と書く。

### 正典（ukadoc）

brief の「ukadoc に Markdown の語は無い」は古い。今の ukadoc の「全体の構成」（https://ukatech.shillest.net/ukadoc-spec/manual_directory.html ）は次のとおり書く。

> readme.txtの代わりにreadme.mdを使用することができ、その場合はMarkdown形式を解釈して文字サイズや表などの装飾つきで表示される。

> 1行目にcharset,UTF-8と書いておくか、BOMを含んでおけばShift JIS以外も使える。

画像は「画像パスが相対パスで、ゴーストの中に実際にファイルが存在し、かつPNGかJPEGの場合のみ」。brief の決まりと同じ。

### 描き方（実測）

| 書き方 | SSP の出し方 |
|---|---|
| 見出し 1〜4 | 太字で、だんだん小さくなる |
| 段落の中の 1 つだけの改行 | **改行として出る** |
| 太字・斜体・打ち消し線 | それぞれの形で出る |
| 行内コード | 下線。等幅ではない |
| コードブロック | 字下げだけ。等幅でも地の色つきでもない |
| 引用 | 字下げだけ |
| チェックの付く箇条書き | ☑・☐ |
| 番号つき（3 から） | 3 から数える |
| 表 | 罫線つき。見出しの行は太字・左右中央の寄せも効く |
| `[文字](URL)` | **「文字 (URL)」に開き、URL だけが押せる**。文の途中に残る |
| そのままの URL・`<URL>` | 押せる |
| 相対リンク・`#`・`file:` | 「文字 (行き先)」の字 |
| 文の途中の画像 | 文の途中に出る |
| 無い画像・外の画像 | 「代わりの文字 (指し先)」の字 |
| 生の HTML | **タグも中の文も字のまま見える** |
| `**「重要」**です` | 太字になる（CommonMark の決まりでは `**` が字のまま残る） |
| 脚注 `[^1]` と `[^1]: 補足の文。` | どちらも字のまま |
| 文の途中と表のマスの `<br>` | 字のまま |
| `&amp;` | 字のまま（`&` にならない） |

### 文字コードと窓（実測）

- `readme.charset` は md にも効く。UTF-8 の md に `readme.charset,Shift_JIS` と書くと字が化けた。キーが無ければ、UTF-8 も Shift_JIS も正しく読めた。
- **1 行目の `charset,UTF-8` は、本文に出ない**。areka の説明書の読み方（`decode_readme`）はこの行を見ず、字のまま出す。利用条件の読み方（`crates/areka/src/install/terms.rs`）は、この行を本文から外している。
- 拡大率は 50・75・100・125・150・200・300・400%。窓の下の端に、ファイルの名前・拡大率・文字コードが並ぶ。

### 測りで答えの出たもの

- 9 章の 1〜3 は上の表のとおり。
- 要件の仮の答えのうち、A5（1 つだけの改行）・A10（「文字（URL）」）・A11（そのままの URL）・A18（`readme.charset`）は、SSP と同じと分かったので仮の印を外した。
- 10 章の 4 は「SSP の結果を見て」が推す根拠だった。SSP は太字にするので、受け入れずに太字で出す形を議題に載せる。作り方の候補は、読んだ後に字のまま残った `**…**` の組を太字へ直す処理（逃がした `\*` は原文の位置で見分ける）。`pulldown-cmark` の新しい版を待つ必要は無い。

### 設計に回す事項の追記

- 16. 1 行目の `charset,` の指定を読む所。`decode_readme`（`crates/areka-parsers/src/charset/readme.rs`）に足せば、字のままの説明書にも効く。SSP で 1 行目と `readme.charset` が食い違うときの勝ち負けは測っていない。

## 12. 討議の結果（2026-12-20）と設計への申し送り

10 章の「要件の文が変わるもの」1〜7 はすべて決まり、要件に入れた（答えは requirements.md の「討議で決めたこと」）。5.5 の日本語の太字は、受け入れずに太字で出す。5 章の A 番号と「仮」の語は、決まる前の書き方のまま残してある。

設計で決めるのは、10 章の 8〜15、11 章の 16 と、次のもの。

- 17. `readme` の指すファイルが無いときに候補の名前へ進む形。`readme_candidates` が「キーの値、続けて 9 つの名前」を返せば、呼ぶ側の `catalog.rs`（触らない約束）を変えずに済む見込み。関連付けの道だけは、キーの値を先頭に残したまま、後ろの 9 つを Markdown でない名前が先の順に組み直す（4.1 の「逆から探す」では足りない）。
- 18. かっこの隣の `**` を太字へ直す所と、逃がした `\*` の見分け方（11 章）。
- 19. 塊の終わりのリンクの字を文から省いたとき、前に残る字（「配布サイト：」など）と、すぐ下の押せるリンクの並べ方。
- 20. HTML の塊から文だけを取り出す読み方。塊の中身は Markdown として読み直さず、字として出す見込み。タグの切れ目と `<script>`・`<style>`・コメントの終わりを、閉じ忘れがあっても止まる形で読む。
- 21. 上限の数を置く 1 か所と、実機で測る検体（要件 6.11・6.12）。

## 13. 設計の調べと決め（2026-12-20・`/kiro-design`）

調べの種類は拡張（今ある窓に足す）。見たのは areka のソース・`windows-reactor` 0.101.0 のソース・`pulldown-cmark` v0.13.6 のタグのソース・検体 3 つの `readme.md`。ビルド・テスト・起動はしていない。使ったスキルの決まりは `kiro-spec-design`（調べ・まとめ・審査の門）と `japanese-writing`（文の書き方）。

### 新しく分かったこと

- **かっこの隣の `**` は、読んだ後に残りを組にする形では直らない**（12 章の 18 の見込みを改める）。`**「重要」**です。これは**「別」**です` では、`pulldown-cmark` の `delim_run_can_open`・`delim_run_can_close`（`firstpass.rs`）の決まりで、2 つ目の `**` が始まり、3 つ目が終わりになり、間の「です。これは」が太字になる。読む前に `**` とかっこの間へ印の文字を挟めば、4 つとも正しく組になる。印は U+FDD0（文字として使われない番号）で、`puncttable.rs` の記号の表に無いことを確かめた。逃がした `\*` は直前の `\` で見分けられ、原文の位置は要らない。
- **`README`（拡張子なし）を候補に足すと、`readme` という名前のフォルダを説明書と取り違える**。`areka-session` の `ReadmeWiring::existing` が `exists()` を使うため。`is_file()` に替える。`catalog.rs` は前から `is_file()`。
- **`catalog.rs` に触らずに 1.1・1.2 を満たせる**（12 章の 17 の見込みのとおり）。`readme_path` は候補を前から見て在るものを返すだけなので、`readme_candidates` の中身を替えれば効く。ただしキーの値を返す口が無いので、落ちたときの警告（要件 1.8）は読み込みのスレッドで descript を読み直して出す。
- **期待値の変わるテストがもう 1 本在る**。`catalog_tests.rs` の `readme_falls_back_to_readme_txt_only_when_present` は「キーの指すファイルが無ければ説明書は無し」を固定している。要件 1.2 で `readme.txt` へ進むようになる。
- **画像のパスの判定は、今ある関数で足りる**。`areka-nar` の `is_valid_one_level_name` が、`:`・`..`・装置の名前・使えない字・終わりの空白とドットを全部断る。パスを `/` と `\` で分けて 1 つずつ通せばよい。公開の印を付けるだけで使え、`freeshell-install` が触るファイルではない。
- **ジャンクションの見分けは std で足りる**。`std::fs::symlink_metadata` の `is_symlink()` はジャンクションにも真を返す（`crates/areka-user-data/src/copy.rs` が同じ使い方で、`copy_tests.rs` が確かめている）。OneDrive の置き場の印は真にならないので、OneDrive の中のゴーストの画像は断られない。
- **`<a@b.c>` の行き先に `mailto:` は付かない**（`scanners.rs` の `scan_email`）。自分で補う。
- **`RichTextBlock` に字の太さと寄せの口は無い**。見出しの中の太字は見出しの太字と見分けがつかず、表の寄せは出せない。
- **塊 1 つの部品は多くて 9 つ**（箇条書きの項目の中の、1 マスだけの表にリンクが在るとき）。2,000 × 9 × 3 = 54,000 で、上流の上限 65,536 に届かない。

### まとめの 3 つの見方

- **1 つにまとめたもの**: 押せるリンクを独立の塊にした。数え方（要件 6.5）と並べ方（4.3）が同じ列で済む。表のマスの中も同じ塊の列にしたので、描く関数は 1 つ。リンクを開いてよいかの判定は、塊へ直す時と開く直前の両方で同じ `classify_link` を呼ぶ。
- **作るか使うか**: Markdown の読み取りは `pulldown-cmark`。画像の寸法は手で読む（COM も依存も要らず、判定したバイト列をそのまま描ける）。開く処理・記録・線・知らせは今あるものを使う。
- **やめたもの**: 塊の木・選ばれたタブだけを作る仕組み・テーマの色を追う仕組み・リンクの番号と見分けの印・下の端の表示の専用の型（文 1 つで足りる）・知らせに窓の鍵を載せること・表の寄せ。

### 実機の測り

（実装の段で、日付つきで書き足す）

## 14. 設計の検証で測ったもの（2026-12-20）

`pulldown-cmark` v0.13.6 を、リポジトリの外の捨てのプログラムで動かした（最適化 `z`・選択肢は設計と同じ 3 つ）。

| 説明書の形 | 大きさ | 行の頭の幅 | 深さ | 時間 |
|---|---|---|---|---|
| `>` を文書の半分まで並べ、残りは短い行 | 1 MiB | 約 52 万 | — | 408 秒 |
| 1 行に `- ` を 200 個ずつ、字下げで積む | 1 MiB | 20,400 | 20,400 | 4.4 秒 |
| `>` 250 個の行をくり返す | 1 MiB | 250 | 251 | 0.007 秒 |
| `>` 250 個の後に短い行 | 1 MiB | 250 | 251 | 0.19 秒 |
| `- ` 125 個の後に短い行 | 1 MiB | 250 | 250 | 0.20 秒 |
| `- ` 125 個の後に空行 | 1 MiB | 250 | 250 | 0.024 秒 |
| タブで 63 段まで積み、残りは空行 | 1 MiB | 250 | 126 | 0.027 秒 |

2 行目の形は 1 行の記号が 200 個なので、`design-validation.md` の直し方「1 行に 256 個まで」では止まらない。記号の数でなく、空白も含めた幅で切る形にした。
