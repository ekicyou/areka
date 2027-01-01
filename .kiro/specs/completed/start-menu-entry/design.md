# 設計: start-menu-entry

## Overview
**目的**: winget か zip で areka を入れた利用者が、右クリックメニューの「スタートメニューに登録」を選ぶだけで、スタートメニューから areka を起動できるようにする。

**使う人**: ふつうの利用者。登録済みならチェックが付き、もう一度選ぶと外れる。

**変わる所**: 本体 `crates/areka` に、ショートカットを扱う部品 1 つと、メニューの枠 1 つを足す。計画・WinUI3・Win32 の描き方は変えない。束縛・テスト・説明の文は、枠が 1 つ増えることに合わせて直す。

この文書は Linux で書いた。設計の芯のコードは、写しの中で Windows 向け（`x86_64-pc-windows-msvc`）の型検査に通した。動かしてはいない。確かめていない動きには【未確認】と付け、「確かめていない Windows の動き」に、仮の答えと、違ったときに直す所を並べた。

### Goals
- 項目 1 つで、登録・解除・書き替えができる。
- 利用者が作ったショートカットを、書き替えも消しもしない。
- 決定論テストを何度回しても、本物のスタートメニューを読まず、書かない。実機のテスト（`menu_look.rs`・`reactor_menu_real_run.rs`・`ghost_call_real_run.rs` など）は本物の areka のメニューを開くので、読むだけはする。

### Non-Goals
- インストーラー版・デスクトップとスタートアップへのショートカット・ピン留め・全員向けの登録・ゴーストを選ぶショートカット。
- `winget uninstall` のときの後片付け。
- 失敗を利用者の画面に出すこと。
- 起動時の自動の直し。

## Boundary Commitments

### This Spec Owns
- プログラムのフォルダの直下の `areka.lnk` と、書き替えの途中だけ在る `areka.lnk.tmp`。
- ショートカットの状態の決め方（`LinkState`）と、選ばれたときの動作の決め方。
- メニューの枠 `Frame::StartMenu`（登記・名前・位置・図形）。
- この項目についての利用者向けの説明。

### Out of Boundary
- メニューの計画・行の寸法・チェックの描き方（`menu/plan.rs`・`menu/win32.rs`・`areka-reactor`）。
- MSIX 版かどうかの判定（`areka_session::package`）と、読み取りだけの起動の印（`areka_session::readonly`）。読むだけで変えない。
- 今の `areka.exe` の解き方（`areka_session::boot_config::exe_location`）。
- 二重起動の扱い（`double-boot-guard`）。
- `\![create,shortcut]`。

### Allowed Dependencies
- `menu/start_menu_frame.rs` → `start_menu.rs` の向きだけ。`start_menu.rs` は `menu` を知らない。
- `start_menu.rs` が使ってよい物: 標準ライブラリ、`windows-core`、`crate::bindings`、`tracing`、`bevy_ecs`（資源の型）、`areka_session::boot_config::exe_location`。
- クレートは足さず、`crates/areka/Cargo.toml` は変えない。
- COM の `unsafe` は `start_menu.rs` に閉じる。

### Revalidation Triggers
- `Frame` に別の枠が足される・`SECTIONS` の「通知を受け取る」の周りが変わる（`popup-menu-shell-look`・`tasktray-minimize`）。
- 枠の登記の場所（`menu/mod.rs` の `wire_runtime_menu`）が変わる。
- winget の入れ先のパスに版が入る。
- インストーラー版が作られる。同じ名前と置き場を使うと、`areka.lnk` の持ち主が 2 つになる。

## Architecture

### Existing Architecture Analysis
- 枠は、供給関数 `Fn(&World, &MenuContext) -> MenuItem` を `MenuRegistry` へ登記する。供給関数は、メニューを出すたびに UI スレッドで呼ばれる（`menu/trigger.rs` の `ask`）。
- 登記の無い枠は `snapshot` に現れず、計画は行も余分な区切り線も出さない（`layout_tests.rs` の `missing_sections_leave_no_stray_separator`）。
- 似た枠は `os_notification_frame.rs`（チェック付き）と `install_frame.rs`（読み取りだけの起動で選べない）。
- UI スレッドの COM は MTA。Shell の COM には STA が勧められている。短命の STA スレッドの前例は `roots/pick.rs`。

### Architecture Pattern & Boundary Map

```mermaid
graph LR
    Main[main.rs] -->|install| Link[start_menu.rs]
    Menu[menu/mod.rs wire_runtime_menu] -->|register| Frame[start_menu_frame.rs]
    Frame -->|state choose| Link
    Plan[menu plan] --> Frame
    Link --> Sta[STA thread]
    Sta --> Shell[Windows Shell]
```

決めたこと:

| 論点 | 決めたこと | 理由 |
|---|---|---|
| 部品と枠 | ファイルを 2 つに分ける | メニューのファイルに COM の `unsafe` を混ぜない。`install_frame.rs` と `install/` の分け方と同じ |
| スレッド | 呼ぶたびに短命の STA スレッドを 1 本起こし、終わりを待つ | UI スレッドは MTA で、STA にできない |
| 書き替え | 同じフォルダの `areka.lnk.tmp` に保存し、読み直して確かめ、名前を付け替える | 途中で失敗しても元のショートカットが残る |
| パスの比べ | 大文字と小文字を区別しない綴りの比べ（`OsStr::eq_ignore_ascii_case`）。指す先のファイルには触れない | 指す先がつながらない共有に在っても、比べる所で UI スレッドが待たない。登録したときの綴りをそのまま比べるので、ふつうはこれで足りる。別の綴り（リンクや短い名前）で指す物は「別の場所の `areka.exe`」に見え、選ぶと書き替わる |
| テストの差し込み口 | フォルダと exe は World の資源 `StartMenuLink`、MSIX 版かどうかは登記の引数 | 資源が無い World では、選べない項目になるだけで何も読まない。`ReadOnlyRun`・`InstallSide` と同じ流儀 |

