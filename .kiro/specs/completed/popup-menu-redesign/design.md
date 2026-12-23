# Design Document: popup-menu-redesign

## Overview

**Purpose**: 右クリックメニューの行を詰め、たまに使う項目を見出しの下にまとめ、項目にアイコンを付ける。利用者は、短い距離で目当ての項目に届く。

**Users**: キャラクターか通知領域のアイコンを右クリックする利用者。後からメニューに項目を足す仕様の担当も、この設計の表と寸法を使う。

**Impact**: 1 段目は 16 行・区切り線 3 本から、13 行・区切り線 4 本になる。並びは WinUI3 と Win32 の両方のメニューに効く。行の余白とアイコンは WinUI3 のメニューにだけ効く。項目を選んだ後の動作と、メニューを出す・閉じる流れは変えない。

この文書の数は、試作を実機で測って決めた（2026-12-23・結果は `research.md` の 17 章）。

### Goals
- 行の送りの差を、同じ拡大率のエクスプローラーのメニューから 2 画素以内にする。
- 並び・まとめ方・区切り線を、1 つの表で決める。
- 固定の項目と見出しの 20 個すべてにアイコンを出す。「交代モード」が入っている間は ✓ に替え、メニューの位置を動かさない。
- ゴーストの一覧に、ゴーストが決めた絵を出す。メニューが開くのを待たせない。

### Non-Goals
- Win32 のメニューの余白とアイコン。
- シェルの `menu.*`・選択中のサムネイル・アクセスキーの改善。
- 一覧の絵を動かすこと。
- 余白・並び・アイコンを利用者が変える設定。
- 設定の窓と文章の窓の寸法。

## Boundary Commitments

### This Spec Owns
- 右クリックメニューの並び・まとめの見出し・区切り線の表（`crates/areka/src/menu/layout.rs`）。
- 固定の項目と見出しに当てる絵の表と、図形の文字列（`crates/areka/src/menu/icons.rs`）。
- メニューの記述に載せる絵の型 `areka_reactor::MenuIcon` と、その描き方。
- WinUI3 のメニューの行の寸法（`crates/areka-reactor/src/reactor_thread/menu_row.rs`）。
- 一覧の絵の読み込みと使い回し（`crates/areka-reactor/src/reactor_thread/menu_picture.rs`）。
- 「すべて終了」の `quitbutton.caption` への対応。
- 絵の原本・変換の道具・記録の置き場（`crates/areka/menu-icons/`）。

### Out of Boundary
- 各項目の動作・チェックの条件・選べる条件。供給関数（`*_frame.rs`）が今のまま決める。
- メニューを出す位置・前面の窓の扱い・Win32 のメニューへの切り替えの条件。
- 通知領域のアイコンの見え方と更新のしかた。読み込みの関数だけを分け合う。
- 設定の窓と共通の寸法の表。`reactor-compact-settings` が作り、この仕様の数をそこへ移す。

### Allowed Dependencies
- `areka` → `areka-reactor`・`areka-ghost`・`areka-kanade`（今と同じ向き）。`areka-reactor` は `areka` のことも、項目の意味も知らない。
- `areka-reactor` の自前の束縛（`tool-bindings` の指示書に行を足す）。`Cargo.toml` の依存も `Cargo.lock` のクレートも足さない。
- `windows-reactor` 0.101.0 はそのまま使う。公開の `MenuItem` には余白も絵も無いので、メニューは今と同じく自前の束縛で組む。
- 指示書に `IconElement` を名前で書かない。生成される束縛が 11,285 行になる。

### Revalidation Triggers
- `Frame` に枠を足す: `layout.rs` と `icons.rs` に行が要る（`start-menu-entry`・`tasktray-minimize`）。
- `MenuItem`・`PlanEntry`・`MenuItemDescription`・`SubmenuDescription`・`FoundationConfig` の形の変更: 作り手の全部を直す（`popup-menu-shell-look`・`menu-thumbnail-preview`）。
- `ROW_PADDING` の変更か移動: `reactor-compact-settings`。
- `tray_picture::read_file` の変更: 通知領域のアイコンと一覧の絵の両方（`tasktray-icon-animation`）。
- Windows App SDK か `windows-reactor` の版上げ: 行の送り・絵の場所・チェックの並びを実機で見直す。
- 項目の名前か場所の変更: `dist/README.txt`・`user-manual-book`。

## Architecture

### Existing Architecture Analysis

今の流れは、登記（`MenuRegistry`）→ 項目名の照会（`captions`）→ 計画（`plan::build`）→ 記述（`describe`）→ 描画、の順である。Win32 のメニューは、計画から直に作る。

- 並びは `Frame::ORDER`、区切り線は `plan.rs` の `group_of` が決めている。2 か所に分かれ、枠 1 つが 1 段目の 1 行になる前提で作られている。
- 計画は「見出しの下に子が並ぶ」木を既に表せる。まとめの見出しに新しい型は要らない。
- 押された項目は、計画が振った番号から枠と動作を引く。並びを変えても、枠と動作の結び付きは変わらない。
- reactor のスレッドは、主スレッドからの仕事を `Waker`（`DispatcherQueue` への依頼）で受け取る。読み終えた絵の受け渡しにも同じ口を使える。
- 通知領域のアイコンは、`icon` のファイルを解く関数と読む関数を既に持つ。

### Architecture Pattern & Boundary Map

今の流れの各段を広げる。新しく足すのは、並びの表・絵の表・行の組み立て・一覧の絵の読み手の 4 つである。

```mermaid
graph TB
    subgraph areka
        Suppliers[Suppliers]
        Icons[icons]
        Layout[layout]
        Captions[captions]
        Plan[plan]
        Describe[describe]
        Win32[win32]
        IconImage[icon_image]
    end
    subgraph areka_reactor
        Api[api]
        Menu[menu]
        Row[menu_row]
        Picture[menu_picture]
        Reader[picture reader thread]
        TrayPicture[tray_picture]
    end
    Icons --> Suppliers
    Icons --> Layout
    Suppliers --> Plan
    Captions --> Plan
    Layout --> Plan
    Plan --> Describe
    Plan --> Win32
    Describe --> Api
    Api --> Menu
    Menu --> Row
    Row --> Picture
    Picture --> Reader
    Reader --> TrayPicture
    IconImage --> Reader
```

**Architecture Integration**
- **境界**: `areka` が「何を・どの順で・どの絵で」を決め、`areka-reactor` は渡された記述のとおりに描く（7.5）。
- **保つもの**: 供給関数の登記の口・照会の流れ・番号から動作を引く方法・部品を開いて結果を 1 回返す橋。
- **依存の向き**: `areka-reactor` の中は `api` → `tray_picture` → `menu_picture` → `menu_row` → `menu` → `mod` の順に、右が左を使う。`areka` の中は `icons` → `layout` → `plan` → `describe` の順とする。
- **steering との整合**: 失敗の道はすべて記録する。判断の分かれ目は、OS に触れない関数にして決定論テストで固定する。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| UI | WinUI3（Windows App Runtime 2.6.4）の `MenuFlyout`・`PathIcon`・`ImageIcon`・`WriteableBitmap` | 行・単色の図形・一覧の絵 | 自前の束縛で呼ぶ |
| UI（逃げ道） | Win32 の `TrackPopupMenuEx` | 同じ計画から出す | コードは変えない |
| 画像 | Windows の `LoadImageW`・WIC | `.ico` と PNG などの読み込み | 通知領域のアイコンと同じ読み手 |
| 束縛 | `tool-bindings`・指示書 `areka-reactor.txt` | 足す口の生成 | 下の「足す束縛」 |
| スレッド | 標準の `std::thread` 1 本・`mpsc` | 一覧の絵の読み込み | 新しい依存は無い |

