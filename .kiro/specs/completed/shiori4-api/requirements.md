# Requirements Document

> 本文の実物の確認は **2026-11-29・本ブランチ**（main `5abebc96`）のもの。コードは「何の定義か」（型名・関数名＋ファイルパス）で指し、行番号では指さない。
> SHIORI4 の ABI と host-protocol の語の正本は上流 `ekicyou/shiori4`（crates.io の `shiori4_abi`・`shiori4`・`shiori4_host`。最新は v0.1.1）。規約の正本は C ヘッダ `shiori4_abi/include/shiori4_abi.h` の冒頭と `shiori4_abi` の `//!`、その言い直しが `doc/textbook/rules.md`、語は `doc/host-protocol.md`、DLL の名前の決まりは `doc/textbook/distribution.md`。本書はそれらを写さず参照する。
> 範囲は `brief.md` の「2026-11-29 棚卸㊻の分割」の ① だけ。② `shiori4-host-requests`・③ `shiori4-com-retire` へ移したものは扱わない。

## Project Description (Input)

- **誰が困っているか**: SHIORI からベースウェアへ問い合わせたいゴーストの作者（プロパティの読み書き・台本の再生・イベントの依頼）と、x64・arm64 の SHIORI を同梱したいゴーストの作者。Python などプロセス全体の状態を持つランタイムを抱えた SHIORI を書きたい第三者。
- **今どうなっているか**: areka の本番の SHIORI の道は、32bit の SHIORI/3.0 の DLL を別プロセスの i686 の helper で読む道だけ。SHIORI からベースウェアへ問い合わせる口は本番のどこにもつながっていない。SHIORI4 の正本は COM の `IShiori` から上流 `ekicyou/shiori4` の C ABI へ移ったが、areka はまだそれを読めない。
- **何を変えるか**: 1 種類の helper の exe が、SHIORI/3.0 の DLL に加えて shiori4 の C ABI の DLL（v4 と v3 互換モード）も別プロセスで読めるようにする。descript.txt の `shiori` から arch の接尾辞つきの名前を先に探し、選んだ DLL の機械の種類に合う helper（x64・arm64・i686）を起こす。SHIORI からの同期の問い合わせ・post・log を helper から親へ運び、本体の受け側へ渡す口までを作る。答える中身は ② が書く。詳細は `brief.md`。

## Introduction

本 spec は SHIORI4（shiori4 の C ABI）の**読み込みの道**を areka に通す。

| 道 | areka の今 | 本 spec の後 |
|---|---|---|
| SHIORI/3.0 の書き出しの DLL（`load`／`loadu`・`request`・`unload`） | i686 の helper が読む（本番） | 変えない |
| shiori4 の v4 の DLL（`shiori_get_api(4)`） | 本番では読めない（同じプロセスで読む試験用の COM の道だけ） | 版に合う helper が別プロセスで読み、kanade の同じ窓口から使える |
| shiori4 の v3 互換モードの DLL（`shiori_get_api(3)`） | 読めない | helper が読み、SHIORI/3.0 のテキストの道に乗せる |
| SHIORI → ベースウェアの問い合わせ・post・log | どこにもつながらない | helper から親へ運び、本体の受け側の口へ渡す（中身は ②） |
| `pasta.x64.dll`・`pasta.arm64.dll` の同梱 | 読まない（`pasta.dll` だけ） | 接尾辞つきの名前を先に探し、合う helper で読む |

### 今ある土台

- **helper の道**: `crates/shiori-host32-helper/`（i686 だけを建てる・`shiori_proxy.rs` の `ShioriByteProxy` が書き出しの DLL を読む）・`crates/shiori-host32-host/`（`process_host.rs` のカレントディレクトリ・`job.rs`・`lifecycle.rs`・`terminator.rs`・`parent_window.rs` の親の窓・`request_headers.rs` の `request_of`・`shiori3.rs`）・`crates/shiori-host32-ipc/src/lib.rs`（札は Hello／Load／Request／Response／Unload の 5 つ・WM_COPYDATA）。
- **kanade の共通の窓口**: `ShioriBackend`（`crates/areka-kanade/src/shiori/real.rs`）。イベント名と番号付きの Reference の並びを受ける。
- **結線**: `ShioriWiring`（`crates/areka-ghost/src/runtime.rs`・本番は `Helper { helper_exe }`）・`crates/areka-ghost/src/shiori_wiring.rs`・起動の設定 `crates/areka-session/src/boot_config.rs`。
- **配布物**: `tools/package.ps1`（本体は x64・arm64、helper と pasta.dll は CPU 種別に依らず i686 の 1 つ）。

