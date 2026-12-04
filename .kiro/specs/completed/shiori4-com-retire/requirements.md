# Requirements Document

> 本文の実物の確認は **2026-12-04・本ブランチ**（main `d16eee65`）のもの。コードは「何の定義か」（型名・関数名＋ファイルパス）で指し、行番号では指さない。
> SHIORI4 の ABI と、SHIORI とベースウェアが交わす語の正本は上流 `ekicyou/shiori4`。本書はそれらを写さず、名前で参照する。
> 範囲は `brief.md` のとおり、`shiori4-api`（着地済み）→ `shiori4-host-requests`（着地済み）→ **本 spec** の 3 本目。
> brief だけでは決まらなかった所は、要件討議（2026-12-04）で決めた。決めたことは末尾の「要件討議で決めたこと」に並べてある。

## Project Description (Input)

- **誰が困っているか**: areka の開発者と、areka 向けに SHIORI を書く第三者。areka には COM の `IShioriFactory`／`IShiori`／`IShioriHost`（`crates/shiori-abi/`）と、JSON-RPC 2.0 の紙の契約（`doc/shiori/fragments/_shared.toml` の封筒）が残っているが、どちらも本番の経路に現れない。読む人は「SHIORI4 は COM なのか C ABI なのか」「本体は SHIORI の DLL を同じプロセスに読むのか」を文書とコードから決められない。
- **今どうなっているか**: 開発者は COM の原案を、OS を問わず C ABI で呼べる形（`ekicyou/shiori4`）に作り直し、`shiori4-api` と `shiori4-host-requests` で本番の v4 の道（別プロセスの helper）が着地した。一方で、COM の面・試験用の COM の DLL（`crates/shiori4-testdll/`）・同じプロセスに x64 の DLL を読む結線（`ShioriWiring::InProc` と `crates/areka-ghost/src/shiori_inproc.rs` の `InProcHost`）・その試験・JSON-RPC の封筒・`doc/COMPAT_ARCHITECTURE.md` §5 の「内部唯一 ABI＝`IShiori`（COM）」が残り、二重の正本になっている。`areka-ghost` の依存 `windows`（`Win32_System_Diagnostics_Debug`）と `windows-core` は、同じプロセスの道のためだけに入っている。
- **何を変えるか**: COM の面と同じプロセスの道を消し、shiori4 の C ABI へ移り切る（開発者の決定 1）。消す試験が固めていたことは、試験用の v4 DLL と helper の道で固まっていることを確かめてから消す。JSON-RPC の封筒をやめて「v4 のペイロード＝SHIORI/3.0 のヘッダ部分（正本は shiori4）」へ書き換える（決定 2）。目録（446 項目）は ukadoc-survey が読むので残す。同じプロセスで SHIORI を動かす道は、設定の項目も選ぶ道も作らない（決定 3）。COMPAT §5 と、今の作りを述べる文書と注記を C ABI の SHIORI4 にそろえる。詳細は `brief.md`。

## Introduction

本 spec は、使われていない COM の SHIORI の道を**消す**後始末である。新しい働きは足さない。

| 対象 | 今 | 本 spec の後 |
|---|---|---|
| COM の面 `shiori-abi`・試験用の COM の DLL `shiori4-testdll` | ワークスペースに在り、`areka-ghost` が依存する | 無い（`Cargo.lock`・第三者の告知からも外れる） |
| SHIORI の結線の選択肢 | helper（本番）・差し替え口（試験の偽の SHIORI）・同じプロセスに読む道（試験だけ） | helper と差し替え口の 2 つだけ |
| 本体のプロセスが SHIORI の DLL を読むこと | 同じプロセスの道を選べば読む（本番からは選べない） | どの道でも読まない |
| 同じプロセスの道の試験（約 2,000 行） | `areka-ghost` に在る | 固めていたことを残る道へ引き継いでから消す（`inproc_fixture.rs` のうち emo2 の実物のシェルでゴーストを組む部分は名前を変えて残す） |
| `_shared.toml` の封筒 | JSON-RPC 2.0・`IShiori`／`IShioriHost` への写し | v4 のペイロード＝SHIORI/3.0 のヘッダ部分（正本は shiori4） |
| COMPAT §5 | 内部唯一 ABI＝`IShiori`（COM・HSTRING/UTF-16）・in-proc COM 直結 | SHIORI4 は shiori4 の C ABI・実体はどの版でも別プロセスの helper |
| 同じプロセスの道のためだけの依存（`areka-ghost` の `windows`・`windows-core`） | 在る | 無い（撤去で使われなくなった依存を外し、新しい警告を出さない） |