**足す束縛**（試作で組めた行から、使う口だけを選ぶ）
- `Microsoft.UI.Xaml.Controls.IControl::put_Padding`
- `Microsoft.UI.Xaml.Controls.IMenuFlyoutItem::put_Icon`・`IMenuFlyoutSubItem::put_Icon`
- `Microsoft.UI.Xaml.Markup.XamlReader::Load`
- `Microsoft.UI.Xaml.Controls.ImageIcon::CreateInstance`・`IImageIcon::put_Source`
- `Microsoft.UI.Xaml.IUIElement::put_Opacity`
- `Microsoft.UI.Xaml.IUIElement::put_HighContrastAdjustment`・`Microsoft.UI.Xaml.ElementHighContrastAdjustment::None`
- 試作に無い行: `Microsoft.UI.Xaml.Automation.AutomationProperties::SetItemStatus`
- `Microsoft.UI.Xaml.Media.Imaging.WriteableBitmap::CreateInstanceWithDimensions`・`IWriteableBitmap::get_PixelBuffer`・`IBufferByteAccess`
- 試作に無い行: `CoInitializeEx`・`CoUninitialize`・`CoCreateInstance`・`COINIT_MULTITHREADED`・`CLSCTX_INPROC_SERVER`・`CLSID_WICImagingFactory`・`IWICImagingFactory::CreateBitmapFromHICON`・`IWICBitmapSource::{GetSize, GetPixelFormat, CopyPixels}`・`GUID_WICPixelFormat32bppBGRA`・`GUID_WICPixelFormat32bppPBGRA`
- 古い形の `.ico` の透明が正しく出ないときだけ足す行: `GetDIBits`・`GetIconInfo`・`GetDC`・`ReleaseDC`・`DeleteObject`（既に在るものは除く）

## File Structure Plan

### Directory Structure
```
crates/areka/src/menu/
├── layout.rs               # 新: 並び・まとめの見出し・区切り線の表（ここだけで決める）
├── layout_tests.rs         # 新: 表と計画の組み合わせの試験
├── icons.rs                # 新: 図形の文字列 20 個と、枠から図形を引く関数
└── icons_tests.rs          # 新: 割り当ての漏れと図形の文字列の書式の試験

crates/areka/menu-icons/    # 新: 絵の原本と作り方（実行時もビルドも読まない）
├── README.md               # 原本の表・割り当て・画風の決まり・利用条件の記録
├── convert.py              # 原本から図形の文字列を作る道具
└── a1.svg d1.svg e1.svg f2.svg check.svg

crates/areka-reactor/src/reactor_thread/
├── menu_row.rs             # 新: 行の寸法・余白・図形・絵・選べるか・アクセスキーを行に当てる
├── menu_row_tests.rs       # 新
├── menu_picture.rs         # 新: 一覧の絵の読み手のスレッド・控え・行への受け渡し
└── menu_picture_tests.rs   # 新
```

`crates/areka/menu-icons/` は、仕様の `art/` から選ばれた絵の原本・道具・記録を写して作る。仕様のフォルダは完了のときに移るので、コードと後の仕様からは `crates/areka/menu-icons/` を指す。

### Modified Files

**並びと項目名（`areka`・`areka-kanade`）**
- `crates/areka/src/menu/mod.rs` — `Frame::ORDER` を `Frame::ALL` に改める（登記の添字のための全部の枠。並びの意味は持たない）。`MenuItem` に `icon` を足す。
- `crates/areka/src/menu/plan.rs` — `build` が `layout` の表を読む形にする。`group_of` を消す。`PlanEntry::Item`・`PlanEntry::Submenu` に `icon` を足す。
- `crates/areka/src/menu/captions.rs` — `CloseAll` の行を `quitbutton.caption` にし、誤った説明を直す。
- `crates/areka-kanade/src/schedule/resources.rs` — `ALLOWED_RESOURCE_IDS` に `quitbutton.caption` を足して 28 個にし、コメントと試験の名前の数を直す。

**アイコン（`areka`・`areka-ghost`）**
- `crates/areka/src/menu/*_frame.rs` と `mod.rs` の供給関数 — `icon` を書く。`info_frame.rs` は子の 2 つにも書く。`shell_frame.rs`・`balloon_frame.rs`・`roots_frame.rs` の一覧の子は `None`。
- `crates/areka/src/menu/ghost_frame.rs`・`call_ghost_frame.rs` — `ghost_entries` が、フォルダ名・ラベルに加えて絵の指定を返す。
- `crates/areka/src/menu/describe.rs` — `icon` を記述へ写す。
- `crates/areka-ghost/src/catalog.rs` — `GhostEntry` に `icon: Option<String>` を足す。`ghost_at` が既に読んだ descript から取る。
- `crates/areka/src/reactor/icon_image.rs`・`seat_icons.rs` — 使えない理由を「ファイルと理由の文」に直す所を 1 つの関数にし、通知領域と一覧で分け合う。
- `crates/areka/src/reactor/desk.rs` — `FoundationConfig` に一覧の絵の読み手を渡す。

**描画（`areka-reactor`）**
- `crates/areka-reactor/src/api.rs`・`lib.rs` — `MenuIcon`・`MenuPicture`・`PictureSource`・`UnusablePicture` を足して公開する。記述の 2 つの型に `icon` を足す。
- `crates/areka-reactor/src/reactor_thread/menu.rs` — 行ごとの組み立てを `menu_row` へ移す。`MenuPart` が `MenuPictures` を持つ。組み終えて `ShowAt` を呼ぶ前に、絵の行を `MenuPictures::begin` へ渡す。
- `crates/areka-reactor/src/reactor_thread/mod.rs` — 起床のたびに、仕事を汲んだ後で `MenuPart` に届いた絵を渡させる（`MenuPictures::deliver`）。土台を作るときに、`FoundationConfig` の読み手の関数と `Waker` を `MenuPart` へ渡す。
- `crates/areka-reactor/src/reactor_thread/tray_picture.rs` — `load_file` の読む順（`LoadImageW` が先、断られたら `decode`）を `read_file` に分ける。
- `crates/tool-bindings/src/areka-reactor.txt`・`crates/areka-reactor/src/bindings.rs` — 口を足して生成し直す。

**型の変更に合わせる所** — `MenuItem`・`PlanEntry`・記述の型・`GhostEntry`・`FoundationConfig` を直に組む試験と `crates/areka/src/reactor/trial.rs`。欄を足すだけで、確かめる中身は変えない。

**実機の試験**
- `crates/areka/tests/reactor_menu_real_run.rs` — 押す行の探し方を新しい並びに合わせる。
- `crates/areka/tests/reactor_real_run/menu_look.rs` — 新: 行の送り・図形 20 個・一覧の絵・3 つのテーマの写し。

