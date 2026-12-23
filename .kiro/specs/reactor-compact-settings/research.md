# ギャップ分析: reactor-compact-settings

2026-12-24 に、`requirements.md`（未承認）と今のコードを突き合わせた。ビルドも実機の走りもしていない。

確かさの印:

- **[ソース]**: リポジトリか、手元の `windows-reactor` 0.101.0 のソースで確かめた。
- **[上流 main]**: `microsoft/microsoft-ui-xaml` の main を 2026-12-24 に読んだ。手元の Windows App Runtime 2.6.4 と同じとは限らない。
- **[未確認]**: 実機で見るまで分からない。

`windows-reactor` のパスは、`C:\rust\cargo\registry\src\index.crates.io-1949cf8c6b5b557f\windows-reactor-0.101.0\src\` から書く。

## 1 要点

- 並べ方・左の欄の幅・窓の大きさ・補足・知らせは、公開の口だけで作れる。`layout.md` 10 節の「在る」の行は、抜き取った全部で行番号も中身も合っていた [ソース]。
- 辞書を足す場所は在る。`ReactorApp::create` は、上流が標準の資源を足した後、窓を 1 つも作らないうちに、reactor のスレッドで呼ばれる [ソース]。
- 選択欄の並びをスライダーと一緒に差し替えても、選択の知らせは戻ってこない。上流が自分の書き込みの知らせを捨てる [ソース]。残るのは見た目のちらつきと、開いた一覧の扱いだけ。
- 要件には、互いに合わない所と、今の数のままでは満たせない所がある（5 節）。大きいのは、題名の列の下限 240 と窓の最小の幅 480、窓の高さに余りが 1 画素も無いこと、「テキストのサイズ」が大きいときの幅の決め方。
- 規模は M、危険は中。最初に小さい窓で実機を確かめれば、危険の大半は早く消える。

## 2 今の作り

| 場所 | 今の役目 | この spec での扱い |
|---|---|---|
| `crates/areka-reactor/src/reactor_thread/window/settings.rs`（668 行） | 窓の部品・下書き・知らせ・全部の並べ方 | 並べ方を差し替える。値と下書きの流れは残す |
| `crates/areka-reactor/src/reactor_thread/window/mod.rs`（38 行） | `whole_window`（題の帯ごと包み、Esc を受ける） | 残す。`rows.rs` の宣言を足す |
| `crates/areka-reactor/src/reactor_thread/app.rs`（252 行） | `ReactorApp::create` が `arm` を呼ぶ | 辞書を足す場所の候補 |
| `crates/areka-reactor/src/reactor_thread/menu_row.rs`（263 行） | `ROW_PADDING`・`SEPARATOR_PADDING`・`ICON_SIDE` | 値を変えずに寸法の表へ移す |
| `crates/areka-reactor/src/api.rs`（511 行） | `SettingsItem` などの記述の型 | 補足の欄を 1 つ足す |
| `crates/areka/src/settings/model.rs`（249 行） | 項目の記述 | 値の範囲を注から補足へ移す。`READONLY_MESSAGE` を替える |
| `crates/areka/src/settings/apply.rs`（358 行） | 値の検査・保存・`Settled` で 1 行の記録 | 変えない |

流れは「窓 → `SettingsNotice` → `crates/areka` → 記述を作り直して窓へ」の 1 方向で、窓は `EditSerial` の下書きで先に値を見せる。この形は変えずに済む。

## 3 確かめたこと

### 3.1 アプリの資源に辞書を足せるか

**足す時機とスレッド** [ソース]

1. `native/app/mod.rs` の `run` は、`OnLaunched` の中で `install_xaml_controls_resources` を呼び、続けて `startup` を呼ぶ。
2. `App::run_application` の `startup` は `ApplicationHost::new` で、その中で `A::create` が同期で呼ばれる（`native/app/application.rs`）。
3. areka の `ReactorApp::create` は `arm` で `build_host` を予約するだけなので、メニュー用の見えない窓もまだ無い。

したがって `ReactorApp::create` の先頭が、標準の資源の後・最初の窓の前・正しいスレッドを全部満たす。`build_host` の先頭でもよいが、ほかの処理との順を気にする所が増える。

**公開の口** [ソース]: 上流に資源を足す公開の口は無い。`resource_overrides` は `Button` と `Expander` だけにある。`Application` の束縛も上流の外からは使えないので、areka の束縛から同じ `Application` を取る。

**束縛に足す行**（`crates/tool-bindings/src/areka-reactor.txt`）:

```text
Microsoft.UI.Xaml.Application::get_Current
Microsoft.UI.Xaml.IApplication::get_Resources
Microsoft.UI.Xaml.IResourceDictionary::get_MergedDictionaries
```

- 3 つの名前は、リポジトリの `Microsoft.UI.Xaml.winmd` に在る。書き方は今の指示書に合わせた案で、生成はしていない [未確認]。
- 並びへの追加は `IVector::Append` で足り、`windows-collections` はもう依存に在る。`crates/areka-reactor/src/reactor_thread/host.rs` が `Children()?.Append` で同じ形を使っている。
- 指示書を変えたら `cargo run -p tool-bindings` で `bindings.rs` を作り直す。`--check` が食い違いを赤にする。

**`ms-appx` で読めるか**

- 上流の `XamlControlsResources` 自身が、`ms-appx:///<名前空間>/Themes/themeresources.xaml` を `Source` に渡して中身を読む [上流 main]。今の areka でこの資源が効いて窓が出ているので、同じ書き方の `Compact.xaml` も読める見込みが高い。
- 手元の 2.6.4 と 2.7.2 の `Microsoft.UI.Xaml.Controls.pri` に、`DensityStyles` と `Compact.xbf` の名前が在る（ファイルのバイトを探した）。
- パッケージにしていない areka で実際に読めるかは [未確認]。

