# ギャップ分析: start-menu-entry

- 測った日: 2026-12-30（作業ブランチの `bab5b2f`・版 0.4.3）
- 対象: `requirements.md`（未承認のまま分析した。結果を要件の議論に使う）
- 環境: Linux。Windows でのビルド・テスト・実機の確かめはしていない。Windows の動きのうち資料で裏付けられないものは【未確認】と書いた

## 1. 要点

- メニューの枠を 1 つ足す道は決まっている。似た枠は `os_notification_frame.rs`（チェック付き・31 行）と `install_frame.rs`（読み取りだけの起動で選べない）。
- 足りないのは `.lnk` を作る・読む・消す部品だけである。束縛は指示書に名前を足すと Linux でも作り直せる（写しの中で実際に作って確かめた）。
- UI スレッドの COM は MTA で、Shell の COM は STA が勧められている。短命の STA スレッドで処理し、結果を待つ形なら、どちらの決まりも守れる。
- 要件どうしの食い違いが 1 つある。壊れた中身を残さない書き替え（5.4）には一時のファイルが要るが、書く物は 1 つだけ（2.7）とも書いてある。
- 規模は S、リスクは低〜中。中とする理由は、COM の動きを Linux で確かめられないこと。

## 2. 今のコードと要件の対応

| 要件 | 使える物 | 足りない物・制約 |
|---|---|---|
| 1.1・1.2・1.7 位置と両方のメニュー | `menu/layout.rs` の `SECTIONS`。計画 `plan::build` を WinUI3 と Win32 が共に使う。行の寸法は描く側が決める | 枠の追加（Missing・小） |
| 1.3 名前 | `captions.rs` の `FRAME_CAPTIONS`。リソース名を `None` にすると、いつも既定名で出る | 1 行（Missing・小） |
| 1.4・1.5 MSIX 版で出さない | 供給関数は必ず `MenuItem` を返すので、枠を省く手段は**登記しない**ことだけ。登記の無い枠は `snapshot` に現れず、`plan::build` が行も余分な区切り線も出さない（`layout_tests.rs` の `missing_sections_leave_no_stray_separator` が固定） | 登記するかの判断（Missing・小）。計画の側の変更は要らない |
| 1.6・4.1 開くたびに読む | 供給関数 `Fn(&World, &MenuContext) -> MenuItem` はメニューを出すたびに呼ばれる | 読む部品（Missing） |
| 1.8 アイコンとチェック | `icons::of_frame`。手描きの前例は `bell.svg` | 図形 1 つ（Missing・小） |
| 2.1〜2.7・3・4 | 無し | `.lnk` の部品（Missing）。束縛（Missing） |
| 5.1 読み取りだけ | `areka_session::readonly::of(world)` | 無し |
| 5.2 今の `areka.exe` | `areka_session::boot_config::exe_location()` | 無し |
| 5.3〜5.6 記録と失敗 | `tracing`。壊さずに置き換える型は `areka-mcp-bridge/src/cache.rs` の `replace`（同じフォルダの一時の名前→付け替え→失敗なら一時を消す。非公開） | 要件 2.7 と食い違う（Constraint・6 節） |
| 6 説明 | 5.3 節の一覧 | 文の直し |
| 7 テスト | `temp-path-kit` の `TempPath::under_target` | 置き場と exe のパスを引数で受ける形にする（Constraint） |

## 3. 調べて分かったこと

### 3.1 束縛

`crates/areka/src/bindings.rs` は生成物で、手で書かない（`tech.md`「Windows の API の束縛」）。`cargo run -p tool-bindings -- areka` が指示書 `crates/tool-bindings/src/areka.txt` から作る。

**Linux で作れる。** リポジトリの写しで `--check` を動かし、`areka` を含む 36 枚に食い違いが無いことを見た。残る 1 枚（`bindings-api-guard-fixture`）の食い違いは、出力先の `tools/` を写さなかったためである。

続けて次の名前を足して作り直した。全部がメタデータに在り、差分は追加だけ（1,611 行 → 1,800 行）だった。生成したコードの Windows でのビルドは【未確認】。

```text
FOLDERID_Programs
IPersistFile::{Load, Save}
IShellLinkW::{GetPath, SetPath, SetWorkingDirectory}
KF_FLAG_DONT_VERIFY
SHGetKnownFolderPath
STGM_READ
STGM_SHARE_DENY_NONE
ShellLink
```