**文書**
- `dist/README.txt` — 「■ 右クリックメニュー」の節と、置き場の項目を選ぶ手順（ほかの節にもある）。
- `doc/settings-map.md` — 5.6 の「今の項目」「予定の項目」と、「5 つの出どころ」の表。
- `doc/ukadoc-coverage/ledger/shiori.toml` — `quitbutton.caption` を実装済みにし、`ukadoc-survey` で派生の文書を作り直す。
- `.kiro/steering/tech.md`・`structure.md` — メニューの説明。

## System Flows

### メニューを開いてから一覧の絵が出るまで

```mermaid
sequenceDiagram
    participant Main as Main thread
    participant Menu as Reactor thread
    participant Reader as Picture reader
    Main->>Menu: Open with description
    Menu->>Menu: Build rows and set known pictures
    Menu->>Reader: Request all pictures with last known stamps
    Menu->>Menu: ShowAt
    loop each picture
        Reader->>Reader: Resolve and compare stamp
        alt same stamp
            Reader->>Reader: Skip
        else new or changed
            Reader->>Reader: Read and fit to side
            Reader->>Menu: New stamp and result, then wake
            Menu->>Menu: Store both and set source on rows
        end
    end
```

- メニューは読み込みを待たずに開く。主スレッドも reactor のスレッドも、絵のためにファイルへ触らない。
- 控えに在る絵は、行を組むときにその場で入れる。2 回目からは、開いた時点で絵が出ている。
- 開くたびに、控えに在る絵も含めて全部を読み手に頼む。前に見たファイルの様子（更新時刻と大きさ）を添えるので、読み手は、変わっていなければ読まない。変わっていれば読み直し、開いているメニューの行へ入れる。
- メニューが先に閉じても、結果は控えに入る。次に開いたときに使う。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|-------------|---------|------------|------------|-------|
| 1.1 | 行の送りの差が 2 画素以内 | MenuRow | `ROW_PADDING` | — |
| 1.2 | 区切り線をまたぐ送り | MenuRow | `SEPARATOR_PADDING` | — |
| 1.3 | 子のメニューも同じ送り | MenuRow | `dress_item`・`dress_submenu` | — |
| 1.4 | 直前の入力によらない | MenuRow | `ROW_PADDING` | — |
| 1.5 | アイコン・チェック・選べるかによらない | MenuRow | `ROW_PADDING` | — |
| 1.6 | 文字を大きくしても切れない | MenuRow | 高さを決め打ちしない | — |
| 2.1 | 13 行・区切り線 4 本 | MenuLayout, MenuPlan | `SECTIONS` | — |
| 2.2 | 「位置を戻す」の子 | MenuLayout | `RESET_POSITIONS` | — |
| 2.3 | 「置き場」の子 | MenuLayout | `ROOTS` | — |
| 2.4 | 「情報」の子 | InfoFrame（今のまま） | `info_item` | — |
| 2.5 | 空のまとめの見出しを出さない | MenuPlan | `build` | — |
| 2.6 | 選べる子が無ければ選べない | MenuPlan | `build` | — |
| 2.7 | 余分な区切り線を出さない | MenuPlan | `build` | — |
| 2.8 | 通知領域からも同じ並び | MenuPlan | `build` | — |
| 3.1 | 項目を減らさない | MenuLayout | `SECTIONS` と `Frame::ALL` の突き合わせ | — |
| 3.2 | 同じ動作を 1 回 | MenuPlan | `MenuPlan::action` | — |
| 3.3 | チェックと選べる条件は同じ | 供給関数（条件は今のまま） | `Supplier` | — |
| 3.4 | 今の `*.caption` を使い続ける | MenuCaptions | `FRAME_CAPTIONS` | — |
| 3.5 | まとめの見出しは固定の名前 | MenuLayout | `Group.label` | — |
| 3.6 | `quitbutton.caption` | MenuCaptions | `FRAME_CAPTIONS`・`ALLOWED_RESOURCE_IDS` | — |
| 3.7 | 空の一覧の見出しは残す | 供給関数・MenuPlan | `build` | — |
| 4.1 | 固定の 20 個に絵を出す | MenuIcons, MenuRow | `of_frame`・`MenuIcon::Glyph` | — |
| 4.2 | ゴーストの絵を元の色と比で出す | GhostCatalog, MenuPicture | `MenuIcon::Picture` | 絵の流れ |
| 4.3 | にじみの無い大きさ | MenuRow, MenuPicture | `picture_side` | 絵の流れ |
| 4.4 | 図形は文字と同じ色 | MenuRow | `PathIcon` | — |
| 4.5 | 選べない行の絵も薄い | MenuRow | `DISABLED_PICTURE_OPACITY` | — |
| 4.6 | 固定の項目は ✓ に替え、一覧は両方出す | MenuRow | `CHECK_GLYPH`・WinUI のテンプレート | — |
| 4.7 | 項目名の左端がそろう | MenuRow | WinUI のテンプレート | — |
| 4.8 | 読み上げの名前は項目名だけ・チェックは状態で渡す | MenuRow | `AutomationProperties.ItemStatus` | — |
| 4.9 | 失敗を記録し文字だけで出す | MenuRow, MenuPicture | 記録の表 | 絵の流れ |
| 4.10 | `icon` の無い行は文字だけ | GhostCatalog, 供給関数 | `MenuItem.icon` が `None` | — |
| 4.11 | 読み込みを待たない | MenuPicture | `begin` | 絵の流れ |
| 4.12 | 後から出しても名前が動かない | MenuPicture | 空の `ImageIcon` を先に置く | 絵の流れ |
| 4.13 | 変わらない間は使い回す | MenuPicture | `Stamp` | 絵の流れ |
| 5.1 | 残りの絵も Recraft V4 | MenuIconSources | `README.md` の原本の表 | — |
| 5.2 | モデルを替える前に了承 | MenuIconSources | `README.md` の手順 | — |
| 5.3 | 画風の案を見せる | MenuIconSources | 要件の討議で済んだ | — |
| 5.4 | 残りの図柄を見せる | MenuIconSources | 設計の段で見せる | — |
| 5.5 | 全部の選択を実装の前に得る | MenuIconSources | 要件の「選んだアイコン」 | — |
| 5.6 | 原本と記録を持つ | MenuIconSources | `crates/areka/menu-icons/` | — |
| 5.7 | 画風の決まりを持つ | MenuIconSources | `README.md` の画風の決まり | — |
| 5.8 | 配布物に表示しない | MenuIconSources | `dist/`・`THIRD-PARTY-NOTICES.md` に書かない | — |
| 6.1 | Win32 も同じ並び | MenuPlan | `win32::build`（変えない） | — |
| 6.2 | 案内の項目は先頭のまま | MenuPlan | `with_leading_item`（変えない） | — |
| 6.3 | Win32 はアイコンと余白を変えない | Win32Menu | `icon` を読まない | — |
| 7.1 | 行の数を 1 か所に置く | MenuRow | 名前つきの定数 | — |
| 7.2 | 並びを 1 か所で決める | MenuLayout | `SECTIONS` | — |
| 7.3 | 資源で当てるときの形 | MenuRow | 資源を使わないので当たらない | — |
| 7.4 | 依存を足さない | MenuRow, MenuPicture | 束縛の行だけを足す | — |
| 7.5 | 絵の割り当ては外で決める | MenuIcons | `MenuIcon` | — |
| 8.1 | 並びの試験 | MenuLayout, MenuPlan | `layout_tests` | — |
| 8.2 | 移した項目の動作の試験 | MenuPlan | `layout_tests` | — |
| 8.3 | 絵の割り当ての試験 | MenuIcons | `icons_tests`・一覧の枠の試験 | — |
| 8.4 | コードを変える前の計測 | MenuRow | 「計測」の節 | — |
| 8.5 | 実装の後の確かめ | RealRunTests | `menu_look` | — |
| 8.6 | 実機の試験を直す | RealRunTests | `reactor_menu_real_run` | — |
| 8.7 | `dist/README.txt` | Documents | — | — |
| 8.8 | `doc/settings-map.md` | Documents | — | — |
| 8.9 | 50 体で開く時間を比べる | MenuPicture | 「計測」の節 | — |