**型の渡し方**

`XamlReader::Load` は、もう束縛に在り、`menu_row.rs` が使っている。文字列の XAML で辞書を作れば、`Thickness` と `double` を Rust の側で箱に入れる必要が無く、`Uri` の束縛も要らない。

```xml
<!-- 配られている辞書 -->
<ResourceDictionary xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
  Source="ms-appx:///Microsoft.UI.Xaml/DensityStyles/Compact.xaml"/>

<!-- 自前の値 -->
<ResourceDictionary xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
  xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml">
  <x:Double x:Key="ComboBoxMinHeight">24</x:Double>
  <Thickness x:Key="ComboBoxPadding">12,1,0,3</Thickness>
</ResourceDictionary>
```

`Source` つきの辞書を `XamlReader::Load` で作ったとき、読めない失敗が `Err` で返るか、後から落ちるかは [未確認]。返らないなら、自前の値へ切り替える要件 8.3 を満たせない。

**`Compact.xaml` の中身** [上流 main]

| 種類 | 中身 |
|---|---|
| 欄と選択欄 | `TextControlThemeMinHeight` 24、`TextControlThemePadding` 2,2,6,1、`ComboBoxMinHeight` 24、`ComboBoxPadding` 12,1,0,3、`ComboBoxEditableTextPadding` 10,0,30,0 |
| 一覧 | `NavigationViewItemOnLeftMinHeight` 32、`ListViewItemMinHeight` 32、木の行 4 つ |
| 日付と時刻 | 余白 3 つ |
| 字 | `ControlContentThemeFontSize` 14、`ContentControlFontSize` 14、`TextBlock` の型だけを指す決まり（`FontSize` 14） |

- メニューの行の鍵は無い。`ControlContentThemeFontSize` の 14 は標準と同じ値なので、メニューの行の送りは変わらない見込み。
- `TextBlock` の決まりは、字の大きさを渡していない `TextBlock` に効く。文章の窓の本文は、字の大きさを自分で渡すか、標準の 14 のまま出しているので、どちらも変わらない見込み。
- タブの見出しとツールチップの字は標準が 14 でない見込みで、変わるかもしれない [未確認]。要件 8.6 は「文章の字」だけを守っているので、これに当たるかを決める。

### 3.2 選択欄の並びをスライダーと一緒に変える

**知らせは戻らない** [ソース]

1. `ComboBox` の `items_source` が前と違うと、上流は並びを書き、続けて `selected_index` を必ず書き直す（`reconcile/plan.rs` の `items_property_changed`、`reconcile/relations.rs` の `apply_index`）。
2. 並びを書く間も、番号を書く間も、`SelectionChanged` は止められている（`native/winui/objects.rs` の `suppress_feedback` と `set_properties`）。
3. 遅れて届く知らせも、記録している値と同じなら捨てられる（`reconcile/feedback.rs` の `apply_observation`）。

利用者が選んだ番号は、知らせが起きたときに登録されていた関数へ渡る（同ファイルの `validate_event_dispatch` の説明）。関数がそのときの並びを抱えていれば、後で並びが替わっても値を取り違えない。今の `RadioButtons` の `choices` がこの形である。

