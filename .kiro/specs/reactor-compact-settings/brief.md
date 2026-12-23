# Brief: reactor-compact-settings

> 起票: 2026-12-22 `/kiro-discovery`。区分 A・windows-reactor の列（版に縛らない）。コンパクト化の 1 本目で、土台と設定の窓を持つ。2 本目は `reactor-compact-text`。

## Problem
WinUI3 で作った設定の窓は隙間が多い。項目は 2 ページで 5 つしか無いのに、窓の大半が余白で埋まる。マウスで使う小さな設定の窓としては、目と手の移動が大きい。

**着地した画面の作り直しである。** 開発者は、動いている設定の窓を見て「レイアウトダサくない？」「既に制作された拡大率画面も空間効率が悪く洗練されていない。設定画面全部をレイアウト設計引き直して。」と指摘した。余白を詰めるだけでは足りず、「表示倍率」を含む 2 ページの全部を、承認済みの `layout.md` の並べ方に作り替える。

開発者の手本は Windows 11 のタスクマネージャー。マウスで触ることを前提にした、詰まった並びにしたい。

## Current State

設定の窓は `crates/areka-reactor/src/reactor_thread/window/settings.rs`、項目の並びは `crates/areka/src/settings/model.rs`。長さの単位は、拡大率 100% の画素。

### 隙間の出どころ
ソースと、上流の標準の寸法（`microsoft/microsoft-ui-xaml` の main・2026-12-22 に読んだ）からの計算。areka の窓を実機で測った値ではない。

| 場所 | 今 | 理由 |
|---|---|---|
| 左の欄の幅 | 320（窓の幅は 720） | `NavigationView` の `OpenPaneLength` を渡していないので、既定の 320 になる。中身は「このゴースト」「詳しい設定」の 2 つだけ |
| 「表示倍率」の高さ | 約 242 | 題名がスライダーとラジオボタンに 1 回ずつ、計 2 回出る。4 つの選択肢（100・125・150・200%）が縦に並び、1 つ 32＋間 8 |
| 項目の並べ方 | 題名の下に部品 | すべての項目が 2 段になる。右側は空く |
| 見出し | 20 ポイント | 本文は 14 |
| まとまりの間 | 24 | `PADDING * 2.0`（`PADDING` は 12） |
| 選択欄・入力欄の高さ | 32 | WinUI の標準の寸法 |

### 手本の寸法
2026-12-22 に開発者の PC のタスクマネージャー（「パフォーマンス」の画面）を写して読んだ、おおよその値。

- 左の欄の項目の刻み: 40（アイコンだけに畳んだ形）
- 数値の表の行の刻み: 19（題名と値が左右に並ぶ）
- 中身の左の余白: 16

タスクマネージャーの「設定」の画面は見ていない。

### 上流にある手段
- **公式の密度の辞書 `Compact.xaml`**: `controls/dev/dll/DensityStyles/Compact.xaml`。アプリの資源に足すと、標準の寸法が小さい版に替わる。

  | 鍵 | 標準 | 小さい版 |
  |---|---|---|
  | `ComboBoxMinHeight` | 32 | 24 |
  | `ComboBoxPadding` | 12,5,0,7 | 12,1,0,3 |
  | `TextControlThemeMinHeight`（入力欄） | 32 | 24 |
  | `TextControlThemePadding` | 10,5,6,6 | 2,2,6,1 |
  | `NavigationViewItemOnLeftMinHeight` | 36 | 32 |
  | `ListViewItemMinHeight` | 40 | 32 |

- **この辞書が効かない部品**: `ToggleSwitch`・`Slider`・`RadioButtons`・`InfoBar`・`TabView`・`Button`。辞書にこれらの鍵が無い。今の設定の窓で高さを取っているのは主にこちらなので、辞書だけでは足りない。
- **手元のランタイム**: Windows App Runtime 2.6.4 の `Microsoft.UI.Xaml.Controls.pri` に、`DensityStyles` と `Compact.xbf` の名前がある。areka から読み込めるかは試していない。
- **`windows-reactor` 0.101.0 の口**:
  - アプリの資源に辞書を足す口は無い。上流は起動時に `XamlControlsResources` だけを足す（`src/native/app_shim.rs`）。
  - 部品ごとの資源の上書き（`resource_overrides`）は `Button` と `Expander` にだけあり、渡せる値は色・余白・角の丸みだけ。高さは渡せない。
  - `NavigationView::open_pane_length`、`RadioButtons::max_columns`、全部品に共通の `min_height`・`min_width`・`margin` はある。
