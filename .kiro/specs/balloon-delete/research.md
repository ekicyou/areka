# Gap Analysis: balloon-delete

> 2026-12-23。コードは `main` `02bfd15` の上の `858cf1d` を Linux で読んだだけで、ビルド・テスト・実機・SSP の測定は 1 つもしていない。行番号は着手時に引き直す。
> パスの `session`・`ghost`・`runtime` は `crates/areka-session/src`・`crates/areka-ghost/src`・`crates/areka-runtime/src`、`areka` は `crates/areka/src` を指す。
> 要件は未承認の版（`spec.json` の `requirements.approved` は `false`）を対象にした。

## 1. 要点

- 削除の本体（場所の判定・指しているものの調べ・ごみ箱・窓口・メニューの枠）は、今のコードに 1 つも無い。新しいファイルで作れる。
- `brief.md` の「断る入口 6 つ」は、**今のコードのシェル・バルーン・ゴーストの切り替え、読み直し、呼び出しを全部覆う**。交代モードと起動の後の `callghost` も、この入口を通る。入口を通らずに削除の間に走りうるのは、落ちたゴーストの戻しだけである（3 章）。ただし、`network-update-canon-order` が先に着地すると、読み直しの入口が 1 つ増える。
- 要件のうち 4.8（記憶の復活）は、書いてあるとおりには成り立たない場合がある。5.8（3 秒待つ）は、実際の待ちが 3 秒より短くなる（7 章）。
- ごみ箱の守りは、Microsoft の文書と、同じ守りを使う公開の実装 2 つで裏づけが取れた。一方、`FOF_WANTNUKEWARNING` は OS の確認の画面を出しうるので、「二重の守り」にならないおそれがある（5 章）。
- 前提の `shell-companion-balloon` は、設計とタスクだけが在り、コードは 1 行も無い。

## 2. 今在るもの・前の spec が作るもの・この spec で足すもの

### 2.1 今のコードに在るもの