areka の側にも 2 重の守りが在る。`Message::Changed` は、出している値と同じなら何もしない。番号が `None` の知らせも捨てる。

**見た目**: 並びは値が変わるたびに新しい入れ物へ丸ごと替わる。ちらつくか、開いた一覧が閉じるかは [未確認]。スライダーを引いている間は一覧を開けないので、一覧が開いたまま並びが替わるのは、MCP などが外から値を変えたときに限られる見込み。

**並びを替えない案**: `ComboBox::placeholder_text`（`generated_declarations.rs:5508`）に今の値を渡し、候補に無い間は番号を `None` にする。並びは 4 つのまま動かない。ただし字は薄い色になり [上流 main]、一覧の中には今の値が出ないので、要件 3.4 を変えることになる。読み上げが今の値を読むかは [未確認]。

**「動かし終えた」の知らせ** [ソース]

- 今は、スライダーと選択肢を包む `Border` が、指を離す・捕まえを失う・キーを離す・焦点を失う、の 4 つで `Settled` を送る。
- 選択欄の一覧は別の場所に出るので、一覧から選んだ後に `Border` が同じ知らせを受けるかは [未確認]。`layout.md` のとおり、選んだときに `Changed` の後で `Settled` を自分で送れば、どちらでも動く。
- 2 回届いても害は無い。`flush_zoom` は控えを取り出した後は何もしない。書けた知らせより先に届く場合も `settle_if_answered` が待つ。

### 3.3 窓の大きさ

- `client_size` は、題の帯を含む中身の大きさで、単位は拡大率 100% の画素。上流が窓の DPI を掛ける [ソース]。
- 上流は、前に渡した値と違うときだけ窓の大きさを変える（`window_visual_changes`）。`SettingsWindow::create` で 1 回計算して持ち、毎回同じ値を渡せば、利用者が変えた大きさは戻らない。`view` の中で毎回計算すると、注が増えたときに窓が動き、要件 5.6 に反する [ソース]。
- 窓を閉じると部品も捨てられるので、開き直したときは計算し直す（要件 5.7）[ソース]。
- 今の設定の窓は `constraints` を渡していない。小さくできる限りは無い [ソース]。
- **小さくできる限りは、画面をまたぐと狂う見込み**。上流は、限りを決めたときの DPI で画素に直し、同じ値なら書き直さない。DPI が変わったときに直す処理は、上流のソースに無い [ソース]。100% の画面で開いて 200% の画面へ移すと、限りは 240×120 相当になる計算。Windows App SDK の側が直すかは [未確認]。
- **画面からはみ出しても、上流は直さない**。作業域を見る処理は窓の道に無い [ソース]。areka の `clamp_to_work_area` は通知領域のメニュー用で、点を収めるだけ。
- **高さに余りが無い**。「詳しい設定」は 252 で、窓 284 から題の帯 32 を引いた値とちょうど同じ。一方で、`NavigationView` は左の形のとき中身の上と左に 1 の線を引く（`NavigationViewContentGridBorderThickness` 1,1,0,0）[上流 main]。`windows-reactor` にも、縁の 1 画素が中身から引かれることがあるという注記が在る（`native/winui/window/mod.rs`）。1 画素でも足りないとスクロールの棒が出て、要件 5.4 を満たさない。

### 3.4 「テキストのサイズ」

**倍率の読み方**（今の areka に読む処理は無い）

| 方法 | 良い所 | 悪い所 |
|---|---|---|
| `UISettings.TextScaleFactor` | 公開の口 | 束縛を足す。指示書の `--in default` で引ける見込み [未確認] |
| レジストリ `HKCU\Software\Microsoft\Accessibility` の `TextScaleFactor` | `RegGetValueW` はもう束縛に在り、`host.rs` が同じ形で使う | 公開の約束に無い。値が無いときを 100% と読む |

この PC には、このレジストリの値が無い（100% のまま使っている見込み）。

**幅がはみ出す計算**（636×2.25＝1431、単位は拡大率 100% の画素）

| 画面 | 使える幅 | 225% の窓 |
|---|---|---|
| 1366×768・100% | 1366 | 65 はみ出す |
| 1920×1080・100% | 1920 | 収まる |
| 1920×1080・125% | 1536 | 収まる |
| 1920×1080・150% | 1280 | 151 はみ出す |
| 2880×1800・200%（この PC） | 1440 | 幅だけなら収まるが、余りは 9 |