## Components and Interfaces

| Component | Domain/Layer | Intent | Req Coverage | Key Dependencies | Contracts |
|-----------|--------------|--------|--------------|------------------|-----------|
| MenuLayout | `areka` 計画 | 並びとまとめ方の表 | 2.1–2.3, 3.1, 3.5, 7.2, 8.1 | Frame (P0), MenuIcons (P1) | State |
| MenuPlan | `areka` 計画 | 表と登記から木を作る | 2.1, 2.5–2.8, 3.2, 3.7, 6.1, 6.2, 8.1, 8.2 | MenuLayout (P0), MenuCaptions (P0) | Service |
| MenuCaptions | `areka`・`areka-kanade` | 項目名のリソース | 3.4, 3.6 | kanade の許可の表 (P0) | State |
| MenuIcons | `areka` 計画 | 枠から図形を引く | 4.1, 7.5, 8.3 | MenuIconSources (P1) | State |
| GhostCatalog | `areka-ghost` | 一覧に `icon` の指定を載せる | 4.2, 4.10 | descript (P0) | State |
| MenuRow | `areka-reactor` | 1 行の見た目を作る | 1.1–1.6, 4.1, 4.3–4.9, 7.1, 7.3, 7.4, 8.4 | WinUI の束縛 (P0), MenuPicture (P1) | Service |
| MenuPicture | `areka-reactor` | 一覧の絵を別のスレッドで読む | 4.2, 4.3, 4.9, 4.11–4.13, 7.4, 8.9 | tray_picture (P0), Waker (P0) | Service, State |
| Win32Menu | `areka` 表示 | 今のまま | 6.3 | MenuPlan (P0) | — |
| MenuIconSources | リポジトリの資料 | 原本と作り方の記録 | 5.1–5.8 | — | — |
| RealRunTests | 実機の試験 | 新しい並びと見た目を確かめる | 8.5, 8.6 | 排他テストの机 (P0) | — |
| Documents | 文書 | 説明を新しい並びに合わせる | 8.7, 8.8 | — | — |

### 計画（`areka`）

#### MenuLayout

| Field | Detail |
|-------|--------|
| Intent | 並び・まとめの見出し・区切り線を 1 つの表で決める |
| Requirements | 2.1, 2.2, 2.3, 3.1, 3.5, 7.2, 8.1 |

**Contracts**: State [x]

##### State Management
```rust
/// 1 段目の 1 行。
pub(super) enum Row {
    Frame(Frame),
    Group(&'static Group),
}

/// まとめの見出し。動作もリソース名も持たない。
pub(super) struct Group {
    pub label: &'static str,
    pub glyph: &'static str,
    pub frames: &'static [Frame],
}

/// 上から順のまとまり。まとまりの間に区切り線が入る。
pub(super) static SECTIONS: &[&[Row]];
```

| まとまり | 行 |
|---|---|
| 1 | ゴースト・他のゴーストを呼ぶ・交代モード |
| 2 | シェル・バルーン・`RESET_POSITIONS`「位置を戻す」（シェル位置初期化・バルーン位置初期化） |
| 3 | ネットワーク更新・インストール…・`ROOTS`「置き場」（置き場を追加…・置き場を先頭へ・置き場を外す） |
| 4 | 設定…・情報 |
| 5 | 終了・すべて終了 |

- 不変条件: `Frame::ALL` の枠が、表にちょうど 1 回ずつ出る。決定論テストで固定する。
- まとめの見出しは `Frame` にしない。登記の口に出ないので、ほかの部品が誤って登記することも、リソース名を問い合わせることも無い。

#### MenuPlan

| Field | Detail |
|-------|--------|
| Intent | 登記の写しを表の順に並べ、見出しと区切り線を足した木を作る |
| Requirements | 2.1, 2.5, 2.6, 2.7, 2.8, 3.2, 3.7, 6.1, 6.2, 8.1, 8.2 |

**Contracts**: Service [x]

##### Service Interface
```rust
pub(crate) fn build(snapshot: Vec<(Frame, MenuItem)>, captions: &CaptionMap) -> MenuPlan;
```
- 入力: 写しの順は問わない。枠ごとに高々 1 つ。
- 枠の行: 登記が無ければ出さない。在れば今の `convert` で 1 行にする。
- まとめの見出しの行: 登記の在る子だけを並べる。子が 0 なら見出しを出さない。見出しの選べる・選べないは「選べる子が 1 つでもあるか」で決める。
- 区切り線: 前に行が出ていて、これから出すまとまりに行が 1 つ以上あるときだけ、間に 1 本入れる。
- 番号: 今と同じく、出た順（見出しの中へ先に降りる順）に 1 から振る。動作は元の枠と組で控えるので、選んだときの記録の `frame` も変わらない。
- 一覧が空の見出しは、供給関数が選べない見出しとして返す。`build` はそのまま写す。

キャラクターの右クリックと通知領域の右クリックは、同じ `build` を通る。Win32 のメニューは、この木を今の再帰のまま出す。

#### MenuCaptions

| Field | Detail |
|-------|--------|
| Intent | 「すべて終了」の項目名をゴーストに問い合わせる |
| Requirements | 3.4, 3.6 |

**Contracts**: State [x]

- `FRAME_CAPTIONS` の `CloseAll` を `(Some("quitbutton.caption"), CloseAll, "すべて終了")` にする。アクセスキーと使えない文言の扱いは、表の全部の行に同じ処理が当たる。
- `ALLOWED_RESOURCE_IDS` に同じ名前を足す。足さないと照会が送られない。
- 表の並びは `Frame::ALL` の順（判別値の順）のままとする。画面の並びとは関係しない。

#### MenuIcons

| Field | Detail |
|-------|--------|
| Intent | 固定の項目と見出しに図形を割り当てる |
| Requirements | 4.1, 7.5, 8.3 |

**Contracts**: State [x]

