# ギャップ分析: balloon-font-file

- 調べた日: 2026-12-23。対象のコードは `origin/main`（`e563434`）と同じ内容の作業木。
- 調べ方: コードの読み取りと、Web 検索で得た Microsoft Learn の抜粋。`learn.microsoft.com` の本文はこの環境から開けなかった。抜粋だけで確かめた事には「抜粋」と書く。
- Windows での組み立て・テスト・測定はしていない。測っていない事には「未測定」と書く。
- パスの略記: `emo-text/` は `crates/areka-emo-text/src/`、`runtime/` は `crates/areka-runtime/src/`。

## 1. 要点

- 名前から書体を決める所は `FontCatalog` 1 つにまとまっている。ファイルを読む口をここへ足せば、`font.name`・`\f[name]`・計測・描画の全部に届く。
- ただし、書式と行の区間に渡しているのは家族名だけで、フォント集を渡す所が無い。フォント集を渡し忘れると、エラーにならずにインストール済みの書体で表示される。直す所は、文字の層の 2 か所（`try_create_format` と `apply_font_ranges`）と、その外の 1 か所（`char_width` の計測）である（2.2）。
- 家族名だけを鍵にしている控えと比較が 2 か所ある（字の幅の控え・区間の書体の比較）。同じ名前の別のフォントを取り違えるので、要件 4.3 のために鍵を足す。
- `FontCatalog` は場所ごとに作られ、拡大率の変化などで作り直される。警告を 1 度にする要件 6.4 と、読み直しまで中身を保つ扱いのために、読んだフォントと警告の覚えは `TextLayerRuntime` が持つ必要がある。
- 規模は M（9〜12 タスク。brief の見積もりの範囲）、リスクは中。Windows で測る 8 件のうち、骨組みに響きうるのは読み込みに掛かる時間だけで、長ければ先読みの道が増える（10 章）。

## 2. 今のコード

### 2.1 名前から書体が決まるまで

| 段 | 場所 | 動き |
|---|---|---|
| `font.name` を候補の列にする | `emo-text/draw.rs:195-263` | カンマで切り、前後の空白を取り、空の候補を捨てる |
| `\f[name,…]` を候補の列にする | `emo-text/look.rs:950-971` | 書いたまま保つ。空白も空の候補も残る |
| 候補を試す | `emo-text/draw_catalog.rs:207-249`（`face_for`） | ファイルの候補は警告して飛ばす（218-226）。ほかは家族名、GDI の名前の順に引く（228-232） |
| バルーンや箱の既定の書体 | 同 257・273（`face_or_default`・`pick`） | 全滅なら ＭＳ ゴシック |
| 区間の書体 | 同 263（`face_or`） | 全滅なら、そのバルーンや箱の書体 |

結果の型は `FontFace { family, weight, stretch, style }`（`draw_catalog.rs:54-60`）で、どのフォント集の書体かを表す欄が無い。

`FontCatalog::new` の本番の呼び手は 2 か所ある。

- `emo-text/actor_decoration.rs:70`（`build_actor_render`）: 文字の場所ごとに 1 つ作り、計測器と描画器が共有する。
- `emo-text/draw_metrics.rs:128`（`DWriteMetrics::new`）: 注記は「本番の呼び手は 0」とするが、`runtime/frame/balloon_props_install.rs:178` が本番で呼んでいる。

`viewbox_draw.rs:172` はテストだけの口である。

### 2.2 フォント集を使う所

| 場所 | 今の動き | 同梱フォントで要る変更 | 直さないとどうなるか |
|---|---|---|---|
| `draw.rs:399-407`（`try_create_format` の `CreateTextFormat`） | フォント集に `None` を渡す | 書体の持つフォント集を渡す | 同じ家族名の書体がインストール済みならそれで、無ければ代わりの書体で表示される |
| `draw.rs:359`（`text_format`）の呼び手 `draw_metrics.rs:155`・`viewbox_draw_render.rs:562,567` | `pick` の結果で書式を作る | `try_create_format` を直せば届く | 同上 |
| `draw_metrics.rs:301`（`probe_format_for`） | 区間の書体で計測用の書式を作る | `try_create_format` を直せば届く | 計測だけ別の書体になり、折り返しと描画がずれる |
| `viewbox_draw_decoration.rs:215-222`（`apply_font_ranges`） | 家族名が違うときだけ `SetFontFamilyName` を呼ぶ | `SetFontCollection` も呼ぶ。比較にフォント集の違いを入れる | 下の「両方向で要る」を参照 |
| `draw_metrics.rs:551-608`（`measure_font_metrics`） | 書式の `GetFontCollection` から引き、取れなければインストール済みの書体の集まりを使う | 変更なし。書式に正しいフォント集が入っていれば足りる | — |
| `runtime/frame/balloon_props_install.rs:167-187`（`MeasureTools::make_tool`） | 自分用の `FontCatalog` を作り、プロパティ `char_width` を測る | 探す場所と読んだフォントを渡す | `char_width` だけが別の書体の幅になる。同じ候補の警告も 2 回出る |

`apply_font_ranges` の変更は両方向で要る。

- バルーンがインストール済みの書体で、区間が同梱フォントのとき: 区間へ同梱フォントのフォント集を渡す。
- バルーンが同梱フォントで、区間が `\f[name,メイリオ]` のとき: 区間へインストール済みの書体の集まりを渡す。渡さないと、同梱フォントのフォント集の中からメイリオを探して見つからない。

