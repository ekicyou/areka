# ギャップ分析: hdr-active-color-mode

- 日付: 2026-12-09
- 対象: `.kiro/specs/hdr-active-color-mode/requirements.md`（生成済み・未承認）と、作業木（`main` b0c2b6df の上の要件の初期化のコミット e5d1ecdb）のコード
- やり方: コードの読み（Grep・Read）、`target\` の下の一時の作業場での束縛の作り直しと、この機械（Windows 11 build 26300）での表示の構成の API の測り、Microsoft Learn と第三者の実装の調べ

## 1. 要約

- 「HDR か」を決めるのは `crates/wintf/src/com/display_config.rs` の `read` の 1 か所だけ（`advanced_color_enabled(bits)`＝第 1 版のビット 1）。白の倍率の式（`color.rs` の `white_scale`）と呼び手（`surface_tone.rs` の `update_output_white`）は「HDR か」と SDR の白の明るさをそのまま使うので、直しはこの関数の中に閉じる＝既存の部品を広げる形（案 A）が素直に合う。
- 第 2 版の定義は束縛の元の型の情報に在る。`windows-bindgen` 0.103.1（`windows-default` 0.102.1）で指示書に 3 つの名を足して作り直すと、型の番号 15・色の出し方の 3 値（SDR=0・WCG=1・HDR=2）・36 バイトの構造体（末尾に `activeColorMode`）が出る（§3.1）。足さない指示書で作り直した物は作業木の束縛とバイトで同じだった。
- この機械の測りで、第 2 版は両方の画面で成功（返り値 0）した。HDR を入れた内蔵の画面は色の出し方 HDR（2）、外の画面は SDR（0）。知らない型の番号を渡すと返り値 87（`ERROR_INVALID_PARAMETER`）だった（§3.3）。
- 穴として大きいのは「第 2 版の無い OS の ACM」。ACM は Windows 11 22H2（22621）から在り、第 2 版は 24H2（26100）から。22H2・23H2 で ACM を入れた SDR の画面は、要件 2.5 のまま（ビット 1 だけ）だと今と同じく「HDR」と読まれ、直らない（§4・議題 2）。
- 倒したときの記録の段（要件 2.3 の debug）は、`.kiro/steering/logging.md` の表の「フォールバック発生＝`warn!`」と食い違う（§3.5・議題 4）。

## 2. 今の姿（コードの読み）

### 2.1 関わるファイル

| ファイル | 役目 | この仕様での扱い |
| --- | --- | --- |
| `crates/wintf/src/com/display_config.rs`（167 行） | `read(monitor) -> Result<MonitorOutput>`。GDI の装置名で有効な経路を探し、第 1 版の Advanced Color の情報と SDR の白の明るさを読む | 直す（判定の場所） |
| `crates/wintf/src/com/display_config_tests.rs`（41 行） | 純な試験 3 本（`sdr_white_level_1000_is_80_nits`・`advanced_color_enabled_is_bit_1`・`device_names_compare_up_to_nul`）と実機の試験 2 本（`primary_monitor_reads_positive_white`・`invalid_monitor_is_err`） | 足す（判定の分かれ道） |
| `crates/tool-bindings/src/wintf.display_config.txt` | 表示の構成の束縛の指示書（`--dead-code` つき・名 15 行） | 名を足す |
| `crates/wintf/src/bindings_display_config.rs`（347 行） | 生成物。第 1 版の構造体のビット欄は `DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO_0_0` の `_bitfield: u32` と読み書きの関数（`advancedColorSupported()` ほか）で出る | 作り直す |
| `crates/wintf/src/lib.rs` 20〜23 行 | `mod bindings_display_config;` に理由つきの `dead_code` の allow | 変えない |
| `crates/wintf/src/ecs/graphics/color.rs` 97 行 | `white_scale(hdr, sdr_white_nits)`＝HDR なら ÷80、でなければ 1.0 | 変えない |
| `crates/wintf/src/ecs/graphics/systems/surface_tone.rs` | `read_window_output`→`display_config::read`。失敗なら `warn!`（`output white level unreadable`）で 1.0。読むたびに `debug!`（`output white re-read`・`hdr`・`sdr_white_nits`・`white_scale`・`changed`）、変わったら `info!` | 変えない（記録の行は実機の手順の「見る所」になる） |
| `crates/wintf/src/ecs/graphics/color_effects.rs` `present_image` | `U8` はガンマを外してから、`F16` はそのまま、どちらも `CLSID_D2D1WhiteLevelAdjustment` で `80×white_scale → 80` を掛ける | 変えない |
| `crates/wintf/src/com/display_info.rs` | WinRT の `IDisplayInformation5` で Advanced Color の変わりの知らせを購読（22621 より古い OS では作らず、その旨を `Once` で `info!` 1 回） | 変えない（倒すときの記録の前例・§3.5） |

### 2.2 今の流れ

1. 窓ができたとき・読み直しの印が立ったとき、`update_output_white` が `display_config::read` を呼ぶ。
2. `read` は有効な経路ごとに `GET_SOURCE_NAME` で装置名を比べ、合った経路の対象（`targetInfo`）で `GET_ADVANCED_COLOR_INFO`（型 9）と `GET_SDR_WHITE_LEVEL`（型 11）を問う。どちらかが失敗すれば `?` で失敗を返す。
3. `hdr = bits & 0b10 != 0`（第 1 版のビット 1）。`sdr_white_nits = level / 1000 × 80`。

### 2.3 試験の置き方の決まり

- 試験は兄弟のファイル（`#[cfg(test)] #[path = "display_config_tests.rs"] mod tests;`）。今の純な試験は非公開の関数を直に呼ぶ形。
- 記録を数える試験は `log-capture-kit` を通す（`wintf` の dev-dependency に在る・`surface_tone_tests.rs` が `capture`・`expect_one`・`expect_field` を使う前例）。