##### State Management
```rust
/// 枠に当てる図形。枠を足すと、ここを書くまで組めない。
pub(super) fn of_frame(frame: Frame) -> MenuIcon;

pub(super) const RESET_POSITIONS: &str;
pub(super) const ROOTS: &str;
pub(super) const README: &str;
pub(super) const VERSION_INFO: &str;
```
- `of_frame` は全部の枠を並べた `match` で書き、既定の枝を置かない。
- 供給関数は、項目名の `captions::default_label(frame)` と同じ書き方で `icon: Some(icons::of_frame(frame))` を書く。
- 図形の文字列は、`crates/areka/menu-icons/convert.py` の出力を写す。16×16 の座標で、使う命令は `M`・`L`・`C`・`Z` だけ。塗りの規則と範囲の印は付けない（描く側が付ける）。
- 割り当ては、要件の「選んだアイコン」の表に従う。

#### GhostCatalog

| Field | Detail |
|-------|--------|
| Intent | 一覧を作るときに読んだ descript から `icon` の指定も渡す |
| Requirements | 4.2, 4.10 |

**Contracts**: State [x]

- `GhostEntry.icon: Option<String>` は、書かれたままの値を持つ。空の値は無いものとする（今の読み方と同じ）。
- 素性の型 `Identity` は 7 項目と決まっているので、そこには足さない。
- `ghost_entries` は、`icon` の在るゴーストだけ `MenuIcon::Picture` を作る。`icon` が無ければ `None` で、何も記録しない。
- ファイルが使えるかはここで確かめない。確かめるとファイルに触るので、読み手のスレッドに任せる。

### 描画（`areka-reactor`）

#### 記述に載せる絵（`api.rs`）

```rust
/// 行の左に出す絵。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuIcon {
    /// 16×16 の座標の図形。文字と同じ色で塗る。
    Glyph(&'static str),
    /// ファイルの絵。元の色で出す。
    Picture(MenuPicture),
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct MenuPicture {
    /// ファイルを探す元のフォルダ。
    pub dir: PathBuf,
    /// 書かれたままのファイルの指定。
    pub file: String,
}

/// 一覧の絵の読み手。どちらも絵の読み手のスレッドで呼ぶ（COM は初期化済み）。
#[derive(Debug, Clone, Copy)]
pub struct PictureSource {
    pub resolve: fn(&Path, &str) -> Result<PathBuf, UnusablePicture>,
    pub decode: fn(&Path) -> Result<IconPixels, String>,
}

pub struct UnusablePicture {
    pub file: PathBuf,
    pub reason: String,
}
```
- `MenuItemDescription` と `SubmenuDescription` に `icon: Option<MenuIcon>` を足す。
- `FoundationConfig` に `menu_pictures: PictureSource` を足す。`resolve` は `icon_image::resolve` を通し、`decode` は通知領域と同じ関数を渡す。フォルダの外を指す `icon` は、`resolve` が今と同じく断る。
- 記録に書く項目名は、行の `label.text` を使う。

#### MenuRow

| Field | Detail |
|-------|--------|
| Intent | 1 行に余白・絵・選べるか・アクセスキーを当てる |
| Requirements | 1.1, 1.2, 1.3, 1.4, 1.5, 1.6, 4.1, 4.3, 4.4, 4.5, 4.6, 4.7, 4.8, 4.9, 7.1, 7.3, 7.4, 8.4 |

**Responsibilities & Constraints**
- メニューの行の寸法は、このファイルの定数だけが持つ。単位は拡大率 100% の画素。
- 余白を当てられない失敗は、今の `SetText` などと同じくメニューを開けない失敗にする。絵の失敗はメニューの失敗にしない。

**Contracts**: Service [x]

##### Service Interface
```rust
const ROW_PADDING: Thickness;             // 左 11・上 4・右 11・下 5
const SEPARATOR_PADDING: Thickness;       // 左 -4・上 4・右 -4・下 4
const ICON_SIDE: u32 = 16;
const CHECK_GLYPH: &str;                  // チェックの付いた固定の項目に出す ✓
const DISABLED_PICTURE_OPACITY: f64;      // 0.36

/// 図形の文字列から `PathIcon` の XAML を作る。
fn glyph_xaml(path: &str) -> String;
/// 拡大率に合わせた絵の一辺。
fn picture_side(dpi: u32) -> u32;
```

**行の余白**
- 項目・チェックつきの項目・見出しの 3 つの型に、同じ `ROW_PADDING` を `IControl::SetPadding` で当てる。1 段目も子のメニューも同じ関数を通る。
- 値を `11,4,11,5` にする理由: 直前の入力がマウスかキーボードだと、WinUI は余白をこの値で上書きする。同じ値を渡せば、どちらの道でも行の送りが変わらない。
- 高さは決め打ちしない。文字が大きくなれば、行もその分高くなる。
- 実測（試作・200% と 150%・拡大率 100% に直した画素）: `ROW_PADDING = 11,4,11,5` の行の送りは 31.0〜31.4 で、エクスプローラーは 32.0。差は 1 画素以内である。1 回目・マウスの後・タッチの後・キーの後の 4 つの条件で変わらず、子のメニューも同じだった。
- 別の拡大率などで差が 2 画素を超えたら、測った値を添えて開発者に相談する（A3）。そのときの候補は、項目の外側の余白 `Margin` で差を埋める形である。エクスプローラーの方が狭ければ負の値、広ければ正の値にする。`Padding` は広げない。マウスかキーの後に WinUI が `11,4,11,5` で上書きし、入力によって送りが変わるからである。
- 区切り線には `SEPARATOR_PADDING = -4,4,-4,4` を、同じ `SetPadding` で `MenuFlyoutSeparator` に当てる。WinUI の標準（`-4,1,-4,1`）では、区切り線をまたぐ送りが 34.0〜34.8 画素で、エクスプローラーの 41.0 画素より約 7 画素狭い。上下を 3 ずつ広げると 40.0〜40.7 画素になり、4 つの条件で変わらない。左右の値は標準のままにする。

**図形（`MenuIcon::Glyph`）**
- `XamlReader::Load` に `<PathIcon Data="F0 …"/>` を渡して作る。`F0` は偶奇の規則で塗る指定で、線の抜きを表す。`glyph_xaml` が必ず付けるので、渡す側は書かない。
- `PathIcon` の塗りは行の文字の色に従う。選べない行の薄さも、3 つのテーマの色も、WinUI が当てる。
- 図形は曲線のまま描かれるので、拡大率ごとの絵は要らない。
- WinUI は図形の大きさを原点から右端・下端までで測り、16×16 に伸ばす。右下に余白のある図形が大きくならないよう、`glyph_xaml` が範囲の印を足す。
- 範囲の印は、右下の角の長さ 0 の線 ` M16,16L16,16` とする。試作では、小さい三角と長さ 0 の線のどちらでも図形の範囲が 16×16 になった。点と印なしでは 10×10 に縮み、図形が引き伸ばされる。線は面積が無く、塗っても点が残らない。

**一覧の絵（`MenuIcon::Picture`）**
- 空の `ImageIcon` を行に置く。控えに絵が在ればその場で入れ、無ければ後で入れる。置き場所は最初から空くので、後から入れても項目名は動かない。
- 絵が使えないと分かっている行にも、空の `ImageIcon` を置く。絵が使えるようになったときも項目名が動かない。
- `ImageIcon` は文字の色に従わない。選べない行では `DISABLED_PICTURE_OPACITY` を自分で当てる。値は、WinUI の選べない文字の濃さ（明るいテーマ `#5C`・暗いテーマ `#5D`）に合わせた。
- 行には `HighContrastAdjustment` の `None` を当てる。既定のままだと、ハイコントラストのとき、WinUI が文字の色だけを差し替え、絵の `Opacity` を無視する。開いている行の図形と文字の色が食い違い、選べない行の絵が薄くならない。
- 空の `ImageIcon` に後から絵を入れても、50 行の項目名の左端は動かなかった（試作・4 種の絵の入れ方）。