### 具体例

1. 第三者が「areka 向けの SHIORI を書きたい」と COMPAT §5 を読む → 今は「`IShiori` を COM で実装せよ」と読めるが、本 spec の後は「shiori4 の C ABI の DLL を書く。areka はそれを別プロセスの helper で読む」と読める。
2. 開発者が `cargo check --workspace --all-targets` を打つ → 本 spec の前も後も警告は 0 件（`shiori-abi` の `windows` の警告は 11-21 に消えている）。撤去で使われなくなる `areka-ghost` の `windows`・`windows-core` も外すので、新しい警告は出ない。
3. ゴーストの起動〜挨拶〜終了の試験 → 今は x64 の COM の DLL を本体と同じプロセスに読む道（`inproc_e2e_test.rs`）と、試験用の v4 DLL を helper で読む道（`shiori4_helper_e2e_test.rs`）の 2 本立て。本 spec の後は helper の道だけが DLL の境目を越えて固め、境目に依らないこと（挨拶の台本が演出の列へどう写るか）は差し替え口の試験が固める。

### 今ある土台

- **残る本番の道**: `ShioriWiring::Helper`（`crates/areka-ghost/src/runtime.rs`）→ `real_connect`（`crates/areka-ghost/src/shiori_wiring.rs`）→ 別プロセスの helper。受け側（`shiori4-host-requests`）は `Helper` の腕にだけつながり、`InProc` にはつながっていない。
- **残る試験の道**: 差し替え口 `ShioriWiring::Custom`（spine の S1〜S7・`real_pasta_test.rs`・`snapshot_capture_test.rs`）。試験用の v4 DLL `crates/areka-shiori-testdll-v4/` と、それを実際の helper で読む `crates/areka-ghost/tests/ghost/shiori4_helper_e2e_test.rs`・`shiori4_host_sink_e2e_test.rs`。helper の中身を試験のプロセスで回す `crates/areka-shiori-client/tests/v4_inproc.rs`（`shiori4-api` の持ち物）。
- **消すもの**: `crates/shiori-abi/`・`crates/shiori4-testdll/`・`crates/areka-ghost/src/shiori_inproc.rs` とその単体試験 4 ファイル・`runtime_tests.rs` の InProc の統合試験・`crates/areka-ghost/tests/ghost/inproc_e2e_test.rs`・`inproc_fixture.rs`（ゴーストを組む部分は名前を変えて残し、引き継ぐ試験が使う）。
- **目録を読むコード**: 無い。`doc/shiori/fragments/` の封筒も目録（`events/`・`resources/`）も、リポジトリのコードは読まない（`crates/ukadoc-survey` の入力は `doc/ukadoc-coverage/catalog.toml` と台帳で、`evidence/resolve.rs` は説明文で名を挙げるだけ）。`doc/shiori/fragments/` と `doc/COMPAT_ARCHITECTURE.md` の名前は `crates/log-capture-kit/tests/doc_tree_guard_test.rs` が改名しない例外として守っている。

## Boundary Context

- **In scope**:
  - COM の面（`shiori-abi`）・試験用の COM の DLL（`shiori4-testdll`）・同じプロセスに SHIORI の DLL を読む結線とその試験の撤去。
  - 消す試験が固めていたことを、残る道の試験へ引き継ぐこと（足りなければ先に足す）。
  - 採取の道具（`snapshot_capture_test.rs`）の出力の形の拠り所を、撤去の後も在る場所へ移すこと。
  - `_shared.toml` の封筒の書き換え（決定 2）。
  - COMPAT §5 の書き直しと、今の作りを述べる文書・注記から消えたものの名指しを外すこと。
- **Out of scope**:
  - v4 の helper・IPC の札・試験用の v4 DLL を作る・変えること（`shiori4-api`・着地済み）。
  - 本体の受け側と kanade の待ちの列（`shiori4-host-requests`・着地済み）。
  - イベントと資源の目録（446 項目）の中身。
  - SHIORI4 の ABI と host-protocol の中身を決めること（正本は shiori4）。
  - 同じプロセスで SHIORI を動かす道を、設定や descript.txt から選べるようにすること（決定 3＝作らない）。
  - pasta を v4 に対応させること。
  - 履歴の文書（`roadmap-history.md`・`completed/` の spec・`doc/archive/`・日付つきの写し `doc/roadmap-overview-2026-10-16.html`）を書き換えること。