| 部品 | 場所 | 使い方と不足 |
|---|---|---|
| バルーンの一覧 | `ghost/catalog_roots.rs:261` `balloons_for` | メニュー・調べ・起動の鎖が共用する。候補から外す引数は無い |
| 綴りの比べ・実体のパス | 同 `:577` `same_root`・`:399` `real_dir`（私有）・`:404` `strip_verbatim` | `real_dir` は `\\?\` を外して返す。公開するだけで使える |
| エイリアスの判定 | 同 `:425` `is_alias_origin`（綴り）・`:444` `overlaps_alias`（実体・上下も見る） | `brief.md` は挙げていない。`overlaps_alias` は判定の備えに使える |
| `areka.exe` の隣の判定 | `session/roots/user_root.rs:72` `plan_copy` | 何も書かない判断だけの関数。`StoreKind::Balloon` と `StoreKind::Ghost` の両方を受ける |
| 一時の置き場の印 | `BasewareRoot::is_temporary`（`catalog_roots.rs:322` ほか） | そのまま使える |
| 席の今のバルーン | `session/ghost_seats.rs:130` `seat_current` → `balloon.dir` | 隠れた席も同じ表に在る。全部の席を回す必要がある |
| 標準・同梱の読み手 | `catalog::standard_balloon_keys`・`companion_balloon`（`session/boot_config.rs:484-485` が使用） | ゴースト用。シェルの標準と推奨は前の spec が作る |
| はい／いいえの画面 | `session/alert.rs:348` `ask_yes_no`・`:456` `show_box` | 既定のボタンの指定が無く、警告のアイコンの 2 択も無い |
| 背景から画面を起こす線 | `wintf::ecs::world::waking_channel`（`crates/wintf/src/ecs/world/tick_waker.rs:91`） | 前例は `session/switch_copy.rs:60` |
| 終了の待ち | `session/exit_wait.rs:97` `register_gate`・`WorkGate` | `enter_write` と `leave_write` の間だけ待たれる |
| 本体への口 | `session/body_systems.rs:12` `BodySystems`・`:89` `NO_BODY`、`areka/main.rs:389` | 欄を 1 つ足す。`..` で補わずに組むテストが在れば直しが要る |
| STA の初期化 | `areka/install/pick.rs:46-50`（短命のスレッド） | `areka` の中の前例。`session/readme/os_port.rs` より近い |
| メニューの枠 | `areka/menu/balloon_frame.rs`・`shell_frame.rs`（`skin_frame`）・`layout.rs` | 枠は 16 種。`Frame::ALL` の数と並びをテストが固定している（`layout_tests.rs:183-184`） |

### 2.2 `shell-companion-balloon` が作るもの（まだコードに無い）

| 部品 | 設計での形 | この spec との関わり |
|---|---|---|
| `AskDesk`（`session/ask_desk.rs`） | `ask(world, AskGround, Question, then) -> bool`・`Answer::{Yes, No, NotShown}` | 要件 3.1・3.9〜3.11。同時に 1 つ。席が降りた・ゴーストが替わった・終了が始まったときは答えを捨てる |
| `alert::ask_caution`・`tell_not_done` | 警告のアイコン、既定は `IDNO` | 要件 3.1・4.4〜4.6。`Question` には題と本文しか無く、**種類の欄が無い**（設計判断 7） |
| `recommended_balloon_keys`・`shell_standard_balloon_keys` | `ghost/catalog.rs` | 要件 3.5 |
| `request_ghost_reset`（`session/ghost_reset.rs`） | 忙しければ断り、`tell_not_done` で知らせる | 要件 5.1・5.5。判定を足すのはこの spec |
| 起動の鎖の引数 `running: Option<&str>` | `resolve_balloon_for_ghost`・`resolve_balloon_or_last_resort` | `ChainContext` にまとめ直す。前の spec が直したテストの呼び出しを、もう 1 度直す |
| `BalloonWishes`・`pick_named` | 起動の鎖の名前で指す段 | 一覧の側で外せば、増える 4 段にもそのまま効く |

前の spec の設計は、「削除のための口や欄を先に作らない」「この部品の形が変われば `balloon-delete` の brief を直す」と書く（設計の「重なりの約束」・タスク 10.3）。よって、着地した後の形を読み直してから設計を確定するのが安全である。

### 2.3 要件と部品の対応

印は **無い**（新しく作る）・**未確認**（測るか調べる）・**制約**（今の作りが形を縛る）・**前の spec 待ち**。

| 要件 | 使える部品 | 不足 | 印 |
|---|---|---|---|
| 1.1〜1.4 | `balloons_for`・枠の登記 | 子ごとに灰色にする枠。`skin_frame` は切り替え専用なので流用できない | 無い |
| 1.5 | `readonly::of` | なし | — |
| 1.6 | — | 台本と MCP の口を足さないだけ | — |
| 2.1〜2.7・2.9 | `real_dir`・`plan_copy`・`is_temporary`・`seat_current` | 場所の判定 `judge` | 無い |
| 2.8 | — | 3 回目の確かめを背景のスレッドで行う形 | 無い |
| 3.1・3.2・3.8〜3.11 | `AskDesk` | 文と、答えの後の道 | 前の spec 待ち |
| 3.3〜3.7 | `list_ghosts`・`shells_for`・`find_balloon*` | 背景の調べ | 無い・前の spec 待ち |
| 4.1〜4.6 | なし | `IFileOperation` と受け手 | 無い・未確認 |
| 4.7・4.9 | `balloons_for` は呼ぶたびに読み直す | `property-catalog-lists` の後は、控えの読み直しが要る（6 章） | 制約 |
| 4.8 | — | 7 章の問題 1 | 制約 |
| 5.1〜5.5・5.7・5.9 | 入口の `Busy` | 口 `balloon_being_deleted` と判定 6 か所 | 無い |
| 5.6 | `LastResort::Kept` | 候補から外す引数 | 無い |
| 5.8 | `WorkGate` | 登記だけ。7 章の問題 2 | 制約 |
| 6.1〜6.4 | — | 測るまで枠を登記しない運び | 未確認 |
| 7・8 | `doc/`・テストの土台 | 文と、偽のごみ箱の口 | 無い |

## 3. 削除の間に走りうる道の数え上げ

`accept_switch`・`accept_skin`・`accept_skin_with`・`boot_into`・`boot_extra_seat_with`・`request_reload`・`start_call`・`resolve_balloon_*`・`spawn_switch_build` の、テストでない呼び手を全部引いた。

### 3.1 シェルとバルーンの切り替え

| 道 | 通る所 | 削除の間 |
|---|---|---|
| メニュー | `areka/menu/shell_frame.rs:90` → `request_skin_switch` → `session/shell_balloon_switch.rs:154` `request_skin_switch_with` | 入口で断れる |
| 台本 | `shell_balloon_switch.rs:86` `drain_switch_requests_with` → 同じ入口 | 入口で断れる |
| 推奨の警告の「はい」（前の spec） | 同じ入口へ入り直す | 入口で断れる |
| 読み直し | `session/reload.rs:646` `advance_skins` → `accept_skin` | 入口は通らないが、`overlap_or_context`（`:323`）を先に通る。進行中の印が在れば `claim` が断るので、列の途中で削除は始まらない |

`accept_skin_with` の呼び手は `:287` と `:305` の 2 つだけである。

### 3.2 ゴーストの切り替えと起動

| 道 | 通る所 | 削除の間 |
|---|---|---|
| メニュー | `areka/menu/ghost_frame.rs:76` → `request_ghost_switch` → `session/ghost_switch_entry.rs:246` → `:279` `accept_switch` | 断れる |
| 台本 | `ghost_switch_entry.rs:36` → 同上 | 断れる |
| 更新の後の読み直し | `areka/update/desk.rs:207` | 更新が忙しい間は `claim` が断るので起こらない |
| 起動中のゴーストへの上書きインストール | `areka/install/overwrite.rs:116`。続きは `resume_between` | インストールが忙しい間は `claim` が断るので起こらない |
| `\![reload,ghost]`・`\![reload,shiori]`・リセット | `reload.rs:388` `start_switch` → `:419` `accept_switch` | 読み直しは `overlap_or_context`、リセットは自分の判定で断る |
| 予約の後の続き（写し待ち・降ろす・起こす） | `switch_copy.rs:172` `poll` → `switch_to`、`ghost_switch_notice.rs:41`・`:67`、`ghost_switch_between.rs:82`・`:100` | どれも `SwitchInFlight` が在る間だけ走る。`claim` がその印を見れば起こらない |
| 実行系だけの組み直し | `ghost_switch_boot.rs:35` `rebuild_runtime_in_place` | 同上。バルーンは選び直さない |
| **落ちたゴーストの戻し** | `session/seat_closing.rs:265` → `ghost_switch_boot.rs:266` `fall_back_seat` → `:141` → `:218` `boot_into` → `:400` | **断れない。ここだけが候補から外す対象になる** |

`boot_into` の呼び手は `ghost_switch_boot.rs:218` と `ghost_switch_between.rs:82` の 2 つだけである。前者を含む `switch_to_default` は 4 か所（`ghost_switch_boot.rs:53`・`:299`、`ghost_switch_between.rs:100`、`ghost_switch_notice.rs:67`）から呼ばれ、`fall_back_seat`（`:299`）のほかは予約の中で走る。

### 3.3 呼び出し・交代モード・複数の席

| 道 | 通る所 | 削除の間 |
|---|---|---|
| メニュー・台本の呼び出し | `areka/menu/call_ghost_frame.rs:56`・`session/ghost_call_progress.rs:73` → `ghost_call.rs:194` → `:198` `start_call` | 断れる。`OnGhostCalling` を送る前（`:234`）に置く必要がある |
| 交代モードで眠っている相手を起こす | `ghost_switch_entry.rs:244` `to_sleeping` → `ghost_swap/handover.rs:101` `start_call` | 断れる。ただし `handover.rs:103` が `Accepted`・`Booted` のほかを全部 `BootFailed` に写すので、切り替えの側の判定の名前は `Busy` にならない |
| `--option callghost` | `areka/install/startup_call.rs:37` → `request_ghost_call` | 最初の刻みだけ。断れる |
| 呼び出しの続き | `ghost_call_progress.rs:76` → `:194` `boot_extra_seat_with` | `CallInFlight` が在る間だけ。`claim` が見れば起こらない |
| 前回の並びの復元・検査用の席 | `areka/main.rs:275-276` → `ghost_seat_extra.rs:46` | メッセージループの前だけ。削除とは重ならない |
| 交代モードの番（`ghost_swap/director.rs:43`） | 動いている席どうしの表示を替えるだけ | 起動もバルーンの選び直しもしない。止めるかは設計判断 5 |
| 動いている相手への表示の切り替え | `ghost_switch_entry.rs:218`・`ghost_call.rs:172` `to_running` | `accept_switch` と `start_call` を通らずに成功する。同じく設計判断 5 |

`claim` は、**全部の席**の `SwitchInFlight`・`SkinSwitchInFlight`・`ReloadInFlight`・`CallInFlight` を見る必要がある。今の `overlap_or_context` は求めた席の印だけを見るので（`reload.rs:320` の説明）、流用できない。`director.rs:143` の `operation` が同じ 4 つの印を 1 席ぶん見ていて、手本になる（私有）。

### 3.4 インストールと更新

- **インストール**: 依頼を渡す所は `areka/install/desk.rs` の `hand_next_order` 1 つである。ここで待てば、メニュー・投げ込み・台本・URL のどれも待つ。待っている依頼は、終了のとき `discard_for_exit` が記録を残して捨てる。
- **`install_busy` が見ないもの**（`install/desk.rs:199`）: URL の取得中（`fetching`・`fetch_queue`）と、ファイルを選ぶ画面（`picking`）。取得は置き場を触らず、取り終えた書庫は同じ列に並ぶので、削除とぶつからない。要件 5.1 の「インストールを始めない」に取得を含めるかは、設計判断 6 で決める。
- **更新**: 受け付けの判定は `areka/update/mod.rs` の `judge` に在る。`brief.md` は `update/desk.rs`（839 行）を挙げるが、足す所は `update/mod.rs`（267 行）である。答え待ちに預かった要求の掛け直し（`desk.rs` の `OrderDone` の腕 → `submit`）も同じ判定を通る。
- 更新が忙しい判定 `update::desk::is_busy` は、段が `Idle` でない間と、後送りの列を持つ間の両方を含む（`desk.rs:613`）。

### 3.5 前の spec が着地すると増える道

- **`network-update-canon-order`**: 更新だけが呼ぶ新しい入口 `request_update_reload`（`reload/update_entry.rs`）が足される。設計は、窓口の今の順の判定を使うと書く。更新が忙しい間は `claim` が断るので、削除の間には呼ばれないはずである。備えとして、共有の判定に断りを置けばこの入口にも効く。
- 同じ spec の自動更新は、受け付けの `judge` でなく `auto.rs` から始まりうる。手で頼んだ更新と自動の更新の両方に条件を足す（要件の Adjacent expectations と同じ）。
- **`double-boot-guard`**: 2 つ目の areka からの頼みを、`request_ghost_call` とインストールの列へ流す。どちらも今の入口を通るので、足す判定は要らない。

## 4. バルーンのフォルダを開いているもの

使用中でないバルーンを消すときに、areka 自身が掴んでいるおそれがある所を調べた。

| 所 | 開き方 | ぶつかる見込み |
|---|---|---|
| 記憶（sylphya） | バルーンの層は `<バルーン>/profile/areka/`（`ghost/runtime.rs:273`）。読み書きのたびに DB を付け、済めば外す（`areka-sylphya/src/store/read.rs:142`・`:179`、`write.rs:172`） | 低い。常に開いたままではない |
| 記憶の遅れた書き | 列に入れた書きは、**受けた時点の置き場**を持つ（`areka-sylphya/src/guardian.rs` の `write`）。置き場は `create_dir_all` で作られる（`store/backend.rs:266`） | 低いが、切り替えの直前に頼まれた書きが遅れると、**消した後にフォルダが作り直されうる**。作り直されたフォルダに `descript.txt` は無いので、一覧には出ない |
| 取りやめた切り替えの資産づくり | 中断すると進行中の印は下りるが、背景のスレッドは最後まで走る（`runtime/switch_assets.rs:148`。`shell_balloon_switch.rs:462-464` は「受け手が落ちたことで結果を捨てる」と書く） | **在りうる**。利用者が中断した直後に、そのバルーンを消すと、画像の読み取りが続いている間は失敗しうる。印では分からない |
| 画像 | WIC の `CreateDecoderFromFilename`（`areka-emo-atlas/src/decode/wic_arm.rs:76`）と `File::open`（`image_arm.rs:88`・`:113`）。どちらも資産づくりのスレッドの中 | 上の行と同じ。常駐の読み手は見つからない |
| 説明書の窓 | `areka/menu/readme_load.rs:98` の背景の読み。元は使用中のバルーン | 低い。使用中のバルーンは消せない |
| ファイルの監視 | 今のコードに無い（`\![execute,filewatch]` は対応表の上だけ・`runtime/script_restriction.rs:50`）。`file-watch-directives` が着地すると、台本がバルーンのフォルダを見張れる | 設計は共有の指定を全部付ける。フォルダ自身を消せるかは、あちらの測定 W2 で確かめる。**親フォルダごと移すときに子の取っ手が在る場合**は、どちらの測定にも無い |
| 降ろし中の席 | `session/seat_reaper.rs` が背景で実行系を止める。席の表からは先に消える | 低い。上の sylphya の扱いと同じ |

どの場合も、OS が断れば「失敗」になり、要件 4.4 で利用者に知らせる。作者のフォルダを失う方向の危険ではない。測ること 2 に「取りやめた切り替えの直後」を足すと、見込みを確かめられる。

## 5. ごみ箱（`IFileOperation`）の裏づけ

`learn.microsoft.com` はこの環境から開けなかった。同じ文書の元（Microsoft の `MicrosoftDocs/sdk-api`）を GitHub で読んだ。

| 事柄 | 文書の記述 | 出どころ |
|---|---|---|
| 使えるスレッド | STA だけで使える。MTA では使えない | [IFileOperation](https://github.com/MicrosoftDocs/sdk-api/blob/docs/sdk-api-src/content/shobjidl_core/nn-shobjidl_core-ifileoperation.md) |
| `FOFX_RECYCLEONDELETE` | Windows 8 から。「When a file is deleted, send it to the Recycle Bin rather than permanently deleting it.」 | [SetOperationFlags](https://github.com/MicrosoftDocs/sdk-api/blob/docs/sdk-api-src/content/shobjidl_core/nf-shobjidl_core-ifileoperation-setoperationflags.md) |
| `FOF_WANTNUKEWARNING` | 「Send a warning if a file or folder is being destroyed during a delete operation rather than recycled. This flag partially overrides FOF_NOCONFIRMATION.」 | 同上 |
| `FOFX_EARLYFAILURE` | `FOF_NOERRORUI` と一緒のときだけ有効。どれかの失敗で全体を止める。無いと「無視」か「続ける」を選んだのと同じに進む | 同上 |
| `FOFX_NOSKIPJUNCTIONS` | シェルの名前空間の junction の話で、NTFS のジャンクションの説明ではない。中の接続点の扱いは、この文書では分からない | 同上 |
| `PreDeleteItem` | 引数の旗は `TRANSFER_SOURCE_FLAGS`。失敗を返すと「the delete operation and all subsequent operations pending from the call to IFileOperation are canceled」 | [PreDeleteItem](https://github.com/MicrosoftDocs/sdk-api/blob/docs/sdk-api-src/content/shobjidl_core/nf-shobjidl_core-ifileoperationprogresssink-predeleteitem.md) |
| `TSF_DELETE_RECYCLE_IF_POSSIBLE` | 「Recycle on file delete, if possible.」だけ。**ごみ箱へ入れられない物では立たない、とは書いていない** | [TRANSFER_SOURCE_FLAGS](https://github.com/MicrosoftDocs/sdk-api/blob/docs/sdk-api-src/content/shobjidl_core/ne-shobjidl_core-_transfer_source_flags.md) |
| `PostDeleteItem` の `psiNewlyCreated` | ごみ箱の中の項目。「If the item was fully deleted, this value is NULL.」 | [PostDeleteItem](https://github.com/MicrosoftDocs/sdk-api/blob/docs/sdk-api-src/content/shobjidl_core/nf-shobjidl_core-ifileoperationprogresssink-postdeleteitem.md) |
| 終わりの値 | `PerformOperations` は、止められたときも成功を返しうる。成否によらず `GetAnyOperationsAborted` を見る | [PerformOperations](https://github.com/MicrosoftDocs/sdk-api/blob/docs/sdk-api-src/content/shobjidl_core/nf-shobjidl_core-ifileoperation-performoperations.md)・[GetAnyOperationsAborted](https://github.com/MicrosoftDocs/sdk-api/blob/docs/sdk-api-src/content/shobjidl_core/nf-shobjidl_core-ifileoperation-getanyoperationsaborted.md) |

同じ守りを使う公開の実装:

- **Electron** は、`PreDeleteItem` で旗が無ければ `E_ABORT` を返す。コメントは「TSF_DELETE_RECYCLE_IF_POSSIBLE will not be set for items that cannot be recycled」と書く（[platform_util_win.cc](https://github.com/electron/electron/blob/main/shell/common/platform_util_win.cc)）。
- **send2trash** も同じ受け手の作りで、旗に `FOFX_EARLYFAILURE` と `FOFX_RECYCLEONDELETE` を使う（[modern.py](https://github.com/arsenetar/send2trash/blob/master/send2trash/win/modern.py)）。渡す前に `\\?\` を外している。

ここから言えること:

1. `brief.md` の受け手の作りは、前例と同じである。ただし「旗が立っていれば必ずごみ箱に入る」は、文書にも前例にも無い。測ること 1 は省けない。
2. **`FOF_WANTNUKEWARNING` は、前例の 2 つとも使っていない**。文書どおりなら、`FOF_NOCONFIRMATION` を付けても OS の確認の画面が出うる。画面が `PreDeleteItem` より先に出るのか、出たときに「はい」を押すと完全に消えるのかは分からない。areka の画面で同意した後にもう 1 枚出るおそれもある。設計判断 3 で扱う。
3. `SHCreateItemFromParsingName` へ渡すパスは、`real_dir` と同じく `\\?\` を外した形にする。260 字を超えるパスで働くかは未確認である。
4. 受け手を `Advise` で付けるときは、`DeleteItem` の 2 つ目の引数を空にする（[DeleteItem](https://github.com/MicrosoftDocs/sdk-api/blob/docs/sdk-api-src/content/shobjidl_core/nf-shobjidl_core-ifileoperation-deleteitem.md)）。

### 束縛

- 指示書は `crates/tool-bindings/src/areka.txt`（110 行）で、`cargo run -p tool-bindings -- areka` が `crates/areka/src/bindings.rs`（796 行）を作る。`--check` が全体テストの段で食い違いを見る（`.kiro/steering/tech.md:80-82`）。生成物は 1,000 行の番人の対象から外れる（`crates/log-capture-kit/tests/file_length_guard_test.rs` の冒頭）。
- `--implement` の前例は `areka-emo-text.txt:3-6` の 1 枚だけで、`Windows.Win32.IDWriteTextRenderer1` のように名前空間つきで書き、親のインターフェースも並べる。使う側の前例は `crates/areka-emo-text/src/viewbox_draw_glyphs.rs:759` の `#[implement(...)]` である。
- 生成器が引く `windows-default` 0.102.1 を取り寄せて名前を調べた。`IFileOperationProgressSink`・`FOFX_RECYCLEONDELETE`・`FOFX_EARLYFAILURE`・`FOF_WANTNUKEWARNING`・`TSF_DELETE_RECYCLE_IF_POSSIBLE`・`SHCreateItemFromParsingName`・`GetAnyOperationsAborted` は在る。`E_ABORT` は確かめられなかった。無ければ、`tech.md:80` の決まりどおり同じ値の定数を crate の中に持つ。
- `areka` も `areka-emo-text` も同じ `windows-core = { workspace = true }` を引くので（`crates/areka/Cargo.toml:46`・`crates/areka-emo-text/Cargo.toml:39`）、`#[implement]` のための依存の変更は要らない見込みである。
- 生成と組み立ては、ここでは試していない。タスクの最初に置くと、名前の過不足が早く分かる。