はみ出すと、右上の閉じるボタンと部品の列が画面の外に出る。

**WinUI の字は、倍率どおりには大きくならない** [上流 main]。`TextFormatting::GetScaledFontSize` の式は `字 + max(18 − e×ln(字), 0) × (倍率 − 1)` で、225% のとき 14 の字は約 27.5（1.97 倍）、12 の字は約 26.1（2.17 倍）になる。幅に 2.25 を掛けると余る。14 の字の倍率を使えば、窓の幅は約 1250 で足りる。

### 3.5 スライダーの細かさ

- つまみの幅は 18 で、つまみの中心が動ける幅は「スライダーの幅 − つまみの幅」[上流 main]。幅 128 なら 110。
- 25〜400 は 375 段の差なので、1 画素で動く値は次のとおり。

| 画面の拡大率 | 今（幅 320） | 案（幅 128） |
|---|---|---|
| 100% | 1.24 | 3.41 |
| 150% | 0.83 | 2.27 |
| 200% | 0.62 | 1.70 |

- `layout.md` 5.2 節の「ドラッグで 1 ずつ。同じ」は、どの拡大率でも成り立たない。今の幅でも、100% の画面では全部の値を選べない。
- 矢印キーは `SmallChange` で動き、`Slider` の既定は 1（Microsoft の文書）。要件 3.7 は今のまま満たせる。
- マウスのホイールは効かない。`Slider` にホイールの処理が無い [上流 main]。上流の `Slider` に `small_change` と `large_change` を渡す口も無い [ソース]。

### 3.6 部品ごとの注意

- **数の欄**: 消すボタンの幅の下限は 40 [上流 main]。10 桁（約 77）と余白 8 を足すと約 125 で、112 を超える。焦点が無いときは 10 桁が入るが、入力の途中は端が隠れる見込み。`layout.md` 3 節の「10 桁と消すボタンが入る」は合わない。
- **候補の選択欄**: 右の印の列が 38、左の余白が 12 で、幅 88 の残りは約 37 [上流 main]。「400%」は約 35 と見積もった。余りは小さい。
- **選べない欄のツールチップ**: WinUI は、選べない部品にマウスの知らせを届けないので、ツールチップが出ない見込み [未確認]。環境変数で決まっている上限と、読み取りだけの起動が当たる。要件 4.2 はこの場合を分けていない。
- **知らせの場所**: `window_frame` に渡す中身を 2 行の `Grid`（知らせ・`NavigationView`）にすれば、`whole_window` の包みはそのまま使える [ソース]。
- **見出しの段**: `automation_heading_level` は `TextBlock` に渡しているので、字の大きさを変えても残る [ソース]。

### 3.7 式の検算

| 場合 | 計算 | 結果 |
|---|---|---|
| 左の欄 6 文字・9 文字 | 44＋84、44＋126 を 4 の倍数へ | 128、172。合う |
| 今の 2 ページ | 32＋252 | 284。合う |
| 知らせと項目の注 1 つ | 284＋48＋20 | 352。注が「詳しい設定」に在るときだけ合う。「このゴースト」に在れば 332 |
| 段 3 | 32＋388 | 420。`layout.md` の「行 8」は、ゴーストの選び替えの行を含めて数えたときだけ合う（項目の行は 7） |

`doc/settings-map.md` の P15 は 1 項目だが、`layout.md` の絵では 4 行になる。「30 項目に当たる記述」は、行に直すと 33 行になる。

### 3.8 テストと行数の番人

| ファイル | 影響 |
|---|---|
| `window/settings_tests.rs`（360 行） | `SettingsItem` を組む 2 か所に補足の欄が要る。`preset_index` と `preset_value` の試験は、今の値を足した並びの試験に替わる。下書きの試験は残る |
| `crates/areka/src/settings/model_tests.rs`（377 行） | 170・234・252・262・270 行目の期待値。`layout.md` は 170 と 252 だけを挙げている |
| `menu_row_tests.rs` | 寸法を移した先の名前に頼る試験が在れば直す |
| `crates/areka/tests/reactor_real_run.rs`（884 行） | 窓の題と記録の行だけを見ているので、並べ方では壊れない。`layout.md` 12 節の見込みと違う。足せるのは 116 行まで |

1 ファイル 1,000 行の番人（`crates/log-capture-kit/tests/file_length_guard_test.rs`）には、どのファイルも余りが在る。生成した `bindings.rs`（3,383 行）は測られない。