- **Adjacent expectations**:
  - 同じウェーブの `multi-ghost-runtime` は `areka-ghost` の `runtime.rs` と、結線の腕を数える試験 2 本（`crates/areka-session/src/boot_config_ghost_wiring_tests.rs`・`crates/areka/src/session_tests/boot_config_module_policy_tests.rs`）に触らない。本 spec は `multi-ghost-runtime` のファイルに触らない。
  - `Cargo.lock` の席はこのウェーブでは本 spec が使う。
  - `doc/COMPAT_ARCHITECTURE.md` は本 spec が §5 を書き直し、同じウェーブのほかの spec は §8 の別々の行だけに触る。
  - 後に続く `windows-rs-migration` は、本 spec が消した `#[implement]`／`#[interface]` を移さなくてよい前提で進む。
  - `clippy-199-lints` の受け持ちに挙がる `crates/shiori-abi/` は、撤去でその行の対象が無くなる（あちらの brief の直しは本 spec の持ち物でない）。

## Requirements

### Requirement 1: COM の SHIORI の面と試験用の COM の DLL を持たない

**Objective:** As a areka の開発者, I want COM の SHIORI の面と試験用の COM の DLL がワークスペースから無くなること, so that SHIORI4 の正本が shiori4 の C ABI 1 つになり、使われない COM の定義を保守しなくてよくなる

#### Acceptance Criteria

1. The areka shall ワークスペースに `shiori-abi` と `shiori4-testdll` の 2 つのクレートを持たない（フォルダごと無く、どのクレートの依存にも試験の依存にも現れない）。
2. The areka shall 依存の固定（`Cargo.lock`）と第三者の告知（`THIRD-PARTY-NOTICES.md`）に、その 2 つのクレートの項を持たない。
3. The areka shall `IShioriFactory`・`IShiori`・`IShioriHost` の定義と実装（`InProcHost` を含む）を、本番のコードにも試験のコードにも持たない（`crates/pilot/examples/` の先進坑の測った時点の記録は除く）。
4. When 撤去の後にワークスペース全体を全ターゲットで検査したとき, the areka shall 撤去の前に無かった警告（未使用の依存の警告を含む）を出さない。
5. If 撤去によって使われなくなった依存（COM の面と同じプロセスでの DLL の読み込みのためだけに入っていた依存）が残るとき, the areka shall それを外し、撤去の前に無かった警告を検査・lint のどちらにも出さない。
6. The areka shall workspace の `Cargo.toml`（members は `crates/*`）を、クレートを消すために書き換えない。

### Requirement 2: 同じプロセスで SHIORI を動かす道を持たない

**Objective:** As a areka の開発者, I want 本体のプロセスに SHIORI の DLL を読む道が無くなること, so that SHIORI の実体がどの版でも別プロセスで動くという決定がコードの上でも 1 通りになる

#### Acceptance Criteria

1. The areka shall SHIORI の結線の選択肢を、helper（本番）と差し替え口（試験の偽の SHIORI）の 2 つだけにする（同じプロセスに SHIORI の DLL を読む選択肢を持たない）。
2. The areka shall 同じプロセスで SHIORI を動かすことを選ぶ設定の項目・descript.txt の項目・環境変数を持たない。
3. While ゴーストが起動・動作・終了している, the areka の本体のプロセス shall SHIORI の DLL を読み込まない（SHIORI の実体は helper の別プロセスで動く）。
4. The areka shall helper の結線と差し替え口の結線の振る舞い（起動・要求・終了・受け側への結線・失敗の記録）を変えない。
5. When 結線の選択肢を全部数える試験（`boot_config_ghost_wiring_tests.rs`・`boot_config_module_policy_tests.rs`）が走るとき, the areka shall 残る 2 つの選択肢だけを数えて緑で通る。
6. The areka shall 同じプロセスで SHIORI を回すのを試験の道具に限り、その道具（helper の中身を試験のプロセスで回す `crates/areka-shiori-client/tests/v4_inproc.rs`）を本 spec で変えない。

### Requirement 3: 消す試験が固めていたことを先に引き継ぐ

**Objective:** As a areka の開発者, I want 消す試験が固めていたことが残る道の試験で固まっていると確かめてから消すこと, so that 撤去で檻が黙って減らない

#### Acceptance Criteria