## 6. 重なる spec

`script-consent-window` のほかは設計とタスクが済み、どれもコードはまだ無い。

| spec | 触る所 | この spec への影響 |
|---|---|---|
| `shell-companion-balloon` | 2.2 のとおり | 必ず先に着地する |
| **`property-catalog-lists`** | バルーンの一覧の控え `GhostLists` を持ち、インストール・更新・写し・根の変更の後に `rescan` する | **`brief.md` と要件に無い重なり**。削除の後にも `rescan` が要る。呼ばないと、消したバルーンが `balloonlist` のプロパティに残る。後に着地した側が合わせる |
| `network-update-canon-order` | `update_busy` を残し、切り替えを断る問いを `update_refuses_switch`、譲る口を `update_yield` に分ける。`update/desk.rs` を分割し、`reload.rs` に出どころを足す | 要件 5.2 の「自動の更新の確認中も断る」は `update_busy`、「確認中は通す」は `update_yield` で書ける。どちらの答えでも口は在る（設計判断 4） |
| `file-watch-directives` | 台本がフォルダを見張る | 4 章。見張りの席へ失敗のイベントが届きうるが、削除の成否は変えない見込み |
| `audit-app-leftovers`・`timer-raise-directives`・`ondestroy-on-exit` | `ghost_switch_boot.rs` の `take_down`、`ghost_switch_entry.rs`、SHIORI を降ろす順 | 触る行が違う。`ondestroy-on-exit` は読み直しの `OnDestroy` を変えないと書くので、要件 5.3 の前提は保たれる |
| `dressup-change-events` | `reload.rs` の `start_shiori` で引き取りを止める | 断りは `start_shiori` より前なので、止めたまま残ることは無い |
| `master-folder-resolve` | 同じ関数の引数を `GhostHome` に替える。`update/desk.rs`・`install/desk.rs`・`catalog.rs` | 引数の置き換えが重なる。`designators_of` は後に着地した側の形で読む |
| `ghost-uuid` | `find_balloon_by_name` | 通すだけで効く |
| `double-boot-guard`・`install-package-type` | `install/desk.rs` を 795 → 820 行以上にする。`AlertScene` を足す | `hand_next_order` に足すのは数行。行数の余裕は 100 行を超える |
| `msix-app-identity` | `accept_switch` の前の写し、入れ先のフォルダを書かない決まり | MSIX の入れ先のバルーンは、`areka.exe` の隣と同じ扱いになる見込み。`plan_copy` が入れ先にも `Copy` を返すかを、着地した側で確かめる |
| `ghost-communicate`・`currentghost-property-others`・`tasktray-balloon`・`ghost-material-metadata` | `reload.rs`・`install/desk.rs`・`menu/`・`body_systems.rs` | 触る関数が違う。`menu/` の枠と `BodySystems` の欄は、足すだけの重なり |
| `script-consent-window` | 設計がまだ無い（brief だけ） | 要件のとおり重ならない |