### 3.9 触るファイルと C46 の行

`roadmap.md` の C46 の行に、次の 3 つが載っていない。

- `crates/areka-reactor/src/api.rs`（`SettingsItem` の補足の欄）
- `crates/areka-reactor/src/reactor_thread/window/mod.rs`（`rows.rs` の宣言）
- `crates/areka-reactor/src/reactor_thread/window/settings_tests.rs` などの試験

同じ行のほかの 5 本は `crates/areka-reactor` を触らないので、重なりは 0 のままである。

## 4 要件と今の作りの対応

| 要件 | 今在る物 | 足りない物 | 印 |
|---|---|---|---|
| 1 行の並べ方 | `Grid`・`GridLength`・`FontWeight::SEMI_BOLD` の口 | 行の部品 | 無い |
| 2 左の欄 | `open_pane_length` | 幅の計算 | 無い。項目の左の余白は未確認 |
| 3 表示倍率 | `Slider`・`ComboBox`・`Settled` の流れ | 今の値を足す並び、選んだ後の `Settled` | 無い。ちらつきは未確認 |
| 4 注・補足・知らせ | `tooltip`・`automation_help_text`・`InfoBar` | 補足の欄、知らせの場所の移動 | 無い。選べない欄は制約 |
| 5 窓の大きさ | `client_size`・`constraints` | 高さの計算、作業域に収める処理 | 無い。画面をまたぐ最小の大きさは制約 |
| 6 操作を減らさない | 下書き・通し番号・`whole_window` | なし | 在る |
| 7 キーボードほか | 読み上げの名前・見出しの段 | 「テキストのサイズ」の読み | 無い |
| 8 小さい寸法 | `ReactorApp::create`・`XamlReader::Load` | 束縛 3 行、足す処理、記録 | 無い。読めるかは未確認 |
| 9 共通の決まり | `menu_row.rs` の定数、地図の 5 節 | 寸法の表、地図の節 | 無い |
| 10 確かめ | 隣に置く試験の形、実機の試験の入口 | 計算の試験、実機の記録 | 無い |

## 5 要件のうち、証拠と合わない所

1. **1.4 と 5.8・5.11**: 1.4 は題名の列を 240 以上とする。窓を 480 まで狭めると、題名の列は 480−128−32−12−224＝84 になる。左の欄が 172 のときは 40 で、2 文字ずつ折り返す。1.4 を「開いたときの幅」に限るか、最小の幅を上げるかを決める。
2. **5.4**: 高さの余りが 0 で、線 1 の分だけ足りなくなる見込み（3.3）。要件 10.4 は実機の値で直すとしているので、直す先に「中身の上の線」も入れる必要がある。
3. **7.8 と 5.8・5.10**: 225% では、部品の列だけで 504 になる。中身の上限 560 のままだと題名の列が 44 になり、最小の幅 480 では部品の列も入らない。560 と 480 にも同じ倍率を掛けないと、7.7 と 5.11 を満たせない。
4. **7.8**: 幅に倍率を掛けるだけでは、1366 の画面や、1920 で拡大率 150% の画面からはみ出す。
5. **5.8**: DPI の違う画面へ移した後は、最小の大きさを守れない見込み（3.3）。
6. **1.5**: 焦点が無いときは満たせる。入力の途中も含むなら、幅 112 では足りない見込み（3.6）。
7. **4.2**: 選べない欄ではツールチップが出ない見込み（3.6）。
8. **10.1**: 「636×352」は、注がどのページに在るかを書かないと決まらない（3.7）。

## 6 作り方の案

### 6.1 全体の分け方

| 案 | 中身 | 良い所 | 悪い所 |
|---|---|---|---|
| A 今のファイルを広げる | `settings.rs` の中で全部を直す | ファイルが増えない | 1,000 行に近づく。メニューや後の窓が寸法を使えず、要件 9.1 を満たしにくい |
| B 設定の窓を新しく書く | 並べ方も下書きも作り直す | 形がそろう | 着地済みの下書きと Esc の動きを壊しやすい |
| C 組み合わせ | 寸法の表 `metrics.rs`、行の部品 `rows.rs`、資源を足す小さいファイルを新しく作り、`settings.rs` は並べ方だけを差し替える | 要件 9 の分け方と合う。値の流れに触らない | ファイルが 3 つ増える |

推奨は C。

### 6.2 小さい寸法の当て方

