# 設計の検証: version-info-menu

- 検証した日: 2026-12-18
- 対象: `design.md`（コミット `0984a49c6`）・`requirements.md`・`research.md`・`brief.md`・steering（`product.md`・`tech.md`・`structure.md`）
- 進め方: `kiro-validate-design` の手順（分析 → 重大な指摘 → 良い点 → GO／NO-GO）を、利用者に尋ねずに進めた

## 設計の検証のまとめ

設計は、今のメニューの作り（枠ごとの供給関数・`ItemBody::Submenu`・子の `caption_resource`）と、`areka-reactor` の「主スレッド → 線 → reactor のスレッドの部品」の型にそのまま乗っている。要件 1.1〜8.5 はすべて対応表に載り、部品・口・テストまでたどれる。下の 3 件は設計の議論で直せる範囲の指摘で、どれも作りの向きを変えるものではないため、GO と判断する。

## コードで確かめたこと

| 設計の主張 | 確かめた所 | 結果 |
|---|---|---|
| 上流は `DispatcherShutdownMode::OnExplicitShutdown` を立てる | `windows-reactor-0.101.0/src/native/app/mod.rs` 658 行・`Application::Start`（688 行）で XAML のループを回す | 合う |
| 上流の窓の口は失敗を panic にする | 同 `mod.rs` 1077 行の `open_component_window(..).unwrap()`・`application.rs` 399 行の `restore_and_activate().unwrap()` | 合う |
| `IWindowNative` は写してある `extras.winmd` に在る | `crates/tool-bindings/winmd/winui/extras.winmd` | 在る |
| `Window`・`ScrollViewer`・`TextBlock` の選択・`RowDefinition`・`Expander`・`KeyRoutedEventArgs` を束縛に足せる | `Microsoft.UI.Xaml.winmd` に `IWindowFactory`・`IsTextSelectionEnabled` などが在る。`Clipboard`・`DataPackage` は既定のメタデータ（`--in default`）に在る | 足せる |
| 結果を待たない仕事は `send_if_open` で「起動中」は溜まる | `crates/areka-reactor/src/foundation.rs` 289 行 | 合う |
| `Stage { menu, host }`・`run_job` が `STAGE` を借りて部品を呼ぶ | `reactor_thread/mod.rs` | 合う |
| `thread_popups`・`hold_foreground`・`is_reactor_window` | `reactor_thread/menu.rs` | 合う |
| `theme_from_registry` は今は非公開 | `reactor_thread/host.rs` 132 行 | 合う（`pub(super)` にする計画どおり） |
| `Frame::Readme` を引くファイル | `crates/areka` の 22 ファイル（本体 4・テスト 18） | 設計の一覧と合う |
| 根の `THIRD-PARTY-NOTICES.md` | 4,253 行・166,743 バイト。`.gitattributes` が `* text=auto eol=lf` | 合う |
| `include_str!` でリポジトリの根を読める | `crates/areka/Cargo.toml` は `publish = false` | 問題ない |

## 重大な指摘

🔴 **指摘 1: 窓の背景と題の帯の色が、要素の色と食い違うおそれ**
**懸念**: 設計は、開くときに `theme_from_registry` の答えを根の要素の `RequestedTheme` に当てるだけで、背景の色と題の帯の色を決めていない。上流は同じ場面で「XAML の土台の背景は要素の色でなくアプリの色に従う」と注釈を付け、`SystemControlBackgroundAltHighBrush` を背景に持つ `Border` で中身を包み、題の帯にも `AppWindowTitleBar.PreferredTheme` を当てている（`native/winui/window/mod.rs` 268〜282 行・523〜533 行）。
**影響**: areka は常駐するので、利用者が動いている途中で Windows のライト／ダークを切り替えることがある。そのあとに窓を開くと、要素の色はレジストリの新しい値になり、背景はアプリの起動時の色のまま残る。白い背景に白い字が並ぶと、版もライセンスも読めない（要件 4.2・4.3 の「読める」を満たさない）。
**提案**: 根の要素に、要素の色に従う背景のブラシを当てる（上流と同じ `ThemeResource` の `Border`、または色ごとのブラシを選んで `Background` に当てる）。題の帯は `IWindow2::AppWindow` → `TitleBar` → `IAppWindowTitleBar3::put_PreferredTheme(UseDefaultAppMode)` で OS の色に合わせる。「束縛に足す名前」に、ここで使う名前（`Border`・`XamlReader::Load` または `SolidColorBrush`・`AppWindowTitleBar` の口）を足す。実機の確かめに「ダークで起動 → ライトへ切り替え → 開く」の 1 行を足す。
**対応する要件**: 4.2, 4.3, 6.1
**設計の箇所**: 「TextWindow」の Responsibilities（色は … 根の要素に当てる）・「束縛に足す名前」