1. The 撤去の作業 shall 消す試験の一本一本について「何を固めていたか」と「撤去の後にそれを固める試験」の対応を、試験を消す前に表にする。
2. The 撤去の作業 shall COM の面・同じプロセスの道にしか無いもの（`IShioriHost` のプロパティ・`Raise`・`Complete`・HRESULT の写し・`shiori_factory` の解決・相対パスの DLL の断り）を、対象ごと消えるので「引き継がない」と対応の表に書く。
3. When 対応の表に DLL の境目を越える起動〜挨拶〜正常な終了が挙がるとき, the areka shall それを試験用の v4 DLL と実際の helper の道の試験で固めている状態にする。
4. When 対応の表に SHIORI の DLL が見つからない・正しくないイメージで読めないときの起動の失敗が挙がるとき, the areka shall helper の道で、その起動が失敗として返り、記録に残ることを試験で固めている状態にする。
5. When 対応の表に応答の読み分け（200＋`Value`・`Value` の無い 200・204・400／500・`ErrorLevel` 付きの 200・読めない応答）が挙がるとき, the areka shall それを helper の道または共通の読み手の試験で固めている状態にする。
6. When 対応の表に DLL の境目に依らないこと（実採取の emo2 の初回起動の挨拶が演出の列へ全順序で写ること・その一周の交信の列）が挙がるとき, the areka shall それを境目に依らない道（差し替え口の偽の SHIORI）の試験で、演出の列と交信の列の両方を固め続ける。その試験は、`inproc_fixture.rs` のうち emo2 の実物のシェルでゴーストを組む部分を名前を変えて残したものを使う。
7. If 対応の表に、撤去の後に固める試験が無い項目が残るとき, the 撤去の作業 shall その試験を消す前に、残る道で同じことを固める試験を足す。
8. When 撤去の後に全体の試験を回したとき, the areka shall 撤去の前に緑だった試験（消した試験を除く）をすべて緑で通す。

### Requirement 4: 採取の道具の出力の形の拠り所を移す

**Objective:** As a areka の開発者, I want 実機の応答を採る道具の出力の形の拠り所が、撤去の後も在る場所を指すこと, so that 採った応答を試験の資料へそのまま置けることが撤去の後も確かめられる

#### Acceptance Criteria

1. The areka shall `snapshot_capture_test.rs` の採取（実 pasta 越し・環境変数 `AREKA_SHIORI_PASTA_DLL` と `AREKA_SNAPSHOT_OUT` の両方があるときだけ動く）と、出力の形を作る純関数の試験を、撤去の後も今と同じに動かす。
2. The areka shall 出力の正準の形（`SHIORI/3.0 200 OK`＋`Charset: UTF-8`＋`Value`、または 204）の拠り所を、消える `crates/shiori4-testdll/snapshots/` でなく撤去の後も在る場所に置く。凍結した初回起動の挨拶の応答（今の `crates/shiori4-testdll/snapshots/OnFirstBoot.txt`）を `crates/areka-ghost/tests/ghost/` の下の試験の資料へ移し、要件 3.6 で引き継ぐ試験と採取の道具の両方がそのファイルを拠り所として指す。凍結した応答に `PROVISIONAL` の印が無いことを確かめる試験も一緒に移す。
3. The areka shall 撤去の後に、消えたファイル・消えたクレートを拠り所として名指しする記述を試験のコードと注記に残さない。

### Requirement 5: 封筒（`_shared.toml`）を v4 のペイロードに書き換える

**Objective:** As a SHIORI を書く第三者, I want SHIORI の契約の文書が実際に流れる形（SHIORI/3.0 のヘッダ部分）を述べること, so that 紙の契約と実際に流れるものの食い違いが無くなる

#### Acceptance Criteria

1. The SHIORI の契約の文書（`doc/shiori/fragments/_shared.toml`） shall `[envelope]` を「v4 のペイロードは SHIORI/3.0 の要求・応答のヘッダ部分で、正本は shiori4」と述べる形にし、JSON-RPC 2.0 の封筒（`method`・`params`・`id`・バッチ）と `IShiori`／`IShioriHost` への写しを述べない。
2. The SHIORI の契約の文書 shall v4 のペイロードと host-protocol の細部を写さず、shiori4 の文書を名前で指す。
3. The SHIORI の契約の文書 shall `[meta]` のうち COM の面と UTF-16（HSTRING）を内部の表現とする記述を、v4（UTF-8）と食い違わない記述にする。
4. The SHIORI の契約の文書 shall イベントと資源の目録（446 項目・`events/`・`resources/`）・`[mapping]`・`[reserved_headers]`・`silence_ruling` の中身と、`_manifest.toml` の並びを変えない。
5. When 撤去の後に ukadoc-survey を回したとき, the ukadoc-survey shall 撤去の前と同じ結果を出す（ukadoc-survey は `doc/shiori/fragments/` を読まない。その入力の `doc/ukadoc-coverage/` は、要件 7.3 の台帳の `note` の文のほかは触らない。`note` は判定にも出力にも使われない）。
6. The SHIORI の契約の文書 shall `doc/shiori/fragments/` のフォルダの名前とファイルの名前を変えない。