research.md は差し込み口を「引数か資源」としていた。フォルダと exe を資源にしたのは、`body_switch_tests/shell_balloon_switch_session_tests.rs` などが本物の結線（`body_register.rs` の `register_body` と、`RuntimeWired` を受けるメニューの受け手）で起動し、メニューの写しを取るため。結線が引数で本物の場所を渡すと、これらのテストが本物のスタートメニューを読む。資源は `fn main` だけが据えるので、テストは据えない限り読まない。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|---|---|---|---|
| OS の口 | `IShellLinkW`・`IPersistFile`・`SHGetKnownFolderPath` | `.lnk` の読み書きと置き場の問い合わせ | 束縛は `tool-bindings` で作る |
| 型の土台 | `windows-core` 0.101（今ある物） | `HRESULT`・`HSTRING` | 失敗は `std::io::Error` へ直して返す（`From` が在る） |

## File Structure Plan

### 新しいファイル
```
crates/areka/src/
├── start_menu.rs                  # areka.lnk の状態の読み・登録・解除、資源 StartMenuLink、COM
├── start_menu_tests.rs            # target\ の下での往復
└── menu/
    ├── start_menu_frame.rs        # 「スタートメニューに登録」の葉、登記、記録
    └── start_menu_frame_tests.rs  # 有無・チェック・選べるかどうか・記録
crates/areka/menu-icons/start-menu.svg  # 図形の原本（手描き）
```

### 直すファイル（本番）
- `crates/areka/src/menu/mod.rs` — `pub(crate) mod start_menu_frame;`、`Frame::StartMenu` を列挙と `Frame::ALL` の `OsNotification` と `Settings` の間に足す（17 → 18）。頭の説明の枠の数と一覧を合わせる。`wire_runtime_menu` の説明「全部の枠を登記する」を、MSIX 版では「スタートメニューに登録」を登記しないことに合わせる。
- `crates/areka/src/menu/layout.rs` — `SECTIONS` の `Row::Frame(Frame::OsNotification)` のすぐ下に `Row::Frame(Frame::StartMenu)`。
- `crates/areka/src/menu/captions.rs` — `FRAME_CAPTIONS` の同じ位置に `(None, Frame::StartMenu, "スタートメニューに登録")`。
- `crates/areka/src/menu/icons.rs` — `of_frame` に 1 腕。頭の説明の「手で描いた `bell.svg`」に `start-menu.svg` を足す。
- `crates/areka/src/main.rs` — `mod start_menu;`、`fn main` の `package::install(…)` の次に `start_menu::install(…)`。
- `crates/tool-bindings/src/areka.txt` と、作り直した `crates/areka/src/bindings.rs`。
- `crates/areka/menu-icons/README.md` — 割り当ての表に 1 行と、手で描いた旨の節。`convert.py` を通さない絵の列挙に `start-menu.svg` を足す。
- `.kiro/steering/structure.md` — `menu/` の行の「枠 17 種」、`start_menu.rs` の 1 行。

### 直すファイル（テスト）
- `menu/mod_registry_tests.rs`・`menu/captions_tests.rs`・`menu/layout_tests.rs`・`menu/icons_tests.rs`・`menu/plan_tests.rs`（頭の説明だけ）
- `body_switch_tests/ghost_session_restart_twice_tests.rs`・`body_switch_tests/ghost_session_switch_tests.rs`（`areka-session` の `ghost_session_restart_tests.rs` は別のファイルで、直さない）
- `main_package_order_tests.rs`
- `crates/areka/tests/reactor_real_run/menu_look.rs`

直す数は「着手前に測り直す所」に並べた。

### 直すファイル（説明）
`dist/README.txt`、`dist/winget/Areka.Areka.Portable.locale.{ja-JP,en-US}.yaml`、`README.md`、`book/src/{install,usage,usage-menu,options,privacy}.md`、`doc/settings-map.md`。文の案は「利用者向けの文」にある。

## System Flows

選ばれたときの動作は、選んだ時点で読み直した状態と、メニューを開いたときに見せたチェックの 2 つで決める。

| 読み直した状態 | チェック無しで見せていた | チェック付きで見せていた |
|---|---|---|
| 無い | 作る → `Registered` | 何もしない → `AlreadyGone`（3.3） |
| 今の `areka.exe` を指す | 何もしない → `AlreadyRegistered`（3.5） | 消す → `Removed`（3.1） |
| 別の場所の `areka.exe` を指す | 書き替える → `Rewritten`（4.2） | 触らず失敗（3.2） |
| ほかの物 | 触らず失敗（4.3） | 触らず失敗（3.2・4.3） |
| 読めない | 触らず失敗（4.3） | 触らず失敗（3.2・4.3） |

表の中の 2 つは、メニューを開いてから選ぶまでの間に外で変わったときだけ起きる。

- **チェック付き・別の場所の `areka.exe`**: 利用者は外そうとしている。4.2 の書き替えは登録の操作なので当てず、3.2 に従って触らない。
- **チェック無し・今の `areka.exe`**: 利用者は登録しようとしている。もう済んでいるので消さない。3.3 と対になる。

書き替えと新しい登録は同じ手順で行う。