## Boundary Context

- **In scope**:
  - shiori4 の 3 クレートへの依存（同じ版・ワークスペースで 1 か所に持つ）。
  - helper が v4・v3 互換モード・SHIORI/3.0 の書き出しを発見の順で読み分けること。helper の中で SHIORI からの問い合わせ・post・log を受けて親へ運ぶこと。
  - 親と helper の間の札の追加（同期の問い合わせとその答え・post・log）と、親が SHIORI の応答を待つ間に問い合わせを受けること。
  - 親が受けた問い合わせ・post・log を本体の受け側へ渡す口と、② が着くまでの既定の扱い。
  - descript.txt の `shiori` からの DLL の選び分け（arch の接尾辞・機械の種類・`shiori_get_api` の有無）と、合う arch の helper を起こすこと。
  - x64・arm64・i686 の helper を建てて配布物に入れること。
  - v4 の要求を SHIORI/3.0 の組み立てと共有して作ること（開始行と Charset を外す）。
  - v4 の道の `load` に渡すフォルダのパスの形。
  - 試験用の v4 DLL と、helper の中身を試験のプロセスの中で回す道。
  - `crates/shiori-host32-host/src/client.rs` の `IShiori` への写像を述べる古い注釈の書き直し。
- **Out of scope**:
  - 問い合わせ・post・log に答える中身（`getproperty`／`setproperty` → sylphya の `Kvs::set`・`rule_of`、post の `SEND`／`NOTIFY` → kanade、log → tracing）、kanade の待ちの列（`nobreak` の SEND・OnHostComplete の応答）、再生の終わりで出す完了、post から起きた要求に付ける `SenderType: internal`・`SecurityLevel: local`（すべて `shiori4-host-requests`）。post の完了（OnHostComplete）は ② が普通の要求として送るので、本 spec は親から helper への完了の札を足さない。
  - COM の面（`crates/shiori-abi/`）・試験用の COM の DLL（`crates/shiori4-testdll/`）・`shiori_inproc*.rs`・`ShioriWiring::InProc` とその試験の撤去、封筒 `doc/shiori/fragments/_shared.toml` の書き換え、`doc/COMPAT_ARCHITECTURE.md` §5 と roadmap の技術の要約の書き直し（すべて `shiori4-com-retire`）。本 spec はそれらを消さない。
  - SHIORI4 の ABI と host-protocol の中身を決めること（正本は shiori4）。
  - SHIORI/3.0 の書き出しの DLL の要求と応答の運び方（変えない）。32bit の SHIORI/3.0 の道のプロパティの輸送（`property-ipc-transport`）。
  - 親と helper の間の通信を Windows 以外で動く形にすること。
  - MAKOTO（`makoto-dll-host`）・pasta の v4 対応（別リポジトリ）・SSP を動かして確かめること。
  - 同じプロセスで SHIORI を動かす製品の道（設定の項目も選ぶ道も作らない）。
  - 上流の確かめの道具 `shiori4-testhost` を areka の CI に取り込むこと（上流の example で依存に足しても建たず、取り寄せは「テストは通信しない」に当たる。areka の試験は自前の試験用の v4 DLL と実際の helper で固める）。
  - 従来の SHIORI/3.0 の書き出しの道を shiori4 の `LegacyRuntime` へ乗り換えること（全ゴーストの起動の道・依存の DLL の探し方・BOOL の読み方が変わるため、新しい道の追加と同時には変えない）。
  - 最初の起動で SHIORI を読めなかったときに既定のゴーストへ戻して台詞で伝えること（版に依らない話のため別に起票する）。本 spec は今の失敗の道に乗る。