### Requirement 6: COMPAT §5 を C ABI の SHIORI4 で書き直す

**Objective:** As a SHIORI を書く第三者と areka の開発者, I want 互換アーキテクチャの台帳の SHIORI ホスティングの節が今の作りを述べること, so that 台帳を読んで SHIORI の書き方と areka の読み方を決められる

#### Acceptance Criteria

1. The `doc/COMPAT_ARCHITECTURE.md` §5 shall 「SHIORI4 は shiori4 の C ABI（v4 のペイロード＝SHIORI/3.0 のヘッダ部分・UTF-8）」「SHIORI の実体はどの版でも別プロセスの helper で動き、本体のプロセスは SHIORI の DLL を読まない」「v4 の DLL と過去互換の SHIORI/3.0・2.x の DLL（32bit を含む）を helper の道に並べ、読み込みの後の判定で話し方を分ける」と述べる。
2. The `doc/COMPAT_ARCHITECTURE.md` §5 shall 「内部唯一 ABI＝`IShiori`（COM・HSTRING/UTF-16）」「in-proc COM 直結」「`IShioriHost` による push」「プロセス内の HSTRING の取り回し」を今の作りとして述べない。
3. The `doc/COMPAT_ARCHITECTURE.md` §5 shall SHIORI4 の ABI と host-protocol の中身を写さず、shiori4 を正本として名前で指す。
4. The 撤去の作業 shall COMPAT の §5 の外では、§7 の SHIORI の 1 行（`IShiori`／`IShioriHost` のメソッド面）と、§8 の「プロパティの名前の英字の大小」の行の `InProcHost`（`shiori_inproc.rs`）を名指す 1 文だけを直し、§8 のほかの行には触らない。
5. The 撤去の作業 shall `doc/COMPAT_ARCHITECTURE.md` のファイルの名前を変えない。

### Requirement 7: 今の作りを述べる文書と注記を撤去にそろえる

**Objective:** As a areka の開発者, I want 撤去の後に、今の作りを述べる文書と注記が消えたクレートと道を今あるものとして述べないこと, so that 読む人が存在しない道を探さない

#### Acceptance Criteria