1. `areka.lnk.tmp` に保存する。
2. 読み直し、状態が「今の `areka.exe` を指す」になることを確かめる。
3. `areka.lnk` へ名前を付け替える（`std::fs::rename` は在る物を置き換える）。
4. 1〜3 のどれかが失敗したら `areka.lnk.tmp` を消し、失敗を返す。`areka.lnk` には触れていない。

一時の名前にプロセス番号は入れない。途中で強制終了されても、次の登録が同じ名前を上書きして片付ける。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|---|---|---|---|---|
| 1.1 | zip 版で「通知を受け取る」の下に 1 つ | `layout.rs`・`start_menu_frame` | `SECTIONS`・`register` | |
| 1.2 | WinUI3 と Win32 の両方 | `layout.rs`・`captions.rs` | 共通の計画 `plan::build` | |
| 1.3 | 名前はゴーストによらない | `captions.rs` | `FRAME_CAPTIONS` のリソース名 `None` | |
| 1.4 | MSIX 版で出さない | `start_menu_frame` | `register(world, is_msix)` | |
| 1.5 | 出さないとき並びを変えない | `start_menu_frame` | 登記しない枠は計画に現れない | |
| 1.6 | 開くたびに読みチェックを付ける | `start_menu_frame`・`StartMenuLink` | `state` | |
| 1.7 | 行の寸法をそろえる | 変更なし | 描く側が全行に同じ寸法を使う | |
| 1.8 | 図形とチェック | `icons.rs`・`start_menu_frame` | `of_frame`・`checked` | |
| 2.1 | 作る | `StartMenuLink` | `choose` | 動作の表 |
| 2.2 | `areka` の名前とアイコンで出る・権限を求めない | `StartMenuLink` | ファイル名 `areka.lnk`・指す先の exe のアイコン | |
| 2.3 | 直に開いたときと同じに起動 | `StartMenuLink` | 引数なし・作業フォルダは exe のフォルダ | |
| 2.4 | winget の上げ直しの後も使える | `StartMenuLink` | 版の入らない入れ先のパスを指す | |
| 2.5 | 選んだとき以外は書かない | `start_menu_frame` | 書く口 `choose` を呼ぶのは項目の動作だけ | |
| 2.6 | フォルダの場所を Windows から得る | `start_menu::install` | `programs_dir` | |
| 2.7 | 書く物は 1 つ・フォルダを作らない・一時のファイルを消す | `StartMenuLink` | `save` | 書き替えの手順 |
| 3.1 | 解除 | `StartMenuLink` | `choose` | 動作の表 |
| 3.2 | 登録済みでなければ消さない | `StartMenuLink` | `choose` | 動作の表 |
| 3.3 | 消えていたら作り直さない | `start_menu_frame`・`StartMenuLink` | `choose(was_checked)` | 動作の表 |
| 3.4 | 外で消されたらチェックなし | `StartMenuLink` | `state` | |
| 3.5 | 登録しようとして、もう済んでいたら消さない | `StartMenuLink` | `choose(was_checked)` | 動作の表 |
| 4.1 | 登録済みでなければチェックなし | `start_menu_frame` | `LinkState::Ours` のときだけ | |
| 4.2 | 別の `areka.exe` なら書き替える | `StartMenuLink` | `choose`・`classify` | 動作の表 |
| 4.3 | ほかの物・引数付き・読めない物に触らない | `StartMenuLink` | `choose`・`classify` | 動作の表 |
| 5.1 | 読み取りだけの起動 | `start_menu_frame` | `enabled` | |
| 5.2 | 場所が分からない | `start_menu::install`・`start_menu_frame` | 資源なし → 選べない | |
| 5.3 | 失敗を error で 1 件 | `start_menu_frame` | `start_menu_failed` | |
| 5.4 | 壊れた中身を残さない | `StartMenuLink` | `save` | 書き替えの手順 |
| 5.5 | 開くときに読めなければ warn | `start_menu_frame` | `start_menu_unreadable` | |
| 5.6 | 済んだら info | `start_menu_frame` | `start_menu_changed` | |
| 5.7 | 画面にも台詞にも出さない | `start_menu_frame` | 記録だけ | |
| 6.1 | README.txt の起動 | `dist/README.txt` | 文の案 | |
| 6.2 | README.txt の動かした後・外す前 | `dist/README.txt` | 文の案 | |
| 6.3 | `InstallationNotes` の日英 | `dist/winget/` | 文の案 | |
| 6.4 | README.md と版の印 | `README.md` | 文の案 | |
| 6.5 | マニュアル | `book/src/` の 5 枚 | 文の案 | |
| 6.6 | `settings-map.md` | `doc/settings-map.md` | 文の案 | |
| 6.7 | Store 版に出ないこと | `book/src/usage-menu.md` | 文の案 | |
| 7.1 | 往復のテスト | `start_menu_tests.rs` | `TempPath::under_target` | |
| 7.2 | 有無・チェック・選べるか | `start_menu_frame_tests.rs` | `register(world, is_msix)` | |
| 7.3 | 要件 4 の 4 通り | `start_menu_tests.rs` | `state`・`choose` | |
| 7.4 | 実機の確かめ | `verification.md`（この spec のフォルダ） | 手順は「Testing Strategy」 | |

## Components and Interfaces

| Component | Layer | Intent | Req Coverage | Key Dependencies | Contracts |
|---|---|---|---|---|---|
| `start_menu` | 本体の部品 | `areka.lnk` を読む・作る・消す | 2, 3, 4, 5.2, 5.4 | Windows Shell（P0） | Service, State |
| `start_menu_frame` | メニュー | 状態から項目を作り、選ばれたら部品を呼び、結果を記録する | 1, 3.3, 4.1, 5 | `start_menu`（P0）・`MenuRegistry`（P0） | Service |