`roadmap.md` に `balloon-delete` の行は無い。`shell-companion-balloon` のタスク 10.3 が、無ければ足すと決めている。

### ファイルの行数（上限 1,000 行・`file_length_guard_test.rs`）

| 変えるファイル | 今 | 見込み |
|---|---|---|
| `session/reload.rs` | 847 | 前の spec の 25 行と、`network-update-canon-order`（900 行未満に保つ約束）の後に、理由 1 つと判定で 10 行ほど。**残りが最も少ない** |
| `session/boot_config.rs` | 811 | 前の spec の後に 20 行ほど。`ChainContext` は別のファイルに置ける |
| `areka/install/desk.rs` | 795 | 5〜10 行 |
| `areka/update/desk.rs`・`update/mod.rs` | 839・267 | `mod.rs` だけに 10 行ほど。`desk.rs` は触らずに済む |
| `areka/main.rs` | 726 | 5 行ほど。`roadmap.md:469` は、`main.rs` を触る spec を互いに直列にすると決めている |
| `ghost/catalog_roots.rs` | 605 | 数行 |
| `areka/menu/{mod,captions,icons,layout}.rs` | 500・361・77・56 | 枠 1 つぶん。前の spec も枠を 1 つ足すので、枠の総数のテストは 2 回直る |
| `session/{shell_balloon_switch,ghost_switch_boot,ghost_call,ghost_switch_entry}.rs` | 483・469・411・367 | 余裕がある |
| `session/{ghost_swap/director,exit_wait,ghost_seat_extra,body_systems}.rs` | 249・200・153・110 | 余裕がある |