**チェックと左端**
- 絵の在る行が段に 1 つでもあれば、WinUI はその段の全部の行に絵の場所を空ける。チェックの印・絵・項目名はこの順に並び、重ならない。
- WinUI は、チェックの印の付く型（`ToggleMenuFlyoutItem`）が段に 1 つでもあると、全部の行に印の場所（28 画素）を空ける。1 段目ではこれを避ける。
- 型の選び方は、行の絵とチェックだけで決める。描く側は、どの項目かを知らない。

| 行の絵 | チェックなし | チェックあり |
|---|---|---|
| 図形（固定の項目） | `MenuFlyoutItem` に、渡された図形 | `MenuFlyoutItem` に `CHECK_GLYPH`。`AutomationProperties.ItemStatus` に「オン」を渡す |
| ファイルの絵か、絵なし（一覧） | `MenuFlyoutItem`（今のまま） | `ToggleMenuFlyoutItem`（今のまま）に、在れば絵 |

- `CHECK_GLYPH` は `menu_row.rs` に置く。原本は `check.svg` である。項目の意味でなく「入っている」という状態の表し方なので、描く側が持つ。後から足すチェックつきの固定の項目も、同じ見え方になる。
- 供給関数の `checked` は変えない。Win32 のメニューは、今までどおりチェックの印を付ける。
- 「オン」を渡せないときは `warn!` で記録し、メニューは出す。

**読み上げ**: 名前は `Text` から作られる。絵に読み上げの属性は付けない。普通の型の行は「チェック済み」を伝えないので、上の表のとおり状態を渡す。

#### MenuPicture

| Field | Detail |
|-------|--------|
| Intent | ゴーストの絵を別のスレッドで読み、控え、開いているメニューの行へ入れる |
| Requirements | 4.2, 4.3, 4.9, 4.11, 4.12, 4.13, 7.4, 8.9 |

**Dependencies**
- Inbound: `MenuPart` — `MenuPictures` を 1 つ持ち、開くときに `begin`、起床のたびに `deliver` を呼ぶ（P0）
- Outbound: `tray_picture::read_file`・`fit` — ファイルの読みと大きさ合わせ（P0）
- Outbound: `Waker` — reactor のスレッドを起こす（P0）

**Contracts**: Service [x] / State [x]

##### Service Interface
```rust
/// 一覧の絵の控えと、読み手のスレッド。落とすと読み手を止めて待つ。
pub(super) struct MenuPictures { /* 下の表 */ }

impl MenuPictures {
    pub(super) fn new(source: PictureSource, waker: Arc<OnceLock<Waker>>) -> Self;
    /// 前のメニューの行を手放し、控えの絵を入れ、全部の鍵を読み手に頼む。ファイルには触らない。
    pub(super) fn begin(&mut self, rows: Vec<WaitingRow>, side: u32);
    /// 届いた結果を控えに入れ、開いているメニューの行へ入れる。
    pub(super) fn deliver(&mut self);
}

struct WaitingRow { picture: MenuPicture, label: String, element: ImageIcon }
```

##### State Management

控えは reactor のスレッドの 1 か所だけに置く。読み手のスレッドは何も覚えない。

```rust
/// 控えの鍵。同じ絵でも拡大率が違えば別に持つ。
#[derive(Clone, PartialEq, Eq, Hash)]
struct Key { picture: MenuPicture, side: u32 }

/// 控えの 1 件。見たファイルの様子と、その結果を必ず一緒に持つ。
struct Known { seen: Seen, bitmap: Option<WriteableBitmap> }

/// 見たファイルの様子。同じなら読み直しも記録もしない。
#[derive(Clone, PartialEq, Eq)]
enum Seen {
    /// ファイルが在った。読めたかどうかは `bitmap` の有無で分かる。
    File { path: PathBuf, modified: SystemTime, len: u64 },
    /// ファイルに解けなかった・様子を見られなかった。
    Unusable { file: PathBuf, reason: String },
}

/// 読み手への頼み。`known` は前に見た様子。
struct Request { menu: u64, key: Key, known: Option<Seen> }

/// 読み手からの返事。様子が `known` と同じなら送らない。
struct Reply { menu: u64, key: Key, seen: Seen, pixels: Result<Vec<u8>, String> }
```

| 持つもの | 消えるとき |
|---|---|
| 今のメニューの行（`WaitingRow`） | 次の `begin`・`MenuPictures` を落とすとき |
| 鍵ごとの控え（`Known`） | 次のメニューに無い鍵は `begin` で捨てる。`MenuPictures` を落とすときに全部 |

- `begin` は、絵の行が 0 でもメニューを開くたびに呼ぶ。前のメニューの行を手放すためである。
- `begin` は、控えに在る鍵も頼む。頼まないと、ファイルが変わったことに気付けない。
- 使えない絵も `Known` に残す。壊れたファイルも、変わらない間は読み直さず、記録も 1 回だけになる。
- `WriteableBitmap` を作れなかったときは、控えに入れない。次に開いたときにもう一度読む。
- 開いたメニューごとに番号 `menu` を振る。前のメニューへの返事は捨てる。読み手は、新しい頼みが届いていれば、古いメニューの残りを読まない。
- 読み手は、絵の行が在るメニューを初めて開いたときに 1 本だけ起こす。頼みを順に処理するので、同じファイルを同時に 2 回読まない。
- 同じゴーストが「ゴースト」と「他のゴーストを呼ぶ」の両方に在っても、鍵は 1 つで、読むのは 1 回である。返事は、同じ鍵の全部の行に入れる。
- 控えは、直前のメニューに在るゴーストの数を超えない。
- 変わったファイルは、読み直すまで前の絵を出し、読み終えたら入れ替える。使えなくなったら絵を外す。

**絵の作り方**
1. `resolve` でファイルに解き、更新時刻と大きさを見る。頼みの `known` と同じなら、返事をせずに終わる。
2. `tray_picture::read_file` で読む。`.ico` は Windows が一辺 `side` に近い絵を選び、ほかの形式は WIC が 1 コマ目を読む。どちらも通知領域のアイコンと同じ絵になる。
3. `.ico` の取っ手は、WIC の `CreateBitmapFromHICON` で画素に直す。ほかの形式は、`fit` が縦横の比を保って一辺 `side` に収める。古い形の `.ico`（α が無く、抜きの面を別に持つ）でも透明が正しく出ることは、まだ確かめていない。決定論テストで先に確かめ、出なければ `GetDIBits` で色と抜きの面を読んで組み立てる。
4. α を掛けた BGRA にして、reactor のスレッドへ送る。
5. reactor のスレッドが `WriteableBitmap` に写し、待っている行の `ImageIcon` に入れる。

正方形でない `.ico` は、`LoadImageW` が同じ幅と高さに伸ばす。通知領域のアイコンと同じ見え方なので、そのまま使う（A4）。

