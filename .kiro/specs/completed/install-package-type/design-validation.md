# 設計の検証: install-package-type

- 日付: 2026-12-23
- 対象: `design.md`・`requirements.md`・`research.md`
- 方法: `kiro-validate-design` の手順で、設計の主張をソースと突き合わせた。Linux のクラウドのセッションなので、**本物のクレートのビルドとテストは走らせていない**。所有権と借用だけは、`design.md` の型を写した小さな模型を `rustc`（2024 エディション）でコンパイルして確かめた。
- 判定: **GO**（下の重要な指摘 3 件を `design.md` に直してからタスクへ進む）

## 要約
書庫を 1 回だけ検証し、中身ごとの `NarArchive` へ移して分ける形は、今の作りに合っている。単体の書庫の動きを変えずに実装できる見込みがある。直すべき所は 3 件あるが、どれも置き場・尋ねる条件・検査の位置を書き直せば済み、骨組みは変わらない。

## 重要な指摘

### 🔴 指摘 1: `areka-nar` の記録を `package.rs` から出すと、今のテストが赤になる
- **問題**: `lib_tests.rs` の `only_the_public_surface_writes_records` は、`src/` の本番のファイルを毎回数え直し、`tracing::` を綴るのは `lib.rs` だけ、`tracing::error!` は `lib.rs` に 1 つだけと決めている。設計は `OpenedNar` を `package.rs` に置き、`warnings` を「`warn!` で出す」、中身の断りを「中身を作った所で出す」と書くが、この見張りに触れていない。
- **影響**: 字面どおりに書くと全体テストが止まる。見張りをゆるめて通すと、「失敗の記録は 1 回」という約束も弱くなる。
- **直し方**: 「`tracing::` は `lib.rs` にだけ置く。`package.rs` は `lib.rs` の `log_failure`（`content` を受ける形）と、警告を出す関数を呼ぶ」と書く。`inflate_entry(` の呼び出しも `lib.rs` に 1 つだけと決まっている（`the_inflate_call_appears_once_outside_its_definition`）ので、`read_entries` も `lib.rs` に残す。
- **要件**: 1.5・1.7・7.1
- **設計の所**: 「`areka-nar`」の「守る事」・「変えるファイル」

### 🔴 指摘 2: `exit_started` が `FirstExit` だけを見ると、「すべて終了」の最中に警告の画面が出る

> 今の形: `SeatClosing` と `app_ending` は `areka-interface/src/seat_closing.rs`。

- **問題**: ゴーストが 2 体以上のとき、「すべて終了」は `SeatClosing` の `all` を立て、席ごとに別れの台詞を待つ。`FirstExit` が World に入るのは、最後の席が止まって `quit_app` を呼んだときである。依頼の席が先に降りると口が閉じ、窓口は「終了ではない」と答える。
- **影響**: 終了の最中に画面が出る。「areka が動き続ける」ときだけ画面を出す要件 3.8 に合わない。設計の未決 3 は、知らせが届く直前の一瞬だけを挙げている。この場合は、残りの席が別れの台詞を終えるまで続く。
- **直し方**: `areka-session` の `seat_closing` にある `refusal_all` は、`FirstExit`・`app_ending`・`all` の 3 つを見る。これを `pub` の関数（例 `is_app_closing(world) -> bool`）で開き、`DeskAsk::ExitStarted` の答えに使う。「変えるファイル」に `seat_closing.rs` を、`desk_exit_tests.rs` に「すべて終了の途中」の 1 件を足す。
- **要件**: 3.7・3.8
- **設計の所**: 「足す口（`InstallPorts`）」・未決 3

### 🔴 指摘 3: 中身の `install.txt` に、長さの上限（1 MiB）が掛からない
- **問題**: 「開く順」の 1 は、`install.txt` の場所と長さの検査を前半（`read_entries`）に入れる。中身が通るのは後半（`parse_manifest` と `descript.txt` の検査）だけなので、検査は最上位の 1 枚にしか掛からない。
- **影響**: 単体なら `UnsupportedEntry`（`TooLarge`）で断る中身が、束ねると通る。この上限は「警告の数を縛るため」に在り、外れると記録がふくらむ。
- **直し方**: 長さの検査を後半へ移し、単体・パッケージの最上位・中身の 3 つに同じ関数を通す。`is_package` で復号する前に掛ける。`package_tests.rs` に「1 MiB を越える中身だけが断られ、ほかは入る」を足す。
- **要件**: 2.1・1.6
- **設計の所**: 「開く順」の 1・2・6