### 本体の部品

#### `start_menu`（`crates/areka/src/start_menu.rs`）

**Contracts**: Service [x] / State [x]

##### Service Interface
```rust
/// 利用者のスタートメニューの `areka.lnk` の置き場と、指させる exe。
#[derive(Resource, Clone)]
pub(crate) struct StartMenuLink {
    pub programs: PathBuf,
    pub exe: PathBuf,
}

/// `areka.lnk` の今の状態。読めないときは `Err`。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LinkState { Absent, Ours, OtherAreka, Foreign }

/// 選ばれて済んだこと。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LinkChange { Registered, Rewritten, Removed, AlreadyGone, AlreadyRegistered }

/// 置き場と exe の場所を調べて World に据える（呼び手は `main` だけ）。
pub(crate) fn install(world: &mut World);

impl StartMenuLink {
    pub(crate) fn path(&self) -> PathBuf;                       // programs\areka.lnk
    pub(crate) fn state(&self) -> io::Result<LinkState>;
    pub(crate) fn choose(&self, was_checked: bool) -> io::Result<LinkChange>;
    fn save(&self) -> io::Result<()>;
}

fn place(world: &mut World, programs: io::Result<PathBuf>, exe: Option<&Path>);
fn classify(target: &Path, has_args: bool, exe: &Path) -> LinkState;
fn programs_dir() -> io::Result<PathBuf>;
fn on_sta<T: Send>(work: impl FnOnce() -> io::Result<T> + Send) -> io::Result<T>;
fn shell_link() -> io::Result<IShellLinkW>;
fn read_link(path: &Path) -> io::Result<(PathBuf, OsString)>;   // 指す先・引数
fn write_link(path: &Path, exe: &Path) -> io::Result<()>;
```

- **`install`**: `place(world, programs_dir(), exe_location())` の 1 行。`place` は両方そろえば資源を据え、欠ければ `warn!(event = "start_menu_unavailable", …)` を 1 件残して据えない。分けるのは、欠けたときの動きをテストするため。
- **`state`**: `symlink_metadata` が `NotFound` なら `Absent`。スレッドも COM も使わない。ほかの失敗は `Err`。在れば `on_sta(read_link)` の結果を `classify` へ渡す。`classify` は文字だけを比べ、ファイルに触れない。
- **`classify`**: 上から順に、引数が空でない → `Foreign`。指す先が今の exe と同じ綴り（大文字と小文字は区別しない）→ `Ours`。ファイル名が大文字と小文字を区別せずに `areka.exe` → `OtherAreka`。残り → `Foreign`。「今の exe か」を名前より先に見るので、利用者が exe の名前を変えていても、登録した後にチェックが付く。
- **`choose`**: 「System Flows」の表の `match`。失敗の `io::Error` には、触らなかった理由の文を入れる。
- **`save`**: 「System Flows」の手順。一時のファイルを消せないときは、`NotFound` を除いて `warn!(event = "start_menu_temp_left", …)`。
- **`programs_dir`**: `SHGetKnownFolderPath(FOLDERID_Programs, KF_FLAG_DONT_VERIFY, …)`。フォルダが無くてもパスは返り、登録のときに保存が失敗する。areka はフォルダを作らない。返された文字列は、成否によらず `CoTaskMemFree` で返す。資料は呼ぶスレッドの COM の初期化を求めているので、これも `on_sta` の中で呼ぶ。
- **`read_link`**: `Load(STGM_READ)` → `GetPath`（旗 0・260 字）→ `GetArguments`（1,024 字）。指す先が空なら `Err`（`GetPath` は、パスの無い物を指すとき `S_FALSE` と空の文字列を返し、`ok()` では失敗にならない）。`Resolve` は呼ばない。
- **`write_link`**: `SetPath(exe)` → `SetWorkingDirectory(exe のフォルダ)` → `Save(path, false)`。アイコンと説明は入れない。`Save` は保存できなかったときに `S_FALSE` を返すことがあるが、直後の読み直しが失敗として拾う。

##### State Management
- 持ち物は資源 `StartMenuLink` 1 つ。プロセスの起動で 1 回だけ据え、変えない。登録したかどうかは覚えない。
- 状態の読みと書きの間に鍵は取らない。同時に選べるメニューは 1 枚で、ほかのプロセスとは、付け替えと削除の直前の読み直しだけで守る。

##### スレッドと COM の失敗

`on_sta` は `std::thread::scope` の中で、名前 `start-menu-link` のスレッドを 1 本起こして待つ。COM の口は `work` の中で作って手放し、その後に `CoUninitialize` を呼ぶ。`CoUninitialize` は初期化に成功したときだけ呼ぶ。

| 起きること | 動き |
|---|---|
| スレッドを起こせない・COM の初期化に失敗 | `Err` が返る。開くときなら `warn!` とチェックなし、選んだときなら `error!`。起動のときなら資源を据えない |
| スレッドの中で panic | `join` が受けて `Err` に直す。ゴーストは動き続ける。`panic_report` の記録が別に 1 件残る |
| スレッドが戻らない | UI スレッドも止まる。時間の上限は付けない。読む所だけは、測った結果で付ける（「確かめていない Windows の動き」の 10） |

上限を付けない理由は次のとおり。