## 7. 要件の問題

要件は書き換えていない。要件の話し合いで扱うものを挙げる。

| # | 要件 | 問題 | 根拠 | 直し方の案 |
|---|---|---|---|---|
| 1 | 4.8・5.6 | 「戻れば、その記憶をまた使う」が成り立たない場合がある。削除そのものは記憶を書かないが、**消えた後にそのゴーストを起こすと、別のバルーンに決まり、前回のバルーンの記憶がそれに書き換わる**。その後でごみ箱から戻しても、次の起動では使われない。落ちたゴーストの戻し（5.6）でも同じで、削除が失敗してフォルダが残ったときも書き換わる | `ghost_switch_notice.rs:248` → `boot_resolve.rs:623-641` `LastUsed::record`。書かない経路は引数・`Kept`・`DefaultGhost` だけ（`boot_resolve.rs:71`） | ⑴ 「次にそのゴーストを起こすまで」と限る ⑵ 前回のバルーンが見つからない起動では記憶を書かない（起動の決まりが変わり、前の spec にも及ぶ） ⑶ 戻しのときだけ、外したせいで決まったバルーンを書かない |
| 2 | 5.8 | 待ちは「3 秒まで」ではなく、**ゴーストを降ろす時間と合わせて 3 秒**である。降ろすのに 3 秒使うと、移し終わりを待つ時間は残らない | `areka/main.rs:289-293`・`:359`、`session_end.rs:103-107`・`:176`（どちらも同じ出発点を渡す） | 「今の終了の待ちに含めて待つ」と書く。延ばすなら OPEN QUESTIONS 8 と一緒に決める |
| 3 | 5.1 | 「ゴーストの切り替え」に、交代モードで**動いている相手へ表示を替えること**が含まれるかが読み取れない。この動きはバルーンを選び直さず、入口 `accept_switch` も通らない | `ghost_switch_entry.rs:218`・`ghost_call.rs:172`・`director.rs:43` | 「相手を起こすこと」だけを断ると書き分ける。含めるなら、断る所が 2 つ増える |
| 4 | 2.4 | 使用中の比べが「同じフォルダ」だけである。消すバルーンの**下**に、席のバルーンやゴースト・置き場・`areka.exe` が在る場合を述べていない。引数で直に渡したものと、`balloon\` の下へ足した置き場で起こりうる。めったに無いが、当たれば「使用中のものを消さない」が破れる | `judge` の下書きは等しさだけを見る。上下も見る前例は `catalog_roots.rs:444` `overlaps_alias` | 「使用中のもの、または置き場・ゴースト・`areka.exe` を中に含むバルーンは消せない」を足す |
| 5 | 4.7 | 「次にメニューを出したときの一覧」だけを述べ、バルーンの一覧を返すプロパティに触れていない | `property-catalog-lists/design.md:226-236`（`rescan` の表に削除が無い） | Adjacent expectations に `property-catalog-lists` を足す |
| 6 | 5.1・5.4 | URL からの取得が「インストール」に入るかが書かれていない | `install/desk.rs:199` の `is_busy` は取得中を数えない | 「取得は続けてよい。置き場へ入れるのを待たせる」と書く |
| 7 | 3.10 | 指しているものを調べている間に席が降りた場合が、「答えの前」に入るかが読み取りにくい。`AskDesk` が見るのは尋ねた後だけである | 前の spec の設計「AskDesk」 | 「選ばれてから答えまでの間」と書く |
| 8 | 「今の areka」4 | `brief.md` と要件の表で、更新中を見る所に漏れは無い。`update_busy` の呼び手は要件の挙げた 4 か所で全部だった | `body_systems.rs:34` の呼び手 | 直しは要らない |

OPEN QUESTIONS へ足せる材料:

- **5（同じ名前のバルーンが残る）**: 起こりうる典型は、利用者ごとの置き場の写しと `areka.exe` の隣の元である。更新がバルーンを写すと（`plan_copy` の `StoreKind::Balloon`）、同じ名前が 2 か所に在る形になる。写しを消すと隣の元が現れ、それは要件 2.6 で消せない。「消しても消えない」と見えるのは、この形が中心になる。
- **6（自動の更新の確認中）**: 6 章のとおり、`network-update-canon-order` の `update_yield` を使えば「削除を通して更新の側を待たせる」も作れる。
- **8（3 秒）**: 同じドライブのごみ箱へは、フォルダ 1 つの名前の付け替えで移る見込みで、大きさによらず短いと考えられる。確かめていない。測ること 1 で掛かった時間も控えると判断できる。

## 8. 実装の案

### 案 A: 今のファイルに足す
判定を `catalog_roots.rs`、窓口を `menu/`、調べを `boot_resolve.rs` に足す。

- 良い点: 新しいファイルが少ない。
- 悪い点: `unsafe` を持つごみ箱の置き場が無い。`reload.rs` などの残りの行を使う。依存の低い crate に「席が使用中か」を持ち込むことになる。

### 案 B: 新しいまとまりを `areka` に作り、入口には口だけを足す（`brief.md` の下書き）
`areka/balloon_delete/{mod,judge,survey,recycle}.rs` を作る。`session` の入口は `BodySystems::balloon_being_deleted` を見る。

- 良い点: `unsafe` が 1 ファイルに閉じる。束縛の指示書が 1 枚で済む。入口の変更は 1 か所ずつ数行になる。ごみ箱の口を差し替えれば、GPU も OS も使わずに窓口を試せる。
- 悪い点: `AskDesk` は `session` に在り、`body_systems` の口をまたぐ。落ちたゴーストの戻しと削除の間を合わせて試すテストは、`areka` の側にしか置けない。

### 案 C: 「削除の間」の印だけを `session` に置き、ほかは案 B
印を `session` の資源（`BalloonBeingDeleted(PathBuf)`）にし、`areka` の窓口が置いて外す。入口は資源を直に読む。

- 良い点: `BodySystems` を変えない。`session` のテストが資源を 1 つ置くだけで、断りと戻しを確かめられる（要件 8.6・8.7）。本体の口の束が無い組み立てでも働く。
- 悪い点: 外し忘れると、その後の切り替えが全部断られる。窓口の終わりの道（成功・失敗・スレッドのパニック・スレッドを起こせない）の全部で外す必要がある。前例の `update_busy`・`install_busy` と形がそろわない。

案 B と案 C は、要件をどちらも満たせる。違いは印の持ち主だけで、設計判断 1 で決める。どちらでも、背景のスレッドが答えを返さずに終わった場合（`waking_channel` の切断）に削除の間を終える処理が要る。`brief.md` の段の図には、この道が無い。

### 規模と危険

- **規模: L**（1〜2 週間）。新しい OS の口、7 か所の断り、判定と調べ、測定がそろって要る。
- **危険: 高**。戻せない削除は取り返しがつかず、守りの効き目が Windows の測定に掛かっている。測定の前は枠を登記しない決まり（要件 6.1）が、この危険を利用者から離す。

### タスクの見立て: 10〜11

| まとまり | 数 | 並べられるか |
|---|---|---|
| 束縛と受け手とごみ箱 | 1〜2 | 最初 |
| 測定（Windows の 3 点・SSP の 1 点） | 1 | ごみ箱の後 |
| 場所の判定 | 1 | 並べられる |
| 指しているものの調べ | 1 | 並べられる |
| 鎖の引数のまとめ直しと、候補から外すこと | 1 | 並べられる |
| 入口の断り（切り替え・読み直し・呼び出し・リセット） | 1 | 印の後 |
| インストールと更新 | 1 | 印の後 |
| 窓口（調べる → 尋ねる → 確かめ直す → 移す・終了の待ち） | 1 | 判定・調べ・ごみ箱の後 |
| メニューの枠と登記 | 1 | 測定の後 |
| 文書 | 1 | 最後 |

`brief.md` の見立て（9〜10）より 1 つ多い。鎖の引数と入口の断りを分けたためである。

## 9. 設計で決めること

> 今の形: 「削除の間」の印 `BarredBalloon` は `areka-interface` の `marks.rs` に置く。`BodySystems` は無い。中身は `design.md` が正本。

1. **「削除の間」の印の持ち主**: `BodySystems` の口か、`session` の資源か（8 章の案 B・C）。
2. **印を必ず外す仕組み**: 背景のスレッドのパニック・スレッドを起こせない・線の切断で、断りを解く形。前例は `switch_copy.rs:76` の `lost` と、`seat_reaper.rs` の `catch_unwind`。
3. **`FOF_WANTNUKEWARNING` を付けるか**: 付ける／付けずに受け手だけに頼る／測定で両方を試して決める。`FOFX_ADDUNDORECORD` を付けるかも合わせて決める（前例は付ける。エクスプローラーの「元に戻す」に載るだけで、ごみ箱からは戻せる見込み）。
4. **自動の更新の確認中**: `update_busy` で断るか、`update_yield` で更新の側を取りやめさせるか（OPEN QUESTIONS 6）。
5. **交代モードの表示の切り替え**: 動いている席どうしの交代を通すか。通すなら、断りは `accept_switch` と `start_call` に置くだけで足りる。
6. **断りの置き場所と戻り値**: `accept_switch`・`request_skin_switch_with`・`start_call` は今の `Busy` を返すか、新しい腕を足すか。インストールの上書きは `Busy` を「後で頼み直す」と読む（`install/overwrite.rs:129`）。インストール中は削除が始まらないので今は害が無いが、腕を足せば読み違いの余地が無くなる。更新の断りは `SubmitVerdict` に腕を足すか、URL の取得を待たせるかも決める。
7. **警告と、指定の無い確認の見た目**: 前の spec の `Question` には種類の欄が無く、どちらも警告のアイコンになる。題と本文だけで分けるか、欄を足すか。
8. **`judge` に渡す使用中の一覧**: 等しさだけを見るか、上下も見るか（7 章の 4）。`overlaps_alias` を備えに使うか。
9. **候補から外す所**: `balloons_for` の直後か、`balloons_for` の引数か。最後の手段の `Kept` は使用中なので外れない。`DefaultGhost` の鎖にも同じ値を通す。戻しで決まったバルーンを記憶へ書くか（7 章の 1）も合わせて決める。
10. **`claim` が見る印**: 全部の席の 4 つの印を集める関数を新しく作るか、`director.rs:143` の `operation` を公開して使うか。呼ばれて起動の途中の席（`is_call_booting`）と、止まりかけの席を忙しいと数えるか。
11. **調べ終わりから尋ねるまでの間**: 席とゴーストの確かめを、尋ねる前にも行うか。調べている間の 2 回目の選択を、灰色にするか断って知らせるか（要件 5.7 は削除だけを 1 つに限る）。
12. **メニューを出すときの判定の費用**: バルーン・置き場・席の数だけ `canonicalize` を UI のスレッドで呼ぶ。根と席の実体は 1 回だけ引いて使い回すか。ネットワークの置き場で遅いときの扱い。
13. **終了の待ちの登記**: `enter_write` を `claim` の中（UI のスレッド）で呼ぶか、背景のスレッドで `still_same` の後に呼ぶか。後者は、待ちに登記される前に終了が始まった場合に始めずに済む。
14. **測定までの運び**: 枠を登記しない間、どこからごみ箱を呼んで測るか。例（`examples`）・無視したテスト（`#[ignore]`）・開発用の口のどれか。測定の後の確かめ（6.2・6.3）を分けたタスクにするか。
15. **`property-catalog-lists` との順**: 先に着地していれば、削除の後の `rescan` を窓口に入れる。後なら、あちらの表へ 1 行を申し送る。