- **areka の側の束縛**: `crates/tool-bindings/src/areka-reactor.txt` に `Application` と `ResourceDictionary` の口を足せば、`areka-reactor` から辞書を足せる見込み。winmd はリポジトリにあり、依存は増えない。

## Desired Outcome
- 設定の窓が、タスクマネージャーのように詰まって見える。題名と部品が左右に並び、1 項目が原則 1 行に収まる。
- 左の欄は、ページの名前が収まる幅まで狭くなる。
- 今の 2 ページは、どちらもスクロールせずに全部見える。窓も中身に合わせて小さくなる。
- 今できる操作は 1 つも減らない。値の読み書き・保存・読み取りだけの表示・Esc で閉じる動きは変わらない。
- 後から項目や窓を足す spec は、寸法を自分で決めずに済む。共通の寸法と行の部品を使えば、同じ詰まり方になる。

## Approach
**提案（未決・要件の討議で決める）**: 公式の辞書・共通の寸法の表・並べ方の作り直しを組み合わせる。

1. **公式の辞書を足す**: reactor のスレッドで、最初の窓を作る前に、アプリの資源へ `Compact.xaml` を 1 回だけ足す。選択欄・入力欄・左の欄の項目は、これで小さくなる。
2. **寸法を 1 か所に集める**: `areka-reactor` に寸法の表（行の高さ・行の間・まとまりの間・外側の余白・見出しと注の文字の大きさ・左の欄の幅）を 1 つ置く。`settings.rs` の `PADDING`・`CONTROL_WIDTH` などの直書きは、ここへ移す。
3. **行の部品を作る**: 「題名が左、部品が右、注は下に小さく」の 1 行を部品にし、すべての項目をこれで並べる。
4. **項目ごとに詰める**: 表示倍率は、題名を 1 回だけ出し、スライダーと選択欄（4 つの選択肢）を 1 行に並べる。スイッチは、題名の右に置く。

採らなかった案:
- **余白の数を小さくするだけ**: いちばん軽いが、左の欄の幅、2 回出る題名、縦に並ぶ選択肢、部品の高さが残る。
- **部品の見た目（テンプレート）を自前で書く**: どこまでも詰められるが、テーマ・ハイコントラスト・上流の更新への追従を areka が抱える。
- **設定の窓を wintf で描く**: 設定の窓は windows-reactor で作る決まり。

## Scope
- **In**:
  - 公式の密度の辞書の読み込みと、読めなかったときの記録
  - 共通の寸法の表と、行の部品
  - 設定の窓の全部（左の欄・ゴーストの選び替え・見出し・スライダー・スイッチ・整数の欄・注・読み取りだけの知らせ・窓の大きさ）
  - `doc/settings-map.md` に、これから足す項目の並べ方の決まりを足すこと
- **Out**:
  - 文章の窓（バージョン情報・説明書）の並べ方＝`reactor-compact-text`
  - 右クリックメニューの行＝`popup-menu-redesign`
  - 設定の項目・ページ・名前・置き場所の変更
  - 詰まり方を利用者が選ぶ設定と、タッチのときだけ広げる切り替え

## 要件の段で決めること
**レイアウト（決め・開発者の承認済み）**: 正本は `layout.md`、絵は `layout-mock.html`。設定の窓は、今の形を詰めるのではなく並べ方から引き直す。下の 5 つの問いの答えは `layout.md` の 11 節で決まっている。下に書いた「案」の値と違う所は `layout.md` に従う。残るのは、`layout.md` 10 節の実機でしか分からないことの確かめ。

1. **「詰まった」の物差し**: 1 行の高さ・行の間・まとまりの間・左の欄の幅を、何画素（拡大率 100%）にするか。案は、1 行 32・行の間 4・まとまりの間 12・外側の余白 12〜16・左の欄 160 前後。押せる所の高さは、公式の小さい版と同じ 24 を下限にする。
2. **表示倍率の形**: スライダーと 4 つの選択肢を両方残すか。案は、両方残して横に並べる。どちらかを外すと、今できる操作が減る。
3. **見出しの大きさ**: 案は、本文と同じ 14 の太字。太字を渡す口があるかは確かめる。
4. **窓の大きさ**: 固定のまま小さくするか、中身に合わせるか。項目が増える段 2・段 3（`doc/settings-map.md` の 3 節）でも使える大きさにする。
5. **辞書を足す範囲**: アプリ全体か、設定の窓だけか。案はアプリ全体。文章の窓と後の窓も、同じ寸法になる。