- **Adjacent expectations**:
  - `shiori4-host-requests` は、本 spec が作る「本体の受け側へ渡す口」の上に中身を書く。本 spec はその口の形を ② が差し替えられる形で残す。
  - `property-ipc-transport` も IPC に札を足す。札の番号と問い合わせの形は本 spec が先に決め、後の方はそれを使う。
  - 同じウェーブ C30 の約束: 依存を足すのは本 spec だけ（`Cargo.lock` の席）。`animated-image-import`・`compose-f16-precision` と触るファイルは重ならない。

## Requirements

### Requirement 1: descript.txt の `shiori` から読む DLL と helper の arch を選ぶ
**Objective:** As a ゴーストの作者, I want SSP 向けの 32bit の `pasta.dll` を残したまま `pasta.x64.dll`・`pasta.arm64.dll` を同梱できること, so that 同じゴーストを SSP と areka の両方で、areka では手元の CPU に合う SHIORI で動かせる

#### Acceptance Criteria
1. When ゴーストを起動するとき, the areka shall descript.txt の `shiori` が指す名前から、shiori4 の名前の決まり（正本は shiori4）どおりに arch の接尾辞つきの候補を先に、接尾辞なしの名前を後に並べ、ゴーストの `ghost/master` に在って今の機械で動かせる最初の候補を読む DLL に選ぶ（shiori4 の配布の決まりどおり、使えない候補は 1.7 で飛ばす）。
2. When arm64 の Windows で起動するとき, the areka shall arm64 の候補の次に x64 の候補を試し、そのあと接尾辞なしの名前を試す（areka は x64 の helper をエミュレーションで起こせるため）。
3. When 読む DLL を選んだとき, the areka shall そのファイルのヘッダの機械の種類（x64・arm64・x86）で起こす helper の arch を決める（接尾辞なしの名前は x86 とも x64 とも在りうるため、名前では決めない）。
4. If 使える候補が 1 つも無い（どれもゴーストのフォルダに無い、または在る候補を全部 1.7 で飛ばした）、または選んだ DLL に合う arch の helper が配布物に無いとき, the areka shall helper を起こさずにそのゴーストを読めなかったゴーストとして扱い、理由（試した候補・飛ばした候補とその機械の種類・無かった helper）を記録に残し、SHIORI を読めなかったときの今の失敗の道（最初の起動・切り替えのそれぞれ）に乗せる。
5. The areka shall DLL を選ぶ・機械の種類を確かめるために、areka の本体のプロセスで DLL を読み込まない。
6. While descript.txt の `shiori` が接尾辞なしの 32bit の DLL だけを指すとき, the areka shall 今までどおり i686 の helper でそれを読む（今ある検体のゴーストの起動の形を変えない）。
7. If ゴーストのフォルダに在る候補のヘッダが読めない、またはその機械の種類が x64・arm64・x86 のどれでもない、または今の機械で動かせない種類（x64 の機械での arm64）であるとき, the areka shall その候補を飛ばしたこと（ファイル・機械の種類）を警告として記録に残し、次の候補へ進む（shiori4 の配布の決まり。正本は shiori4）。

### Requirement 2: 1 つの helper で SHIORI の版を読み分ける
**Objective:** As a ゴーストの作者, I want v4・v3 互換モード・従来の SHIORI/3.0 のどれで書いた DLL も同じ descript.txt の書き方で読まれること, so that 版ごとに別の設定を書かずに済む