`side` は `16 × DPI ÷ 96` を四捨五入した値で、DPI はメニューを出す点のモニターから取る。画面の画素と 1 対 1 になる。

1 画素ごとに白と黒が入れ替わる絵を試作で出し、画面の画素と比べた。200% と 150% のどちらも、渡した画素がそのまま出て、にじまなかった。

```rust
/// ファイルから読んだ絵。通知領域は取っ手に、一覧は画素に直して使う。
pub(crate) enum FilePicture { Icon(OwnedIcon), Pixels(Vec<u8>) }

pub(crate) fn read_file(
    path: &Path,
    decode: fn(&Path) -> Result<IconPixels, String>,
    size: u32,
) -> Result<FilePicture, String>;
```

**スレッドの始まりと終わり**
- `std::thread::Builder` で名前 `areka-menu-picture` を付けて起こす。`areka_actor::spawn_actor` は、起こせないときに panic する。絵のためにメニューを失わないよう、ここでは使わない。
- 始めに `CoInitializeEx(COINIT_MULTITHREADED)`、終わりに `CoUninitialize` を呼ぶ。
- `MenuPictures` を落とすと、頼みの線を閉じ、止める旗を立てて、終わりを待つ。土台の持ち物（`Stage`）と一緒に、XAML を畳む前に落ちる。落ちた後の起床では持ち主が無いので、`deliver` は呼ばれない。読み手は 1 枚ごとに旗を見る。待ちが延びたときは、土台を止める上限（3 秒）の記録が今のとおり出る。

**`BitmapImage` に任せない理由**

`BitmapImage` に `file:` の URI を渡す形も、試作では同じくらいの速さで動いた。それでも画素を自分で渡す。

- ファイルを解く処理は、どのみち別のスレッドが要る。
- 読んだファイルをいつ閉じるかを決められない。開いたままだと、ゴーストの更新がファイルを書き換えられないおそれがある。
- 変わったファイルを読み直すかは、WinUI の控えしだいになる。
- 動く GIF が動く。1 コマ目だけにするには、止める処理が要る。

**開く時間の実測**（試作・200%・「ゴースト」と「他のゴーストを呼ぶ」に 50 体ずつ・絵の無い一覧との差）

| 測ったもの | 起動して最初の 1 回（各 10 回の中央値の差） | 2 回目から（中央値の差） |
|---|---|---|
| 1 段目のメニューが開くまで | +1.7 ミリ秒 | −2.9 ミリ秒 |
| 1 段目のメニューの最初の描画まで | +1.5 ミリ秒 | −4.2 ミリ秒 |
| 「ゴースト」の一覧の最初の描画まで | +10.6 ミリ秒 | +5.6 ミリ秒 |

どれも 16 ミリ秒以内なので、一覧の絵を出す。ただし「ゴースト」の一覧の最初の 1 回は、平均の差が 14.3 ミリ秒（標準誤差 3.9）で、余裕は小さい。測ったのは、別のセッションが動いている PC である。試作の画素は作り物なので、ファイルを読む時間は入っていない。読むのは別のスレッドで、開く時間には足されない。

`BitmapImage` は `.ico` を出せた。それでも、上の理由で画素を渡す形にする。

### 資料と文書

#### MenuIconSources
- `crates/areka/menu-icons/README.md` は、`art/README.md` の中身（モデル・指示の文・request の番号・日付・利用条件の URL と確かめた日・画風の決まり・変換の方法）を引き継ぐ。
- 「ほかのモデルに替えるときは、使う前に利用条件を開発者に示して了承を得る」を手順に書く。
- `dist/README.txt` と `THIRD-PARTY-NOTICES.md` には、生成 AI のことも出どころも書かない。

#### Documents
- `dist/README.txt` は、1 段目の 13 行と見出しの下を書き、置き場の操作は「置き場」→「置き場を追加…」の形にそろえる。
- `doc/settings-map.md` は、着地した「設定…」「情報」「バージョン情報」を「予定の項目」から「今の項目」へ移す。

## Data Models

保存するデータは無い。メモリの上の形は、上の `Row`・`MenuIcon`・`Key`・`Known`・`Seen` で全部である。設定・記憶・ファイルの形式は変えない。

## Error Handling

### Error Strategy

絵の失敗は、その行を文字だけにして続ける。メニューと、ほかの行の絵は変わらない。失敗はどれも記録する。

| 起きること | 行の見え方 | 記録 |
|---|---|---|
| 図形を作れない・行に付けられない | 文字だけ | `warn!` `menu_icon_failed`（`label`・`detail`） |
| `icon` のファイルが無い・フォルダの外・読めない | 文字だけ（絵の場所は空く） | `warn!` `menu_picture_unusable`（`label`・`file`・`reason`） |
| 絵を画面の部品にできない | 文字だけ | `warn!` `menu_icon_failed` |
| 読み手を起こせない・COM を始められない・読み手が落ちた | 控えに無い絵は出ない | `error!` `menu_picture_reader_failed`（`stage`・`error`） |
| モニターの DPI を取れない | 拡大率 100% の大きさで出す | `warn!` `menu_picture_dpi_unknown` |
| ゴーストに `icon` が無い | 文字だけ | 記録しない |

- 一覧の絵の同じ失敗は、メニューを開くたびには記録しない。控えの `Seen` が変わったときだけ記録する。
- 図形の失敗は、開くたびに記録する。図形の文字列は組み込みなので、失敗は作りの誤りか WinUI の異常であり、ふだんは起きない。
- 読み手が落ちたときは、次にメニューを開いたときに起こし直す。
- 余白か `HighContrastAdjustment` を当てられないときは、今の部品の失敗と同じ道で Win32 のメニューに替わる。

### Monitoring
- 今の `reactor_part_opened` の `open_ms` で、開くまでの時間を見られる。
- `debug!` `menu_pictures_begun` に、絵の行の数・控えから入れた数・頼んだ数を残す。実機の試験が使い回しを確かめるのに読む。

## Testing Strategy

### Unit Tests（決定論）

**並びと動作**（`layout_tests.rs`・`plan_tests.rs`）
- 16 枠が全部在るとき: 13 行・区切り線 4 本・2 つのまとめの見出しの中身を、書き下した期待値で確かめる。
- 一部の枠が無いとき: まとまりが丸ごと無い・まとめの見出しの子が 1 つだけ・子が 0・先頭と末尾のまとまりが無い。
- まとめの見出しの子が全部選べないときだけ、見出しも選べない。
- `Frame::ALL` の枠が、表にちょうど 1 回ずつ出る。
- 見出しの下へ移した 5 つの項目の番号から、元の枠と元の動作が引ける。
- 案内の項目を足しても、先頭の 1 行と区切り線のほかは変わらない。
- `Frame::ORDER` の位置を見ていた試験（`ghost_swap_frame_tests.rs`・`reset_balloon_pos_frame_tests.rs`）は、表の試験に置き換える。

**項目名**（`captions_tests.rs`・`resources.rs`）
- `quitbutton.caption` の文言が「すべて終了」に使われる。返らないとき・空のときは既定の名前になる。
- `close_all_frame_tests.rs` は「すべて終了」にリソース名が無いことを確かめているので、`quitbutton.caption` を持つことの確かめに直す。
- 許可の表が 28 個ちょうどである。まとめの見出しの名前は問い合わせに出ない。