## 10. 持ち越す調べ（Research Needed）

どれも Windows か SSP が要る。

- 測ること 1〜4（要件の表）。1 には、`PreDeleteItem` に届く旗の値、呼ばれる回数（フォルダ 1 つか、中のファイルごとか）、`FOF_WANTNUKEWARNING` の画面が出る順、掛かった時間を足す。
- 測ること 2 に、資産づくりのスレッドが画像を読んでいる最中と、共有の指定を全部付けた取っ手が中に在る場合を足す。
- 260 字を超えるパスと、名前の終わりが点や空白のフォルダ。シェルのパスの読みで別の場所に化けないか。
- `FOF_NOERRORUI` を付けたとき、管理者の権限が要る場所のフォルダが黙って失敗するか、権限を尋ねる画面が出るか。
- OS のセッションの終了の間に、`IFileOperation` が途中で止められたときの残り方。
- `E_ABORT` が生成器のメタデータに在るか。`IFileOperationProgressSink` の `--implement` が警告 0 で通るか。
- `learn.microsoft.com` の今の版が、上の GitHub の版と同じか。

## 11. 設計で決めたこと（2026-12-23）

設計の段で、`main` を取り込んだ `f5fc1ae` のコードと、先に着地する 2 つの spec の `design.md` を読み直した。ビルド・テスト・測定はしていない。

