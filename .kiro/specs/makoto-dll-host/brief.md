# Brief: makoto-dll-host

> 起票: 2026-09-02（`/kiro-discovery`・Path D の 2 本目・**L 規模**）。翻訳経路の **後半**＝MAKOTO/2.0 DLL のホスティング。前半は [areka-P0-translate-pipeline](../areka-P0-translate-pipeline/brief.md)（継ぎ目・展開順序・OnTranslate）で、本 spec は前半が用意する `Translator` フックへ DLL 鎖を差し込む。
> **種別**: 互換機能の新設（32bit MAKOTO DLL・任意 charset・付け外し命令）。emo2 は使わない＝**M2 ゲート扱い**。
> **ブリーフィング段階の裁定（2026-09-02・開発者）**: ⑷ 実機サインオフは**本物の MAKOTO DLL 1 本**（YAYA as MAKOTO の UTF-8 改良版）＋自前テスト DLL ⑸ **任意の charset 対応は常に欲しい**（当初は SHIORI 側 wire も本 spec で広げる裁定＝**rebase 時に同日起票の [areka-P0-charset-canon](../areka-P0-charset-canon/brief.md)（追記(91)・SHIORI/3 の Charset 交渉＋surfaces.txt）が SHIORI 側を所有していると判明**→本 spec は charset-canon を**上流**に据えてその符号化器と交渉規則を MAKOTO wire に再利用し、SHIORI 側の配線は持たない） ⑹ **シェル側 MAKOTO も含める**（ゴースト側→シェル側の鎖）⑺ spec 名は本名で確定。
> ⚠ **一次資料**: MAKOTO/2.0 の wire 規格ページは ukadoc に無い（`spec_makoto.html` は 404・MCP スナップショットにも無し）。正典は materia（偽春菜）の原典 `usada.sakura.vg/contents/makoto.html`（サイトは消滅・Wayback 2008-02-10 のスナップショット http://web.archive.org/web/20080210074700id_/http://usada.sakura.vg/contents/makoto.html）。**要求行は `EXECUTE MAKOTO/2.0`**。Mac 互換ベースウェア Ourin が使う `TRANSLATE Sentence MAKOTO/2.0` は Ourin 独自（GitHub 全検索で Ourin 以外に 0 件・自身のコメントも「ninix の挙動参照に留め」）＝採用しない。「§ 原典の追記」節に詳細。
> ⚠ **2026-09-20 移管**: 切れ端 ⓐ「helper の `loadu` 優先」は [areka-P0-shiori-loadu](../completed/areka-P0-shiori-loadu/brief.md) へ移した（`loadu` は DLL 共通仕様＝SHIORI の入口であり、makoto を待つ理由が無い）。本文に残る `loadu` の記述は移管先が正本で、本 spec は `ShioriByteProxy` を流用して結果だけを受け取る＝`shiori_proxy.rs` は本 spec の編集集合から外れる。

## Problem