討議では、今の窓と案の窓を同じ拡大率で並べた絵を見せる。

## Boundary Candidates
- 土台（辞書の読み込み・寸法の表・行の部品）＝`crates/areka-reactor`。何の設定かは知らない。
- 設定の窓の組み立て＝`reactor_thread/window/settings.rs`。
- 項目の記述＝`crates/areka/src/settings/`。寸法は持たない。

## Out of Boundary
- 設定の値・保存・知らせの流れ。
- `windows-reactor` のフォークと `[patch]`。

## Upstream / Downstream
- **Upstream**: ✅ `reactor-settings-window`・✅ `settings-screen-map`。`popup-menu-redesign` の着地（`areka-reactor.txt` と `bindings.rs` を分け合う）。
- **Downstream**:
  - `reactor-compact-text`（土台を使う）
  - 設定の窓に項目を足す `areka-usage-stats`・`log-file-retention`・`menu-thumbnail-preview`。`log-file-retention` の要件 6.2（「記録を残す日数」の題名を左、欄と「日」を右に置いた 1 行）は、今の整数の欄の部品では題名が上に出るので、この spec で満たす
  - WinUI3 の窓やフライアウトを作る `backlog-viewer`・`balloon-communicatebox`・`inputbox-user-input`・`script-impact-tiers`・`shell-tooltip`・`balloon-link-hover`
  - `user-manual-book` の設定画面の写し（この spec の後に撮り直す）

## Existing Spec Touchpoints
- **Extends**: 完了 `reactor-settings-window`
- **Adjacent**: `popup-menu-redesign`（メニューの行を詰める。寸法の数を 1 か所に置いてもらい、この spec が寸法の表へ移す）・`readme-viewer`（文章の窓を作り替えている最中なので、`text.rs` には触らない）

## Constraints
- 正本は、Windows App Runtime 2.6.4 が入った PC の見え方。上流の main のソースと 2.6.4 の中身が同じとは限らないので、寸法は実機で確かめる。
- 最初に、辞書を読み込めるかを小さく試す。読めないときの逃げ道は、同じ鍵と値を `areka-reactor` が自分で辞書に入れる形。
- 辞書を足せなかったときは、記録を残して標準の寸法で開く。窓は必ず開く。
- 高さは下限で渡し、固定しない。Windows の「テキストのサイズ」を大きくしても、文字が切れない。
- 題名と部品を左右に分けても、読み上げの名前（`automation_name`）と Tab の順は今のまま。
- 明るいテーマ・暗いテーマ・ハイコントラストで読める。
- 新しい依存は足さない。束縛は `tool-bindings` の指示書から作る。
- 並びと寸法に頼る試験の候補: `settings_tests.rs`・`crates/areka/src/settings/` の試験・`crates/areka/tests/reactor_real_run.rs`。

## 起票の見積もり（main `bd05caa76`）
10〜14 タスク（M）。要件定義は Opus で足りる。

## 申し送り（readme-viewer より）

- 設定の窓の中身も、題の帯ごと `window/mod.rs` の `whole_window` で包むようになった。外すと、題の帯や空いた所を押した後に Esc が届かない。
- 直した後の実機で、スライダー（ドラッグとキー）・数の入力・窓の移動・最大化は今までどおり効いた。題の帯の最小化と最大化のボタン、タッチは見ていない。

## 申し送り（popup-menu-redesign より・2026-12-23 着地）

- メニューの行の余白は `crates/areka-reactor/src/reactor_thread/menu_row.rs` の `ROW_PADDING`（`11,4,11,5`）の 1 か所に在る。実機の行の送りは、拡大率 200% で 31、150% で平均 31.5、100% で 31 画素だった（`completed/popup-menu-redesign/measurements.md`）。
- WinUI は、ハイコントラストのとき、文字の色を差し替え、`Opacity` を無視する。メニューは行の `HighContrastAdjustment` を `None` にして直した。設定の窓で図形の色や薄さを自分で決めるなら、同じことが起きないかをハイコントラストで見る。