#### Acceptance Criteria
1. The areka shall SHIORI/3.0 と SHIORI4 の両方を 1 種類の helper の exe で受け持ち、SHIORI 1 つにつき helper のプロセスを 1 つ起こす。
2. When helper が DLL を読んだとき, the areka shall shiori4 の発見の順（正本は shiori4）で試す＝`shiori_get_api` があれば v4、v4 を持たなければ v3 互換モード、`shiori_get_api` が無ければ `loadu`、それも無ければ `load` の書き出し。
3. If `shiori_get_api` を持つ DLL の読み込みが失敗したとき, the areka shall SHIORI/3.0 の書き出しの口へ戻って読み直さず、そのゴーストを読めなかったゴーストとして扱い、記録に残し、今の失敗の道に乗せる（`shiori_get_api` を持つ DLL は v4 だと名乗っているため）。
4. Where helper が x64 または arm64 で動くとき, the areka shall v4 と v3 互換モードだけを読み、書き出しの口だけを持つ DLL は読めなかったゴーストとして扱う。
5. Where helper が i686 で動くとき, the areka shall v4・v3 互換モード・`loadu`・`load` の 4 つ全部を読める。
6. When v3 互換モードの DLL を読んだとき, the areka shall その要求と応答を SHIORI/3.0 の書き出しの DLL と同じ SHIORI/3.0 のテキストの道に乗せる（ゴーストから見た動きは書き出しの DLL と同じ）。v3 互換モードの SHIORI からベースウェアへの問い合わせは無い（ABI の外）。
7. The areka shall v4・v3 互換モードの SHIORI には SHIORI/2.x かを見分ける版の問い合わせ（`GET Version`）を送らず、helper がどの口で読んだかを親へ知らせ、親はそれで版を決める（v3 互換モードの SHIORI は 2.x の要求に 400 を返す決まりのため）。従来の書き出しの DLL の版の見分けは今のまま。
8. The areka shall shiori4 v0.0.2 以前で作った v4 の DLL のための互換の手当てを持たない（0.1.0 とは二進互換でない。検体と試験の DLL は 0.1.0 以降で作ったものだけを使う）。

### Requirement 3: v4 の要求と応答を SHIORI/3.0 の道と同じ意味で運ぶ
**Objective:** As a ゴーストの作者, I want v4 の SHIORI が受けるイベントと Reference が SHIORI/3.0 の SHIORI と同じであること, so that SHIORI/3.0 で書いた辞書の作りをそのまま v4 へ移せる

#### Acceptance Criteria
1. When kanade がイベントを SHIORI へ送るとき, the areka shall v4 の DLL へも SHIORI/3.0 の DLL と同じイベント名・同じ Reference の並び・同じヘッダを送る。
2. The areka shall v4 の要求を、SHIORI/3.0 の要求と同じ組み立てから開始行と `Charset` を外した形（shiori4 の v4 のペイロード＝SHIORI/3.0 のヘッダ部分そのもの・UTF-8 固定）で作る。SHIORI/3.0 の道の要求のバイト列は変えない。
3. When v4 の SHIORI が応答を返したとき, the areka shall 戻り値の状態と応答のヘッダを SHIORI/3.0 の応答の状態と同じ意味で読み、ゴーストの動き（台本の再生・204 の無応答・失敗の扱い）を SHIORI/3.0 の DLL が同じ応答を返したときと同じにする（文字コードの扱いは 3.4 と 3.6 を除く）。
4. If v4 の応答が UTF-8 として読めないとき, the areka shall その応答を壊れた応答として扱い（読めない字を置き換えて再生しない）、エラーとして記録に残す。
5. The areka shall v4 の DLL を kanade の SHIORI の共通の窓口（`ShioriBackend`）から、SHIORI/3.0 の helper の道と同じ形で使う（kanade に v4 のための分岐を足さない）。
6. The areka shall v4・v3 互換モードの SHIORI への要求を、descript.txt の文字コードの指定（`shiori.encoding`・`shiori.forceencoding`）にかかわらず UTF-8 で送り、指定を使わなかったことを記録に残す（SSP 向けの 32bit の DLL と同じ descript.txt のまま同梱できるように）。

### Requirement 4: SHIORI を別プロセスで、SHIORI/3.0 の道と同じ環境で動かす
**Objective:** As a Python などプロセス全体の状態を持つランタイムを抱えた SHIORI の作者, I want SHIORI がいつも専用のプロセスで、ゴーストのフォルダをカレントディレクトリにして動くこと, so that ベースウェアのプロセスの状態に左右されずに SHIORI を書ける