字形・色つきの字・下線は、行の TextLayout が渡す字形の走りの `fontFace` を使う（例: `viewbox_draw_underline.rs:468-479`）。書体を引き直す所は無いので、変更は要らない見込みである。

`crates/wintf` のラベルなどもフォント集に `None` を渡す（`wintf/src/ecs/widget/text/draw_labels.rs:103`）。バルーンの文字ではないので対象外。

### 2.3 家族名だけを鍵にしている所

| 所 | 場所 | 起きること |
|---|---|---|
| 字の幅の控え `ProbeCond` | `emo-text/draw_probe_cache.rs:70-103` | 控えは `TextLayerRuntime` に 1 つで、バルーンを替えても残る（`actor.rs:253,391`）。同じ家族名の別のフォントや、読み直しで中身が変わった同じファイルに、前の幅を返す |
| 区間の書体の比較 | `viewbox_draw_decoration.rs:215` | 家族名が同じだと切り替えの呼び出しを省き、別のフォントの字形で描く |
| 計測の鍵 `FontKey`・書式の鍵 `FormatKey` | `look.rs:204`・`viewbox_draw.rs:79` | 鍵は候補の列。場所ごとの描き手の中だけで使うので、探す場所が替わるときに描き手を作り直せば取り違えない |
| 候補の列の覚え `memo` | `draw_catalog.rs:121` | 台詞の切れ目で空になる（`forget_talk`）。ファイルの中身までここに置くと、台詞ごとに読み直す |

`ProbeCond::new` は `FontFace` の欄を全部ほどいている（`draw_probe_cache.rs:88-94`）。`FontFace` に欄を足すとここがコンパイルエラーになり、直し忘れない。鍵に足す値はパスではなく、読み込むたびに変わる番号にする。パスでは、読み直しで中身が変わったことを見分けられない。

### 2.4 探す場所を文字の層へ渡す道

| 物 | 今 |
|---|---|
| 箱の探す場所 | `runtime/shell_box_assets.rs:124` がシェル、`ghost/master` の順で作り、`assets.rs:428` → `ShellBoxAssets::hand_to`（48-74）→ `TextLayerRuntime::set_box_layout` → `box_font_dirs`（`emo-text/actor_box.rs:128,142`）まで届く。読む本番の呼び手は 0 |
| 普通のバルーンのフォルダ | 文字の層へ渡していない。渡すのは名前だけ（`runtime/frame/attach.rs:518`・`frame/switch.rs:840` の `set_balloon_label`） |
| 起動とスコープの追加で使える値 | `assets.rs:550` 付近の `balloon_root`。`BalloonScopeAssets` に欄を足せば `attach.rs` の装着まで届く |
| 切り替えで使える値 | `switch.rs:807`（`finish_balloon`）の `target.dir`。`switch.rs:617` が同じ値を `swap_balloon_sources` へ渡している |
| ゴーストのフォルダ | `model.shiori.dir`（`assets.rs:428`） |

### 2.5 台本を実行するゴースト

- `TalkMeta.runner` は `TalkRunner { name, place: Option<GhostPlace { master, root }> }`（`crates/areka-talk/src/meta.rs:13-60`）。
- 押すのは `crates/areka-kanade/src/schedule/talk_meta.rs:8-18` の 1 か所で、**いつもその kanade 自身のゴーストを押す**。ほかのゴーストや MCP から頼まれた台本でも、`sender` が変わるだけで `runner` は変わらない。
- `TextLayerRuntime` はゴーストの起動ごとに作られる（`runtime/lib.rs:531`）。今の作りでは「台本を実行するゴースト」と「バルーンを表示しているゴースト」は必ず同じになる。
- `place` が `None` になるのは、絶対パスを作れなかったとき（`crates/areka-ghost/src/config.rs:64-81`）と、テストで置き場を渡さないときだけである。
- 文字の層は `TalkMeta` を受け取っていない。`EmoTextSink`（`emo-text/sink.rs:61-73`）は `Clone` を持つので、`begin_talk` が何もしない一括の実装に乗る（`areka-ghost/src/sink.rs:43,53-60`）。emo-text は `areka-ghost` に依存していない。
- 受け口を包む前例は `runtime/scope_cue.rs` の `ScopeGate` にある。`begin_talk` を内側へ渡す。

### 2.6 切り替えと読み直し

| 出来事 | 文字の描き手 | この spec で要ること |
|---|---|---|
| バルーンの切り替え・読み直し | 差し込み口の entity が新しくなり（`areka-emo-present/src/presenter_replace_tests.rs:184-199`）、再追従が違いに気付いて描き手を捨てる（`emo-text/actor_attach.rs:363-409`） | `finish_balloon` で探す場所を入れ替え、読んだフォントと警告の覚えを捨てる。同じフォルダの読み直しでも捨てる |
| シェルの切り替え・読み直し | `set_box_layout` が箱の描き手を全部捨てる（`actor_box.rs:54-64`） | 箱の側だけを捨てる |
| ゴーストの切り替え・読み直し | `TextLayerRuntime` ごと作り直す（`attach.rs:260-262` の注記） | なし |
| スコープの追加 | 装着と同じ道を通る（`runtime/scope_build.rs`） | `BalloonScopeAssets` に欄を足せば届く |
| 拡大率・画面の大きさの変化 | 描き手を捨てる（`actor_attach.rs:407`） | 読んだフォントと警告の覚えは残す |
| 描画の装置の作り直し | 描き手を全部捨てる（`actor_present.rs:180-210`）。DirectWrite の工場も作り直す（`wintf/src/ecs/graphics/core.rs:185`） | 読み込み器の登録先の工場が替わる。読んだフォントを組み直すかを決める |
| `\s` で箱の置き場所が替わる | 箱の登録を外して付け直す（`actor_box.rs:361-400`） | 読んだフォントと警告の覚えは残す |