### 11.1 調べ方と使ったスキル
- 種類は「今の仕組みへの拡張」で、つなぐ所を読む調べ方にした。OS の API の調べは 5 章で済んでいるので、やり直していない。
- 使ったスキル: `kiro-spec-design`（手順・境界・まとめ・確認の関門）、`japanese-writing`（文の書き方）。

### 11.2 新しく分かったこと

| 調べたこと | 分かったこと | 設計への影響 |
|---|---|---|
| 戻しで起きたゴーストの記憶 | 前回のバルーンは、起動が返った直後（`boot_seam::on_boot_ok`。`GhostRoute::Default` は書く側）と、定常に入ったとき（`record_steady_memory`）の 2 回書かれる。その後の `\![reload,shiori]` も `on_boot_ok` を通る。3 つとも `LastUsed::record` の `route.writes_memory()` で決まる | 書く時に「削除の間か」を見る形では、削除が先に終わると書いてしまう。決めた時の経路 `BalloonRoute::DuringDelete` を席の決めに載せて運ぶ |
| `AskDesk` の答えの捨て方 | 席が降りたときなどは `then` を呼ばずに捨てる | 窓口に「尋ねている」段を置くと戻らなくなる。段は 3 つにし、尋ねていることは `is_asking` で見る |
| `WorkGate` を下ろす順 | `end` は門の欄を無条件に消す | 答えを送る前に門を下ろす。逆だと、次の削除の印を消しうる |
| `plan_copy` | 綴りで比べ、並びで利用者ごとの置き場が下に在ると「写さない」と答える | 要件 2.6 には使わない。根の実体が `areka.exe` のフォルダと同じかで見る（2.1 の表の見立てを替えた） |
| `SwitchVerdict` を全部並べる `match` | `areka/install/overwrite.rs` の 1 か所だけ | 新しい腕を足しても直しは小さい |
| `areka` の形 | 実行ファイルだけの crate | `examples` からは非公開の口を呼べない。測定は `#[ignore]` のテスト |
| `find_balloon`・`find_balloon_by_name`（`boot_resolve.rs`）・`scan_balloons` | 前の 2 つは非公開、後の 1 つは crate の中だけ | 公開にする |
| `E_ABORT` | `windows-default` 0.102.1 の文字の表では、ほかの名前の末尾に重なっていて、在るかを決められない | 無ければ同じ値の定数を持つ |