## 3. 調べで分かったこと（下書きの未決 a〜d）

### 3.1 束縛の元の型の情報と作り直した生成物（a）

- 束縛の生成器は `windows-bindgen` 0.103.1（`Cargo.lock`）で、元の型の情報はその依存の `windows-default` 0.102.1 の `Windows.Win32.winmd`（`tech.md` の「`windows-default` 0.102」と合う。brief の「0.101.0」は 12-09 の依存の更新（#582）より前の版）。0.101.0 と 0.102.1 の両方の winmd に `DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO_2`・`DISPLAYCONFIG_DEVICE_INFO_GET_ADVANCED_COLOR_INFO_2`・`DISPLAYCONFIG_ADVANCED_COLOR_MODE`（`_SDR`・`_WCG`・`_HDR`）・`activeColorMode`・`highDynamicRangeUserEnabled` の名が在る。
- `target\hdr-gap-scratch\`（一時・調べの後に消した）で同じ版の `windows_bindgen::bindgen(["--etc", …])` を回した。
  - 指示書をそのまま（出力先だけ替えて）回した物は、作業木の `bindings_display_config.rs` とバイトで同じ（作り直しの道具が同じ物を出すことの確かめ）。
  - 次の 3 行を `--filter` に足し、列挙の括弧にも `DISPLAYCONFIG_DEVICE_INFO_GET_ADVANCED_COLOR_INFO_2` を足して回した差分は次のとおり（ほかの行は動かない）。

```text
+ pub type DISPLAYCONFIG_ADVANCED_COLOR_MODE = i32;
+ pub const DISPLAYCONFIG_ADVANCED_COLOR_MODE_HDR: DISPLAYCONFIG_ADVANCED_COLOR_MODE = 2;
+ pub const DISPLAYCONFIG_ADVANCED_COLOR_MODE_SDR: DISPLAYCONFIG_ADVANCED_COLOR_MODE = 0;
+ pub const DISPLAYCONFIG_ADVANCED_COLOR_MODE_WCG: DISPLAYCONFIG_ADVANCED_COLOR_MODE = 1;
+ pub const DISPLAYCONFIG_DEVICE_INFO_GET_ADVANCED_COLOR_INFO_2: DISPLAYCONFIG_DEVICE_INFO_TYPE = 15;
+ pub struct DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO_2 {
+     pub header: DISPLAYCONFIG_DEVICE_INFO_HEADER,
+     pub Anonymous: DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO_2_0,   // union { Anonymous: ..._2_0_0, value: UINT32 }
+     pub colorEncoding: DISPLAYCONFIG_COLOR_ENCODING,
+     pub bitsPerColorChannel: UINT32,
+     pub activeColorMode: DISPLAYCONFIG_ADVANCED_COLOR_MODE,
+ }
+ （..._2_0_0 は `_bitfield: u32` と読み書きの関数 16 個）
```

- 第 2 版のビット欄（`_2_0_0` の関数が示す並び）: ビット 0 `advancedColorSupported`・1 `advancedColorActive`・2 `reserved1`・3 `advancedColorLimitedByPolicy`・4 `highDynamicRangeSupported`・5 `highDynamicRangeUserEnabled`・6 `wideColorSupported`・7 `wideColorUserEnabled`・8〜31 `reserved`。
- 第 1 版のビット欄（今の生成物）: ビット 0 `advancedColorSupported`・1 `advancedColorEnabled`・2 `wideColorEnforced`・3 `advancedColorForceDisabled`・4〜31 `reserved`。今のコードは関数を使わず、共用体の `value`（u32）を読んで自前の `advanced_color_enabled` でビット 1 を取っている。
- 大きさ: 第 1 版 32 バイト・第 2 版 36 バイト（測りの道具で `size_of` を出して確かめた）。
- 生成物が増えるのは読み書きの関数 16 個と共用体・構造体・定数だけで、`dead_code` は `lib.rs` の理由つきの allow に入る。`mod` の宣言・`Cargo.toml`・`Cargo.lock` は動かない（要件 4.3 を満たせる）。

### 3.2 Microsoft の文書（b）

- `DisplayConfigGetDeviceInfo` の返り値は `ERROR_SUCCESS`・`ERROR_INVALID_PARAMETER`（引数と旗の組が無効）・`ERROR_NOT_SUPPORTED`（WDDM の装置が無い）・`ERROR_ACCESS_DENIED`（コンソールの会話に触れない・遠隔の会話）・`ERROR_INSUFFICIENT_BUFFER`（包みが小さい）・`ERROR_GEN_FAILURE` の 6 つ。知らない型の番号に何を返すかは書いていない。
  - https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-displayconfiggetdeviceinfo
- `DISPLAYCONFIG_DEVICE_INFO_TYPE` の頁は `GET_ADVANCED_COLOR_INFO_2`・`SET_HDR_STATE`・`SET_WCG_STATE` を列挙に載せるが、値も説明も書いていない（値は列挙の並びから 15・16・17）。`GET_ADVANCED_COLOR_INFO`（9）にも説明が無い。
  - https://learn.microsoft.com/en-us/windows/win32/api/wingdi/ne-wingdi-displayconfig_device_info_type
- 構造体の頁（`ns-wingdi-displayconfig_get_advanced_color_info`・`…_info_2`・`ne-wingdi-displayconfig_advanced_color_mode`）は 2026-12-09 に開くと 404 だった＝各ビットの意味（`wideColorEnforced`・`advancedColorForceDisabled`・`advancedColorLimitedByPolicy` ほか）は Microsoft Learn から引けなかった。**Research Needed**: Windows SDK の `wingdi.h`（26100 以降）の注記で確かめる。
- 「HDR か」で白の倍率を分けることの根拠は DirectX の Advanced Color の文書にある。SDR の Advanced Color の画面（ACM）は表示基準で 1.0 が画面の基準の白、HDR の画面は場面基準で 1.0 が 80 nit。「Reference white applies only to HDR displays」（同頁の注記）。つまり ACM の SDR で白に SDR の白の明るさ ÷ 80 を掛けるのは誤りで、この仕様の直しの向きと合う。同じ頁は WinRT の `AdvancedColorInfo.CurrentAdvancedColorKind`（SDR・WCG・HDR）を「いちばん大事に見る値」とし、DXGI の `DXGI_OUTPUT_DESC1.ColorSpace` は ACM の SDR をふつうの SDR と分けられない（HDR だけを見分ける）とする。ACM の SDR は Windows 11 22H2（22621）から。
  - https://learn.microsoft.com/en-us/windows/win32/direct3darticles/high-dynamic-range
  - https://learn.microsoft.com/en-us/uwp/api/windows.graphics.display.advancedcolorinfo.currentadvancedcolorkind
- 第 2 版が入った版: Microsoft の文書では確かめられなかった。第三者の実装（HDRTray）は build 26100（24H2）以上かを先に見てから第 2 版を呼び、成功でなければ第 1 版へ倒す。第 2 版の `activeColorMode == HDR` だけを HDR とする。Kodi の議論も「24H2 で第 2 版」「24H2 から ACM と HDR が同時に入りうる・22H2／23H2 では両立しない」と述べる。
  - https://github.com/res2k/HDRTray/pull/15/files
  - https://github.com/xbmc/xbmc/pull/26140
- 第 1 版のビットの読み分け（第三者の観測・Kodi の PR の説明）: HDR の画面＝`advancedColorSupported=1`・`wideColorEnforced=0`。Advanced Color の SDR の画面（22H2 以降）＝`wideColorEnforced=1`。`advancedColorEnabled=1` は HDR の画面なら HDR が入り、SDR の画面なら ACM が入りを意味する。

### 3.3 この機械での測り（build 26300・2026-12-09）

`target\hdr-gap-scratch\` の一時の道具で、有効な経路の全部に第 1 版・第 2 版を問うた（測りの後に消した）。

| 画面 | 第 1 版 返り値・ビット | 第 2 版 返り値・ビット | 第 2 版 色の出し方 | 備考 |
| --- | --- | --- | --- | --- |
| 内蔵の OLED（HDR 入り・10 bpc） | 0・`0b0011`（対応・入り） | 0・`0b0111_0011`（対応・入り・HDR 対応・HDR 利用者が入れた・広色域対応） | 2（HDR） | 今の読みでも第 2 版でも「HDR」 |
| 外の 17MT70（8 bpc） | 0・`0b0101`（対応・**`wideColorEnforced`=1**・入りは 0） | 0・`0b0100_0101`（対応・`reserved1`=1・広色域対応） | 0（SDR） | 今の読みでも第 2 版でも「HDR でない」 |

- 第 2 版の型の番号に第 1 版の大きさ（32）を渡すと 87、知らない型の番号（99）を渡すと 87（`ERROR_INVALID_PARAMETER`）。24H2 より前の OS が型 15 を知らないときも 87 を返す見込みが高いが、古い OS が手元に無く**確かめていない**（Research Needed・議題 1）。
- 外の画面は ACM の無い SDR だが、第 1 版の `wideColorEnforced` は 1 だった（Kodi の読み分けの「Advanced Color の SDR の画面」側と同じ形）。
- この機械では ACM の入った SDR の画面の組（第 1 版 入り＝1・第 2 版 WCG）は作れない。

### 3.4 白の倍率は `u8` と `f16` の両方に掛かるか（c）

- 掛かる。`color_effects.rs` の `present_image` は合成の色空間で枝を分けるのは「ガンマを外すか」だけで、白の倍率（`CLSID_D2D1WhiteLevelAdjustment` の入力の白＝80×`white_scale`）は両方の枝の後で同じに掛かる。倍率は窓（`OutputMonitor`）から描画面へ `resolve_surface_tone` が届け、合成の色空間とは別に引く。
- したがって要件の Introduction・要件 3.5 の「合成の色空間で分けない」は今のコードどおりで、brief の Problem が `f16` だけを挙げるのは狭い（下書きの OPEN QUESTION 5 は事実で閉じられる）。
- 試験の今の姿（`display_config_tests.rs`）: §2.1 の 5 本。純な試験は非公開の関数を直に呼び、実機の試験は主画面の `read` が正の有限の白を返すこと・無効な画面が失敗になることだけを見る（「HDR か」の値は見ない）。

### 3.5 記録の段の決まり（d）

- `.kiro/steering/logging.md` の段の表: `warn!`＝「回復可能なエラー、警告、非推奨の使用」の例に「フォールバック発生」、`info!`＝「ライフサイクルイベント」の例に「ディスプレイ構成変更」、`debug!`＝「開発者向け詳細情報」、`trace!`＝「高頻度イベント」。
- 要件 2.3（倒したら `debug!`）は表の字面（フォールバック＝`warn!`）と合わない。一方で古い OS では倒すのがふつうの道で、読み直しのたび・窓ごとに `warn!` を出すと利用者の記録を埋める。
- 前例: `com/display_info.rs` は「22621 より古い OS では購読を作らない」という OS の版による倒しを、`std::sync::Once` で `info!` 1 回だけ残す。同じ形を取れば表の「回復可能な警告」と「頻度」の両方を満たせる。
- 構造化の欄と `[関数名]` の前置きの決まり（`[display_config]` のような前置き・`error = ?e`／返り値の番号は数の欄）に従う。

## 4. 要件ごとの対応表

| 要件 | 使える物 | 穴 | 種別 |
| --- | --- | --- | --- |
| 1.1〜1.3 色の出し方で「HDR か」 | `read` の経路探し・`header` の組み立て・`check` | 第 2 版の構造体と型の番号（束縛に無い）・色の出し方からの判定 | Missing（束縛の作り直しで埋まる） |
| 1.4 未知の値は「HDR でない」 | — | 判定の関数に書くだけ | Missing |
| 1.5 第 2 版があれば第 1 版のビットを使わない | — | 呼ぶ順（第 2 版を先に・成功なら第 1 版を呼ばない形が自然） | Missing |
| 2.1 断られたら第 1 版のビット 1 | 今の `advanced_color_enabled` | 倒す条件（どの返り値で倒すか） | Unknown（議題 1） |
| 2.2 倒した先も失敗なら今の失敗 | 今の `check(...)?` | — | 在る |
| 2.3 倒した記録（debug） | `tracing`・`log-capture-kit` | 段と頻度が steering と食い違う | Constraint（議題 4） |
| 2.4 SDR の白の読み方は変えない | 今の `GET_SDR_WHITE_LEVEL` | — | 在る |
| 2.5 第 1 版はビット 1 だけ | 今の関数 | 22H2／23H2 の ACM の SDR が直らない | Constraint（議題 2） |
| 3.1〜3.3 返す形・換算・見つからない | 今の `MonitorOutput`・`sdr_white_nits`・`ERROR_NOT_FOUND` | — | 在る |
| 3.4 入り切りで読み直す | 今の知らせ（WinRT の購読・窓のメッセージ） | — | 在る |
| 3.5 合成の色空間で分けない | `present_image` の作り（§3.4） | — | 在る |
| 4.1〜4.3 束縛の作り直しから使う | `tool-bindings`（`-- wintf.display_config`・`--check`） | 指示書に 3 名（§3.1） | Missing（作り直すだけ） |
| 5.1・5.2 分かれ道の決定論の試験 | 兄弟の試験の形 | OS を呼ばない判定の関数（形は議題 5） | Missing |
| 5.3・5.4 今の実機の試験が通る | 今の 2 本 | — | 在る |
| 6.1〜6.3 実機の手順 | `surface_tone.rs` の `output white re-read` の `debug!` | 置き場（spec の文書）・この機械の OLED は SDR の白が 80 nit なので HDR を入れても倍率は 1.0（§5） | Constraint |

## 5. 実機の確かめの制約

- `compose-f16-precision` の research.md §12.9・§12.10・§13: この機械の内蔵の OLED は HDR を入れても SDR の白が 80 nit で、白の倍率は 1.0 から動かなかった。要件 6.2（HDR 入りで倍率＝SDR の白 ÷ 80）をこの機械で回しても、倍率 ≠ 1 の道は見えない（「HDR か」の読みは見える）。SDR の白の明るさを変えられる HDR の画面か、設定の「SDR の内容の明るさ」が効く画面が要る。
- ACM の入った SDR の画面は手元に無い（要件 6.3 の前提のまま）。

## 6. 実装の案

### 案 A: `display_config.rs` の中で第 2 版を先に読み、断られたら第 1 版へ倒す（既存を広げる）

- 中身: 指示書に 3 名を足して作り直す。`read` の中で、合った経路の対象に第 2 版（型 15・36 バイト）を問い、成功なら `activeColorMode == DISPLAYCONFIG_ADVANCED_COLOR_MODE_HDR` で決め、失敗なら今の第 1 版を問うてビット 1 で決める。決め方は OS を呼ばない小さな関数（例: 第 2 版の結果と、第 1 版を読む閉包を受ける）に切り出し、兄弟の試験で分かれ道を固定する。
- 触るファイル: brief の 4 つだけ（`surface_tone.rs`・`color.rs` に触れない）。
- 良い所: 呼び手・返す形・失敗の仕方が今のまま。24H2 以降は第 1 版を呼ばない（API の呼び出しは増えない）。分量は S。
- 弱い所: 22H2／23H2 の ACM の SDR は、第 1 版の読みを今のままにする限り直らない（議題 2）。
- 規模 S・危うさ 低。

### 案 B: WinRT の `AdvancedColorInfo.CurrentAdvancedColorKind` で読む（新しい読みの道）

- 中身: `IDisplayInformationStaticsInterop::GetForMonitor`（`GetForWindow` と同じく 22621 から）で `DisplayInformation` を取り、`GetAdvancedColorInfo`→`CurrentAdvancedColorKind` で SDR・WCG・HDR を読む。Microsoft の文書が「いちばん大事に見る値」とする読み。22H2／23H2 の ACM も WCG と読める見込み。
- 触るファイル: `display_info.rs` か新しいファイル・`wintf.txt` の束縛（`IDisplayInformation5` の `GetAdvancedColorInfo` は今は `usize` の席だけ）。ファイルの境界の約束（brief の 4 つ）を越える。
- 弱い所: 呼ぶスレッドに `DispatcherQueue` が要る（`display_info.rs` の `ensure_dispatcher_queue`）。22621 より古い OS では使えず、結局第 1 版への倒しが要る。WinRT の物を毎回作る重さ。SDR の白の明るさは今の DisplayConfig のまま読むなら道が 2 本になる。
- 規模 M・危うさ 中。

### 案 C: 案 A ＋ 第 1 版への倒しの読みを強める（混ぜ方）

- 中身: 案 A に加え、倒した先の第 1 版で「`advancedColorEnabled` が立ち、かつ `wideColorEnforced` が立っていない」ときだけ HDR とする（Kodi の読み分け）。22H2／23H2 で ACM を入れた SDR の画面（`wideColorEnforced`=1 の見込み）を「HDR でない」と読める。
- 良い所: 触るファイルは案 A と同じ 4 つ。22H2／23H2 の ACM も直る見込み。
- 弱い所: ビットの意味が Microsoft の文書で引けず、第三者の観測だけが根拠（この機械の外の画面が `wideColorEnforced`=1 なのは読み分けと合う）。Windows 10 で `wideColorEnforced` がどう出るかは未確認。要件 2.5 と要件の Objective「古い OS では今と同じ見え方」を書き換えることになる。
- 規模 S・危うさ 中（根拠が非公式）。

## 7. 規模と危うさ

- 規模: S（1〜3 日）——判定の場所は 1 関数、束縛は作り直すだけ、試験は兄弟のファイルに足すだけ。
- 危うさ: 低（案 A）〜中（案 B・C）——案 A は既存の形の延長。古い OS の返り値と 22H2／23H2 の ACM の振る舞いを手元で確かめられないことが残る。

## 8. 設計へ渡す議題（要件討議の材料）

1. **倒す条件**: 第 2 版がどんな返り値で失敗しても第 1 版へ倒すか、87（`ERROR_INVALID_PARAMETER`）だけで倒すか。文書は知らない型の返り値を書いていない。この機械では知らない型は 87。`ERROR_ACCESS_DENIED`・`ERROR_NOT_SUPPORTED` は第 1 版でも同じく失敗する見込みで、どれでも倒せば「倒した先も失敗なら今の失敗」（要件 2.2）に収まる。OS の build 番号で先に分ける形（HDRTray の形・`display_info.rs` の `os_build`）も取りうる。
2. **第 2 版の無い OS の ACM（要件 2.5）**: ACM は 22H2 から、第 2 版は 24H2 から。22H2／23H2 で ACM を入れた SDR の画面は、ビット 1 だけの倒しでは「HDR」のまま＝この仕様の困りごとがその OS で残る。選べる形: (a) 今の要件どおりビット 1 だけ（古い OS は今のまま・直らないことを明記）、(b) 案 C の `wideColorEnforced` を足す読み分け、(c) 案 B の WinRT の読みを倒しに使う。答えでコードが変わる。
3. **未知の色の出し方（要件 1.4）**: 第 2 版が成功して 0・1・2 のどれでもない値を返したとき、「HDR でない」にする（今の要件）か、第 1 版へ倒すか。今の winmd の値は 3 つだけ。
4. **倒したときの記録の段と頻度（要件 2.3）**: `logging.md` は「フォールバック発生＝`warn!`」。古い OS では読み直しのたびに倒すので、毎回の `debug!`（今の要件）・`Once` で `info!` 1 回（`display_info.rs` の前例）・`warn!` のどれにするか。第 2 版の返り値の番号を欄に残すことは共通。
5. **判定の関数の形と試験**: 要件 5.1 の「OS を呼ばない」をどう作るか。たとえば「第 2 版の結果（色の出し方か返り値の番号）」と「第 1 版を読む閉包」を受ける純な関数にし、第 1 版を呼んだかどうかも試験で見る（要件 1.5 の「第 2 版があれば第 1 版を使わない」を固定できる）。倒しの記録を試験で数えるなら `log-capture-kit` を使う。
6. **読みの記録に色の出し方を載せるか**: 実機の手順（要件 6.1）の「見る所」は今の `output white re-read` の `hdr` の欄で足りる。色の出し方（SDR・WCG・HDR）と、第 2 版で読んだか倒したかを `display_config.rs` の側の `debug!`／`trace!` に載せると、ACM の画面での確かめが一目で分かる（`surface_tone.rs` には触れない）。
7. **指示書の書き方**: 第 2 版の型の番号を、今の書き方にそろえて単独の行と列挙の括弧の両方に書く（§3.1 で確かめた形）。`DISPLAYCONFIG_ADVANCED_COLOR_MODE` は型の名だけで 3 値が出る。作り直しの後は `cargo run -p tool-bindings -- --check` で食い違い 0 を確かめる（要件 4.2）。
8. **実機の手順の範囲（要件 6.2）**: この機械の OLED は HDR を入れても SDR の白が 80 nit で倍率 1.0 のまま。手順の「HDR を入れたとき倍率＝SDR の白 ÷ 80」は、SDR の白を 80 nit 以外にできる画面でしか値の違いが見えないことを手順に書くか。

### 要件討議の結論（2026-12-09・推奨どおり一括承認）

- 議題 1（倒す条件）: 成功以外のどの返り値でも第 1 版へ倒す。build 番号で先に分けない（要件 2.1）。
- 議題 2（第 2 版の無い OS の ACM）: (a) ビット 1 だけ。22H2／23H2 の ACM の SDR の画面は直らないことを既知の限界として要件に書いた（要件 2.5）。
- 議題 3（未知の色の出し方）: 「HDR でない」にし、第 1 版へは倒さない（要件 1.4）。
- 議題 4（倒しの記録）: プロセスで初めて倒したときに `info!` を 1 回だけ、第 2 版の返り値の番号つきで（`display_info.rs` の前例・要件 2.3）。
- 議題 8（実機の手順）: 置き場はこの research.md。HDR の入り切りは任意の段で、SDR の白が 80 nit の画面では倍率が変わらないことを書き添える（要件 6）。
- 議題 5・6・7 は設計の段（`/kiro-design`）で決める。

## 9. 設計の段へ持ち越す調べ（Research Needed）

- 24H2 より前の Windows が型 15 に返す番号（手元に古い OS が無い）。
- 第 1 版の `wideColorEnforced`・`advancedColorForceDisabled` と第 2 版の `advancedColorLimitedByPolicy` の公式の意味（Windows SDK の `wingdi.h` の注記）。議題 2 で (b) を取るなら必須。
- ACM の入った SDR の画面での第 1 版・第 2 版の実の値（ACM の画面を持つ人の手順で）。

## 10. 次の段

- 要件討議（`/kiro-requirements-discussion hdr-active-color-mode`）で §8 の議題を決め、要件を確定する。
- その後 `/kiro-design hdr-active-color-mode` で設計へ進む。

## 11. 設計の段（2026-12-09・`/kiro-spec-design -y`）

### 11.1 調べの種類と使った物

- 種類: 軽い調べ（既存の部品を広げる形）。外の調べは §3 のギャップ分析で済んでいるので足さず、コードの読みを足した: `display_config.rs`・`display_config_tests.rs`・`wintf.display_config.txt`・`display_info.rs` の `Once` の前例・`log-capture-kit` の `capture`（`tracing::subscriber::with_default`＝呼んだスレッドの記録だけを拾う）・`surface_tone_tests.rs` の `capture`／`expect_one`／`expect_field` の使い方・`tool-bindings` の `--check`。
- 使った手引き: `kiro-spec-design` の規則（design-principles・design-discovery-light・design-synthesis・design-review-gate）、steering の `tech.md`（「Windows の API の束縛」）・`logging.md`（段の表・前置き・構造化の欄）・`structure.md`（束縛の置き方）。ほかの領域の skill は関わらない。

### 11.2 設計へ持ち越した議題の決め（§8 の 5・6・7）

- 議題 5（判定の関数の形と試験）: 非公開の `decide_hdr(color_mode: Result<DISPLAYCONFIG_ADVANCED_COLOR_MODE, i32>, read_enabled_bits: impl FnOnce() -> Result<u32>, fallback_noted: &Once) -> Result<bool>`。第 1 版は閉包で渡し、第 2 版が答えたときは呼ばれないことを試験で見る（要件 1.5・5.2）。倒しの記録を数える `Once` は引数にした。`capture` が呼んだスレッドの記録だけを拾うので、`static` を試験から踏むと並列の試験の順で数が揺れるため（本番は `read` の中の `static` 1 つ）。
- 議題 6（記録に色の出し方を載せるか）: 載せる。判定ごとに `debug!`（`[display_config] hdr decided`・欄 `color_info`＝`v2`／`v1`・`active_color_mode`・`hdr`）。`surface_tone.rs` の `output white re-read` は「HDR か」と倍率しか出さず、ACM の画面で「HDR でない」が出ても、画面が WCG と答えたのか ACM が入らず SDR と答えたのかを分けられないため。倒しの `info!` は `[display_config] advanced color info 2 refused`・欄 `status`。読みは窓ができたときと読み直しのときだけなので `debug!` の量は小さい。
- 議題 7（指示書の書き方）: `DISPLAYCONFIG_ADVANCED_COLOR_MODE`（型の名だけ＝§3.1 で 3 値が出ると確かめた形。3 値とも本番か試験で使う）、`DISPLAYCONFIG_DEVICE_INFO_GET_ADVANCED_COLOR_INFO_2`（単独の行と列挙の括弧の両方＝今の書き方にそろえる）、`DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO_2` の 3 名を辞書順の位置に挿す。作り直しは `cargo run -p tool-bindings -- wintf.display_config`、確かめは `cargo run -p tool-bindings -- --check`。

### 11.3 合成（generalization・build vs adopt・simplification）

- 一般化: 要件 1・2 はどれも「第 2 版の答え（または断り）と第 1 版の読みから 1 つの真偽を決める」ことの変種なので、1 つの関数 `decide_hdr` にまとめた。口は広げない（「HDR か」の真偽だけを返し、色の出し方を `MonitorOutput` に足さない）。
- 採る／作る: 第 2 版の定義は束縛の生成物を採る（手書きしない）。WinRT の `CurrentAdvancedColorKind`（案 B）は、`DispatcherQueue` が要りファイルの境界を越えるので採らない（要件討議で案 A に決まった）。
- 削ったもの: build 番号での先の分け（要件 2.1）・第 2 版の対応の有無の覚え（読み直しの度に問う方が 3.4 に素直で、問いは安い）・新しい型や列挙（`bool` で足りる）・第 1 版の他のビットの読み分け（要件 2.5）。

### 11.4 危うさと手当て

- 第 2 版の問いの型の番号と構造体の大きさを取り違えると、24H2 以降でも毎回 87 で倒れ、判定の試験は緑のまま直しが効かない。手当て: 実機の試験 `primary_monitor_answers_color_info_2`（主画面の判定の `debug!` が `color_info = v2`）。期待は試験の中で `RtlGetVersion` で読んだ build で決める（26100 以上なら `v2`、未満なら `v1`・設計の議論で確定）。
- 24H2 より前の OS が型 15 に返す番号は確かめていない（§9）。どの番号でも倒すので、振る舞いは番号に頼らない。

### 11.5 設計討議の結論（2026-12-09・推奨どおり一括承認）

- 議題 1（実機の試験の build の前提）: 試験の中だけで `crate::bindings::RtlGetVersion` で build を読み、26100 以上なら `color_info="v2"`、未満なら `v1` を確かめる。飛ばさない。本番の `read` は build で分けない（要件 2.1 のまま）。
- 議題 2（記録の文言）: 英語の短い頭のまま（`[display_config] advanced color info 2 refused`・`[display_config] hdr decided`）。同じ流れの兄弟の行（`surface_tone.rs` の `output white re-read`）にそろえる。`logging.md` に言葉の決まりは無い。
- 自明な直し: 判定の `debug!` の呼び所を第 2 版の枝と第 1 版の枝の 2 つに分け、`active_color_mode` は生の数のまま出す（tracing は呼び所ごとに欄の組が決まる・`Option` だと `Some(0)` と出て手順の字面と合わない）。

## 12. ACM の入った SDR の画面の実機の確かめの手順

開発の機械（Windows 11 build 26300）には ACM の入った SDR の画面が無い。この手順は、その画面を持つ人が回して結果をこの節の末尾に残すためのもの。回していないことは本仕様の完了を妨げない（確かめは束縛の作り直しと決定論の試験で行う）。

### 12.1 準備

1. Windows 11 24H2（build 26100）以降の機械で、ACM（設定 → ディスプレイ → 「色を自動的に管理する」）を入り切りできる SDR の画面を用意する。HDR は切っておく。
2. ゴーストを 2 体用意する: `u8` のゴースト（emo2 そのまま＝`descript.txt` に `areka.compose` の鍵が無い）と、`f16` のゴースト（emo2 の写しの `ghost\master\descript.txt` の末尾に `areka.compose,f16` の 1 行を足したもの）。置き場はワークツリーの `target\` の下。
3. wintf の debug の記録を開けて areka を起こす: `$env:RUST_LOG = 'info,wintf::com::display_config=debug,wintf::ecs::graphics::systems::surface_tone=debug'`。

### 12.2 操作

1. ACM を切った状態で、ゴーストをその画面に出す（窓を画面へ動かすか、その画面を主画面にして起こす）。見た目の白の明るさを覚えておく（写真か、同じ白の画像と並べる）。
2. ACM を入れる。読み直しの知らせで白の倍率が読み直される（入らなければ窓をその画面の外へ出して戻す）。
3. ACM を切る。
4. `u8` と `f16` のゴーストで 1〜3 を回す。

### 12.3 見る所

- `[display_config] hdr decided` の行の `color_info`・`active_color_mode`・`hdr`。
- `output white re-read` の行の `hdr`・`sdr_white_nits`・`white_scale`。

### 12.4 期待

| 状態 | `hdr decided` | `output white re-read` | 見え方 |
| --- | --- | --- | --- |
| ACM 切り | `color_info="v2"`・`active_color_mode=0`（SDR）・`hdr=false` | `hdr=false`・`white_scale=1.0` | 基準 |
| ACM 入り | `color_info="v2"`・`active_color_mode=1`（WCG）・`hdr=false` | `hdr=false`・`white_scale=1.0` | ゴーストの白の明るさが ACM 切りと同じ |

- ACM を入れても `active_color_mode=0` のままなら、その画面では ACM が効いていない（手順の前提が崩れている）。結果は「確かめられず」として残す。
- `color_info="v1"` が出たら第 2 版の問いが断られている（24H2 より前の OS か、配線の誤り）。`advanced color info 2 refused` の `info!` の `status` を書き添えて残す。

### 12.5 任意の段: HDR の入り切りできる画面

1. HDR を入れる。期待: `active_color_mode=2`（HDR）・`hdr=true`・`white_scale` が `sdr_white_nits ÷ 80`。
2. HDR を切る。期待: `hdr=false`・`white_scale=1.0`。
- SDR の白の明るさが 80 nit の画面（この開発の機械の内蔵の OLED がそう＝`compose-f16-precision` の research.md §12.9・§12.10）では、HDR を入れても `white_scale` は 1.0 のままで、違いは `hdr` と `active_color_mode` の欄にしか出ない。設定の「SDR の内容の明るさ」を動かせる画面なら、倍率が 1.0 から動くのを見られる。
- 実装の中で開発者に HDR の入り切りを頼むことはしない（HDR を入れたときの第 2 版の値は §3.3 で測り済み）。

### 12.6 結果の記録

- （回した人が、日付・OS の build・画面の型番・上の表の実の値・見え方をここに残す。未記入＝未実施。）