下の 3 行があるので、`FontCatalog` の `warned`（`draw_catalog.rs:126`）に頼ると、切り替えも読み直しも無いのに同じ警告が繰り返される。

### 2.7 スレッドと寿命

- `FontCatalog` は `Rc` と `RefCell` で持ち、UI スレッドだけが触る（`draw_catalog.rs:20`）。
- バルーンとシェルの資産は別のスレッドで読む（`runtime/switch_assets.rs:176`）。資産を渡した後はファイルを読まない前提である（`assets.rs` の `BootAssets` の説明）。
- フォントを `face_for` の中で読むと、最初に使うフレームで UI スレッドがファイルを読む。日本語のフォントは数 MB から十数 MB になる。掛かる時間は未測定。

### 2.8 再利用できる物

- 相対パスの確かめ: `runtime/shell_cursor_table.rs:337-351` の `candidate_paths`。絶対パス・ドライブ名付き・区切りから始まるパス・`..` を断り、フォルダの順に候補を並べる。要件 2.5 と同じ決まりである。`pub(crate)` で、emo-text から見て上の crate にあるため、そのままでは呼べない。
- `areka_sakura::talk_path::resolve`（`crates/areka-sakura/src/talk_path.rs:39-72`）は、絶対パスと `..` を認め、バルーンやシェルのフォルダを知らない。要件 2.5 にはそのまま使えない。
- 3 つの理由を分けて記録する前例: `runtime/shell_cursor_assets.rs:145-178`（外を指す・見つからない・読めない）。
- 警告を 1 度にする仕組み: `draw_catalog.rs:92-98,281`（`WarnKey` と `first_time`）。
- Windows では `Path` が `/` と `\` の両方を区切りとして扱う。`\f[…]` の中の `\` は `\]` のときだけ特別で、ほかは字のまま残る（`crates/areka-parsers/src/sakura/lexer.rs:405-408`）。`\f[name,fonts\a.ttf]` は `fonts\a.ttf` として届く。

## 3. DirectWrite の口

対応する OS は Windows 11 以降（`.kiro/steering/tech.md:155`）。下の口はどれも Windows 10 の時期に入った物なので、版による分岐は要らない。

### 3.1 読み方の比較

| | 案 1: パスを渡して DirectWrite に読ませる | 案 2: areka が読み、メモリの中身を渡す | 案 3: 自作の読み込み器 |
|---|---|---|---|
| 使う口 | `IDWriteFontSetBuilder1::AddFontFile`、または `IDWriteFactory3::CreateFontFaceReference`（パス） | `IDWriteFactory5::CreateInMemoryFontFileLoader` → `CreateInMemoryFontFileReference` | `IDWriteFontFileLoader` と `IDWriteFontFileStream` を実装する |
| ファイルをつかむか | **資料に記述が見つからない・未測定** | つかまない。読み終えた時点で areka がファイルを閉じる | つかまない作りにできる |
| 使用中の上書き・削除（7.5・7.6） | 未測定。最終更新日時が食い違うと後の操作が失敗しうる（抜粋） | 影響を受けない | 影響を受けない |
| 読めない理由のログ（6.2） | HRESULT だけ | 読み取りの失敗は `std::io::Error`、形式の失敗は HRESULT で分かれる | 案 2 と同じ |
| メモリ | DirectWrite に任せる | ファイルの大きさだけ使う。`ownerObject` に null を渡すと、DirectWrite が中身を複製する（抜粋） | ファイルの大きさだけ使う |
| 後始末 | なし | 読み込み器を工場へ登録し、使い終わってから外す（抜粋） | 同じ |
| 足すコード | 少ない | 中 | 多い |

どの案も、その後は同じ形になる: フォントセットを作り、`IDWriteFactory3::CreateFontCollectionFromFontSet` でフォント集にし、`CreateTextFormat` と `SetFontCollection` へ渡す。

案 2 は、ファイルをつかむかどうかの答えに左右されずに要件 7.5・7.6 を満たす。

### 3.2 先頭の書体だけを使う（要件 4.6）

`AddFontFile` は、1 回の呼び出しでファイルの中の書体を全部足す（抜粋）。`.ttc` では、家族名と太さで引いたときに先頭でない書体が選ばれうる。

`IDWriteFactory3::CreateFontFaceReference` は書体の番号を受け取る（抜粋）。番号 0 だけを `AddFontFaceReference` で足せば、フォント集の中の書体は 1 つになる。

- `.ttc` の先頭の書体が必ず選ばれる。
- 家族名と太さは、フォント集の 0 番の家族の 0 番の書体から読める。
- 可変フォントでは既定の形だけになる。太字を重ねたとき、フォントの持つ太さの軸ではなく、DirectWrite が線を太らせた字になる見込みである（未測定）。

### 3.3 家族名の付け方

`IDWriteFactory3` の口は太さ・幅・斜体で家族を分ける（WWS）。`IDWriteFactory6` の口は家族の分け方を選べる（抜粋）。areka の書式と区間の設定は、太さ・幅・斜体で書体を選ぶ今の口を使っているので、`IDWriteFactory3` の側が合う。

家族名をファイル名から推測せず、できたフォント集から読めば、名前の付け方の違いに左右されない。

### 3.4 フォントに無い字（要件 4.5）

代わりの書体を選ぶ一覧は、指定しなければシステムの物が使われる（抜粋）。独自のフォント集を渡したときも同じように選ばれるかは未測定。違っていたら、`apply_font_ranges` と書式に代わりの書体の一覧を渡す変更が要る。

### 3.5 壊れたファイル（要件 6.2）

- `IDWriteFontFile::Analyze` で、フォントとして読めるかと書体の数が分かる。
- 先頭だけが正しく、途中から壊れたファイルが、どの段で失敗するかは未測定。フォントセットの書体の数が 1 であることと、`CreateFontFace` が成功することまで確かめてから採るのが安全である。

### 3.6 束縛の指示書に足す名前

`crates/tool-bindings/src/areka-emo-text.txt` に足し、道具で `emo-text/bindings.rs` を作り直す。`IDWriteFactory3`〜`8` の型は今も `bindings.rs` にあるが、使わない関数は `usize` の穴埋めになっている（例: 1756 行からの `IDWriteFactory3_Vtbl`）。

```
IDWriteFactory::{…今の一覧…, RegisterFontFileLoader, UnregisterFontFileLoader}
IDWriteFactory3::{CreateFontFaceReference, CreateFontSetBuilder, CreateFontCollectionFromFontSet}
IDWriteFactory5::{CreateInMemoryFontFileLoader}
IDWriteInMemoryFontFileLoader::{CreateInMemoryFontFileReference}
IDWriteFontFile::{Analyze}
IDWriteFontFaceReference::{}
IDWriteFontSetBuilder::{AddFontFaceReference, CreateFontSet}
IDWriteFontSet::{GetFontCount}
IDWriteFontCollection1::{}
IDWriteTextLayout::{…今の一覧…, SetFontCollection}
DWRITE_FONT_SIMULATIONS_NONE
DWRITE_FONT_FILE_TYPE・DWRITE_FONT_FACE_TYPE
```

- 案 1 なら、`RegisterFontFileLoader` から `IDWriteInMemoryFontFileLoader` までの代わりに `IDWriteFactory::CreateFontFileReference` を足す。
- `CreateFontFaceReference` と `AddFontFaceReference` は同じ名前の口が 2 つずつある。生成物では片方の名前の末尾に `2` が付く（今の `bindings.rs` の `CreateFontFaceReference2`）。どちらがメモリのファイルを受け取る口かは、作り直した後に引数の型で確かめる。
- テストが結果を読むために `IDWriteTextLayout::GetFontCollection` が要るかもしれない。
- クレートの依存は足さない。

## 4. 要件と今のコードの対応

印: **無い**＝作る、**変更**＝今の物を直す、**在る**＝そのまま使える、**未測定**＝Windows で測る。

| 要件 | 使う物 | 印と差 |
|---|---|---|
| 1.1〜1.3 | `FontCatalog`・`try_create_format`・`apply_font_ranges` | 無い: ファイルを読む口。変更: フォント集を渡す所 |
| 1.4 | — | 在る: フォント集は areka の中だけで使われ、OS へ登録しない |
| 1.5 | `look.rs:961-963` | 在る |
| 2.1 | `BalloonScopeAssets`・`finish_balloon` | 無い: 普通のバルーンの探す場所を渡す道 |
| 2.2 | `box_font_dirs` | 在る: 渡す道。無い: 読む側 |
| 2.3〜2.5 | `candidate_paths` | 変更: emo-text から呼べる所へ移す |
| 2.6 | `TalkMeta` | 無い: 文字の層への道。本番でこの状態になるのは、絶対パスを作れないときだけ |
| 2.7・6.1〜6.3 | `load_file` の作り | 無い |
| 3.1〜3.6 | `face_for` のループ | 変更: ファイルの候補を飛ばす枝だけを替える |
| 4.1 | — | 無い: 書体の太さ・幅・斜体を読む。`FontFace::regular` は使えない |
| 4.2 | `weight_with`・`style_with` | 在る。描かれる字は未測定 |
| 4.3 | `ProbeCond`・`apply_font_ranges` | 変更: 2.3 の 2 か所 |
| 4.4 | 計測と描画が同じ書式を使う作り | 在る。`MeasureTools` は変更 |
| 4.5 | システムの代わりの書体 | 未測定 |
| 4.6 | `CreateFontFaceReference` | 無い |
| 5.1・5.2 | `create_line_layout`（`draw.rs:446`） | 在る。同梱フォントでの字形は未測定 |
| 5.3 | `face_for` は書字方向を見ない | 在る |
| 6.4 | `WarnKey` | 変更: 覚えを `TextLayerRuntime` へ移す |
| 6.5 | `face_or_default`・`face_or` | 在る |
| 7.1〜7.4 | 2.6 の表 | 変更: 切り替えの後始末で読んだフォントを捨てる |
| 7.5・7.6 | — | 案 2 なら読み方で満たす。案 1 なら未測定 |
| 8.1・8.2 | 3 つの欄を読む所は無い（台帳は `absent`・`assets.toml:963,1936,2287`） | 在る: 何もしなければ 8.2 を満たす |
| 9.1〜9.3 | フォントのファイルは今リポジトリに 1 つも無い | 無い |
| 9.4〜9.7 | `assets.toml:1645` 付近・`sakura-script.toml:5089` 付近・`compat-architecture.md:210,270` | 変更: 実装のとき |

## 5. 作り方の案

### 案 A: `FontCatalog` を広げる

`draw_catalog.rs`（382 行）の中でファイルを読み、読んだフォントも `FontCatalog` が持つ。探す場所は `build_actor_render` の引数で渡す。

- ✅ 直すファイルが少ない。
- ❌ 描き手の作り直しのたびにファイルを読み直す。
- ❌ 要件 6.4 を満たせない（2.6 の下の 3 行）。
- ❌ 4 つのスコープが同じフォントを別々に読む。

### 案 B: 読んだフォントの置き場を新しく作り、`FontCatalog` から切り離す

`TextLayerRuntime` が置き場を持ち、名前の解決も置き場が行う。`FontCatalog` はその薄い口になる。

- ✅ 寿命がはっきりする。
- ❌ 今の `FontCatalog` のテスト（`draw_catalog_tests.rs` 628 行）と台詞の番号の仕組みを作り直す。

### 案 C: 置き場は新しいファイル、候補を試す順は `FontCatalog` のまま

- 新しいファイル（例 `emo-text/draw_font_files.rs`）が、パスの確かめ・読み込み・フォント集・読み込みの番号・警告の覚えを持つ。`TextLayerRuntime` が 1 つ持ち、場所ごとの `FontCatalog` へ共有で渡す。
- `FontCatalog::face_for` は、ファイルの候補のときだけ置き場へ問い合わせる。探す場所の列は `FontCatalog` を作るときに受け取る。
- `FontFace` に「どのフォント集か」の欄を足す。

- ✅ 今の作りと名前の候補の動き（要件 3.6）を変えない。
- ✅ 読み込みを案 1 と案 2 の間で替えても、直す所が 1 ファイルに収まる。
- ✅ 要件 8.1 の後の機能は、置き場と探す場所の列を渡すだけで同じ決まりを使える。
- ❌ `FontCatalog` と置き場の 2 つに警告の覚えが分かれるので、どちらが何を出すかを決める必要がある。

**勧める案は C。** 決めるのは設計の段で行う。

## 6. 設計で決めること

1. **読み方**: 3.1 の案 1・案 2・案 3。勧めるのは案 2。未測定の「ファイルをつかむか」に左右されない。
2. **置き場の持ち主と寿命**: `TextLayerRuntime` に 1 つ。切り替えと読み直しで捨て、拡大率・箱の置き場所の変化では残す。普通のバルーンと箱で別々に捨てられる形にする。
3. **`FontFace` に足す欄の中身**: フォント集そのものを持つか、番号だけを持って置き場から引くか。番号だけなら `ResolvedFont` に COM の値が入らない。その場合、`create_text_format`（公開の口・`draw.rs:350`）にフォント集を渡す引数が要る。
4. **普通のバルーンの探す場所を渡す道**: `set_balloon_label` と同じ形の口を足すか、`ResolvedBalloonText` に載せるか。前者は口を足すだけで済む。後者は、探す場所の違いで再追従が自動で働くが、毎フレームの比較に欄が増える。
5. **台本を実行するゴーストの扱い**: ⒜ 今は必ず同じゴーストなので、結線が渡す `ghost/master` を `\f[name]` にも使う。⒝ `begin_talk` で受け取り、合図と同じ列で文字の層へ届ける。⒝ は `EmoTextSink` の `Clone` をやめて包みを足す変更が要る。⒜ を採るなら要件 2.6 の書き換えが要る（7 章の 1）。
6. **ファイルを読む時期**: 最初に使うとき UI スレッドで読むか、`font.name` の分だけ資産の読み込みのスレッドで先に読むか。`\f[name]` の分は台本が来るまで分からない。先に掛かる時間を測る。
7. **`candidate_paths` の移し先**: `areka-sakura` の `talk_path` の隣へ移して両方から呼ぶか、emo-text に同じ物を作るか。
8. **装置の作り直しでの扱い**: 工場が替わったとき、読んだフォントを組み直すか。`DWRITE_FACTORY_TYPE_SHARED` の工場で作った物を、作り直した工場で使えるかは未測定。工場ごとに置き場を作り直すのが安全側である。その場合もファイルの中身は読み直さない。
9. **`MeasureTools`**: 置き場と探す場所を受け取る形へ変える。`DWriteMetrics::new` の「本番の呼び手は 0」の注記も直す。
10. **brief の申し送り（作り直した書体と計測の食い違い）**: 今の `text_format` は既定の書体での作り直しをしない（`draw.rs:365-366`）。申し送りが書いた食い違いは、今のコードでは起きない。閉じてよいかを設計で確かめる。

## 7. 要件の問題点

> 2026-12-23 の要件討議で、11 件とも `requirements.md` に反映した。6 章の 5 は ⒜（表示しているゴーストの `ghost/master` を使う）に決まった。この文書の要件の番号は反映前の物で、反映後は旧 2.6 が無くなり、旧 2.7 が 2.6 になった。

1. **2.6 と用語「ゴーストのフォルダ」**: `runner` と表示しているゴーストは、今の作りでは必ず同じになる（2.5）。置き場が無いときの動きは本番でほぼ起きず、そのためだけに文字の層へ新しい道が要る。「結線が渡すゴーストのフォルダを使う」と書くか、将来のために今の書き方を保つかを決める。
2. **5.1 と 4.5**: 5.1 は「別の書体へ差し替えずに描く」とだけ書くので、フォントに無い字も差し替えないと読める。4.5 は差し替えると書く。5.1 に「フォントにある字は」の条件が要る。
3. **4.2 と対象外の「太字・斜体を areka が作ること」**: 太字の無いフォントに太字を重ねると、DirectWrite が線を太らせた字を作る見込みである。インストール済みの書体と同じ動きなので 4.2 には合うが、対象外の文とぶつかって読める。「areka が自分で作ることは対象外。DirectWrite が作る分は今のまま」と書けば分かれる。
4. **4.1 と可変フォント**: 太さを軸として持つフォントで、「そのファイルが持つ太さ」が何を指すかが決まっていない。既定の形とするのが、先頭の書体を使う 4.6 と合う。
5. **6.4 の「同じ文字の表示先」**: 1 つのバルーンが 2 つのスコープに出ていると、同じ警告が 2 回出る書き方である。`char_width` の計測を表示先に数えるかも決まっていない。「バルーン・シェルの読み込み 1 回につき、候補ごとに 1 度」とすると、回数が決まってテストで確かめやすい。
6. **7.4 と 7.6 の間**: 読み直していないのに、拡大率の変化などで描き手が作り直されたとき、前の中身と今の中身のどちらで描くかが書かれていない。読み直しまで前の中身を保つと書けば、置き場の寿命が決まる。
7. **7.4 のゴーストのフォルダ**: バルーンだけを読み直したとき、ゴーストのフォルダのフォントは「読み直した物」に入らない。同じ置き場をまとめて捨てれば読み直されるが、要件はどちらでもよいとも読める。読み直しても構わないと書くと実装が簡単になる。
8. **4.4 に `char_width` が無い**: プロパティ `char_width` もバルーンのフォントの幅を返す。描くのと同じフォントで測る物に加えないと、テストの無いまま食い違う。
9. **9.1 の確かめ方**: 4.3 は「同じ名前の書体がインストールされているとき」を含むが、テストはフォントをインストールしない。家族名を Windows に必ずある書体の名前にした試験用のフォントを使えば確かめられる。7.5 はファイルを実際に上書き・削除して確かめる。
10. **9.2 と、テストの中で作るフォント**: テストの実行時にフォントを組み立てれば、リポジトリに置くファイルは無くなる（8 章の案 1）。9.2 は「置くときは」の条件にすると、どちらの案でも満たせる。
11. **`\f[name]` の空白**: `\f[name,メイリオ, a.ttf]` の 2 つめは、空白付きの ` a.ttf` として届く。`font.name` では空白が取れる。ファイルの候補でそろえるか、今のままにするかが書かれていない。

1〜3 と 5・6 は、読み手によって違う実装になる。要件討議で決めるのがよい。

## 8. 試験用のフォント

フォントのファイルも、フォントを作る道具も、今のリポジトリには無い。

| 案 | 中身 | よい所 | 困る所 |
|---|---|---|---|
| 1. テストの中で組み立てる | 最小の TrueType の表を Rust で書き出す支えを作る | ライセンスの問題が無い。家族名・太さ・送り幅・字形・`.ttc`・壊れた物を好きに作れる | 支えのコードが 200〜300 行ほど要る（見積もり）。縦書き用の字形は表をもう 1 つ書く |
| 2. 自作のフォントを 1 つ置く | 外の道具で作り、作り方と一緒に置く | テストのコードが短い | 同じ家族名の別の物・壊れた物・`.ttc` を別に用意する |
| 3. OFL のフォントを小さくして置く | 必要な字だけ残す | 本物の字形で確かめられる | 名前の予約（Reserved Font Name）があるフォントは、字を減らすと名前を変える必要がある。ライセンス全文を置く |

勧めるのは案 1。要件 3・4.1・4.3・4.6・6.2 で要る種類の違うフォントを、全部 1 つの支えから作れる。

ライセンスの道具は、どの案でも変えなくてよい。

- `about.toml` と `deny.toml` は依存クレートだけを見る。`THIRD-PARTY-NOTICES.md` は `cargo about` が作り直すので、手で足した行は消える（仮定 8 の理由と一致）。
- `areka-emo-text` は `publish = false` で、配布の zip は決まったファイルだけを入れる（`tools/package.ps1:370-376`）。テストの材料は入らない。
- 置き場所の前例は `crates/areka-input/cursor/README.md`（出どころと許諾を同じフォルダに書く）。

## 9. ほかの spec との重なり

`origin/main` を 2026-12-23 に取り直して確かめた。4 本とも `brief.md` だけで、要件も設計も無い。先に従うべき決めは無い。

| spec | 重なるファイル | 気を付けること |
|---|---|---|
| `text-typesetting` | `draw.rs`・`draw_metrics.rs`・`viewbox_draw_render.rs`・`actor.rs`・`lib.rs` | 1 字の計測と行の TextLayout の両方を変える。`try_create_format` の引数が変わると両方に響く |
| `text-ruby` | `draw_metrics.rs`・`viewbox_draw_render.rs`・`actor.rs`・`lib.rs` | ルビのフォントは `FontCatalog` を通せば同じ決まりになる |
| `balloon-markers` | `lib.rs`・`runtime/` の結線 | `number.font.name` は置き場と探す場所の列を渡して引く |
| `emo-text-color-glyph-reuse` | `viewbox_draw_glyphs.rs`・`viewbox_draw_record.rs`・`lib.rs`。`viewbox_draw_render.rs` は決め方次第 | 字の絵を覚える鍵に家族名を使うと、2.3 と同じ取り違えが起きる。鍵には読み込みの番号か `fontFace` を使う必要がある |

`lib.rs` の一覧（`every_source_file_is_either_scanned_or_explicitly_excluded`）は、新しいファイルを足すたびに直す。DirectWrite を触る新しいファイルは `SOURCES_OUTSIDE_THE_PURE_SCAN` の側に載せる。

## 10. 規模とリスク

- **規模: M（3〜7 日）**。タスクは 9〜12 で、brief の見積もりのまま。新しいファイルが 1 つと試験用フォントの支え、直すファイルが emo-text で 8〜10、runtime で 5〜6。`actor.rs` は 888 行で、1 ファイル 1,000 行の上限に近い。足す欄は 1〜2 に抑え、処理は子のファイルに置く。
- **リスク: 中**。名前を引く所と書式を作る所がまとまっていて、足す場所ははっきりしている。渡し忘れがエラーにならず見た目の違いで出るので、テストで守る必要がある。

### Windows で測ること

| # | 測ること | 仮の答え | 外れたら直す所 | 骨組みが変わるか |
|---|---|---|---|---|
| 1 | メモリから読んだフォントで、書式・区間・D2D の描画が通るか | 通る | 読み込みのファイル（案 1 へ替える） | 変わらない。ただし案 1 では 7.5 が 2 の答え次第になる |
| 2 | パスを渡す読み方で、使用中のファイルを上書き・削除できるか | 分からない | 案 2 を採るなら測らなくてよい | 変わらない |
| 3 | 独自のフォント集で、無い字が今と同じ代わりの書体になるか | なる | 書式と区間に代わりの書体の一覧を渡す | 変わらない |
| 4 | 書体が 1 つのフォント集で、太字と斜体がどう描かれるか | DirectWrite が作った字になる | 要件 4.2 の書き方 | 変わらない |
| 5 | 壊れたファイルがどの段で失敗するか | `Analyze` か `CreateFontFace` | 読み込みのファイルの確かめの段 | 変わらない |
| 6 | 装置の作り直しの後も、読んだフォントが使えるか | 使えないものとして組み直す | 置き場の寿命 | 変わらない |
| 7 | 10 MB 程度のフォントを読んで最初に描くまでの時間 | 1 フレームを越えうる | 読む時期（6 章の 6） | **先読みの道が増える可能性がある** |
| 8 | 切り替えを繰り返したとき、前のフォントのメモリが放されるか | 放される | 読み込み器を外す時期 | 変わらない |

1・3・7 を実装の最初のタスクで測る。7 のほかに骨組みが変わるのは、3.1 の案 1 と案 2 の両方が通らない場合だけである。

## 11. 設計へ持ち越す調べ物

- 10 章の 8 件。
- `learn.microsoft.com` の本文の確認: `CreateInMemoryFontFileReference`・`SetFontCollection`・`IDWriteFontFallback::MapCharacters`・`CreateFontFaceReference`。この環境では開けなかった。
- 束縛を作り直した後の、同じ名前の口の区別（3.6）。

## 12. 参考にした資料

どれも検索の抜粋で読んだ。

- [Custom Font Sets](https://learn.microsoft.com/en-us/windows/win32/directwrite/custom-font-sets-win10)
- [IDWriteInMemoryFontFileLoader::CreateInMemoryFontFileReference](https://learn.microsoft.com/en-us/windows/win32/api/dwrite_3/nf-dwrite_3-idwriteinmemoryfontfileloader-createinmemoryfontfilereference)
- [IDWriteFactory::CreateFontFileReference](https://learn.microsoft.com/en-us/windows/win32/api/dwrite/nf-dwrite-idwritefactory-createfontfilereference)
- [IDWriteFactory3](https://learn.microsoft.com/en-us/windows/win32/api/dwrite_3/nn-dwrite_3-idwritefactory3)
- [IDWriteFactory6](https://learn.microsoft.com/en-us/windows/win32/api/dwrite_3/nn-dwrite_3-idwritefactory6)
- [IDWriteFontFallback::MapCharacters](https://learn.microsoft.com/en-us/windows/win32/api/dwrite_2/nf-dwrite_2-idwritefontfallback-mapcharacters)

## 13. 設計の段の調べと決定（2026-12-23）

決めた内容は `design.md` にある。ここには、調べた事と、選ばなかった案の理由を残す。要件の番号は承認後の物を使う。

### 調べ方

- 種類: 今ある仕組みへの追加なので、つなぎ目を中心に調べた（light discovery）。DirectWrite の寿命の決まりだけ、Microsoft の文書を追加で読んだ。
- 使ったスキル: `kiro-spec-design`（手順と確認の決まり）・`japanese-writing`（文体）。
- `origin/main` は `a083c2d`。`emo-text-color-glyph-reuse` の設計が入っていた。`text-typesetting`・`text-ruby`・`balloon-markers`・`balloon-inline-image` は `brief.md` だけだった。

### 新しく分かった事

- **読み込み器の寿命**（11 章の持ち越しの一部）: メモリのフォントの参照は、作った読み込み器に結び付き、読み込み器が工場に登録されている間だけ有効である。アプリは、フォントを使っている間は登録を保ち、使い終わったら工場がなくなる前に外す。持ち主の後始末で外してよい。`ownerObject` に null を渡すと、DirectWrite が中身を複製する。読めるのは素の OpenType だけで、WOFF は読めない。出典は `MicrosoftDocs` の GitHub にある原文を、要約の道具を通して読んだ物: [CreateInMemoryFontFileReference](https://raw.githubusercontent.com/MicrosoftDocs/sdk-api/docs/sdk-api-src/content/dwrite_3/nf-dwrite_3-idwriteinmemoryfontfileloader-createinmemoryfontfilereference.md)・[Custom Font Sets](https://raw.githubusercontent.com/MicrosoftDocs/win32/docs/desktop-src/DirectWrite/custom-font-sets-win10.md)・[UnregisterFontFileLoader](https://raw.githubusercontent.com/MicrosoftDocs/sdk-api/docs/sdk-api-src/content/dwrite/nf-dwrite-idwritefactory-unregisterfontfileloader.md)。登録を外した後に、作り終えた書体を使えるかは書かれていない。
- **束縛の生成は Linux で動く**（3.6 と 11 章の持ち越しの答え）: `windows-bindgen` 0.103.1 で今の指示書から作ると、今の `bindings.rs` と 1 バイトも違わない。関数を足した指示書でも生成が通った（3,926 行 → 4,522 行）。ファイルを受け取るのは `CreateFontFaceReference`（末尾に数字の無い方）、性質の列を渡さないのは `AddFontFaceReference2` だった。Windows 向けの型の検査はしていない。
- `char_width` の計測は、装着と切り替えの中で普通のバルーンの `font.name` を引く。置き場を共有すると、普通のバルーンのファイルは台詞の前に読まれる。
- 普通のバルーンのフォルダは、ゴーストに 1 つである（`ScopeSources::balloon_root`・`swap_balloon_sources`）。スコープごとに探す場所を持つ必要は無い。
- `retired_renders` の数は、提示を省く門の鍵に入っている（`actor_frame_whole.rs:103`）。描き手を引退させれば、次の提示は省かれない。

### まとめて考えた結果

- **一般化**: 要件 2・3・4・6・8 は「候補の列と探す場所の列から、書体を 1 つ決める」という 1 つの問題である。探す場所を持つ置き場 1 種類で、普通のバルーン・箱・後の 3 つの欄を扱う。
- **作るか使うか**: 読み込みは DirectWrite のメモリの読み込み器を使い、自作しない。パスの確かめはカーソルの関数を移して使う。試験用のフォントは、壊れた物・同じ名前の物・`.ttc` が要るので、組み立てる部品を作る。
- **減らした物**: 読み込みの世代の番号を配る仕組み（置き場ごと替えれば要らない）、ファイルの警告の覚え（候補の答えの覚えで足りる）、フォント集を渡す引数（書体が持つ）、装置の作り直しでの組み直し、先に読む仕組み。

### 選ばなかった案

> 今の形: 起動の結線は `areka_runtime::prepare_runtime` → `areka_session` の `runtime_boot::boot_runtime`（`ghost_session::boot_wired` が直に呼ぶ）→ `PreparedRuntime::finish`。`wire_runtime` と型 `BootRuntimeFn` は無い。

| 所 | 選ばなかった案 | 理由 |
|---|---|---|
| 書体の欄 | 番号だけを持ち、使う所が置き場から引く | 公開の `create_text_format` ほかの引数が増え、渡し忘れが見た目の違いでしか出ない |
| 普通のバルーンの探す場所 | `ResolvedBalloonText` に載せる | 毎フレームの比較に欄が増える。同じフォルダの読み直しでは値が同じなので、違いに気付けない |
| 同上 | 起動の `wire_runtime` で渡す | 装着だけを通すテストに届かない。箱の束と入口が分かれる |
| 置き場の中身 | 1 つの置き場を空にして使い回す | 片付け前の描き手が、新しい探す場所を引いてしまう |
| 読み込み器 | プロセスに 1 つ | 複製した中身がいつ放されるかが文書に無い。置き場ごとなら、置き場と一緒に終わる |
| 装置の作り直し | 工場ごとに組み直す（6 章の 8 の安全側） | ファイルの中身をもう 1 部持つことになる。測って要ると分かれば足す（`design.md` の M4） |
| 太さの読み方 | フォント集の 0 番の家族の 0 番の書体から読む（3.2） | DirectWrite が作る太字や斜体が、家族の列に混ざりうる |

### 設計の確認の結果

- 要件の番号 49 個が、すべて対応の表にある。
- 骨組みを変える未確認の事は無い。読む時間（10 章の 7）は、長くても読む段を別のスレッドへ移すだけで済む形にした。

### タスク分解のときに見つけた事（2026-12-23）

- 3.6 の「1 枚の指示書へ足す」形は、`tech.md` の束縛の決まりに合わない。同じ名前の関数が 2 つ生成されるので、使わない方の警告が `bindings.rs` に残る。フォントを読む関数を `areka-emo-text.font_files.txt` へ分ける形に、設計を直した。
- Linux に Windows 向けの標準ライブラリ（`rustup target add x86_64-pc-windows-msvc`）を入れると、`cargo check -p areka-emo-text --lib --target x86_64-pc-windows-msvc` が通る。テストの実行はできないが、型の誤りはここで見つけられる。