## 良い点
- **変わりうる所の閉じ込め方**: 続けるか（`onward`）・時点（`announce.rs`）・順（`order_contents`）が互いを知らない。SSP の測定の結果ごとに、直す所が表になっている。
- **値 1 つで決める形**: 消す判断・`callghost`・`bootghost`・画面・記録・`OnInstallCompleteAll` が、どれも `PackageEnd` から決まる。旗が無いので食い違わない。

## 確かめた結果

| 確かめた事 | 結果 |
|---|---|
| 所有権と借用 | 成り立つ。`NarPackage` の中身の移動・途中で抜けた後の残りの回収・`run_content` への書庫の受け渡しを、模型でコンパイルできた |
| 単体の書庫のイベントの順と Reference | 変わらない。失敗・断り・拒否は、今も記録の直後に送る。締めで口が閉じても飛ばした同梱の警告を出す順も、`run_content` が値を返す形で保てる |
| 単体の書庫の記録の欄 | 変わらない。`None` の欄は記録に出ない。変わるのは `install_abandoned` の文だけで、文を見るテストは無い |
| `exit_started` で止まらないか | 止まらない。終了の側が待つのは「書いている最中」の門だけで、尋ねるのは書く段の外である。`begin_close` の後は返信端が落ち、窓口がもう回らなくても背景のスレッドは join されない |
| `ArchiveEnd` の `match` | 本番は `run_order`・`end_word`・`decide_call_ghost` の 3 か所と、`sources_to_delete` の `matches!`。設計が全部を挙げている |
| `RefuseReason` の `match` | `failure_word` だけ。15 種を数えるテスト（`error_tests`・`lib_vocabulary_tests`・`judge_tests`）も設計が挙げている |
| 起動の前の「消す → 画面」の順 | 正しい。消した結果を確かめてから 1 回だけ出せる |
| `bootghost` の道 | 主張どおり。`Pointed::Name` は記憶を読まず、並びの復元が空になり、写しと次の起動のための記憶は働く。`main.rs` は経路 `Argv` しか見ない |
| ファイルの行数の見張り（1,000 行） | 超えない見込み |

## 軽微な指摘

| # | 指摘 | 直し方 |
|---|---|---|
| 1 | `FakePorts`・`Call`・`run_one` は `pub(super)` で、`procedure` の外から見えない。`package.rs` の子に置く `package_tests` などから使えない | `pub(in crate::install)` へ広げると「変えるファイル」に書く |
| 2 | 最上位の利用条件の知らせで口が閉じると、`run_package` は `Closed` を返して `Abandoned` になり、扱わなかった中身の名前が記録に残らない | このときも全部を `unhandled` にして `install_package_done` を残してから返す |
| 3 | 最後の中身が入らなかったとき、門の名前がその中身のまま残る。締めの返事か画面を待つ間に終了が始まると、扱い終えた中身が `exit_wait_abandoned` に載る | 中身を全部扱い終えたら門の名前を手放す（口をもう 1 つ足すか、`begin_content` に「終わり」を渡せるようにする） |
| 4 | イベントの定数を `announce.rs` へ移すと、網羅台帳 `shiori.toml` の 8 か所の「`crates/areka/src/install/procedure.rs`」が古くなる。同じ台帳の「拒否の 15 種」も 16 になる | 「変えるファイル」に `shiori.toml` を足す |
| 5 | 台帳の検査は、`implemented` の行に、ソースの `// ukadoc:` の URL を求める。`bootghost` の行を実装済みにするには URL の行が要る | `PACKAGE_KEYS` の上に `bootghost` の URL を書き、`ON_*` の URL の行も定数と一緒に移すと書く |
| 6 | `after_package` は `&PackageEnd` を受けるが、`items()` は `ArchiveEnd` にしか無い。`completed` は `&[InstalledItem]` を受けるので、`Vec<&InstalledItem>` のままでは渡せない | `items()` と `completion()` を `PackageEnd` に置き、`ArchiveEnd` から呼ぶ。渡す前に複製すると書く |
| 7 | 起動の前の口は、覚えた中身のフォルダ名を次の書庫で消すと書いていない。`install_refused_no_ghost` も、`content` を足す記録の表に無い | `begin_archive` で消すと書き、表に足す |

## 最終の評価
**GO**。要件の全部に実現する所があり、単体の書庫を変えない道もソースで確かめられた。重要な指摘 3 件は、どれも設計の数行の直しで閉じる。

**次にする事**
1. 設計の討議で、重要な指摘 3 件と軽微な指摘 7 件を `design.md` へ反映する。
2. `/kiro-spec-tasks install-package-type` でタスクを作る。