- 書く所で打ち切ると、書けたかどうかが分からないまま続くことになる。
- 指す先が共有に在っても、`Resolve` を呼ばず、比べでもファイルに触れないので、待たない（届かない共有を指すショートカットの読みは 7.7〜24.6 ミリ秒・`research.md` 12.2）。残るのは、プログラムのフォルダが応答しない共有に在るとき。
- ゴースト・シェル・バルーンの枠も、置き場のフォルダを UI スレッドで直に読んでいて、同じ性質を持つ。

### メニュー

#### `start_menu_frame`（`crates/areka/src/menu/start_menu_frame.rs`）

**Contracts**: Service [x]

```rust
/// 「スタートメニューに登録」枠の供給関数を登記する。MSIX 版は Windows が載せるので登記しない。
pub(crate) fn register(world: &mut World, is_msix: bool);
fn start_menu_item(world: &World, ctx: &MenuContext) -> MenuItem;
```

- `checked` は `Some(状態が Ours か)`。資源が無いか、読めなければ `Some(false)`。
- `enabled` は「資源が在る、かつ `!areka_session::readonly::of(world)`」。
- 動作の閉包は、資源の写しと、見せたチェックの値を持つ。選ばれたら `choose(was_checked)` を呼び、結果を記録する。
- `label`・`caption_resource`・`icon` は、ほかの枠と同じく `captions` と `icons` から取る。

##### 記録

| event | 水準 | いつ | 欄 |
|---|---|---|---|
| `start_menu_unavailable` | warn | 起動時に、フォルダか exe の場所が分からない | `reason` |
| `start_menu_unreadable` | warn | 開くときに読めない | `path`・`error` |
| `start_menu_changed` | info | 登録・解除・書き替えが済んだ（もう済んでいたときも含む） | `change`（`LinkChange`）・`path` |
| `start_menu_failed` | error | 登録か解除に失敗した | `operation`（`register`・`unregister`。見せたチェックで決める）・`path`・`error` |
| `start_menu_temp_left` | warn | 一時のファイルを消せない | `path`・`error` |

`path` には Windows のユーザー名が入る。記録にフォルダの場所が残ることは、説明書とプライバシーポリシーに書いてある。

**Implementation Notes**
- Integration: 枠の登記は、知らせ `RuntimeWired` を受けるメニューの受け手が呼ぶ `wire_runtime_menu`（`menu/mod.rs`）に置く。`os_notification_frame::register` の次に 1 行足す。
- Risks: 供給関数は MSIX 版では呼ばれないが、`start_menu::install` は呼ばれる。フォルダの場所を尋ねるだけで、ファイルには触れない。

### 図形

2×2 に並ぶ角の丸い四角 3 つと、右下の「＋」。線の太さは 1.0 で、画風の決まりに合う。Linux の Chrome で偶奇の規則で描き、形を見た。

```text
M1.9 0.5L5.6 0.5C6.37 0.5 7 1.13 7 1.9L7 5.6C7 6.37 6.37 7 5.6 7L1.9 7C1.13 7 0.5 6.37 0.5 5.6L0.5 1.9C0.5 1.13 1.13 0.5 1.9 0.5zM2.1 1.5L5.4 1.5C5.73 1.5 6 1.77 6 2.1L6 5.4C6 5.73 5.73 6 5.4 6L2.1 6C1.77 6 1.5 5.73 1.5 5.4L1.5 2.1C1.5 1.77 1.77 1.5 2.1 1.5zM10.4 0.5L14.1 0.5C14.87 0.5 15.5 1.13 15.5 1.9L15.5 5.6C15.5 6.37 14.87 7 14.1 7L10.4 7C9.63 7 9 6.37 9 5.6L9 1.9C9 1.13 9.63 0.5 10.4 0.5zM10.6 1.5L13.9 1.5C14.23 1.5 14.5 1.77 14.5 2.1L14.5 5.4C14.5 5.73 14.23 6 13.9 6L10.6 6C10.27 6 10 5.73 10 5.4L10 2.1C10 1.77 10.27 1.5 10.6 1.5zM1.9 9L5.6 9C6.37 9 7 9.63 7 10.4L7 14.1C7 14.87 6.37 15.5 5.6 15.5L1.9 15.5C1.13 15.5 0.5 14.87 0.5 14.1L0.5 10.4C0.5 9.63 1.13 9 1.9 9zM2.1 10L5.4 10C5.73 10 6 10.27 6 10.6L6 13.9C6 14.23 5.73 14.5 5.4 14.5L2.1 14.5C1.77 14.5 1.5 14.23 1.5 13.9L1.5 10.6C1.5 10.27 1.77 10 2.1 10zM11.75 9.5C11.75 8.83 12.75 8.83 12.75 9.5L12.75 11.75L15 11.75C15.67 11.75 15.67 12.75 15 12.75L12.75 12.75L12.75 15C12.75 15.67 11.75 15.67 11.75 15L11.75 12.75L9.5 12.75C8.83 12.75 8.83 11.75 9.5 11.75L11.75 11.75z
```

### 束縛

`crates/tool-bindings/src/areka.txt` に次を足し、`cargo run -p tool-bindings -- areka` で作り直す。写しの中で作れることと、上の口の型検査が Windows 向けに通ることを見た。

```text
  FOLDERID_Programs
  IPersistFile::{Load, Save}
  IShellLinkW::{GetArguments, GetPath, SetArguments, SetPath, SetWorkingDirectory}
  KF_FLAG_DONT_VERIFY
  SHGetKnownFolderPath
  STGM_READ
  ShellLink
```

`SetArguments` を使うのは、引数付きのショートカットを作る単体テストだけ。lib だけの組み立てで未使用の警告が 1 つ増える。`tech.md` の決まり（単体テストだけが使う名前は lib の束縛に残し、警告の数と名を記録する）のとおりに記録する。