ukadoc [トランスレータ](https://ssp.shillest.net/ukadoc/manual/manual_translator.html): ゴースト側（`ghost/master/makoto.dll`・descript [`makoto,ファイル名`](https://ssp.shillest.net/ukadoc/manual/descript_ghost.html#makoto_2c_30d5_30a1_30a4_30eb_540d:1)）とシェル側（`shell/<名>/makoto.dll`）の両方に置け、**ゴースト側の翻訳の後にシェル側の翻訳**が行われる。SHIORI の `OnTranslate` と併用時は SHIORI → MAKOTO。用途は今日「シェルによって口調を変える」仕掛け（YAYA as MAKOTO：季節で服装と口調が変わるシェル・ウィンドウにお座りするシェル）。付け外しは [`\![reload,makoto]`](https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html#_5c_21_5breload_2cmakoto_5d:1)・[`\![unload,makoto]`](https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html#_5c_21_5bunload_2cmakoto_5d:1)・[`\![load,makoto]`](https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html#_5c_21_5bload_2cmakoto_5d:1)（SSP 2.5.58）。

DLL の口は SHIORI と同じ [DLL 共通仕様](http://ssp.shillest.net/ukadoc/manual/spec_dll.html)（`load(HGLOBAL,long)`／`unload()`／`request(HGLOBAL,long*)`・要求 HGLOBAL は DLL が解放・応答 HGLOBAL はホストが解放・NUL 終端保証なし）。wire は SHIORI/2.x 風のヘッダ形式:

```
EXECUTE MAKOTO/2.0\r\n
Sender: <ベースウェア名>\r\n
String: <台詞>\r\n
Charset: <符号名>\r\n
\r\n
```

応答は `MAKOTO/2.0 200 OK\r\n`＋`String: <変換後>\r\n`＋`Charset: …\r\n`＋`\r\n`。状態は 200／**204 No Content（触らない＝素通し）**／400／500（原典）。

**利用者から見える結果（今日）**: `makoto,` を書いたゴースト／シェルは無言で翻訳されない（descript の未知キーは捨てられる）。加えて areka の wire は UTF-8 のみなので、Shift_JIS の MAKOTO DLL（hanasi 等・大半）は文字化けするか読めない。SHIORI 側の同じ問題（里々／YAYA テンプレートが会話できない）は `charset-canon` が所有する。

## Current State（2026-09-02 実測・着手時に再検証）

- **32bit helper は DLL 1 本専用**: プロキシ保持スロット 1 つ（[main.rs:155](../../../crates/areka-shiori-host/src/main.rs:155)）・DLL 名は argv 1 枠（`main.rs:491`）・wire の `MsgTag` は Hello/Load/Request/Response/Unload の 5 種で DLL 選別子なし（[lib.rs:44](../../../crates/areka-shiori-host-ipc/src/lib.rs:44)・凍結）。**関数の型は MAKOTO と同一**（[shiori_proxy.rs:63-70](../../../crates/areka-shiori-host/src/shiori_proxy.rs:63)）で `ShioriByteProxy` は SHIORI/3.0 の知識を持たない＝そのまま流用可。spawn 契約は `[parent_hwnd, load_dir, dll_name]`（[process_host.rs:233](../../../crates/areka-shiori-client/src/process_host.rs:233)・cwd＝load_dir・`load()` の引数はディレクトリを ANSI で）。
- **charset**: SHIORI/3.0 codec は `Charset::Utf8` のみ（[shiori3.rs:39](../../../crates/areka-shiori-client/src/shiori3.rs:39)・Shift_JIS は「切替シームのみ」と明記）。`client.rs:132/:169` が固定で渡す。`encoding_rs 0.8` はワークスペース依存に既にある（`areka-parsers` が descript の charset で使用）。
- **descript**: `makoto,` は読まれない（[resolve.rs:76](../../../crates/areka-parsers/src/package/resolve.rs:76)・認識キーは name 4 種・`shiori`・`seriko.defaultsurfacedirectoryname` のみ）。shell 側 descript は bindgroup 既定値だけ転記（`resolve.rs:146`）。`ShioriMount` は `#[non_exhaustive]`（[model.rs:198](../../../crates/areka-parsers/src/package/model.rs:198)）。
- **付け外し命令**: `reload`/`load`/`unload` の消費者は 0（reload という概念自体が未実装・`events.rs:109` に「M1 に reload なし」）。`\!` の消費者台帳は 4 行（[consumer_ledger.rs:221](../../../crates/areka/src/emo2_boot/consumer_ledger.rs:221)＝move／bind／set,zorder／reset,zorder・全て表示側）。**ゴースト側（アクター）へ届く cue 消費者は今日 1 つも無い**。
- **接続の所有**: `ShioriConnection`（窓＋helper ライフサイクル・[real.rs:36](../../../crates/areka-kanade/src/shiori/real.rs:36)）が SHIORI 1 本分。
- **テスト資産**: 偽 32bit DLL `areka-shiori-testdll`（cdylib・出力 `shiori.dll`・HGLOBAL 所有権を忠実に再現・`AREKA_SHIORI_TESTDLL_LOAD_FAIL` で load 失敗注入）と `areka-shiori-client/tests/*_e2e.rs`（i686 helper を先ビルド・`AREKA_SHIORI_HOST_EXE`）。

## Desired Outcome

1. **descript の `makoto,` を読む**: ゴースト側（`ghost/master/descript.txt`）とシェル側（`shell/<名>/descript.txt`）の両方。未指定なら翻訳なし（推測しない）。ukadoc（最新）は単値＝正典。原典 materia の複数値 `makoto,[a.dll,b.dll]`（左から順に鎖・最後の出力が最終）は**旧書式のエイリアスとして受理**（toolkit 仕分け規則「新書式正典・旧書式は alias」）。原典の `ghost/master/alias.txt` の `makoto,別名.dll` 上書きは ukadoc に無い＝要件定義で採否を裁定（推奨: 読むが `info!` で記録）。
2. **MAKOTO/2.0 の wire codec**（純粋関数・要求組立と応答解析）: 上記形式。`Sender: areka`。応答は状態行 `MAKOTO/x.y 200` かつ `String:` ありのとき置換（空文字列も採用）、**204 は素通し**（正典どおり・`debug!`）、それ以外（400／500・`String:` なし・解析不能・タイムアウト）は**元の台詞**（`warn!`）。台詞中の CR/LF は要求に載せない（さくらスクリプトの改行は `\n` タグ＝実改行は持たない・持っていたら除去して `debug!`）。⚠ **HGLOBAL 所有権の食い違い**: DLL 共通仕様（ukadoc）は「要求 HGLOBAL は DLL が解放」だが、原典は「204 のときは**ハンドルを解放せずに**返せ」＝204 では要求ハンドルがホストに残る。要件定義で helper の解放規則を裁定（推奨: 応答 204 のときだけホストが要求ハンドルを解放・テスト DLL で両方の振る舞いを注入し二重解放・リークの決定論テスト）。
3. **ホスティング＝DLL 1 本につき 32bit helper プロセス 1 つ**（ゴースト側・シェル側で最大 2 つ追加）。wire（`MsgTag`）は無改変・helper の DLL 名 argv をそのまま使う・`ShioriByteProxy` 流用。親側に `MakotoConnection`（`ShioriConnection` と同形・窓＋ライフサイクル）。**load 失敗は致命ではない**: `error!` を残して翻訳なしで起動を続ける（SHIORI の load 失敗＝致命とは扱いが違う・COMPAT §8）。終了時は SHIORI と同じ正規の unload 経路。
4. **鎖の順序**: 〔前半 spec の OnTranslate〕→ ゴースト側 MAKOTO → シェル側 MAKOTO。鎖は起動時に組む（シェル切替は未実装＝切替時の付け替えは将来 spec）。
5. **任意 charset＝`charset-canon` の符号化器と交渉規則を再利用**（上流・本 spec は新しい符号化器を作らない）: 要求は選定 charset で符号化し `Charset:` ヘッダに宣言・応答は応答の `Charset:` を優先して復号（無ければ要求側を継承）・以後の要求は応答 charset に追随。初期 charset は charset-canon の規則（`shiori.forceencoding` ＞ `shiori.encoding` ＞ 既定 Shift_JIS）を MAKOTO にも当てる（MAKOTO 専用の descript キーは ukadoc に無い＝COMPAT §8 に登記）。**`loadu()` 優先**（SSP 2.6.92 以降の UTF-8 パス・ukadoc `spec_dll`）＝DLL が export していれば使い、無ければ `load()`（OEM コードページ）へ落とす。この規則は helper 側（`shiori_proxy.rs`）の変更であり SHIORI DLL にも効く＝charset-canon（helper 非接触と宣言）が持たない唯一の charset 項目として本 spec が所有する。charset-canon 未着手のまま本 spec が先行する場合は、符号化器の型（`&'static encoding_rs::Encoding` の newtype＝charset-canon 案 ⒝）を本 spec が先に置き charset-canon が rebase する（順序は棚卸で裁定）。
6. **付け外し命令**: `\![unload,makoto]`（鎖の全 DLL を unload・以後は素通し）／`\![load,makoto]`（unload 後に再ロード・ロード済みなら冪等）／`\![reload,makoto]`（unload→load）。消費者台帳に 3 行（選別子 `makoto`）。**cue 消費者からゴースト側アクターへ届く最初の配線**＝UI スレッドを塞がないメッセージ経路で設計する。命令は鎖の両側（ゴースト側・シェル側）に効く（SSP は明記なし＝COMPAT §8）。
7. **決定論テスト**: ⑴ codec の往復（要求 bytes golden・応答行列 200／200 空／非 200／`String:` なし／壊れた charset）⑵ MAKOTO wire の charset（Shift_JIS 要求の golden bytes・Shift_JIS 応答の復号・応答 `Charset` 省略時の継承・`loadu` 有無の分岐）⑶ 新設 `areka-shiori-makoto-testdll`（i686 cdylib・出力 `makoto.dll`・決定論の変換〔例: 末尾に固定語を付ける〕・応答 charset を Shift_JIS に切り替える env・load 失敗注入・非 200 注入）で helper 経由の e2e ⑷ descript 読取（ゴースト／シェル／不在／複数値）⑸ 鎖の順序（ゴースト側→シェル側の変異＝入れ替えると赤）⑹ 命令 3 種の状態遷移（Loaded／Unloaded・冪等）⑺ load 失敗時に起動が続く。
8. **実機サインオフ**（有界 auto-exit＋`RUST_LOG` grep）: ⑴ **YAYA as MAKOTO UTF-8 改良版**（nightwork 配布）＋語尾変換の小辞書を emo2 の複製ゴーストへ `makoto,` で装着し、台詞に変換が出ること・`\![reload,makoto]` の往復 ⑵ 同じ DLL をシェル側に置いて鎖の順序 ⑶ Shift_JIS 応答を返すテスト DLL で文字化けなし。Shift_JIS の**実 SHIORI**（里々テンプレート）は `charset-canon` の実機項目。
9. `cargo test --workspace` 緑（i686 先ビルド）・1,000 行未満・例外表非接触。

## Approach

**別プロセス案（推奨）**: MAKOTO DLL 1 本につき既存 helper をもう 1 プロセス起こす。wire・helper は無改変（DLL 名は既に汎用 argv）、親側の接続型を SHIORI と同形でもう 1 つ持つ。解決: 32bit 同居・所有権・ライフサイクル・死活監視が SHIORI と同じ機構で得られる。未解決: プロセスが最大 3 つになる（起動コストは helper 1 本あたり数十 ms・M1 の計測結果を再計測）。

**多重 DLL 案（不採用）**: helper に DLL 選別子を足して 1 プロセスで複数 DLL を飼う。解決: プロセス数 1。未解決: 凍結 wire（`MsgTag`）の改変・helper の単一スロット設計の全面改修・SHIORI と MAKOTO の障害が同居する（片方のクラッシュで会話が止まる）。SAORI の「同 32bit プロセス同居」（COMPAT §5:87）は SHIORI が自分で `LoadLibrary` する話であり、ベースウェアが呼ぶ MAKOTO には当てはまらない。

x64 in-proc（SHIORI4。2026-10-23 に COM の `IShiori` から C ABI の `ekicyou/shiori4` へ移った＝`shiori4-api`）の MAKOTO 版は作らない（そのような DLL は存在しない・MAKOTO は常に 32bit helper 経由）。arm64 ホストでも helper は i686（SHIORI と同じ）。

## Scope

- **In**: descript `makoto,`（ghost／shell）・`MakotoMount`・MAKOTO/2.0 codec（charset-canon の符号化器を呼ぶ）・`MakotoConnection`（第 2/3 helper）・鎖と順序・`Translator` フックへの差し込み・命令 3 種と消費者台帳 3 行・`areka-shiori-makoto-testdll` 新設・e2e・実機サインオフ・COMPAT §5（MAKOTO ホスティング）／§8（裁量 4 件＝複数値拒否・load 失敗は非致命・命令は鎖全体・charset 追随規則）・`boot_config.rs`（helper exe の再利用）。
- **Out**: `OnTranslate`・翻訳の継ぎ目・展開順序（前半 spec）・**SHIORI/3 wire の charset 交渉・`shiori.encoding`／`forceencoding` の解析・surfaces.txt の decode**（`charset-canon`）・シェル切替時の鎖の付け替え（切替自体が未実装）・SAORI／PLUGIN／HEADLINE・`\![reload,shiori]`（本 spec の reload 機構で書けるようになるが起票は別・追跡登記）・MAKOTO/1.0（`execute`・生台詞）・符号の自動判別。

## Boundary Candidates

- ⓐ ~~helper の `loadu` 優先~~ → **`areka-P0-shiori-loadu` へ移管（2026-09-20）**。本 spec の上流。
- ⓑ **第 2 helper のライフサイクル＋MAKOTO codec＋descript＋鎖**（L・本体・charset-canon の後）。
- ⓒ **付け外し命令 3 種**（M・ゴースト側へ届く cue 消費者の初出＝配線の型を決める）。
- 分割の裁定は開発者（推奨: ⓑⓒ を 1 PR・ⓐ は任意で先行）。

## Out of Boundary

- 翻訳の継ぎ目そのもの（前半 spec が所有・本 spec はフックを埋めるだけ）。
- helper の wire（`MsgTag`）改変・helper の多重 DLL 化。
- 里々／YAYA を areka がソースビルドすること（COMPAT §5:87・bitness 連鎖）。

## Upstream / Downstream

- **Upstream**: `translate-pipeline`（`Translator` フックと出所語彙）・**`charset-canon`**（符号化器の型・交渉規則・descript `shiori.encoding`／`forceencoding`）・完了 spec `host32-ipc`／`host32-lifecycle`／`host32-request`／`host32-shiori-load`（helper・wire・ライフサイクル）・`parser-foundation`（encoding_rs・descript charset）・`package-mount`（`MountModel`）。
- **Downstream**: `ukadoc-coverage-roadmap`（MAKOTO 項目 5 件＋charset の段階 A 反映）・将来のシェル切替 spec（鎖の付け替え）・`\![reload,shiori]`（reload 機構の再利用・追跡登記）・Shift_JIS 実ゴースト（里々／YAYA テンプレート）の起動検証 spec。

## Existing Spec Touchpoints

- **Extends**: `package-mount`（`MountModel` に `makoto`）・完了 spec `host32-shiori-load`（helper の `load` 解決に `loadu` を足す）。完了 spec の文書は改変せず、縮退表の更新は COMPAT §8 で行う。
- **Adjacent**: **`charset-canon`**（`shiori3.rs`／`client.rs`／`resolve.rs` を持つ＝本 spec は符号化器を呼ぶ側・**charset-canon を先に着地**・`resolve.rs` は両方が触る＝後着 rebase）／`property-query-channels` ⑵ IPC 片（`areka-shiori-*`・`areka/shiori_host.rs`＝**共有あり**）と ⑴⑶（`consumer_ledger.rs`＝**共有あり**）→ **直列**（先着が rebase 源）／`ukadoc-survey-shiori`（kanade/schedule の doc 1 行＝後着 rebase）／`ukadoc-survey-toolkit`（`Cargo.lock` の機械マージのみ）／`emo2-conformance-e2e`（tests のみ・`loadu` 分岐は SHIORI 経路に触る＝e2e 全緑で不変を担保）。
- **編集集合（2026-09-02 実測）**: `crates/areka-shiori-client/src/`＋新規 `makoto_client.rs`（MAKOTO codec・charset-canon の符号化器を呼ぶ）・`crates/areka-shiori-host/src/shiori_proxy.rs`（`loadu` 優先のみ）・新規 `crates/areka-shiori-makoto-testdll/`・`crates/areka-parsers/src/package/{model,resolve}.rs`・`crates/areka-kanade/src/shiori/real.rs`＋新規 `crates/areka-kanade/src/makoto/{mod,chain}.rs`・`crates/areka-ghost/src/{runtime.rs, shiori_wiring.rs}`＋新規 `makoto_wiring.rs`・`crates/areka/src/{boot_config.rs, emo2_boot/consumer_ledger.rs}`・`Cargo.lock`・`doc/COMPAT_ARCHITECTURE.md` §5/§8。`shiori3.rs`／`client.rs`（charset-canon 所有）と `areka-shiori-host-ipc` の wire は非接触。

## Constraints

- 32bit 可搬性の適用範囲は host-32 系のみ（roadmap 制約）・helper は i686・テストは x64 の偽境界＋i686 e2e（記憶 prefer-x64-fake-boundary-tests-not-x86）。
- ログ無し失敗経路の禁止（load 失敗・非 200・charset 未知は全て `warn!`/`error!`）。
- 本番 env は `AREKA_` 冠（テスト DLL の注入 env は `AREKA_SHIORI_` 系の既存慣行に従う）。
- 1 ファイル 1,000 行未満・兄弟テスト・例外表非接触。
- 実機の定石: 絶対パス起動・i686 先ビルド・`AREKA_APP_SMOKE_EXIT_MS`・`RUST_LOG` grep（記憶 areka-real-machine-signoff-bounded-auto-exit）。
- 正典の根拠: ukadoc [トランスレータ](https://ssp.shillest.net/ukadoc/manual/manual_translator.html)・[descript makoto](https://ssp.shillest.net/ukadoc/manual/descript_ghost.html#makoto_2c_30d5_30a1_30a4_30eb_540d:1)・[DLL 共通仕様](http://ssp.shillest.net/ukadoc/manual/spec_dll.html)・`\![load|unload|reload,makoto]`・[ゴースト](https://ssp.shillest.net/ukadoc/manual/manual_ghost.html)／[シェル](https://ssp.shillest.net/ukadoc/manual/manual_shell.html)の配置図・YAYA wiki「YAYA as MAKOTO」。wire 形式の原典: materia `makoto.html`（Wayback・下記）。傍証: dnproxy（`IMakoto20 : ILoad, IUnload, IRequest`）・ooyashima 用語集。

## 原典の追記（2026-09-02・調査サブエージェントの裏取り結果）

- **要求行は `EXECUTE MAKOTO/2.0`**（原典の記述例: `EXECUTE MAKOTO/2.0` / `Sender: embryo` / `String: \0\s0これはペンです。\e` / `Charset: Shift_JIS`、応答 `MAKOTO/2.0 200 OK` / `String: …` / `Charset: Shift_JIS`）。export は `request(HGLOBAL, long*)`。framing（CR+LF・1 行目＝命令＋版・`名: 値`・空行で終端・NUL 終端保証なし）は ukadoc `spec_dll` と同じ。
- **MAKOTO/1.0 は別物**: export が `execute(HGLOBAL, long*)` で、ヘッダなしの生の台詞を受けて生の台詞を返す。本 spec は 2.0 のみ（DLL が `request` を持たず `execute` だけ持つときは `warn!`＋翻訳なし＝世代の記録のみ・1.0 の実装は起票しない）。
- **`load()` は DLL のディレクトリを受ける**（1.0／2.0 とも・戻り値は materia が見ていない）。SSP 2.6.92（2025-01-16）以降は `loadu()`（UTF-8 パス）を先に探す。
- **状態**: 200（`String` を使う）／204（触らない＝素通し・**要求ハンドルを解放せずに返す**＝所有権の食い違い・上記 2 項）／400／500。**非 200 や `String` 欠落時の SSP の振る舞いは文書化されていない**＝素通し（204 と同義）を areka の裁量として COMPAT §8 に登記。
- **鎖と別名**: 原典は `makoto,[a.dll,b.dll]` の順次連鎖と `alias.txt` の `makoto,` 上書きを定義（ukadoc には無い＝旧書式エイリアス扱い・上記 1 項）。`sstp.alwaystranslate`（SSTP でも翻訳）は SSTP 未実装ゆえ範囲外。
- **YAYA as MAKOTO UTF-8 改良版**: 配布中（`YAYA_as_MAKOTO_UTF-8(20250116).7z`・yaya.dll Tc571-9・辞書 UTF-8・`makoto_systemfunc.dic`）。**呼び出される YAYA 関数名は未確認**（同梱 readme／`.dic` にある＝要件定義で開発者が展開して確認・サブエージェントは配布物のダウンロードを行わない）。
- 到達不能: `navy.nm.land.to/post/makoto.html`（MAKOTO 総合解説・2026-03 にサービス終了・Wayback は 429）・`usada.sakura.vg/contents/specification{,2}.html`（Wayback 429・再試行の価値あり）。

## 2026-09-29 申し送り（`mcp-reload` の起票から）

- SSP MCP 移植の `areka-P0-mcp-reload`（α 後）が、再読み込みの操作と台本の `\![reload,ghost／shiori／shell／balloon／descript]` を作る。上の Downstream の「`\![reload,shiori]`（reload 機構の再…）」は同 spec が引き受けた。
- `mcp-reload` は **makoto だけ `NG:` で返してログを出す縮退の口**を置く。本 spec が `\![reload,makoto]` を作るときは、その口（MCP の `reload` の `target: "makoto"`）も同じ操作へつなぐこと。どちらが先に着地しても、後着がつなぐ。


---

## 2026-10-02 棚卸⑳の再測定（main `03e8d7d6`・α 完成宣言の後）

- 優先度 低〜中（MAKOTO を同梱する今どきのゴーストは少ない）。**そのままでは 20 タスクを超える**＝要件の段で ⒜ ホスト・文字コード・鎖 と ⒝ `\![load/unload/reload,makoto]` に切る（⒝ は `mcp-reload` と口を共有）。
- **崩れた前提**: 「`\!` の消費者は 4 つだけ」は誤り（切替・インストール・更新・説明書・割り込み禁止が増えた）／「読み直しは無い」は誤り（`crates/areka/src/update/procedure.rs` がゴーストを読み直す）／「シェルの切替は将来」は誤り（`shell-balloon-switch` が着地）＝**シェルの側の MAKOTO を切替と更新の後に付け直すことが範囲に入る**。
- 前提は `translate-pipeline`（掛ける場所）。`property-ipc-transport` とは同じクレートを触るので同時に走らせない。


---

## 2026-10-04 棚卸㉑の再測定（main `634032f6`・C2 の着地の後）

- 規模: 22〜27 タスク＝**切る**。案: ⒜ 本体＝descript の `makoto,`（ゴースト・シェル）・MAKOTO/2.0 の組み立てと読み・DLL 1 本につき helper 1 つ・起動時の鎖（ゴースト側→シェル側）を `TranslateSeams.makoto` へ差す・テスト DLL・e2e＝L（15〜18）／⒝ `\![load|unload|reload,makoto]`・シェルの切替と更新の読み直しの後の付け直し・`mcp-reload` の `target: "makoto"` の口＝M（7〜10）。順は ⒜→⒝。**brief は今分けてよい**: ⒝ だけが `mcp-reload`（未着手）と口を分け合い、前提が違う。⒜ は待つものが無い。
- 前提の状態: `translate-pipeline`（PR#226）・`charset-canon`・`shiori-loadu` は着地済み。⒝ の相手 `mcp-reload` はまだ（どちらが先でも後着がつなぐ、の約束のまま）。
- 崩れた前提／古くなった位置:
  - 差し込む口は `crates/areka-kanade/src/translate.rs` の `MakotoChain`（`Box<dyn Fn(&str, &str) -> String + Send>`）。kanade の起動時に 1 回渡され、本番の結線は `crates/areka-ghost/src/runtime.rs` の `TranslateSeams { … makoto: TranslateSeams::passthrough().makoto }` の 1 か所。**`Fn` で中身を変えられず、起動後に差し替える口も無い**＝⒝ の付け外しとシェルの切替（kanade を作り直さない）での付け直しには、閉包の中に共有の状態（鎖の入れ物）を持たせるのが要る。kanade の型を変えずに済む（変えるなら kanade の列に入る）。
  - kanade の運行表（`schedule/*`）には触らない＝roadmap の「kanade の進行」の列の最後に置く理由は薄い。触る kanade のファイルは無いか、`translate.rs` だけ。
  - 文字コードは `crates/areka-shiori-client/src/charset.rs` の `Charset`（`encoding_rs::Encoding` の包み）と `CharsetNegotiator` が在る＝brief の「⒝ 案の型を本 spec が先に置く」の分岐は不要。
  - `loadu` は `shiori-loadu` で着地済み（helper の `shiori_proxy.rs` は編集集合から外れたまま）。
  - 「`\!` の消費者は 4 つ」は古い: 台帳 `consumer_ledger.rs` の登記は今 move・bind・set/reset zorder・open readme・change ghost・切替の選び手・execute install など。`("load", Some("makoto"))` などの 3 行を足す。
  - 読み直しは在る（`crates/areka/src/update/procedure.rs`）・シェルの切替も在る（`crates/areka/src/emo2_boot/shell_balloon_switch.rs`）＝シェル側の鎖は切替と更新の後に付け直す（前回どおり・⒝ に入れる）。
  - `crates/areka-parsers/src/package/resolve.rs` は 866 行（上限まで 134）・`model.rs` 457 行。
- 触るファイル（並走の照合用）:
  - ⒜: `crates/areka-parsers/src/package/{model,resolve}.rs`・新規 `crates/areka-shiori-client/src/makoto.rs`（組み立てと読み・`charset.rs` を呼ぶ）・`crates/areka-shiori-client/src/lib.rs`・新規 `crates/areka-shiori-makoto-testdll/`・`crates/areka-ghost/src/runtime.rs`（783）＋新規 `crates/areka-ghost/src/makoto_wiring.rs`・`crates/areka/src/boot_config.rs`・`Cargo.toml`（workspace の members）・`Cargo.lock`・`doc/COMPAT_ARCHITECTURE.md` §5／§8
  - ⒝: `crates/areka/src/emo2_boot/consumer_ledger.rs`＋新規の受け口・`emo2_boot/mod.rs`・`emo2_boot/shell_balloon_switch.rs`・`crates/areka/src/update/procedure.rs`・`crates/areka/src/mcp/reload.rs`
  - `doc/ukadoc-coverage/ledger/{sakura-script,assets}.toml`（4 行）
- 議題（答えで作業が変わるものだけ）: 今 brief を ⒜⒝ に分けるか（上の案）。
- 見つけた穴: なし。並走の照合: `areka-shiori-client` を `property-query-channels`（`SenderType` のため `shiori3.rs`・`client.rs`）と `property-ipc-transport` が触る＝同時に走らせない（⒜ の新しいファイルは別でも `lib.rs`・`Cargo.lock` を分け合う）。`areka-ghost/src/runtime.rs` を `mcp-get-property`・`property-query-channels` と分け合う。

## 2026-10-04 棚卸㉑で切った後の範囲

- 残した範囲: ⒜ descript の `makoto,`（ゴースト・シェル）・MAKOTO/2.0 の組み立てと読み・DLL 1 本につき helper 1 つ・起動時の鎖（ゴースト側→シェル側）を `TranslateSeams.makoto` へ差すこと・テスト DLL と e2e・実機の確認（付け外しの往復を除く）。鎖は後続が中身を差し替えられる入れ物の形で作っておく。
- 規模: L（15〜18 タスク）。
- 移した先: `\![load|unload|reload,makoto]`・シェルの切替と更新の読み直しの後の付け直し・`mcp-reload` の `target: "makoto"` の口は新しい spec `makoto-reload-directives` へ（本 spec が前提）。網羅台帳の命令 3 行の持ち主は向こうが着地するときに直す。

## 2026-10-05 棚卸㉒の再測定（main `f26aa1c1`・C3 の着地の後）

- 規模: L（15〜18）のまま。切る: なし（一度切り出した spec）。
- 前提の状態: 中身の前提（`translate-pipeline`・`charset-canon`・`shiori-loadu`）は全部着地済み。待つのは areka-shiori-client の列の順だけで、触るファイルが重なるのは `crates/areka-ghost/src/runtime.rs`（受け口の登録の並びと `TranslateSeams` の結線）と `Cargo.lock`・workspace の members。`shiori3.rs`・`client.rs` には触れない。
- 崩れた前提／古くなった位置:
  - 差し込む口は今も `crates/areka-kanade/src/translate.rs` の `MakotoChain` の定義行（44 行のファイル）・本番の結線は `runtime.rs` の `TranslateSeams` を組む所の `makoto: TranslateSeams::passthrough().makoto` の 1 行。`runtime.rs` は 788 行（`mcp-get-property` が `sylphya_reader()` を足して +5）。
  - areka-shiori-client の列の相手が増えた: 10-05 起票の `script-security-level`・`mcp-shiori-query`（どちらも優先）が `shiori3.rs` の `build_request` を触る。本 spec はそこに触れないので、文字の衝突は `runtime.rs` だけ。
  - `host32-testdll-marker-race`（✅ 10-04）が偽の DLL `crates/areka-shiori-testdll/src/lib.rs` の印の書き方を直した（自分の置き場の印だけを書く）。新設の `areka-shiori-makoto-testdll` も同じ作り（置き場ごとの印・テストの揺れ）を最初から写す。
  - `resolve.rs` 866・`model.rs` 457・`charset.rs` 286 は前回と同じ。
- 触るファイル: `crates/areka-parsers/src/package/{model,resolve}.rs`・新規 `crates/areka-shiori-client/src/makoto.rs`・`crates/areka-shiori-client/src/lib.rs`・新規 `crates/areka-shiori-makoto-testdll/`・`crates/areka-ghost/src/runtime.rs`＋新規 `crates/areka-ghost/src/makoto_wiring.rs`・`crates/areka/src/boot_config.rs`・`Cargo.toml`（members）・`Cargo.lock`・`doc/COMPAT_ARCHITECTURE.md` §5／§8・`doc/ukadoc-coverage/ledger/assets.toml`。
- 議題（答えで作業が変わるものだけ）: なし。
- 見つけた穴: なし。並走の照合: `runtime.rs` を触る spec（`property-query-channels`・`mcp-*` で実行系に口を足すもの）と同時に走らせない。新しいクレートで `Cargo.lock` が動く＝「依存を足す spec は 1 ウェーブに 1 本」の席を使う。

## 2026-10-10 棚卸㉓の再測定（main `ee3af616`・C4 の着地の後）

- 前提の変化: C4 の 16 本は本 spec の触るファイルを変えていない。差し込む口（`crates/areka-kanade/src/translate.rs` の `MakotoChain`）と本番の結線（`crates/areka-ghost/src/runtime.rs` の、翻訳の継ぎ目を組む所の `makoto` の 1 行）は棚卸㉒のまま。`runtime.rs` 788 行・`crates/areka-parsers/src/package/resolve.rs` 866 行・`model.rs` 457 行・`crates/areka-shiori-client/src/charset.rs` 286 行も同じ。中身の前提（`translate-pipeline`・`charset-canon`・`shiori-loadu`）は着地済み。
- 触るファイル: 棚卸㉒の一覧のまま。直す所が 2 つある。
  - 根の `Cargo.toml` は触らない（`members` は `crates/*` なので新しいクレートは自動で入る）。
  - 全体テストの道具 `tools/test-all.ps1` の「i686 の成果物を建てる」段に、新しい偽の DLL を足す（一覧に無かった）。
- 規模: L（15〜18 タスク）のまま。
- 先に要るもの: 働きの前提なし。席の縛りだけがある。
  - 新しいクレートで `Cargo.lock` が動く（`mcp-stdio-bridge`・版上げと同じウェーブに置かない）。
  - `runtime.rs`（`mcp-reload` が `\![reload,shiori]` を含めるとき・`property-query-channels`・`currentghost-property-tree`）。
  - `tools/test-all.ps1`（`dev-helper-x64-clobber`・`areka-test-binary-stability` の件 1・2 などが挙げている）。
  - `script-security-level`・`mcp-shiori-query` とは、`shiori3.rs`・`client.rs` に触れないので重ならない見込み（`crates/areka-shiori-client/src/lib.rs` の公開の行だけ照合する）。
- 優先度の区分: C（ukadoc のトランスレータの拾い残し・台帳の段は「その他」・MAKOTO を同梱する今どきのゴーストは少ない）。
- 要件定義のモデル: Fable（MAKOTO/2.0 の一次資料が ukadoc に無く原典から決める・別プロセスとの受け渡し）。
- 分割の案: なし（一度切り出した spec）。
- 見つけた穴・古くなった記述: 上の 2 点。roadmap の台帳の本 spec の行の前提の欄「`property-query-channels`（areka-shiori-client の列）」は古い（同 spec は棚卸㉒で列から外れた）。網羅台帳 `doc/ukadoc-coverage/ledger/sakura-script.toml` の `\![load/unload/reload,makoto]` の 3 行の持ち主が本 spec のまま（`makoto-reload-directives` が着地するときに直す約束）。

## 申し送り（shiori4-com-retire より）

- 同じプロセスで SHIORI を動かす道（`ShioriWiring::InProc`）は消え、SHIORI の実体はどの版でも別プロセスの helper になった。本文の「x64 in-proc（SHIORI4…）」は「x64 の SHIORI4（C ABI・helper の道）」と読み替える。MAKOTO の DLL も helper の道に並ぶ。