| 案 | 良い所 | 悪い所 |
|---|---|---|
| a 配られている辞書を読み、だめなら自前の値（今の要件 8.3） | 上流の値に追従する | 道が 2 本になり、実機で両方を試す。`TextBlock` の決まりも入る |
| b 自前の値だけ | 道が 1 本。読めない心配が無い。`TextBlock` の決まりを入れずに済み、文章の窓へ影響しにくい。数の欄の余白も一緒に直せる | 要件 8.3 を変える。上流が値を変えても追従しない |
| c `XamlControlsResources` の `UseCompactResources` を真にする | 上流の仕組み | 読み先の `compact_themeresources` の名前が、手元の 2.6.4 と 2.7.2 の `pri` に見つからない。使えない見込み |

要件が決まるまでは a を前提にする。b は、要る鍵が 6 つほどで済むので、討議に出す価値が在る。

### 6.3 表示倍率の選択欄

| 案 | 要件 | 残る危険 |
|---|---|---|
| a 並びに今の値を足す | 3.4 のまま | ちらつき [未確認] |
| b 並びは 4 つ、今の値は `placeholder_text` | 3.4 を変える | 薄い字、読み上げ [未確認] |
| c 値を字で出し、選択欄は候補だけ | 3.9 の逃げ道 | 1 行の幅が増える |

a から実機で確かめ、だめなら b、c の順に試すのが、要件からのずれが小さい。

### 6.4 画面に収める方法

| 案 | 中身 | 注意 |
|---|---|---|
| a 開く前に主画面の作業域で上限を掛ける | `MonitorFromPoint`・`GetMonitorInfoW`・`GetDpiForMonitor` はもう束縛に在る | 窓が別の画面に開くと、上限が合わない |
| b 開いた後に、窓の在る画面で直す | `Message::Opened` で窓の取っ手が届き、`SetWindowPos` も在る | 大きさが 1 回動いて見えるかもしれない |
| c 字の実際の伸び（14 の字で 1.97 倍）を使い、収める処理は入れない | 簡単。幅は約 1250 | 1920 で拡大率 175% 以上の画面では、まだはみ出す |

a と c を合わせると、動いて見えることなく、ほとんどの場合を収められる。

## 7 規模と危険

- **規模 M（3〜7 日）**: 新しい部品は多くないが、実機の確かめが多い。起票の見積もり 10〜14 タスクと合う。
- **危険 中**: 使う口はほぼそろっている。資源の読み込み・実機の寸法・選択欄の見た目が未確認で、結果しだいで式の数が変わる。

## 8 設計で決めること

1. 窓の最小の幅と、題名の列の下限（5 節の 1）
2. 高さに持たせる余り（5 節の 2）
3. 「テキストのサイズ」の倍率の読み方、掛ける倍率、最小の幅と中身の上限にも掛けるか（5 節の 3）
4. 画面に収めるか、収めるならどの方法か（6.4）
5. 小さい寸法を配られている辞書から取るか、自前の値だけにするか（6.2）
6. 表示倍率の選択欄の形を試す順（6.3）
7. スライダーの幅 128 のまま、細かい値を矢印キーに任せるか（3.5）
8. 数の欄の幅を 112 のままにするか（3.6）
9. 選べない欄の補足を、どう見せるか。行の側にツールチップを付ける、読み上げの説明だけにする、のどちらか（3.6）
10. DPI の違う画面へ移した後の最小の大きさを、要件から外すか、手当てするか（3.3）
11. タブの見出しとツールチップの字が変わったら、要件 8.6 に反すると見るか（3.1）

## 9 実機で確かめること

`layout.md` 10 節の 1〜13 に、次を足す。

1. `XamlReader::Load` で作った `Source` つきの辞書が、読めないときに `Err` を返すか。わざと違う名前を渡して見る。
2. `NavigationView` の中身の上と左の線の幅。284 の窓でスクロールの棒が出ないか。拡大率 125% と 150% の端数も見る。
3. 外から表示倍率を変えたとき、開いている選択欄の一覧がどうなるか。
4. 選べない数の欄で、ツールチップが出るか。
5. 数の欄に 10 桁を入れている途中の見え方。
6. 拡大率の違う画面へ移した後の、窓の最小の大きさ。この PC の画面が 1 枚なら、表示の設定で拡大率を変えて代える。
7. タブの見出しとツールチップの字の大きさが、辞書を足す前と同じか。
8. 選択欄の一覧から選んだとき、`setting_changed` の記録がちょうど 1 行出るか。