#### Acceptance Criteria
1. The areka shall v4・v3 互換モードの DLL も helper のプロセスで読み、areka の本体のプロセスでは SHIORI の DLL を読まない（同じプロセスで動かす製品の道・設定の項目を作らない）。
2. The areka shall v4 の helper のプロセスを SHIORI/3.0 の helper と同じ環境で起こす＝カレントディレクトリはゴーストの `ghost/master`・親のプロセスが終われば一緒に終わる・同じ終わらせ方・SHIORI の DLL が依存する DLL を同じ順で探す（DLL の置き場を先に探す）。
3. When helper が v4・v3 互換モードの DLL の `load` を呼ぶとき, the areka shall フォルダのパスを「絶対パス・OS の区切り・末尾に区切りあり・UTF-8」の形で渡す（shiori4 の abi-conventions の決まり）。
4. When v4 の道の `load` のパスの形を入れた直後, the areka shall 今ある検体のゴースト（その時点の検体・SHIORI/3.0 の道）が今までどおり起動することと、試験用の v4 DLL が渡された形のパスを受け取ることを確かめる。
5. The areka shall helper の中で、SHIORI を呼ぶのを 1 つの決まったスレッドからだけ行う（shiori4 のスレッドの規約）。

### Requirement 5: SHIORI からの問い合わせ・post・log を本体の受け側へ運ぶ
**Objective:** As a SHIORI4 の SHIORI の作者, I want `host.request`・`host.post`・`host.log` が別プロセスの helper を越えて areka の本体へ届くこと, so that ② が中身を書いた時点で、SHIORI からプロパティを読み書きし台本の再生とイベントを頼める

#### Acceptance Criteria
1. When v4 の SHIORI が `load`・`request`・`notify` の処理中に同期の問い合わせ（`host.request`）を出したとき, the areka shall それを親へ運び、本体の受け側の答えを SHIORI へ返す。
2. While 親が SHIORI の応答を待っているとき, the areka shall helper から届いた同期の問い合わせを受けて答え、親と helper が互いに待って止まらない。
3. While 親が同期の問い合わせに答えているとき, the areka shall その SHIORI へ新しい要求を送らない（shiori4 の再入禁止と同じ）。
4. When v4 の SHIORI が任意のスレッドから post（`host.post`）を出したとき, the areka shall それを親へ非同期に運び、本体の受け側へ渡す。SHIORI の処理は post の配送を待たない。
5. When v4 の SHIORI が log（`host.log`）を出したとき, the areka shall それを親へ運び、本体の受け側へ渡す。
6. The areka shall 本体の受け側へ渡す口を、`shiori4-host-requests` が中身を差し替えられる形で 1 か所に持つ。
7. While `shiori4-host-requests` が受け側の中身を書いていないあいだ, the areka shall 同期の問い合わせには host-protocol の拒否の形（400＋`Reason: forbidden`）で答え、post は受け付けて捨てずに記録に残し、log は areka の記録に残す。どれも黙って捨てない（post の完了はこのあいだ届かない）。
8. If helper から届いた札が壊れている、または知らない札であるとき, the areka shall その札を捨てて記録に残し、SHIORI の要求と応答の道を止めない。
9. The areka shall SHIORI/3.0 の書き出しの DLL と v3 互換モードの DLL には問い合わせ・post・log の口を開かない（ABI がホストを呼ぶ口を持たないため）。

### Requirement 6: SHIORI を終わらせる
**Objective:** As a 利用者, I want v4 の SHIORI を抱えたゴーストも SHIORI/3.0 のゴーストと同じように終わること, so that 終了・切り替え・OS のシャットダウンで固まらない

#### Acceptance Criteria
1. When ゴーストを終わらせる・切り替えるとき, the areka shall v4 の SHIORI の `unload` を SHIORI/3.0 の道と同じ順と待ち時間の中で呼び、helper のプロセスを終わらせる。
2. When `unload` を呼んだとき, the areka shall まだ配送していない post を捨てる（shiori4 の規約）。
3. If helper が待ち時間の中で終わらない、または途中で落ちたとき, the areka shall SHIORI/3.0 の helper と同じ強制終了と失敗の扱いを行う。
4. The areka shall v4 の SHIORI の応答を、helper の中で SHIORI を外した後に捨てても落ちない順で扱う（shiori4 0.1.0 以降では応答のメモリはホストが作るため、この順の縛りは無い）。

### Requirement 7: x64・arm64・i686 の helper を建てて配る
**Objective:** As a 利用者, I want 手元の CPU に合う SHIORI を同梱したゴーストが、配布された areka だけで動くこと, so that 追加の部品を自分で入れずに済む

