# Implementation Plan

> **始める条件**: タグ `v0.4.0` が打たれていること。文書だけのウェーブで書いた計画なので、始める前に `/kiro-validate-design msix-package-build` で今のコードとのずれを確かめて直す。
>
> **測ってから作る**: タスク 1 は Windows の実機で測る。結果は `research.md` に「W の番号・測った値・Windows の版」の形で書き足す。仮の答えと違ったら、設計の「Windows で測る値」の表の「直す所」を先に直す。⚠ の付いた 4 つ（W1 の arm64・W4・W6・W10）が外れたら、そこで止めて開発者に報告する。
>
> **開発者の手が要る所**: 証明書を `LocalMachine\TrustedPeople` へ入れる・WACK を回す・Windows Sandbox を有効にする、の 3 つは管理者権限が要る。その手前で止まり、打つコマンドを示して頼む。
>
> 測るときに作る物は全部 `target\` の下に置く。手で作った証明書とその信頼は 1.2 から 1.4 まで使い、1.4 の終わりに片付ける。W5 はどちらの答えでも直す所が無いので測らない。W2・W8・W14 は `msix-store-release` で、W7 は `msix-app-identity` で分かる。どのスクリプトも、注釈の外の文字は ASCII だけで書く。

- [x] 1. 実機で測り、雛形を固める
- [x] 1.1 マニフェストの雛形と PRI の設定を置き、手で包めることを確かめる
  - 先に、Windows SDK の `makeappx`・`makepri`・`signtool` と、WACK の `appcert` が在ることを確かめる。無ければ開発者に導入を頼む
  - Windows Sandbox（`WindowsSandbox.exe`）が在ることも確かめる。無ければ、1.4 までに有効にして再起動するよう開発者に頼み、待たずに先へ進む
  - 設計の ManifestTemplate のとおりに雛形を、IconAssets のとおりに `makepri` の設定を `dist/msix/` に置く
  - 今の `package.ps1` が作った中身を `target\` の下へ写し、手で値と絵を入れて `makepri` と `makeappx` で x64 と arm64 の `.msix` と束を作る。x64 からは arm64 の補助 exe を外す
  - W13（雛形を断らないか）・W11 の PRI が作れるか・W10 の `makeappx` の分（日本語のファイル名が通るか）を測る
  - 手で作った束が `target\` の下にでき、3 つの結果が `research.md` に在る
  - _Boundary: ManifestTemplate, IconAssets の設定_
  - _Dispatch: standard — 道具の断りの文を読んで雛形を直す_
  - _Requirements: 2.1, 2.2, 2.3, 2.4, 2.5, 2.6, 2.7, 6.2_

- [x] 1.2 手で署名して入れ、別名と記憶と PowerShell の部品を測る
  - 依存のフレームワーク（Windows App Runtime と VCLibs）の `.msix` を x64 分そろえ、`target\` の下に置く（1.4 でも使う）
  - 手元用の自己署名の証明書を、設計の LocalSign と同じ Subject と FriendlyName で作って署名し、開発者に信頼の追加を頼んでから、依存と一緒に入れる
  - W3（1 つの Application に別名 2 つ）・W4（別名で起こした中継の標準入出力）・W9（記憶を残して外せるか）・W11 のタスクバーの見た目・W15（PowerShell 7 から `Appx`・`PKI` を使えるか）・W17（署名した証明書を読めるか）を測る
  - スタートメニューの項目が 1 つだけで、2 つの別名がそれぞれの exe を起こすことを見る
  - 6 つの結果が `research.md` に在り、手元用のパッケージが外れている。証明書・その信頼・署名済みの物は 1.4 まで残す
  - _Dispatch: standard — 中継へ MCP の要求を流すなど、測り方を組む_
  - _Requirements: 2.2, 2.3, 7.1, 7.3, 7.5_

- [x] 1.3 手で WACK を回し、混ざった CPU 種別の結果と報告書の形を測る
  - 1.2 の署名済みの物を開発者に管理者の窓で回してもらい、W1（x64。arm64 は arm64 の機械が在るときだけ）・W10 の WACK の分・W12（報告書の XML の形）を測る
  - arm64 を測れなければ、測れなかったと書いて先へ進む
  - 報告書の要素の名前と、合格・警告・不合格の書き方が `research.md` に在る
  - _Dispatch: mechanical — 決まったコマンドを回して結果を書き写す_
  - _Requirements: 6.1, 9.1, 9.2_

- [x] 1.4 手で Windows Sandbox を開き、窓が出るかと権限を測る
  - 1.2 でそろえた依存の `.msix` を、署名済みの物と一緒に読むだけのフォルダで渡す
  - W6（vGPU の有り無しの両方でゴーストの窓が開くか）・W16（起動のコマンドが管理者の権限で動くか）・起動からトークまでの秒数を測る
  - 2 つの結果と秒数が `research.md` に在り、待つ時間の仮の値（90 秒・600 秒）を直すかどうかが書かれている
  - 終わりに、手元用のパッケージと証明書が `CurrentUser\My` にも `LocalMachine\TrustedPeople` にも残っていない（後者は開発者に消してもらう）
  - _Dispatch: standard — 中で止まった所を割り当てたフォルダへ書き出して調べる_
  - _Requirements: 8.1, 8.2_

- [x] 2. 土台: 今のスクリプトを、中身を変えずに使える形へ直す
- [x] 2.1 後始末と前の物の削除を、消せないファイルが在っても最後まで進める
  - 設計の「失敗と完成」のとおり、完成品を先に消し、1 つずつやり直し、残った物の絶対パスを印字する。終了コードは変えない
  - `preflight` の前の物の削除も、残り全部を試してから止まる形にする
  - 掴んだままのファイルを 1 つ混ぜた検査を `package.selftest.ps1` に足す
  - `tools/package.ps1 -SelfTest` が、今の項目を変えずに全部通る
  - _Boundary: PackageSteps_
  - _Dispatch: standard — 途中の失敗でも後始末を最後まで進める_
  - _Requirements: 1.8_

- [x] 2.2 zip・PE・起動の記録を読む関数を、ほかのスクリプトからも読み込めるファイルへ移す
  - 設計の Modified Files に挙げた関数と定数だけを `tools/package-common.ps1` へ移し、中身は変えない。版を `2.2.0` に上げ、ヘルプの較正値の置き場を書き直す
  - `tools/package.ps1 -SelfTest` と `tools/encoding-check.ps1` が通る
  - 実機で指定なしの `-Arch all` を変更の前と後に回し、zip の項目の並びが同じで、違うバイトは `BUILD-INFO.txt` と exe だけである
  - _Boundary: PackageCommon_
  - _Dispatch: mechanical — 移す物の一覧を設計が与える_
  - _Requirements: 1.1, 6.3_

- [x] 2.3 原画を縮める所を、共通の関数に取り出す
  - 縮めて渡されたパスへ書く所だけを `tool-common.ps1` へ移し、一時の名前・上書きしない移動・`OK`／`FAIL` の行は `app-icon.ps1` に残す
  - `tools/app-icon.ps1 -SelfTest` が、今の項目を変えずに通る
  - _Boundary: IconAssets の `Save-ScaledPng`_
  - _Dispatch: mechanical — 今の描き方をそのまま移す_
  - _Requirements: 6.2_

- [ ] 3. 判定と値の関数（Windows SDK なしで検査できる物）
- [x] 3.1 版の変換と、要る Runtime の読み口を、自動テストの入れ物と一緒に作る
  - `tools/msix-common.ps1` と `tools/msix.selftest.ps1` を置き、`package.selftest.ps1` が読み込んで検査の表に足す
  - 版は 1 か所の式で `X.Y.Z.0` にし、接尾辞つきと 65535 を超える数字を断る
  - Runtime の名前と版は本物の 2 つの Rust のファイルから読み、ちょうど 1 件でなければ止まる
  - 設計の「版の変換」と「Runtime の口」の項目が、マニフェストとの名前の一致（3.3 で足す）を除いて `tools/package.ps1 -SelfTest` で通る
  - _Boundary: MsixVersion, RuntimeReader, MsixSelfTest_
  - _Dispatch: standard — 正規表現の許す揺れと断る形を決める_
  - _Requirements: 4.1, 4.3, 4.4, 5.1, 5.2, 5.3, 5.4, 5.5, 6.7_

- [x] 3.2 Identity の値を決めて検査する
  - 引数・環境変数・手元用の値の順で決め、一部だけ・空の引数・形の誤りを、値を出さずに名前だけで知らせる
  - 設計の「Identity」の項目が全部通り、追跡するファイルにストアの値が 1 つも無い
  - _Boundary: MsixIdentity_
  - _Dispatch: mechanical — 順序と決まりの表を設計が与える_
  - _Requirements: 3.1, 3.2, 3.3, 3.4, 3.6, 6.7_

- [x] 3.3 雛形からマニフェストを作る
  - 1 つの雛形の印を全部差し替え、値を XML として逃がす。印が残るか XML として読めなければ止まる
  - x64 と arm64 の違いが CPU 種別だけであることなど、設計の「マニフェスト」の項目が全部通る
  - 作ったマニフェストの依存の名前と版が、本物の 2 つの Rust のファイルから読んだ値と一致する検査が通る
  - _Boundary: ManifestTemplate の `New-MsixManifest`_
  - _Dispatch: mechanical — 関数の形とテストの値を設計が与える_
  - _Requirements: 2.1, 2.4, 2.5, 2.6, 2.7, 2.8, 5.1, 5.4, 6.7_

- [x] 3.4 MSIX 用の絵 18 枚を、今のアイコンから書き出す
  - 3 枚は原画から縮め、15 枚は今ある寸法ごとの絵を写す。W11 で PRI を使わないと決めたら 3 枚だけにする
  - 書いた枚数と、名前どおりの寸法を見る検査が通る
  - _Boundary: IconAssets_
  - _Depends: 2.3_
  - _Dispatch: mechanical — 絵の一覧を設計が与える_
  - _Requirements: 6.1, 6.2, 6.7_

- [x] 3.5 `.msix` の中身を、判定済みの zip と突き合わせる
  - 項目の名前を復号し、外す一覧・管理用のファイル・絵を足し引きして過不足とバイトを比べる（判定 M1〜M3）。否は全部返す
  - 設計の「中身の検査」のうち、合格の組・欠け・余計・1 バイト違い・x64 に arm64 の exe・署名のファイル・日本語の名前の項目が通る
  - _Boundary: MsixCheck の中身の判定_
  - _Depends: 2.2_
  - _Dispatch: standard — 符号化された名前と空のフォルダの扱いを組む_
  - _Requirements: 1.4, 1.10, 2.5, 6.1, 6.3, 6.6, 6.7_

- [x] 3.6 `.msix` のマニフェストを読み戻して判定する
  - 判定 F1〜F7 を作り、否を全部返す
  - 権限の追加・別名の指す exe の違い・見える項目が 2 つ・絵の欠けが否になり、3.3 の作ったマニフェストが合格する
  - _Boundary: MsixCheck のマニフェストの判定_
  - _Dispatch: standard — 名前空間を含めて XML を読む判定を 7 つ組む_
  - _Requirements: 2.1, 2.2, 2.3, 2.4, 2.5, 2.6, 2.7, 6.4, 6.6, 6.7_

- [x] 3.7 束と提出用のファイルを読み戻して判定する
  - 判定 B1〜B3 を作り、否を全部返す
  - 片方の欠け・版の違い・中身の違う提出用が否になり、否が 2 つあれば 2 つとも返る
  - _Boundary: MsixCheck の束の判定_
  - _Dispatch: mechanical — 判定の表と要素の名前を設計が与える_
  - _Requirements: 4.2, 6.5, 6.6, 6.7_

- [x] 3.8 Windows SDK の道具と、依存のフレームワークを選ぶ
  - 道具は、版の新しい順に今の機械の CPU 種別のフォルダを見る。パッケージの読み取りは束と `.msix` の両方を受ける
  - 依存は、ファイルの名前でなくマニフェストの名前・CPU 種別・版で選び、足りない物の名前と要る版を返す
  - 偽のフォルダと偽のパッケージで、版の不足・CPU 種別の違い・一番新しい物・道具が無いとき・版でない名前のフォルダ（`x64`・`x86`）が混ざったときの検査が通る
  - _Boundary: SdkTools, FrameworkFiles_
  - _Dispatch: standard — 束の中の `.msix` を開いて読む_
  - _Requirements: 1.7, 7.4, 7.6, 8.3, 6.7_

- [ ] 3.9 Sandbox の記録と WACK の報告書から合否を読む
  - Sandbox は、写したログから要件の 3 つの条件だけを今の起動の判定で読む。WACK は、1.3 で確かめた形から全体の結果と、不合格・警告の項目を読む
  - どちらも自動テストから読めるように `tools/msix-common.ps1` に置く
  - 合格・各条件の否、合格・警告・不合格・壊れた報告書の検査が通る
  - _Boundary: LocalSandbox の判定, LocalWack の読み取り_
  - _Depends: 1.3, 2.2_
  - _Dispatch: standard — 実物の報告書に合わせて読み取りを組む_
  - _Requirements: 8.2, 9.2, 9.3, 6.7_

- [x] 4. `package.ps1` に MSIX の段をつなぐ
- [x] 4.1 指定と前提の検査と、前の物の削除を足す
  - 引数 4 つと、Identity → 版 → Runtime → 道具の順の検査を足す。外れたら、ビルドも削除も始めずに終了コード 3 で止まる
  - 完成品の名前を 1 か所で決め、`-Msix` の回だけ、同じ種類の前の `.msix`・束・提出用を消す
  - `-Msix` なしで Identity の引数を渡す検査が `-SelfTest` で通り、`-Msix` なしの回は SDK を探さない
  - _Boundary: PackageSteps_
  - _Depends: 2.1, 3.1, 3.2, 3.8_
  - _Dispatch: standard — 今の前提の検査の並びに順序を守って差し込む_
  - _Requirements: 1.1, 1.6, 1.7, 3.1, 3.2, 3.3, 3.4, 3.5, 4.4, 4.5, 5.5_

- [x] 4.2 CPU 種別ごとに配置・包み・検査をし、`.msix` を完成させる段を足す
  - 配置に中身・マニフェスト・絵・PRI を置き、問いかけの出ない指定で包み、3.5 と 3.6 の判定に掛ける。署名はしない
  - 最後の段で、zip に続けて `.msix` を移し、移した物を 1 つずつ後始末の一覧に入れる
  - 実機で `-Arch x64 -Msix` を回すと、zip と一緒に手元用の名前の x64 の `.msix` が残り、束と提出用を作らなかったことが印字される
  - _Boundary: PackageSteps_
  - _Depends: 1.1, 3.3, 3.4, 3.5, 3.6_
  - _Dispatch: standard — 外の道具の失敗を段の失敗につなぐ_
  - _Requirements: 1.3, 1.4, 1.5, 1.6, 1.8, 1.9, 1.10, 3.5, 6.1, 6.3, 6.4, 6.6_

- [x] 4.3 束と提出用を作り、zip と一緒に完成させる
  - 束にはパッケージの版を必ず渡し、3.7 の判定に掛ける。最後の段に束と提出用の移動を足し、4.2 と同じく後始末の一覧に入れる
  - 手元用のときは提出できないことを印字する。引数・作る物・置き場・終了コードを `Get-Help` の説明に書く
  - 実機で `-Arch all -Msix` を回すと、zip 2 つと MSIX の 4 つがそろい、終了コード 0 で終わる
  - _Boundary: PackageSteps_
  - _Depends: 3.7_
  - _Dispatch: standard — 完成の順と後始末をつなぐ_
  - _Requirements: 1.2, 1.3, 1.6, 1.8, 3.2, 3.5, 4.2, 6.5, 10.5_

- [x] 4.4 包む側の失敗と、今の呼び方が変わらないことを実機で確かめる
  - 3 つの失敗を、ファイルを一時的に書き換えて起こし、終わったら戻す。雛形の要素を壊す／最後の段の `.msix` の移動の直前に例外を足す／道具を探す既定の置き場を無いフォルダにする
  - 前の 2 つでは zip も MSIX も残らず終了コード 1、最後はビルドの前に終了コード 3 になる
  - `-Arch x64 -Msix` で古い束と提出用が消える。指定なしの回は zip と `.sha256` だけを作り、MSIX に触らない
  - 結果が `research.md` に在り、`git status` にほかの変更が無い
  - _Boundary: PackageSteps_
  - _Dispatch: mechanical — 起こす失敗と期待の値をこのタスクが与える_
  - _Requirements: 1.1, 1.3, 1.5, 1.7, 1.8_

- [ ] 5. 手元の確かめのスクリプト
- [x] 5.1 入口と、署名と証明書の片付けを作る
  - `tools/msix-local.ps1` に操作の読み分けと `Get-Help` の説明を置く。まだ無い操作の名前は断る
  - 手元用の Identity の物だけに、写しへ署名する。鍵は書き出せない指定で作り、外に書くのは公開の `.cer` だけにする
  - 信頼が無ければ管理者で打つコマンドを印字する。片付けは、消すコマンドを印字してから自分の証明書だけを消す
  - 実機で `sign` が署名済みの束を `target\` の下に作り、`clean-cert` の後に自分の証明書が残らない。`clean-cert` を先に試し、その後で作り直した証明書を 5.2〜7 で使う。ストア用の名前の物は終了コード 3 で断る
  - _Boundary: LocalEntry, LocalSign_
  - _Depends: 1.2, 3.8, 4.3_
  - _Dispatch: standard — 証明書の見分けと信頼の確かめを組む_
  - _Requirements: 7.1, 7.2, 7.8, 7.9, 10.5_

- [x] 5.2 入れる・入れ直す・外すを作る
  - 署名・信頼・依存を先に全部確かめ、揃わなければ今の物を外さずに終了コード 3 で止まる
  - 同じ版か新しい版が入っていれば、記憶が消えることを印字してから外して入れる（W9 で残せると分かれば、残す形にする）
  - 外す相手は、名前と発行者の両方が手元用と一致する物だけにする
  - 実機で、入れる・同じ版の入れ直し・外すが 1 回ずつの操作で終わり、入れたときに名前と版が印字される
  - _Boundary: LocalInstall_
  - _Dispatch: standard — 外す前の検査と失敗の知らせを組む_
  - _Requirements: 7.2, 7.3, 7.4, 7.5, 7.6, 7.7_

- [x] 5.3 (P) Sandbox の中で入れて起こし、ログを外へ写すスクリプトを作る
  - Windows PowerShell 5.1 で動く書き方にし、設計の 6 つの段ごとに結果を 1 行ずつ外へ書く。失敗した段でも結果のファイルを書いて Sandbox を終わらせる
  - 証明書・フレームワーク・本体の順に入れ、別名で起こし、2 か所の置き場からログを写す
  - `tools/encoding-check.ps1` が通り、1.4 の手で開く形に差し替えて回すと、結果のファイルとログが外に出る
  - _Boundary: SandboxGuest_
  - _Depends: 1.4, 5.1_
  - _Dispatch: standard — 失敗の途中でも結果を必ず外へ出す_
  - _Requirements: 8.1, 8.2, 8.5_

- [x] 5.4 Sandbox を開いて合否を決める操作を作る
  - 開く前に、Sandbox が使えるか・ほかに開いていないか・署名・依存を確かめ、外れたら終了コード 3 と手順を印字する
  - 書ける外のフォルダは結果用の 1 つだけにし、ネットワークは切る。時間切れは最後に進んだ段を印字して終了コード 2 にし、窓は開いたままにする
  - 実機で合格の回が 3 つの条件ごとの合否を印字して 0 で終わり、依存のフォルダを空にした回が Sandbox を開かずに 3 で終わる
  - _Boundary: LocalSandbox_
  - _Depends: 3.9, 5.2, 5.3_
  - _Dispatch: standard — 時間を区切って待ち、外で判定する_
  - _Requirements: 8.1, 8.2, 8.3, 8.4, 8.5, 8.6_

- [ ] 5.5 WACK を回して結果を印字する操作を作る
  - 管理者・対話のセッション・WACK の有無を先に確かめ、外れたら終了コード 3 にする
  - 報告書を `target\` の下に残し、全体の合否と、不合格・警告の項目を印字する。警告だけなら 0、不合格は 2、読めなければ 1 にする
  - 管理者でない窓では回さずに 3 で終わり、開発者が管理者の窓で回すと報告書と要約が出る
  - _Boundary: LocalWack_
  - _Depends: 3.9, 5.1_
  - _Dispatch: mechanical — コマンドと終了コードを設計が与える_
  - _Requirements: 9.1, 9.2, 9.3, 9.4_

- [ ] 6. 手順の文書を書く
  - 設計の PackagingGuide の 7 つの章を `doc/msix-packaging.md` に書く。値の例は架空の物にし、コマンドはできたスクリプトから写す
  - 開発者の手で行う 4 つの作業を、コマンドか画面の操作つきのチェックリストにする
  - `doc/README.md` の表に行を足し、`doc/` の照合テスト（`doc_tree_guard_test.rs`）が通る
  - _Boundary: PackagingGuide_
  - _Depends: 4.3, 5.4, 5.5_
  - _Dispatch: mechanical — 章立てと書く事を設計が与える_
  - _Requirements: 9.5, 10.1, 10.2, 10.3, 10.4_

- [ ] 7. 文書のとおりに、作る所から片付けまでを実機で通す
  - 6 の文書だけを見て、作る → 署名 → 入れる → 別名 2 つの起動 → 入れ直し → Sandbox → WACK → 外す → 証明書の片付けを 1 回通し、文書と違った所を直す
  - この機械に元から入っているほかのアプリ・フレームワーク・zip 版が、外した後も残る
  - マニフェストの「確認済みの版」を、通した Windows の版に直し、`-SelfTest` を通す
  - 通した結果が `research.md` に在り、`msix-app-identity` の着地の前なら、通せなかった動きも書かれている
  - _Depends: 6_
  - _Dispatch: standard — 食い違いの元が文書かスクリプトかを見分けて直す_
  - _Requirements: 2.2, 2.3, 7.1, 7.3, 7.5, 7.7, 7.8, 8.1, 8.2, 9.1, 10.1_

## Implementation Notes

- 1.1: `makepri` は出力を UTF-16LE で書き、`makeappx` は 1 バイト単位の文字で書く。段で子の出力を取り込むときは、道具ごとに読み方を分ける。
- 1.1: ストア版の PowerShell 7 から `Enable-WindowsOptionalFeature` を打つと、DISM が `0x80040154` で進まなかった（2026-12-25 の実機）。Sandbox を有効にする手順は、管理者の Windows PowerShell で打つ `dism.exe /online /enable-feature /featurename:Containers-DisposableClientVM /all /norestart` で案内する（5.4 の印字と 6 の文書）。使えるのは再起動の後。
- 1.1: 開発者に頼むコマンドが再起動などの副作用を持つときは、コマンドより前に書く（5.x の印字と 6 の文書も同じ）。
- 基準: 変更の前の `package.ps1 -Arch all` の zip は `target/msix-baseline/` に在る（2.2 の比べ用）。依存の x64 の `.msix`・`.appx` は `target/msix-frameworks/x64/` に在る。
- 1.2: `Get-AuthenticodeSignature` の `Status` は、信頼の前は `UnknownError` になる。拇印だけを読み、`Status` で決めない。
- 1.2: `New-SelfSignedCertificate` は `CurrentUser\CA` にも公開の写しを置く。`clean-cert` と 1.4 の片付けは、同じ拇印を両方から消す。
- 1.2: Claude の Bash の道具は `%LOCALAPPDATA%` の見え方が違う。`%LOCALAPPDATA%` に触る確かめは PowerShell の道具で回す。
- 1.2: `Add-AppxPackage` には足りない依存のファイルだけを渡す。`-DependencyPath` の並びは `-UseWindowsPowerShell` を通すと 1 つにつながるので、`powershell.exe` の子で渡す（5.2）。依存と一緒に入れる動きは、この PC では測れず、1.4 の Sandbox で確かめる。
- 1.4 へ: Sandbox では、段を分けた導入のほかに、依存つきの `Add-AppxPackage -DependencyPath` を 1 回打って測る（1.2 のレビューの申し送り）。
- 1.3: `appcert.exe` は、管理者でないと使い方の表示（`/?`）も起動できない。管理者の検査を必ず先に置く（5.5）。
- 3.2 へ: ストアの Identity の形は、Name が「数字 5 桁.名前」、Publisher が `CN=<GUID>` だけ（`O=` は付かない）。架空の値（例 `12345.example`・`CN=00000000-0000-0000-0000-000000000000`）で、この形が通る検査を足す。本物の値は、検査にも文書にも書かない。
- 引き継ぎ: ストアの下書きへ上げて W2・W8 を測れるのは、4.3 で `.msixupload` ができた後。上げる操作は `msix-store-release` の範囲で、開発者の了解が要る。
- full suite: left to /kiro-complete
- `msix-common.ps1` と `package.ps1` は PowerShell 7.3 以上を要る（`RegexOptions.NonBacktracking`）。`README.md` のビルドの前提は「PowerShell 7（`pwsh`）」のままなので、タスク 6 で「7.3 以上」に直す
- 中継を隠す指定・別名・絵のパスの誤りは `New-MsixManifest` の検査では見つからない。マニフェストの判定（F1〜F7）のタスクで、本物の雛形から作ったマニフェストが合格する検査を必ず入れる
- `New-MsixManifest` は空の Identity を断らない。4.1・4.2 は `Resolve-MsixIdentity` の `Error` を見て止まってから呼ぶ
- PowerShell では `XmlAttribute` の `InnerText` が空で返ることがあった。XPath で読んだ属性は `.Value` で読む
- `New-MsixAssets` は `Assets\` の付かない名前 18 個を返し、書き先に元から在るファイルは消さない。4.2 は空の配置フォルダに書く。`Test-MsixContent` の `$AssetNames` も `Assets/` なしの名前で受ける
- `Test-MsixContent` などの判定は、否が 0 件なら `$null`、1 件なら文字列 1 つが返る。呼ぶ側は `@(…)` で受ける。4.2 は `Test-ZipContent` に合格した zip を渡す（外す exe が zip に無いことは、そちらが見る）
- `Get-ZipEntryMap`（`tools/package-common.ps1`）は、開いた後の項目の列挙で例外が出ると zip を閉じない（コードを読んだだけで再現はしていない・この spec より前からの形）
- 窓を出すか areka を起動する確かめ（入れた `.msix` の起動・WACK・Sandbox を含む）は、排他テストの机を取って 1 本ずつ行う
- `/kiro-complete` への申し送り: 全体テストの段 `gui tests` は、通しではまだ一度も走っていない（2026-12-25 時点・個別の合格は見えないデスクトップの中だけ）。赤なら、この spec の範囲外でも原因を直して PR に含め、並走する raise-on-talk・surface-overflow-draw・audit-app-leftovers・reactor-compact-text に原因とコミットを伝える。先に直しの知らせが届いていれば取り込む。GUI テストの分離は PR#782（`47099d154`）で main に入った。このブランチには同じ直しを `ecc74c611` で先に取り込んである
- `Read-MsixInfo` は、頼んだ CPU 種別が無い束（と CPU 種別の違う単体の `.msix`）でも throw せず、`Dependencies` を空で返す。LocalInstall・LocalSandbox は先に `Archs` を見て、含まれなければ終了コード 3 で止まる。見ないと「依存なし」として進む
- `Find-SdkTool` は無ければ `$null`、`Find-FrameworkFiles` は無いフォルダで throw。文の印字と終了コード 3 は呼ぶ側。フォルダを渡されなければ `Get-MissingFrameworks` の `$Files` に `@{}` を渡す
- `package.ps1` の関数で、引数や局所の変数に `$Archs` と名付けない。PowerShell の名前は大文字と小文字を区別せず、呼んだ先の `$ARCHS` の表を隠す（4.1 で実際に落ちた）
- `-MsixPublisher` の値は `, ` を含みうるので、引用符で囲んで渡す。囲まないと後ろの組が別の引数に入る。タスク 6 で文書に書く
- `makepri` の出力の `Resource Map Name:` に、ストア用の Identity の Name が出る（Publisher と PublisherDisplayName は出ない）。CI の記録に出したくなければ `msix-store-release` でマスクする
- `makeappx` は、文の日本語の部分を自分で `?` にする。読めるのはエラー番号・行・列・要素名
- `Read-MsixInfo` は、束では頼んだ CPU 種別の中身の Identity だけを読む。外側ともう一方の Identity が違う物は、`signtool` が形式の誤りで断る（5.1 のレビューの実測）
- リポジトリのパスに ASCII でない文字が在ると、印字する `certutil -addstore` のパスが `\uXXXX` に化けて、そのままでは打てない。6 の文書に書く
- `msix-local.ps1` に操作を足すときは、`Get-LocalArgsError` の操作の並びと `Get-Help` の説明を一緒に直す
- `Add-AppxPackage` は `-Path` と `-DependencyPath` をワイルドカードとして読み、当たる物が無くても成功で終わる。`[1]` などを逃がし、導入の後に読み戻す（5.3 の Sandbox の中でも同じ）
- `-UseWindowsPowerShell` で読み込んだモジュールのコマンドには、`& script.ps1` の形で呼ぶと `$ErrorActionPreference` が届かない。`-ErrorAction Stop` を必ず付ける
- 5.2: 依存を一緒に入れる動きと、動いている areka を見つけて止まる動きは、この PC の実機では見ていない。前者は 1.4・5.4 の Sandbox、後者は 7 で見る
- 1.4 の証明書の片付け: 今の手元用の証明書（拇印 `97F312B4…`）は 5.x と 7 でも使うので、7 で `clean-cert` と開発者の `certutil -delstore` を使って消す。1.2 の古い証明書（`AE195EA6…`）は `LocalMachine\TrustedPeople` にだけ残り、開発者が消す。
- 5.3 へ: 別名の `Start-Process`、証明書を入れて読み戻すこと、依存を別々に入れる形と `-DependencyPath` で一緒に入れる形は、Sandbox の PowerShell 5.1 で動いた。ログは `%LOCALAPPDATA%\Packages\<PackageFamilyName>\LocalCache\Local\areka\profile\areka\logs\` に在り、読み書きの共有で開けば areka の実行中も読める。窓の行の直後は、ゴーストがまだ描かれていない。
- 5.4 へ: 次の Sandbox は `WindowsSandbox*` のプロセスが消えるのを待って開く。`vmmemCmZygote` は閉じた後も残るので、開いている印に数えない。合否はログだけで読むので、絵が描かれたことまでは示せない。
- 5.3: `tools/msix-sandbox-guest.ps1` をわざと壊した写しで検査が赤になるかは、最後の形では回していない（レビューでは自動モードの見張りに止められた）。`$ErrorActionPreference = 'Stop'` が消えたら赤になる、というのはコードを読んだ判断。証明書の段の最後の直しは本物の Sandbox で未確認で、5.4 の実機の回で通す。
- 5.4 へ: 外から `progress.txt` を読むときは、書き込みを許す共有で開く。妨げると、その段が `FAIL` になりうる。
- 3.9 の順: 1.3（WACK）が開発者の操作を待つ間に 5.4 を進めるため、3.9 のうち `Test-SandboxRun` とその検査は 5.4 と一緒に作る。3.9 に残るのは `Read-WackReport` の分。
- 1.3: WACK の「アプリケーション数」が `FAIL`（任意の扱い）。Microsoft の文書は「複数のアプリを含むパッケージはストアの認定を通らない」と書くが、同じ形の winget と CPython がある。断られるかは初回の提出まで分からず、断られたら形を開発者と決める。`msix-store-release` の brief へ、完了の棚卸で申し送る（免除の話だけでは足りない）。
- 1.3 → 3.9・5.5: 項目は `/REPORT/REQUIREMENTS/REQUIREMENT/TEST` で、名前は `@NAME`、結果は `RESULT` の CDATA、文は `MESSAGES/MESSAGE/@TEXT`。全体が `WARNING` でも項目には `FAIL` が在りうるので、項目は別に拾う。報告書は BOM 付き。全体が `WARNING` のとき `appcert.exe` の終了コードは 0 だったので、合否は報告書から決める。1 回は約 85 秒。
- 1.3 の続き: ストアが Application 2 つを断ったときの案の 1 つは、中継を別のアプリ（別のパッケージ）にすること（開発者の案。採るかはまだ決めていない）。中継と areka は `127.0.0.1` の番号で話すので、話す道はパッケージが分かれても変わらない見込み（コードを読んだ判断で、実機では試していない）。変わるのは、控えの置き場・help に出す別名のパス・ストアの提出が 2 本になること。`msix-store-release` へ一緒に申し送る。
- 1.3 の続き（もう 1 つの案。まだ決めていない）: 中継を別名で直に起こさず、Claude Desktop に `areka` の別名と引数を登録し、`areka.exe` が中継を子として起こして標準入出力を渡す。Application は 1 つで済む（SHIORI の補助 exe も子として起こすので Application に数えない）。別アプリにする案より、ストアの提出が 1 本で済み、控えの置き場も変わらない。`areka.exe` の改変が要り、実機では試していない。
- 1.3 の続き（上の案を軽くした形。開発者の案で、起票するかは未決）: 子として起こさず、`areka.exe` が引数を見て自分で中継になる。中継の中身は `areka-mcp-bridge` のライブラリに在り、exe の側は記録の用意と標準入出力をつなぐ約 100 行だけなので、そこをライブラリへ移せば呼べる見込み（コードを読んだ判断）。分かれ道は、記録の初期化・起動中の印・ゴーストの起動より前に置く。zip 版で登録済みの `areka-mcp-bridge.exe` のパスが切れないよう、その exe を残すかも決める。