- 上の行数は、`KF_FLAG_DEFAULT` と `SLGP_RAWPATH` も足して作ったときの値である。使わない名前を残すと未使用の警告が出るので、使うと決めた物だけを書く。
- `SetArguments`・`GetArguments` も要るかは、設計判断 5 で決まる。
- `CoCreateInstance`・`CoInitializeEx`・`CoUninitialize`・`CoTaskMemFree`・`CLSCTX_INPROC_SERVER`・`COINIT_APARTMENTTHREADED` は既に在る。
- 引数の型は混ざる。`IPersistFile` のパスは `*const u16`、`IShellLinkW::SetPath` は `PCWSTR`。

### 3.2 COM のスレッド

- UI スレッドは MTA で初期化される（`crates/wintf/src/runtime/mod.rs` の `init_ui_com`）。同じスレッドで STA を求めると `RPC_E_CHANGED_MODE` で失敗する。
- Microsoft の資料は、Shell のオブジェクトを使うスレッドに STA を勧めている（[Processes, Threads, and Apartments](https://learn.microsoft.com/windows/win32/com/processes--threads--and-apartments)）。
- `ShellLink` の登録の `ThreadingModel` は資料で見つからなかった【未確認】。UI スレッドで直に作ったとき、別の部屋の代理を通るかどうかも決められない。
- 前例の `roots/pick.rs`・`install/pick.rs` は、短命のスレッドで STA を初期化し、COM の口を関数 1 つに閉じ、対にして解放する。初期化の書き方はそのまま使える。スレッドを起こす `install/desk.rs` の `spawn_pick` は「画面は 1 枚まで」と告知の抑止を持つので、流用に向かない。`std::thread::scope` と `spawn_scoped` で足りる。

供給関数はその場で `MenuItem` を返すので、答えを待つ必要がある。待つ時間の扱いは次のとおり。

- ファイルが無ければ COM もスレッドも要らない。登録していない利用者にかかるのは、フォルダの場所の問い合わせと、在るかどうかの確かめだけになる。
- 在るときはスレッド 1 本と小さなファイルの読みで、ローカルのディスクなら短いと見込む【未計測】。
- `SHGetKnownFolderPath` は、既定ではフォルダが在るかを確かめ、ネットワークの上では時間がかかる。`KF_FLAG_DONT_VERIFY` はその確かめを省く（[KNOWN_FOLDER_FLAG](https://learn.microsoft.com/windows/win32/api/shlobj_core/ne-shlobj_core-known_folder_flag)）。ただし、プログラムのフォルダが応答しない共有に移されていると、ファイルを見る所で UI が止まりうる。
- 呼ばれるのは右ボタンを離したとき（`trigger::ask`）で、メニューが見えるより前である。ゴーストへの照会は最大 1 秒待つ（`QUERY_TIMEOUT`）。その間にファイルが変わってもチェックには映らないので、動作の側で状態を読み直す。

### 3.3 `Load` と `GetPath`

- 指す先を探す・画面を出す・`.lnk` を書き替えるのは `IShellLinkW::Resolve` である（[Resolve の説明](https://learn.microsoft.com/windows/win32/api/shobjidl_core/nf-shobjidl_core-ishelllinkw-resolve)）。呼ばなければ避けられる。`Load` と `GetPath` がネットワークに触れないと言い切る資料は無い【未確認】。
- `GetPath` が返すのは `MAX_PATH` まで（[GetPath](https://learn.microsoft.com/windows/win32/api/shobjidl_core/nf-shobjidl_core-ishelllinkw-getpath)）。winget の入れ先は約 130 文字で収まる。zip を深い所に置くと超えうる。そのとき `SetPath` が失敗するか、切れたパスが入るかは【未確認】。保存した物を読み直して今の `areka.exe` と比べれば、どちらも失敗として拾える。
- パスを取れないときは **`S_FALSE`** と空の文字列が返る。`HRESULT::ok()` は `S_FALSE` を成功とみなすので、空かどうかも見る。プリンターなどファイルでない物を指すショートカットがこれに当たる。
- `SLGP_RAWPATH` は環境変数を展開しない綴りを返しうる。比べるには旗なし（0）が扱いやすい。旗なしで、指す先が無くなった後も元のパスが返るかは【未確認】で、要件 7.3 のテストが確かめる。

### 3.4 パスの比べ方

- `areka_user_data::is_same_or_below(dir, outer)`（`within.rs`）が使える。絶対にし、在る所までをリンクと 8.3 の名前を解いた綴りに直し、大文字と小文字を区別せずに比べる。ファイルの下には何も置けないので、`is_same_or_below(指す先, 今の exe)` がそのまま「同じファイルか」になる。
- 本体の `Cargo.toml` では `areka-user-data` が `[dev-dependencies]` にだけ在る。使うなら `[dependencies]` へ移す。`areka-session` を通して既に組まれるので、外部のクレートも依存の向きも変わらない。`areka-session` から出し直す形は、再公開を避ける今の決まりに合わない。
- 指す先が応答しない共有に在ると、`canonicalize` が待つことがある。綴りだけで比べれば待たないが、8.3 の名前と、winget の `Links\areka.exe` を指す手製のショートカットを「別の場所」と見る。
- 名前が `areka.exe` かどうかは `file_name()` と `eq_ignore_ascii_case` で足りる。

### 3.5 `exe_location()` と winget

- `exe_location()` は `current_exe` のリンクをたどり、プロセスで 1 回だけ解いて覚える。`None` になるのは `current_exe` が失敗したときだけである。リンクを解けないときは `Links\areka.exe` のまま返り、`warn!` が 1 件残る。
- 実機の記録（`completed/areka-P0-release-package-versioned/verification/winget-local-check.md`）では、リンク経由で起動しても、根はパッケージのフォルダになった。開発者モードがオフのときは、winget はリンクを作らずにそのフォルダを `PATH` へ足す。どちらでも入れ先の `areka.exe` が得られる。
- 入れ先のフォルダの名前に版は入らない（同じ記録では `Areka.Areka.Portable__DefaultSource`）ので、上げ直しても同じパスになる見込みである。本物の配布元での上げ直しは【未確認】。
- areka が動いている間の上げ直しは失敗する。winget-cli の [#5235](https://github.com/microsoft/winget-cli/issues/5235) に `remove_all: Access is denied` の報告がある（重複として閉じられ、直しは別の番号で扱われている）。ショートカットの有無で変わる話ではなく、この spec で扱う必要は無い。

### 3.6 `.lnk` に入れる物

- **作業フォルダ**: エクスプローラーで exe を開くと、作業フォルダは exe のフォルダになる。ショートカットで空のままにしたときの値は【未確認】。要件 2.3（直に開いたときと同じ）を満たすには `SetWorkingDirectory` で exe のフォルダを入れるのが確実である。
- **アイコン**: 入れなければ指す先の exe のアイコンが使われる見込み【実機で確かめる】。
- **AppUserModelID**: areka はプロセスの ID を設定していない（`crates` に該当の呼び出しが無い）ので、ショートカットにも要らない。

### 3.7 アプリ専用の場所への回り込み

Microsoft の資料は、MSIX のアプリが新しく作る物の回り先に `Roaming\Microsoft\Windows\Start Menu\Programs` を名指しで挙げている（[packaged desktop apps の動き](https://learn.microsoft.com/windows/msix/desktop/desktop-to-uwp-behind-the-scenes)）。要件 1.4 で MSIX 版に出さないことと、要件 7.4 で Claude のアプリから起こした areka を使わないことの裏付けになる。

## 4. 実装の案

### 案 A: `menu/start_menu_frame.rs` に全部を置く
- ✅ 新しい本番ファイルが 1 つで済む。
- ❌ メニューの枠に COM の `unsafe` が混ざる。ほかの枠は動作を `install/`・`roots/`・`os_notification/` に置いている。`\![create,shortcut]` を作るときに使い回しにくい。

### 案 B: 部品と枠を分ける（推奨）
- `crates/areka/src/start_menu.rs`: プログラムのフォルダの場所、状態の読み、登録、解除。フォルダと exe のパスを引数で受け、メニューも World も知らない。`unsafe` はここに閉じる。
- `crates/areka/src/menu/start_menu_frame.rs`: 状態から `MenuItem` を作り、選ばれたら部品を呼ぶ。
- ✅ brief の「Boundary Candidates」と同じ分け方で、`install_frame` と `install/` の前例にも合う。部品は一時フォルダだけで試せる。
- ❌ ファイルが 1 つ増える。

### 案 C: 部品を別の crate（`areka-session` か `areka-user-data`）に置く
- ✅ ほかの crate からも使える。
- ❌ 使い手が本体だけなので、公開の口と、もう 1 枚の指示書が増えるだけになる。brief は `areka-user-data` を範囲の外と決めている。

どの案でも、1 ファイル 1,000 行の見張り（`log-capture-kit/tests/file_length_guard_test.rs`）には届かない。触る既存のファイルで最も長いのは `main.rs`（753 行）と `captions_tests.rs`（663 行）である。

### 状態の分け方（案 A〜C に共通）

| 状態 | チェック | 選ぶと |
|---|---|---|
| 無い | なし | 作る |
| 今の `areka.exe` を指す | あり | 消す |
| 別の場所の `areka.exe` を指す | なし | 書き替える |
| ほかの名前を指す・読めない | なし（読めないときは `warn!`） | 何も変えず `error!` |

解除で消すかどうかも、選ばれた時点で読み直したこの状態で決まる。要件 3.2・3.3・4.2・4.3 を 1 つの分岐で満たせる。ただし、チェックを見て解除を選んだ直後に外でファイルが消えていると、この分岐は「作る」に進み、要件 3.3 に反する。動作の閉包に、開いたときのチェックの値を持たせれば防げる。

## 5. 触る所

### 5.1 本番

> 今の形: `main.rs` の `wire_body_after_runtime` は無い。枠の登記は `menu/mod.rs` の `wire_runtime_menu` に在り、メニューの受け手が知らせ `RuntimeWired` を受けて呼ぶ。

- `menu/mod.rs`: `Frame` の列挙と `Frame::ALL`（17 → 18）、`mod` の宣言、頭の説明。判別値が登記の添字なので、列挙・`ALL`・`FRAME_CAPTIONS` の並びをそろえる。
- `menu/layout.rs`（`SECTIONS`）・`menu/captions.rs`（`FRAME_CAPTIONS`）・`menu/icons.rs`（`of_frame`）。
- `main.rs` の `wire_body_after_runtime`: 登記の 1 行。
- `crates/areka/Cargo.toml`（3.4 節の比べ方を採るとき）・`areka.txt`・`bindings.rs`。
- `crates/areka/menu-icons/`: 原本の SVG と `README.md` の割り当ての表。図形は `M`・`L`・`C`・`z` だけ、座標は 0〜16（`icons_tests.rs` が固定）。手描きなら `convert.py` も外部の生成サービスも要らない。
- `.kiro/steering/structure.md` 308 行の「枠 17 種」。

### 5.2 枠の数と並びを固定した試験

| ファイル | 直す所 |
|---|---|
| `menu/mod_registry_tests.rs` | 枠の一覧と「17 個」 |
| `menu/captions_tests.rs` | 対応表の 17 行・名前の引き |
| `menu/layout_tests.rs` | `full_snapshot`・`FULL_OUTLINE`（31 行 → 32 行。以後の番号が 1 つずれる）・`(0..17)`・行と区切り線の数 `(14, 4)`・項目の数 18・先頭に足す案内の番号 19 |
| `menu/icons_tests.rs` | `FIXED`（21 → 22）・図形の数 21（2 か所）・1 段目の行 14・枠の登記 |
| `session_tests/ghost_session_restart_tests.rs` | 登記の一覧 2 か所 |
| `session_tests/ghost_session_switch_tests.rs` | 登記の一覧 1 か所 |
| `tests/reactor_real_run/menu_look.rs` | `FIRST_LEVEL`（14 → 15・実機のテスト） |

`win32_tests.rs` と `tray_open_tests.rs` は `full_snapshot` を使い回すので、数の直しは要らない。`plan_tests.rs` は頭の説明の「17 枠」だけ直す。

`icons_tests.rs` は本番の供給関数を本当に呼ぶ。供給関数が本物のプログラムのフォルダを読むと、テストの結果が開発者の PC の `areka.lnk` に左右される。フォルダを差し替えられる形にする（例: 登記の関数の引数で渡す）。

MSIX 版の判定 `package::is_msix()` はプロセスで 1 回だけ決まり、テストから変えられない。登記の関数が `is_msix: bool` を引数で受け、`main.rs` が本物を渡す形なら、要件 7.2 を満たせる。本番が本物の判定を渡していることは、`main_package_order_tests.rs` の前例（本文の字面を数える）で固定できる。

### 5.3 文書

- `dist/README.txt`「■ 起動」。`package.ps1` が zip に入れ、`manual.yml` も変更を見ている。
- `dist/winget/*.locale.ja-JP.yaml`・`*.locale.en-US.yaml` の `InstallationNotes`。
- `README.md` 61 行。
- `book/src/install.md` 24・152 行、zip と winget の外し方（110 行・178 行からの節）、「外した後に残る物」の表。
- `book/src/usage.md` 29 行、`book/src/usage-menu.md` の並びの説明・表・チェックの説明・名前が変わらない項目の説明。
- `doc/settings-map.md`: 今の項目 21 → 22（359・639 行）、1 段目 14 行 → 15 行、予定の表（391 行）から移す。
- 版の印は `book/AUTHORING.md` 7 節のとおり `【x.y.z から】`。今の版は 0.4.3 で、載る版は着地のときに決まる。

正典の台帳（`doc/ukadoc-coverage/`）に直す所は無い。`\![create,shortcut]` は未対応のままである。

## 6. 設計で決めること

1. **読む・書くスレッド**: ⑴ 短命の STA スレッドを起こして待つ（推奨。前例と資料に合う）。⑵ UI スレッドの MTA で直に呼ぶ（短いが、代理を通るかが【未確認】）。
2. **置き換え方と一時のファイル**: ⑴ 同じフォルダの一時の名前に保存し、読み直して確かめ、付け替える（推奨。途中で落ちても元が残る。要件 2.7 に「一時のファイルは終わるまでに消す」と足す）。⑵ `areka.lnk` に直に保存し、失敗したら控えの中身を書き戻す（2.7 は文字どおり守れるが、途中で落ちると壊れる）。⑶ `%TEMP%` に作って移す（別のドライブだと付け替えが失敗する）。一時の名前はスタートメニューに出にくいよう `.lnk` で終わらせない。`Save` がその名前を受けるかは【未確認】。
3. **パスの比べ方**: `is_same_or_below`（推奨）か、綴りだけの比べか。3.4 節。
4. **フォルダの問い合わせの旗**: `KF_FLAG_DONT_VERIFY` を付け、無いことは保存の失敗で知る（推奨）か、付けないか。
5. **起動オプション付きのショートカット**: 利用者が自分で作った `areka.lnk`（例: `--ghost emo2` 付き）が今の `areka.exe` を指すとき、要件の定義では「登録済み」になり、選ぶと消える。⑴ そのまま（単純）。⑵ 引数が付いていれば areka の物とみなさず、4.3 と同じに扱う（`GetArguments` が要る）。要件の議論で決めるのがよい。
6. **テストの差し込み口**: MSIX 版の判定・プログラムのフォルダ・exe のパスを、登記の関数の引数で渡すか、World の資源に置くか。
7. **図形**: 手描き（推奨）か、`menu-icons/README.md` の手順での生成か。生成は費用がかかり、モデルを替えるなら開発者の了承も要る。

## 7. 規模とリスク

- **規模 S（1〜3 日）**: 新しい本番ファイルは 2 つで、残りは決まった形の追記とテストの数の直し。文書の直しは 8 ファイル前後ある。
- **リスク 低〜中**: 枠の追加は前例どおり。COM の動きは Windows のテストと実機でしか確かめられない。

## 8. 設計・実装へ持ち越す確かめ

1. 一時の名前への `IPersistFile::Save` と、付け替えの後の表示。
2. 指す先が無くなった `.lnk` と壊れた `.lnk` で、`Load`・`GetPath` が返す値。
3. 260 文字を超える `areka.exe` のパスの登録。
4. メニューを開く時間が、登録の有無でどれだけ変わるか。
5. スタートメニューと検索に出るまでの時間、アイコン、作業フォルダ。
6. 本物の winget の配布元での上げ直しの後、同じショートカットから起動できるか。

## 9. 要件の文書で直すか確かめるとよい所

1. **2.7 と 5.4 の食い違い**: 6 節の 2。
2. **「登録済み」の定義に引数が無い**: 6 節の 5。2.3 の「起動オプションを付けずに」とも合わない。
3. **プログラムのフォルダの場所を Windows から得られないとき**が無い。5.2 は exe の場所だけを扱う。同じ扱い（チェックなしの選べない形）と、`warn` の記録を足す案がある。
4. **6.5 の範囲から漏れるマニュアル**: `book/src/options.md` の「できなくなること」（選べない項目の列挙）と、`book/src/privacy.md` の「PC に残る情報」（areka が書くファイルの表）。
5. **6.6 で移す行の説明の食い違い**: `doc/settings-map.md` 391 行は「ショートカットがあるかを見て印を付ける」と書く。要件 1.6・4.1 では、今の `areka.exe` を指すときだけ付く。
6. **1.6 の「開くとき」**: 実際に読むのは右ボタンを離したときで、最大 1 秒早い（3.2 節）。要件の文は変えなくてよい。
7. **`README.md` の版の印**: `README.md` は `main` に入るとすぐ公開される。新しい版が出るまでの間、まだ無い項目を案内することになる。6.5 は版の印をマニュアルにだけ求めているので、6.4 に印を付けるかを決める。

---

## 10. 設計のときに調べて決めたこと（2026-12-30）

- 種類: 今ある仕組みへの拡張（light discovery）。コードの調べは 1〜9 節を使い、足りない所だけを足した。
- 使ったスキル: `kiro-spec-design`・`japanese-writing`・`ponytail`（最小の変更にする指針。型・差し込み口・オプションを増やさない判断に使った）。

### 10.1 足した調べ

> 今の形: `BODY_SYSTEMS` は無い。本物の結線で起動するテストは、`body_register.rs` の `register_body` で本体の受け手を登録する。

- **型検査**: 写しの中で 3.1 節の名前に `GetArguments`・`SetArguments` を足して束縛を作り直し、設計の部品の芯（読む・作る・書き替える・消す・フォルダの場所）を Windows 向け（`x86_64-pc-windows-msvc`）の `cargo check` に通した。動かしてはいない。引数の型は `Save(Option<*const u16>, bool)`・`GetPath(PWSTR, i32, Option<*mut WIN32_FIND_DATAW>, u32)`。
- **失敗の型**: `windows-result` 0.101 に `From<Error> for std::io::Error` が在る。ファイルと COM の失敗を `io::Error` 1 種類で運べるので、自前の型は要らない。
- **`SHGetKnownFolderPath`**: 資料は、呼ぶスレッドの COM の初期化を求め、成否によらず `CoTaskMemFree` で返すと書く（[Known Folders](https://learn.microsoft.com/windows/win32/shell/known-folders)・[SHGetKnownFolderPath](https://learn.microsoft.com/windows/win32/api/shlobj_core/nf-shlobj_core-shgetknownfolderpath)）。
- **`IPersistFile::Save`**: 名前に求めるのは絶対パスだけで、拡張子の制限は書かれていない。保存できなかったときに `S_FALSE` を返すことがある（[Save](https://learn.microsoft.com/windows/win32/api/objidl/nf-objidl-ipersistfile-save)）。
- **アイコン**: ショートカットの絵は、対応する物の絵から作られる（[Shell Links](https://learn.microsoft.com/windows/win32/shell/links)）。
- **本物の結線で写しを取るテスト**: `shell_balloon_switch_session_tests.rs` の `menu_children` は、`BODY_SYSTEMS` で起動した席の `snapshot` を呼ぶ。登記の引数で本物の場所を渡す形だと、このテストが本物のスタートメニューを読む。
- **UI スレッドでの同期の読みの前例**: ゴースト・シェル・バルーンの枠の供給関数は、置き場のフォルダを直に読む。

### 10.2 6 節の設計判断の答え

| 6 節 | 選んだ物 |
|---|---|
| 1 スレッド | 推奨どおり、短命の STA スレッドを起こして待つ。時間の上限は付けない |
| 2 置き換え方 | 推奨どおり。一時の名前は `areka.lnk.tmp` に固定した。プロセス番号を入れると、強制終了で残った物を誰も片付けない |
| 3 パスの比べ方 | 推奨どおり `is_same_or_below` |
| 4 旗 | 推奨どおり `KF_FLAG_DONT_VERIFY` |
| 5 起動オプション付き | 要件の議論の 9 で決定済み（areka の物とみなさない） |
| 6 差し込み口 | MSIX 版かどうかは登記の引数、フォルダと exe は World の資源。理由は 10.1 の `menu_children` |
| 7 図形 | 推奨どおり手描き |

### 10.3 まとめ直し（synthesis）

- **一般化**: 登録・解除・書き替えと、触らない場合の全部を、状態と見せたチェックの組の 1 つの `match` にまとめた。
- **作るか使うか**: `.lnk` の読み書きは OS の口、同じファイルかの判定は `is_same_or_below`、置き換えは `std::fs::rename` を使う。`.lnk` の形式を自分で読むことはしない。
- **削った物**: 自前の誤りの型、trait、時間の上限、読んだ結果の控え、アイコンと説明の指定、Windows への変更の通知（`SHChangeNotify`）。最後の物は、実機でスタートメニューに出るのが遅いときだけ考える。

### 10.4 見直しの関門

- 要件の番号 40 件が全部、設計の表に在る。
- 直しは 1 回。「読まない」のは決定論テストに限ることと、起動のときの手間を足した。

## 11. 設計の議論で変えたこと（2026-12-30）

- **パスの比べ（3.4 節・6 節の 3・10 節の決定を置き換える）**: `is_same_or_below` をやめ、大文字と小文字を区別しない綴りの比べにした。`is_same_or_below` は指す先と親のフォルダに `canonicalize` を順に当てるので、つながらない共有を指すショートカットがあると、右クリックのたびに UI スレッドが待ちうる。`areka-user-data` を本番の依存へ移すこともやめた。
- **もう登録済みのとき**: チェックなしで見せた項目を選んだ時点で登録済みなら、消さずに済んだものとして扱う（要件 3.5 を足した）。

## 実装前の突き合わせ（2027-01-01）

`d206c1c90` のコードと照らし、判定は GO。要件・部品の分け方・動作の表は変わらない。

- `crates/areka/src/session_tests/` は無くなり、テストは `body_switch_tests/` と `body_rule_tests/` へ移った。この文書の前の節に残る古い道は、`.kiro/specs/completed/crate-tangle-tests-home/research.md` の 14 で引く。
- `doc/settings-map.md` の今の項目は 23 と数える。表の行をそのまま数えれば合うようにするため。本文の数を 22 にして「リンクの行き先をコピー」を数に入れないと注記する案は、表の行数と食い違うので採らない。

## 12. Windows の動きを確かめた結果（2027-01-01）

設計の「確かめていない Windows の動き」の 1〜4・10・11 を、Windows 11 Pro（10.0.26300）の上で確かめた。使ったショートカットは全部 `target\` の下に作った。本物のスタートメニューは読まず、書いていない。時間と届かない共有の確かめは、一時のテストで行い、済んだ後に消した。

| # | 答え | 仮の答えと | 確かめ方と、直した所 |
|---|---|---|---|
| 1 | 保存できる。`areka.lnk.tmp` に保存した物は読み直せ、`areka.lnk` に名前を付け替えた後も同じ指す先が返る | 同じ | 在る `areka.lnk.tmp` への上書きも通った。2.2 の一時の名前は `areka.lnk.tmp` のまま |
| 2 | 返す。exe だけが無いとき、フォルダごと無いとき、ドライブ（`Q:`）が無いときの 3 通りとも元のパスだった | 同じ | 旗は 0 のまま、束縛も足さない。テスト `link_to_a_vanished_exe_reads_the_original_path` |
| 3 | 失敗しない壊れ方がある（12.1） | **違う** | `read_link` の判定を 1 つ足した。テスト `broken_link_is_an_error`・`link_cut_before_its_arguments_is_an_error` |
| 4 | 50 ミリ秒未満（12.2） | 同じ | 直さない |
| 10 | 50 ミリ秒未満（12.2）。読みは届かない共有を待たない | 同じ | `state` に待ちの上限を付けない |
| 11 | そのままでは登録できない。`GetPath` は、在る exe の短い名前を長い名前に直して返す | **違う** | 2.1 で直す（12.3） |

### 12.1 壊れた `.lnk`（3）

| 壊し方 | 結果 |
|---|---|
| 空のファイル | `Load` は通り、指す先が空になる → `Err` |
| `.lnk` でない文章・乱れた 1,024 バイト・見出し 76 バイトの後が乱れた物 | `Load` が `E_FAIL` → `Err` |
| 途中で切れた物（1 バイト刻みで全部の長さを試した） | 長さによって、`Err` になるか、**途中までのパスで成功する**（`C:\home` など）。見出しの直後で切ると、デスクトップのパスが返る長さもある |
| 1 バイトだけ化けた物 | 1 字違うパスで成功するか、`Err` になる |

- 途中までのパスは、今の exe とも `areka.exe` という名前とも一致しないので「ほかの物」になり、触らない。要件 4.3 の動きは変わらない。失敗にならないので、`warn!` は残らない。
- 困るのは起動オプションの欠けである。`--ghost emo2` の付いた 1,570 バイトの物を切ると、416 通りの長さで、指す先は `areka.exe`、起動オプションは空と読めた。これを今の登録とみなすと、利用者の作った物を消しうる。
- そこで `read_link` は、起動オプションが空のときに見出しの `LinkFlags` を見て、「起動オプション在り」の印が立っていれば `Err` にする。直した後は 416 通りが 0 になった。10.3 節の「`.lnk` の形式を自分で読まない」の例外で、読むのは見出しの 1 バイトだけである。
- 末尾の終わりの印（4 バイト）で切れたかどうかを見分ける案は採らなかった。切れた物の 190 通りが、たまたま同じ値で終わる。

### 12.2 読みの時間（4・10）

メニューを開くときに延びる時間として、`on_sta(read_link)` が戻るまでを、デバッグビルドで測った。毎回新しいプロセスで `programs_dir()` を 1 回呼び（起動のときの `install` と同じ）、その後の 1 回目と、続く 20 回の中央値・最大を取った。プロセスは 1 通りにつき 5 回起こした。無いときの問い合わせ（`symlink_metadata`）は 0.1〜0.4 ミリ秒である（1 回だけ 1.0 ミリ秒）。

次の表は、`read_link` を直した後に、CPU の使用率が 2 回続けて 25% 以下になるのを待ってから測った値である。

| 指す先 | 1 回目 | 中央値 | 最大（20 回の中） |
|---|---|---|---|
| 在る exe（4） | 6.9〜15.9 ミリ秒 | 1.1〜2.5 ミリ秒 | 1.5〜3.5 ミリ秒 |
| `\\192.0.2.1\x\areka.exe`（10） | 7.7〜12.0 ミリ秒 | 1.8〜2.8 ミリ秒 | 2.1〜4.4 ミリ秒 |
| 在った共有（10） | 10.8〜24.6 ミリ秒 | 2.1〜5.4 ミリ秒 | 2.6〜7.1 ミリ秒 |

- 「在った共有」は、`\\localhost\C$` の exe を指すショートカットを作り、中の `localhost` を同じ長さの `192.0.2.1` に書き替えた物である。共有に届いていた間に作ったショートカットと同じ中身になる。
- ほかのセッションがビルドしている間（cargo と rustc が 2〜18 本、CPU の使用率は控えた時点で 7〜100%）は、どれも延びた。1 回目は、在る exe で 17〜47、`\\192.0.2.1\x` で 23〜83、在った共有で 33〜290 ミリ秒だった。20 回の中の最大は 98 ミリ秒である。50 ミリ秒を超えた回は全部この状態で出た。
- `programs_dir()` も呼んでいないプロセスで最初に読むと、Shell の DLL の読み込みが加わる。ビルド中の値だけが在り、在る exe で 32〜61 ミリ秒だった。本番では起動のときに `programs_dir()` が先に走る。
- 書く側は待つ。`\\192.0.2.1\x\areka.exe` を指すショートカットの `write_link` は 42.3 秒かかった。本番で書くのは動いている自分の exe だけなので、上限は付けない。areka を共有から動かしている間に共有が切れ、その後に登録を選ぶと、UI スレッドが待ちうる。

### 12.3 短い名前のパス（11）

| 入れた綴り | `GetPath` が返した綴り |
|---|---|
| `C:\home\maz\git\areka\CLAUDE~1\WORKTR~1\KI7CC4~1\target\START-~1\areka.exe`（在る） | 長い名前の全体 |
| `C:\PROGRA~1\Windows Defender\MpCmdRun.exe`（在る） | `C:\Program Files\Windows Defender\MpCmdRun.exe` |
| `C:\PROGRA~1\WINDOW~1\areka.exe`（無い） | 入れた綴りのまま |

短い名前で起動した areka は、保存の後の読み直しで自分の exe と綴りが合わず、登録に失敗する。2.1 の `install` で exe のパスを `canonicalize` し、頭の `\\?\` を外してから資源に入れる。在る 2 つは、この形にすると入れた綴りのまま返った。

2.1 で気を付けること:

- 共有の上の exe は `canonicalize` が `\\?\UNC\サーバー\共有\…` を返す。頭の `\\?\` だけを外すと、`GetPath` は `C:\UNC\localhost\C$\…` という誤ったパスを返した。`\\?\UNC\` は `\\` に置き換える。`\\localhost\C$\…` の綴りなら、書いたまま返る。
- `canonicalize` が失敗したときは、元のパスをそのまま使う。

## 13. 使っていない束縛の警告（2027-01-01）

メニューまでつないだ後に `cargo check -p areka`（x64）で数えた。

- この spec が足した束縛のうち、警告が残ったのは `IShellLinkW` の `SetArguments` の 1 件である。使うのは、起動オプションの付いたショートカットを作る単体テスト（`start_menu_tests.rs`）だけなので、`tech.md` の決まりのとおり束縛に残す。
- `areka` の警告は全部で 18 件あり、残りの 17 件は、この spec の前から在る束縛のものである。`start_menu.rs` と `menu/start_menu_frame.rs` に、使っていないコードの警告は無い。