1. The `.kiro/steering/roadmap.md` の技術の要約 shall 「SHIORI4 は C ABI の shiori4」「SHIORI の実体はどの版でも別プロセスの helper」と述べる（すでに述べているなら変えない）。
2. The `.kiro/steering/roadmap.md` の今の作りを述べる所（制約の「32bit 可搬性の適用範囲＝`areka-shiori-*`／`shiori-abi`」・areka-shiori-client の列の表の触るファイルの `shiori_inproc.rs`・覚え書きの「`IShiori` in-proc（`InProc` の SHIORI を外から終わらせる手を決める）」の宿題） shall 消えたクレートと同じプロセスの道を今あるものとして述べず、決定 3 と食い違わない記述にする。計画の行（ウェーブ編成の表・席・台帳・注で本 spec を名指す行）は、完了のときのロードマップの更新に任せる。
3. The steering（`structure.md`・`tech.md` の 32bit 可搬性の範囲と「SHIORI は内部唯一 ABI=`IShiori`」の記述・`logging.md`）・`README.md`・`crates/areka-shiori-client/README.md`・`crates/pilot/README.md` の本番のクレートの並び・`doc/shiori/README.md`・網羅台帳 `doc/ukadoc-coverage/ledger/assets.toml` と `ledger/shiori.toml` の備考 shall `shiori-abi`・`shiori4-testdll`・`IShiori`・同じプロセスの道を今あるものとして述べない。`doc/README.md` の `doc/shiori/fragments/` を「道具が読む」とする記述は、読むコードが無い事実と食い違わない記述にする。
4. The 残るコードの注記（`areka-ghost` の `shiori_wiring.rs`・`tests/ghost/recorder.rs`・`tests/ghost/spine_e2e_test.rs`・`tests/ghost.rs`・`Cargo.toml`、`areka-shiori-client` の `client.rs`・`request_headers.rs`・`charset.rs`、`areka-shiori-host` の `shiori_proxy.rs`、kanade の `shiori/probe.rs`・`shiori/real.rs`） shall 消えた同じプロセスの道とクレートを名指ししない。
5. The 撤去の作業 shall 注記の直しで、コメントの規律（`.kiro` の spec・要件の番号・タスクの番号を書かない・変えた経緯を書かない）に従う。
6. The 撤去の作業 shall 履歴の文書（`roadmap-history.md`・`completed/` の spec・`doc/archive/`・`doc/roadmap-overview-2026-10-16.html`）と `doc/ideas/`（着想の記録）を書き換えない。`doc/ukadoc-coverage/` の調査文書（`briefing.md`・`linkage.md`・`roadmap-draft.md`）の「`IShiori` の in-proc 化」は持ち主の `coverage-roadmap-refresh` へ申し送り、本 spec では書き換えない。
7. When 撤去の後に、消えたクレートの名前・`ShioriWiring::InProc`・`InProcHost`・`shiori_inproc`・`inproc_connect`・`IShiori`・`in-proc` をリポジトリ全体で検索したとき, the areka shall 要件 7.6 の履歴の文書と申し送った調査文書・`.kiro/specs/` の spec の文書・`.kiro/steering/roadmap.md` の計画の行（要件 7.2）・`crates/pilot/examples/` の先進坑の測った時点の記録（`q6-com` の注記・README の表・`REWRITE_TABLE.md`・`q9-api-count` の名前の一覧）・試験用の v4 DLL の指紋の形の試験の見本の文字列（`crates/areka-shiori-testdll-v4/src/locate_tests.rs` の `shiori_abi`＝cargo の記録の写しで、クレートの有無に依らず通る・`shiori4-api` の持ち物）のほかに当たりを出さない。

### Requirement 8: 今ある動きを変えない

**Objective:** As a areka の利用者, I want 撤去の前と後でゴーストの起動・会話・終了が変わらないこと, so that 後始末が見える振る舞いに漏れない

#### Acceptance Criteria

1. The areka shall helper の道（v4 の DLL・SHIORI/3.0 の DLL・SHIORI/2.x の DLL・32bit の DLL）でのゴーストの起動・要求・終了と、SHIORI からの問い合わせ・post・log への答え方を変えない。
2. The areka shall 起動の設定（ゴーストの DLL を読む・読まないの決め）から選ばれる結線を変えない。
3. The 撤去の作業 shall `multi-ghost-runtime` が触るファイル（brief の「棚卸㊽の再測定」と roadmap の「ウェーブ編成」に挙がるもの）に触らない。
4. The 撤去の作業 shall shiori4 の ABI・host-protocol・試験用の v4 DLL・helper・IPC の札・本体の受け側・kanade の待ちの列の振る舞いを変えない。

## 要件討議で決めたこと（2026-12-04・全議題を推奨案で承認）

1. 採取の道具の出力の形の拠り所: 凍結した `OnFirstBoot.txt` を `crates/areka-ghost/tests/ghost/` の下へ移し、引き継ぐ試験と採取の道具の両方が指す。`PROVISIONAL` の印が無いことの試験も移す（要件 4.2）。
2. 実採取の emo2 の挨拶の全順序の釘: 差し替え口の偽の SHIORI で引き継ぐ（演出の列と交信の列）。`inproc_fixture.rs` のゴーストを組む部分は名前を変えて残す（要件 3.6）。
3. 先進坑: `crates/pilot/examples/` の測った時点の記録は書き換えない。今の姿を述べる `crates/pilot/README.md` の本番のクレートの並びだけ直す（要件 1.3・7.3・7.7）。
4. `_shared.toml` の `[meta]`: COM・UTF-16 の記述も直す（要件 5.3）。
5. COMPAT: §5 に加え §7 の SHIORI の 1 行と §8 の `InProcHost` を名指す 1 文を直す（要件 6.4）。
6. `roadmap.md`: 今の作りを述べる 3 か所と `tech.md` の同じ文を直し、計画の行は完了のときの更新に任せる（要件 7.2・7.7）。
7. 直す文書と注記の範囲: 要件 7.3・7.4 の並びへ足した所を本 spec で直す。`doc/ukadoc-coverage/` の調査文書は `coverage-roadmap-refresh` へ申し送る。検索語に `IShiori`・`in-proc` を足す（要件 7.3・7.4・7.6・7.7）。