## Error Handling
- 失敗は `std::io::Error` 1 種類で運ぶ。COM の `HRESULT` は `windows_core::Error` を経て直す。自前の誤りの型は作らない。
- 開くときの失敗は `warn!` にし、メニューは開く。選んだときの失敗は `error!` を 1 件残し、ゴーストは動き続ける。
- 画面にも台詞にも出さない。

## Testing Strategy

### 決定論テスト（`start_menu_tests.rs`・`target\` の下・本物の COM を使う）
どれも `StartMenuLink { programs, exe }` に `TempPath::under_target` のフォルダを入れる。

1. **往復**: 空のフォルダで `choose(false)` → `Registered`・`Ours`。フォルダの中身は `areka.lnk` 1 つだけ（2.1・2.7）。`choose(true)` → `Removed`・`Absent`（3.1）。
2. **消えていたとき**: 空のフォルダで `choose(true)` → `AlreadyGone`。ファイルは作られない（3.3）。
3. **別の場所の `areka.exe`**: 在る物と無くなった物の 2 通りで `OtherAreka`。`choose(false)` → `Rewritten`・`Ours`（4.2）。`choose(true)` → 失敗で、中身のバイトは同じ（3.2）。
4. **触らない物**: 別の名前の exe・引数付きの今の exe・でたらめなバイトの 3 通り。`choose` は `true` と `false` のどちらでも失敗し、中身のバイトは同じ（3.2・4.3）。
5. **書き替えの失敗**: `areka.lnk.tmp` と同じ名前のフォルダを先に置いて保存を失敗させる。`areka.lnk` のバイトは同じ（5.4）。
6. **もう登録済み**: `choose(false)` で登録した後に、もう一度 `choose(false)` → `AlreadyRegistered`。中身のバイトは同じ（3.5）。
7. **綴りの比べ**: `classify` に、大文字と小文字だけが違うパスを渡すと `Ours`、在りもしない共有（`\\server\share\areka.exe`）を渡すと `OtherAreka`（4.1）。
8. **フォルダが無い**: `choose(false)` は失敗し、フォルダは作られない（2.7）。
9. **`place`**: 片方が欠けると資源が無く、`start_menu_unavailable` が 1 件（5.2）。
10. **`programs_dir`**: 絶対パスが返る。場所を尋ねるだけで、中は読まない（2.6）。

### 決定論テスト（`start_menu_frame_tests.rs`）
1. **zip 版**: 名前・リソース名なし・選べる。選んで開き直すたびにチェックが付いて外れる（1.3・1.6・4.1）。
2. **MSIX 版**: `register(world, true)` の後、`registered_frames()` に枠が無い（1.4）。
3. **読み取りだけの起動**: `ReadOnlyRun` を足すと選べない。登録済みならチェックは付く（5.1）。
4. **資源なし**: チェックなしで選べない（5.2）。
5. **記録**: 成功で info 1 件、触らない物を選ぶと error 1 件、壊れた物で開くと warn 1 件（5.3・5.5・5.6）。
6. **開いた後に消えた**: チェック付きの項目を作り、ファイルを消してから動作を呼ぶと、ファイルは作られない（3.3）。

### 既存のテスト
- 数と並びを直す。所は「着手前に測り直す所」。
- `layout_tests.rs` に、`Frame::StartMenu` だけを除いた計画の姿が、今の 31 行と同じになるテストを足す（1.5）。
- `main_package_order_tests.rs` の `production_passes_the_package_judgement_to_the_bridge_and_initial_install` の列に、`menu/mod.rs` の `start_menu_frame::register(world,areka_session::package::is_msix())` を足す（1.4）。
- `main_package_order_tests.rs` に、`main.rs` の `start_menu::install(` が 1 回だけ在り、`= boot_first_ghost(` より前に在ることを確かめるテストを足す。呼び手が `main.rs` だけであることは、`body_rule_tests/readonly_body_tests.rs` の走査と同じ形で確かめる。呼び出しが落ちると項目が黙って薄い色のままになり、テストの土台が呼ぶと本物のスタートメニューに触れるため（1.1・5.2・7.1）。
- `icons_tests.rs` では `start_menu_frame::register(&mut world, false)` を呼ぶ。資源を据えないので、何も読まない。

### 実機の確かめ（7.4）
開発者が自分の端末から起動した areka で行い、`.kiro/specs/completed/start-menu-entry/verification.md` に結果を書く。WinUI3 のメニューと、Windows App Runtime の無い PC か、それに当たる起動で出る Win32 のメニューの両方で行う。

1. 選ぶ → スタートメニューと検索に `areka` が areka のアイコンで出る。出るまでの時間も書く。
2. スタートメニューから起動する → `areka.exe` を直に開いたときと同じゴーストが出る。
3. メニューを開く → チェックが付いている。行の高さと左端が隣の行とそろっている。
4. もう一度選ぶ → スタートメニューから消える。`menu_look.rs` は「交代モード」のほかの行にチェックが無いことを見るので、この手順で外してから回す。

## 確かめていない Windows の動き

**下のどれが外れても、部品と枠の分け方・状態の種類・動作の表は変わらない。** 直す所は関数 1 つか 2 つに収まる。1〜4・10・11 はテストの書き方と `start_menu.rs` の中身を決めるので、束縛の次のタスクで先に確かめる。4 だけは、直した後も目安を超えると「開くたびに読む」形を見直すことになる。そのときは止めて開発者に報告する。