**絵の割り当て**（`icons_tests.rs`・一覧の枠の試験・`describe_tests.rs`）
- 本物の登記から作った計画で、固定の 20 行すべてに図形が在り、20 個とも違う。
- 一覧では、`icon` の在るゴーストの行にだけ絵の指定が在る。シェル・バルーン・置き場の一覧には無い。
- 図形の文字列は `M`・`L`・`C`・`Z` と数だけでできていて、座標が 0〜16 に収まる。
- `describe` が絵の指定をそのまま写す。

**行と一覧の絵**（`menu_row_tests.rs`・`menu_picture_tests.rs`・`tray_picture_tests.rs`）
- チェックの付いた行の型の選び方: 図形の行は普通の型と ✓、一覧の行はチェックの印の型になる。1 段目には、チェックの印の型が出ない。
- `glyph_xaml` が `F0` と範囲の印を付ける。`picture_side` が 96・120・144・168・192 DPI で 16・20・24・28・32 を返す。
- 使い回しの判断: 同じなら読まない・更新時刻か大きさが変われば読む・拡大率が変われば読む・無くなった鍵を捨てる・同じ失敗は 1 回だけ記録する・失敗から直ったら読む。
- 控えに在る鍵も頼みに入る。絵の行が 0 のメニューを挟んだ後も、同じ絵がもう一度出る。画面の部品を作れなかった絵は、次に開いたときに読み直す。
- 前のメニューへの返事を捨てる。同じ鍵の 2 行に両方入る。
- `.ico`（α つき・古い白黒の抜き）と PNG と縦長の PNG が、期待した画素と透明になる。動く画像は 1 コマ目になる。
- 読み手を止めると、残りの頼みを読まずに終わる。

### Integration Tests
- Win32 のメニューが、同じ計画から同じ並び・見出し・区切り線・項目名を出す（`win32` の今の試験を新しい並びに合わせる）。
- 通知領域とキャラクターの 2 つの入口から、同じ計画ができる。
- `tool-bindings` の生成し直しで、束縛に差が出ない。

### E2E/UI Tests（実機・排他テストの机が要る）

**今ある 2 本の直し**（`reactor_menu_real_run.rs`）
- WinUI3: マウスを上から下へ動かして、子のメニューが開く行を数える。最後の行までなぞり、開いた見出しの数が、試験の検体で選べる見出しの数と合うときだけ、「位置を戻す」の行に戻る。選べる見出しは、検体（ゴースト・シェル・バルーンの数と置き場の渡し方）で決まるので、試験に書き下す。開いた子のメニューの 1 行目を押し、記録の `frame=ResetPosition` がちょうど 1 件であることを見る。1 段目の項目は押さないので、「ネットワーク更新」や「終了」を押すことが無い。数が違えば、何も押さずに失敗する。
- Win32: 見出し「位置を戻す」まで下キーで動き、右キーで開き、Enter で「シェル位置初期化」を選ぶ。
- 並びの変更とこの直しは、同じタスクで行う。間でこの 2 本を動かさない。

**見た目の確かめ**（`menu_look.rs`・Windows App Runtime 2.6.4 の PC・新しい並びの試験が通った後）
- 図形 20 個が全部作れ、`menu_icon_failed` が 0 件である。
- `.ico`・PNG・壊れたファイル・`icon` なしの 4 種の検体のゴーストで、絵が出る行と文字だけの行が期待どおりである。検体はワークツリーの `target\` の下に作る（同梱の `emo2` は `icon` を持たない）。
- 2 回目に開いたとき、絵を読み直さない。
- 1 段目と子のメニューの行の送りを測る。1 回目・マウスの後・タッチの後・キーの後で比べる。拡大率は 200%・150%・100% の 3 つとする。100% は、2 枚目の画面を数分だけ切り替えて測り、元に戻す。切り替える前に開発者に声をかける。
- 明るいテーマ・暗いテーマ・ハイコントラストの写しを残す。チェックと絵の重なり・選べない行の薄さ・項目名の左端・一覧の絵のにじみ（200% と 150%）を見る。
- 「テキストのサイズ」を大きくして、項目名の上下が切れないことを見る。
- 交代モードを入れる前と後で、1 段目の項目名の左端が動かず、アイコンが ✓ に替わる。
- UI オートメーションで読んだ項目の名前が、項目名と一致する。交代モードを入れた行の `ItemStatus` が「オン」である。ナレーターで読ませ、オンが伝わるかを聞いて記録する。試作の計測の道具（PowerShell）で読み、結果を記録に残す。

### Performance

**計測**（コードを変える前・試作は `target\popup-menu-proto\`）

| 測るもの | 条件 | 使う所 |
|---|---|---|
| 今のメニューと、余白を詰めたメニューの行の送り | 200% と 150%・1 回目／マウスの後／タッチの後／キーの後 | `ROW_PADDING`・広い余白の理由の判定 |
| エクスプローラーの行の送り | 同じモニター・マウスで右クリック | 1.1・1.2 の合否 |
| 開く時間 | 50 体＋50 体・絵なしと、絵の入れ方ごと | 8.9 の判断 |
| 開く時間 | 固定の図形 20 個の有無 | 図形を作る時間の記録 |
| 後から入れた絵で項目名が動くか | 子のメニューが開いた後に入れる | 4.12 |
| 範囲の印の形ごとの図形の大きさ | 4 通り | `glyph_xaml` |

広い余白になる理由は、見立てのとおりだった。今のメニューの行の送りは、1 回目とタッチの後が 39.0〜39.3 画素、マウスの後とキーの後が 31.0〜31.4 画素である。WinUI は直前の入力で余白を選び、入力がまだ無いときは広い方になる。

結果は `research.md` に残す。実装の後は、同じ条件の行の送りと `open_ms` を測り直す。

## Migration Strategy

保存したデータの移し替えは無い。実装の順だけを決める。

1. `readme-viewer` の着地の後に `main` を取り込む。`api.rs`・`lib.rs`・`dist/README.txt` が重なる。
2. 20 個の絵の選択が、要件の「選んだアイコン」の表に書かれていることを確かめる。
3. 並び・項目名・実機の試験 2 本の直しを、1 つのまとまりとして入れる。
4. 行の余白と図形を入れる。
5. 一覧の絵を入れる（計測で出すと決まったとき）。
6. 見た目を実機で確かめ、文書を直す。

## 設計で置いた前提

議題にはしなかったが、変わりうる前提と、変わったときに直す所を示す。

| # | 前提の対象 | この設計の前提 | 変わったら直す所 |
|---|---|---|---|
| 1 | エクスプローラーとの差が 2 画素を超えたとき | 開発者に相談する。候補は `Margin`（狭める・広げるの両方） | `menu_row.rs` |
| 2 | 選べない行の絵の薄さ | 0.36（WinUI の選べない文字と同じ濃さ） | `DISABLED_PICTURE_OPACITY` |
| 3 | 絵の原本の置き場 | `crates/areka/menu-icons/` | 「File Structure Plan」 |
| 4 | 変わった絵を読み直すまでの見え方 | 前の絵を出し、読み終えたら入れ替える | `menu_picture.rs` |