🔴 **指摘 2: 塊に分けるか（要件 6.5）を決める測りが最後にあり、切り替えると公開の型からやり直しになる**
**懸念**: 1 つの `TextBlock` で足りるかは、実装の終わりの実機の確かめ（筋書き `info` と目で見る確かめ）で初めて分かる。切り替えると `TextWindowDescription.body` が `Vec<TextSection>` に変わり、`version_info` の区切り、`Expander` の束縛、`text_window` の組み立て、決定論のテスト、`lib_tests.rs` の型の検査がまとめて変わる。`research.md` 13 章の「焦点のある選べる `TextBlock` に矢印・Page Up／Page Down・Home／End が届くか」も同じく最後まで分からない。届かなければ読むだけの `TextBox` に替わり、速さの測りもやり直しになる。
**影響**: タスクの生成で「どちらの形で作るか」が決まらず、条件つきのタスクが残る。最後に切り替えると、作り終えた口とテストを作り直す。
**提案**: タスクの順を「束縛と窓の骨組み → 実機で本物の 167KB を 1 つの `TextBlock` に入れて測る」とし、口の使い手とテストを固める前に測る。測る項目は、開くまでの時間・最後の行まで描かれるか・ホイールとキーでスクロールできるか・Ctrl＋A で選べる範囲（上の部分と本文が別の `TextBlock` なので、Ctrl＋A は焦点のある方だけを選ぶ。要件 4.7 の「全部」をこれで満たすと見てよいかも、ここで決める）。結果を `research.md` の測りの記録に書き、`tasks.md` には選んだ形だけを載せる。
**対応する要件**: 4.7, 6.1, 6.3, 6.4, 6.5, 8.4
**設計の箇所**: 「塊に分ける形（要件 6.5・条件つき）」・「TextWindow」の Implementation Notes（危うさ）・「Performance」

🔴 **指摘 3: `open_ms` が測る範囲が、要件 6.1 の「選んでから版が読めるまで」と合わない**
**懸念**: `open_ms` は「reactor のスレッドが仕事を受けてから根の要素の `Loaded` まで」を測る。メニューが閉じてから主スレッドが動作を走らせるまでの時間、線と起こしの待ち、`Loaded` の後に最初の絵が出るまでの時間は入らない。それなのに実機の試験は `open_ms` を「証拠に残す」としている。
**影響**: `open_ms` が 1 秒より短くても、利用者が版を読めるまでに 1 秒を超えることがある。測りの記録（要件 8.4）が要件 6.1 の判定に使えない。
**提案**: 主スレッドの `version_info_requested` の記録から reactor の `reactor_text_window_opened` の記録までを、記録の時刻の差として実機の試験で読む。または `Job::ShowTextWindow` に主スレッドで取った `Instant` を載せ、`open_ms` をその時刻から数える。1 秒の判定は目で見る確かめと合わせて書き、`open_ms` は内訳として扱う。
**対応する要件**: 6.1, 8.4
**設計の箇所**: 「TextWindow」の記録の表（`reactor_text_window_opened`）・「RealRunInfo」・「Monitoring」

## 設計の良い点

- 上流の窓の口が失敗を panic にすることを、上流のソースの行で確かめたうえで、自前の束縛で WinUI の `Window` を作る形を選んでいる。panic を起こす呼び出しを作らない決まり（要件 7.2・`logging.md`）と、`areka-reactor` が版もライセンスも知らずに受けた文字列を描くだけという `reactor-foundation` の境界を、どちらも守っている。
- 分かれ道を `decide(state)`、窓の中身を `version_info` の純粋な関数に分け、`FoundationState` のすべての腕と文章の組み立てを決定論のテストで固定できる。要件の対応表が 1.1〜8.5 を部品と口まで漏れなくたどる。

## 最終判断

- **判断**: GO
- **理由**: 今の作りの境界と依存の向きに合い、要件はすべて部品とテストまでたどれる。上流についての設計の主張もコードで確かめられた。3 件の指摘は、色の当て方・タスクの順・測る範囲を直せば済み、作りの向きは変わらない。
- **次の段**: 設計の議論（`/kiro-design-discussion version-info-menu`）で 3 件を議題にし、`design.md` に反映したあと `/kiro-spec-tasks version-info-menu` でタスクを作る。指摘 2 の測りは、タスクの前のほうに置く。