| # | 確かめること | 仮の答え | 違ったら直す所 |
|---|---|---|---|
| 1 | `IPersistFile::Save` が `.lnk` で終わらない名前に保存できるか | できる。資料は「絶対パス」だけを求めている | `TEMP_NAME` を `areka.tmp.lnk` にする。保存の間だけ、スタートメニューに 2 つ目が見えうる |
| 2 | 指す先が無くなった `.lnk` で `GetPath`（旗 0）が元のパスを返すか | 返す | `read_link` の旗を `SLGP_RAWPATH` にし、束縛に 1 つ足す |
| 3 | 壊れた `.lnk` で `Load` か `GetPath` が失敗するか | 測った答え: 空・でたらめなバイトは `Err`。途中で切れた物は `Ok` で返ることがある（`research.md` 12.1） | 直した。頭に「起動オプション在り」の印が立っているのに起動オプションが空なら、`read_link` が `Err` を返す |
| 4 | メニューを開くまでの時間が、登録の有無でどれだけ延びるか | 50 ミリ秒未満 | `on_sta` の中身だけを、UI スレッドの MTA での直の呼び出しに替えて測り直す。それでも超えるなら、この設計の「開くたびに読む」を見直す |
| 5 | 260 字以上の exe のパス | `SetPath` が失敗するか、切れたパスが入る。どちらも `save` の確かめで失敗になり、`error!` が残る | 直さない。登録できない制約として受け入れる |
| 6 | アイコンを入れないと exe のアイコンになるか | なる。資料は「対応する物の絵を使う」と書く | `write_link` に `SetIconLocation(exe, 0)` を足し、束縛に 1 つ足す |
| 7 | 作業フォルダを空にしたときの値 | 決めない。exe のフォルダを必ず入れる | 直す所は無い |
| 8 | 上げ直しの後も winget の入れ先のパスが同じか | 同じ（brief と実機の記録による） | 直さない。違えば「別の場所の `areka.exe`」になり、選び直すと直る |
| 9 | 名前の付け替えだけで、スタートメニューに出て、解除で消えるか | 出る・消える | `save` と削除の後に `SHChangeNotify` を呼び、束縛に足す |
| 10 | 届かない共有（例: `\\192.0.2.1\x\areka.exe`）を指す `areka.lnk` で、`state` が戻るまでの時間 | 50 ミリ秒未満。`Load` と `GetPath` は指す先に触れない | 読む所（`state`）だけに待ちの上限を付け、超えたら読めない扱い（`warn!` とチェックなし）にする。`thread::scope` は終わりを必ず待つので、そのときは独立したスレッドとチャンネルに替える |
| 11 | areka を短い名前（`PROGRA~1` の形）のパスで起動したときに、登録できるか | 測った答え: `GetPath` は長い名前へ直して返すので、そのままでは登録に失敗する（`research.md` 12.3） | `install` で exe のパスを `canonicalize` し、頭の `\\?\UNC\` を `\\` に替え、`\\?\` を外してから資源に入れる。`canonicalize` に失敗したら元のパスを使う |

50 ミリ秒は、開くのが遅れたと感じない上限として置いた仮の値である。

## 着手前に測り直す所

`popup-menu-shell-look` と `tasktray-minimize` も `menu/` に枠を足す。行番号ではなく名前で探し、次を測ってから始める。数は `d206c1c90` で測った。

| 所 | 今 → この spec の後 |
|---|---|
| `Frame::ALL` の数（`menu/mod.rs`） | 17 → 18 |
| `mod_registry_tests.rs` の枠の一覧と「17 個」・`all_is_the_seventeen_frames_and_matches_slot_indices` の名前 | 17 → 18 |
| `captions_tests.rs` の対応表 | 17 行 → 18 行。`Frame::StartMenu` の名前の引きを 2 行足す。`frame_captions_table_is_the_seventeen_rows` の名前も直す |
| `captions.rs`・`captions_tests.rs` の、リソース名を持たない枠を挙げた説明 | 「スタートメニューに登録」を足す |
| `layout_tests.rs` の `full_snapshot`・`FULL_OUTLINE` | 31 行 → 32 行。「14 スタートメニューに登録」が入り、後ろの番号が 1 つずつ増える |
| `layout_tests.rs` の `(0..17)`・`Frame::ALL.len()`・説明 2 か所 | 17 → 18 |
| `layout_tests.rs` の行と区切り線・項目の数・案内の番号 | `(14, 4)` → `(15, 4)`・18 → 19・「19 案内」→「20 案内」 |
| `layout_tests.rs` のテスト名 `all_seventeen_frames_make_fourteen_rows_and_four_separators` | 数に合わせて直す |
| `icons_tests.rs` の `FIXED`・図形の数 2 か所・1 段目の行 | 21 → 22・21 → 22・14 → 15 |
| `body_switch_tests/` の `ghost_session_restart_twice_tests.rs`（2 か所）・`ghost_session_switch_tests.rs`（1 か所）の登記の一覧 | `Frame::OsNotification` の次に 1 つ |
| `tests/reactor_real_run/menu_look.rs` の `FIRST_LEVEL` | 14 → 15 |
| `doc/settings-map.md` の今の項目・1 段目の行・「5 つの出どころ」の⑴ | 21 → 23・14 → 15・21 → 23。表は今 22 行で、「リンクの行き先をコピー」が本文の数に入っていないので、合わせて数える。内訳は「1 段目の 15 行、見出しの下の 7 項目、リンクを右クリックしたメニューの 1 項目」と書く。⑴ に並ぶ項目の名前には、2 つとも足す |
| 枠の登記の呼び場所 | `menu/mod.rs` の `wire_runtime_menu`。登記の字面を見るテストも、このファイルを読む |
| 資源を据える場所 | 今は `fn main` の `package::install` の次。最初のゴーストより前であればよい |
| 本物の結線でメニューの写しを取るテスト | 今は `body_switch_tests/shell_balloon_switch_session_tests.rs`。どれも `StartMenuLink` を据えていないこと |

## 利用者向けの文

版の印は、次に出す予定の 0.4.5 にする（`book/AUTHORING.md` 7 節）。`main` に入る前に予定の版が変わったら、印も直す。

**`dist/README.txt`「■ 起動」**（「winget で入れたときは」の行の次）。頭の「この説明書は … 時点」の日付も直す。
```text
・zip か winget で入れたときは、キャラクターを右クリックして、メニューの「スタートメニューに登録」を選ぶと、次からスタートメニューの「areka」でも起動できます。登録してあると、項目にチェックが付きます。
・zip を展開したフォルダを動かした後は、動かした先の areka.exe を開いて、「スタートメニューに登録」を選び直します。
・areka を外す前に、「スタートメニューに登録」を選んでチェックを外します。外さずに消すと、スタートメニューに開けない「areka」が残ります。
```

**winget の `InstallationNotes`**（始めの文を次に替え、後ろの文は変えない）
```text
初めて起動するときは、新しく開いたターミナルで areka と打ちます。キャラクターを右クリックして、メニューの「スタートメニューに登録」を選ぶと、次からスタートメニューの「areka」でも起動できます。winget uninstall の前に、もう一度選んでチェックを外してください。
```
```text
The first time, open a new terminal and run "areka". To start it from the Start menu after that, right-click the character and choose "スタートメニューに登録" (Add to Start menu). Choose it again to clear the check mark before you run "winget uninstall".
```

**`README.md`**（winget の行の「（スタートメニューには出ません）」を削り、文を足す）
```text
**【0.4.5 から】** 起動した後に、右クリックメニューの「スタートメニューに登録」を選ぶと、次からスタートメニューの「areka」でも起動できます。
```

**マニュアル**

| 所 | 直し方 |
|---|---|
| `usage-menu.md` の表（「通知を受け取る」の次） | 「スタートメニューに登録」｜**【0.4.5 から】** スタートメニューの「areka」から起動できるようにします。もう一度選ぶと外れます。Microsoft Store から入れた areka には出ません |
| `usage-menu.md` の並びの説明 | 「通知を受け取る」の下に「スタートメニューに登録」が並ぶことを、版の印を付けて足す。「「設定…」のすぐ上」と書いた今の文を、0.4.2 からの並びとして合うように直す |
| `usage-menu.md` の箇条書き | チェックの付く項目と、名前の変わらない項目に足す。チェックは、今動いている areka を指すときだけ付くと書く |
| `usage.md`「起動する」の表 | zip と winget の行に、登録した後はスタートメニューの「areka」でも起動できると足す |
| `install.md` の比べる表・winget の起動の手順 | 「スタートメニューには出ません」を削り、登録のしかたを足す |
| `install.md` の zip と winget の外し方 | 手順 1 の前に、チェックが付いていれば選んで外す手順を足す |
| `install.md`「外した後に残る物」 | 行を足す: スタートメニューの「areka」｜プログラムのフォルダの `areka.lnk`｜チェックを外さずに areka を外したとき |
| `options.md`「できなくなること」 | 「スタートメニューに登録」は選べなくなると足す |
| `privacy.md` の日本語と英語の表 | 行を足す: スタートメニューのショートカット｜`areka.exe` の場所｜もう一度選んでチェックを外すまで。頭の「最後に直した日」も日英とも直す |

zip のフォルダを動かした後に選び直すことは、`install.md` の zip の節に 1 文で書く。

**`doc/settings-map.md`**: 予定の表から行を外し、今の項目の「通知を受け取る」の次へ移す。5.3 節の例の行はそのまま使える。
```text
| スタートメニューに登録 | 操作（ショートカットを作る・消す） | メニューだけ | 選ぶたびに登録と解除が入れ替わる。登録したかを areka は覚えず、メニューを出すときに、ショートカットが今の `areka.exe` を起動オプションなしで指しているかを見て印を付ける。MSIX 版では出さない |
```

## Performance
- 登録していない利用者にかかるのは、開くたびのファイル 1 つの在否の確かめだけ。
- 起動のときに、スレッド 1 本とフォルダの場所の問い合わせが 1 回足される。release ビルドの起動のログでは、ほかの据え付けも入る区間が 18〜93 ミリ秒だった（`verification.md`）。目に付く遅さではないので、最初にメニューを開くときまで遅らせることはしない。
- 登録済みなら、スレッド 1 本と小さなファイル 1 つの読みが足される。目安は「確かめていない Windows の動き」の 4。

## 設計の議論で決めたこと

2026-12-30 に、全件を推奨のとおりに決めた。

1. **パスの比べ**: 綴りだけで比べ、指す先のファイルに触れない。
2. **待ちの上限**: `on_sta` に付けない。届かない共有で測り、50 ミリ秒を超えたら、読む所だけに付ける。
3. **フォルダの場所を調べる時点**: 起動のとき 1 回だけ。areka が動いている間に利用者がプログラムのフォルダを移すと、起動し直すまで前の場所を使う。
4. **外そうとした直前に、別の areka がショートカットを書き替えていたとき**: 触らず、失敗として記録する。
5. **登録しようとした直前に、外で登録が済んでいたとき**: 消さず、済んだものとして扱う。
6. **図形**: 四角 3 つと「＋」の手描き。
7. **長いパス**: 260 字以上の場所にある `areka.exe` は登録できない制約として受け入れ、マニュアルには書かない。