### 11.3 9 章の 15 件の答え

> 今の形: 「削除の間」の印 `BarredBalloon` は `areka-interface` の `marks.rs` に置く。`BodySystems` は無い。中身は `design.md` が正本。

理由と採らなかった案は `design.md` の「設計の判断」の同じ番号に書いた。

| # | 選んだもの |
|---|---|
| 1 | `BodySystems::balloon_being_deleted`。印は持たず、窓口の段から計算する |
| 2 | 受信端が「まだ」以外なら必ず `Idle` へ戻す。背景は `catch_unwind` で包む。起こせたときだけ `Deleting` にする |
| 3 | `FOF_WANTNUKEWARNING`・`FOFX_ADDUNDORECORD` は付けない。前者は測定で両方試す |
| 4 | `update_yield` を、ほかの断りの後に呼ぶ。口が無ければ `update_busy` で断る |
| 5 | 動いている席どうしの入れ替えは通す |
| 6 | 4 つの答えの型に `BalloonDeleting` を足す |
| 7 | `Question` に欄を足さない。題と本文で分ける |
| 8 | 使用中のバルーンとは上下も見る。ゴースト・置き場・`areka.exe` は中に含むときだけ断る。`overlaps_alias` をエイリアスの判定に使う |
| 9 | `resolve_balloon_for_ghost` の中で `listed` から外す |
| 10 | `director.rs` の `operation` を `ghost_swap::seat_operation` として開き、全部の席に当てる |
| 11 | 尋ねる前にも席とゴーストを確かめる。2 回目の選択は断って知らせる |
| 12 | 実体は 1 回の判定で 1 度だけ引く。UI のスレッドで行い、時間を記録する |
| 13 | `claim` の中で `enter_write`。下ろすのは背景が持つ札の `Drop` |
| 14 | `#[ignore]` のテスト |
| 15 | 先に在れば削除のスレッドで `rescan`。後なら相手の文書へ文を渡す |

### 11.4 まとめと取捨
- **まとめたもの**: 判定・調べ・候補から外す所・印の 4 か所が「実体のパスで比べる」を使うので、型 `RealPath` 1 つにした。3 回目の確かめ直しは、専用の関数を作らず、同じ `judge` をもう 1 度通す（`brief.md` の `still_same` は作らない）。
- **使うもの**: `IFileOperation`・`AskDesk`・`WorkGate`・`waking_channel`・`restriction`。
- **作らなかったもの**: `Question` の種類の欄、印の資源、`balloons_for` の引数、メニューの背景での判定、ドライブごとの確かめ（測定で要ると分かったときだけ足す）。

### 11.5 残った危うさ
- 10 章の持ち越しは、どれもそのまま残る。測定 1 で、どのドライブでも `PreDeleteItem` が頼れないと分かれば、ごみ箱の口から選び直す。ほかの測定の結果では、部品の分け方は変わらない。
- 先に着地する 2 つの spec のコードがまだ無い。着手するときに、着地した形と設計を突き合わせる。
- 確かめ直しから OS が動くまでの一瞬の隙間は残る。その間に替わったものも、ごみ箱へ入る項目だけを通すので戻せる見込みだが、確かめていない。