#### Acceptance Criteria
1. The areka shall helper を i686 に加えて x64 と arm64 でも建てる。
2. The areka shall x64 版と arm64 版のどちらの配布物にも、x64・arm64・i686 の 3 つの helper を入れる（建て方を 1 つにそろえるため。x64 版の arm64 の helper は使われないだけ）。
3. When 配布物を作るとき, the areka shall 入れた helper それぞれのヘッダの機械の種類が名乗る arch と合うことを確かめ、合わなければ配布物を作らない。
4. The areka shall 本体が arch ごとの helper を、配布物の中の決まった置き場と名前で見つける（置き場と名前は設計で決める）。

### Requirement 8: shiori4 を上流として使う
**Objective:** As a areka の開発者, I want SHIORI4 の規約を shiori4 の 1 か所だけに持つこと, so that ABI の規約・post のキュー・unload の順を二重に書かずに済む

#### Acceptance Criteria
1. The areka shall shiori4 の 3 クレート（`shiori4_abi`・`shiori4`・`shiori4_host`）を同じ版（0.1 系）で使い、版をワークスペースの 1 か所に持つ。0.0.x を混ぜない。
2. The areka shall SHIORI4 の ABI・host-protocol・DLL の名前の決まりの語を areka の文書へ写さず、shiori4 の正本を参照する。
3. The areka shall shiori4 の 3 クレートの追加に伴う第三者のライセンスの表記を配布物の表記に追随させ、ライセンスの検査と表記の生成が許すライセンスの表に、新しく入る依存のライセンス（shiori4_host が引く `libloading` の ISC）を足す。

### Requirement 9: 今ある道を壊さない
**Objective:** As a 利用者, I want 今動いている SHIORI/3.0 のゴーストが本 spec の後も同じように動くこと, so that 読み込みの道の追加で今のゴーストが壊れない

#### Acceptance Criteria
1. The areka shall SHIORI/3.0 の書き出しの DLL の要求と応答の運び方・文字コードの扱い（Charset での切り替え・forceencoding・`&#NNNN;`）・`load` のバイト列を変えない。
2. When 本 spec の変更を入れたとき, the areka shall 今ある検体のゴースト（emo2 ほか、その時点の検体）が今までどおり起動し、挨拶し、終わることを確かめる。
3. The areka shall `ShioriWiring::InProc`・COM の面・試験用の COM の DLL とその試験を消さずに残す（撤去は `shiori4-com-retire`）。
4. The areka shall `crates/shiori-host32-host/src/client.rs` の、`IShiori` への写像を述べる注釈と要件の番号を名指す注釈、および `crates/shiori-host32-host/src/shiori3.rs` の `Method` の説明に残る `IShiori` の語を、今の道（kanade の窓口と helper の道）の言葉に書き直す。

### Requirement 10: 決定論の試験で固定する
**Objective:** As a areka の開発者, I want v4 の読み込みの道が実際の DLL とプロセスの境目を越えて試験で固まっていること, so that ② と ③ がこの道の上に安心して乗れる

#### Acceptance Criteria
1. The areka shall 試験用の v4 DLL を shiori4 0.1 系の高水準層（`shiori4::Ghost`）で作り、起動・挨拶・終了と、同期の問い合わせ・post・log を出す働きを持たせる。
2. The areka shall helper の中身（受けたものを親へ運ぶ働きと SHIORI を回す働き）を、試験のときだけ試験のプロセスの中で、プロセスを起こさずに決定論的に回せる形にする（製品の道には使わない）。
3. The areka shall 実際の helper のプロセスと試験用の v4 DLL を使い、起動〜挨拶〜終了の往復と、同期の問い合わせ・post・log が本体の受け側の口まで届くことを試験で確かめる。
4. The areka shall 親が SHIORI の応答を待つ間に同期の問い合わせが届いても止まらないことを試験で確かめる。
5. The areka shall DLL の候補の並び・機械の種類から helper の arch を選ぶこと・発見の順の判定（v4・v3 互換モード・書き出し・読めない）を、DLL を読まずに試験で確かめる。
6. Where 試験の機械で動かせない arch（x64 の機械での arm64 の helper）のとき, the areka shall 建てたものの機械の種類を確かめることで足り、実行の確かめは求めない。

