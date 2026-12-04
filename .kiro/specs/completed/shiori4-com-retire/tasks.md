# 実装計画

> 順は design.md の Migration（段 1〜6）のとおり: 先に引き継ぐ試験を足して緑を確かめ、それから古い道とクレートを消し、最後に文書と注記をそろえて検証フックを回す。

- [x] 1. 土台: emo2 の挨拶の資料（凍結した応答と共有ゴースト）
- [x] 1.1 凍結した初回起動の挨拶の応答を、撤去の後も在る試験の資料の置き場へ写す
  - 置き場に行末をそのまま保つ属性のファイル（`*.txt -text`）を先に置き、それから今の凍結した応答をバイトのまま写す（元のファイルはまだ消さない。元は 3.2 でクレートごと消える）
  - 完了の姿: 写した応答が元とバイトで同じで、git の行末の表示が CRLF のまま（`i/crlf`）
  - _Dispatch: mechanical — 置き場と写し方を設計が与える_
  - _Requirements: 4.2_

- [x] 1.2 emo2 の実物のシェルで組む共有ゴーストの道具を、名前を変えて新しく置く
  - 今の同じプロセスの道の資料から、emo2 のシェルのハードリンクの組み立て・共有の錠・起動記録の消去・鮮度の判定を新しい道具へ移し、DLL の部分（在り処の探し・配置・鮮度の DLL の条件・在り処の試験）を落とす
  - descript の `shiori,` 行は DLL の在り処を要らない名前にし、根はワークツリーの `target\test-roots\` の下の新しい名前にする（古い共有ゴーストの根と錠を使い回さない）
  - 凍結した応答を全文の定数と `Value` の取り出し（行末に依らない読み）で配り、「`PROVISIONAL` の印が無い」「200＋`Charset: UTF-8`＋`Value` 行を持つ」の 2 本の試験を足す。組み立て・鮮度・錠の 3 本の試験は DLL の条件を外して移す
  - 試験のバイナリの mod 宣言に新しい道具を足す（古い道具の宣言はまだ残し、新旧が並んで走れる）
  - 完了の姿: 新しい道具の 5 本の試験が緑で、古い同じプロセスの道の試験も緑のまま
  - _Depends: 1.1_
  - _Dispatch: standard — 既存の道具から DLL の部分を外して移す（形は設計が与えるが中身の切り分けがある）_
  - _Requirements: 3.6, 4.2_

- [x] 2. 中核: 消す試験の引き継ぎ
- [x] 2.1 (P) 実採取の emo2 の挨拶の全順序（演出の列と交信の列）を差し替え口で固める試験を足す
  - 今の同じプロセスの道の e2e の I1・I2 を新しい試験のファイルへ移し、結線だけを差し替え口へ替える。偽の SHIORI は今ある台本の偽物で、台本は OnInitialize → username(204) → OnFirstBoot(凍結した Value) → basewareversion → OnClose → unload(Clean)
  - I1 は偽物をそのまま、I2 は交信を記録する包みで包んで渡す。期待の列（118 件の cue・交信の 7 件）・駆動の輪・壁時計の上限・照合は今のまま。DLL の欠落・不正イメージの I3 は移さない
  - 試験の名前と注釈に `inproc`・「実 DLL 境界」の語、spec の名前・要件の番号を書かない
  - 試験のバイナリの mod 宣言に足す
  - 完了の姿: 新しい I1・I2 の後継が緑で、台本に無い呼び出しが来れば panic で赤になる（演出の列と交信の列の両方を照合する）
  - _Boundary: C4 emo2 の挨拶の e2e_
  - _Depends: 1.2_
  - _Dispatch: standard — 既存の e2e の結線を差し替え口へ移し、台本を組む_
  - _Requirements: 3.6, 3.7_

- [x] 2.2 (P) 採取の道具の出力の形の拠り所を移した凍結ファイルへ向け直す
  - 採取の道具の `//!` の「出力の正準形式」の拠り所と drop-in の置き先を、移した置き場へ書き換える
  - 出力の形を作る純関数の Value の出力が、移した凍結ファイルとバイトのまま（CRLF を含む）一致する試験を 1 本足す。既存の採取の道と純関数の試験 5 本は変えない
  - 完了の姿: 足した照合の試験と既存の純関数の試験が緑で、採取の道具の注記が消えるクレートを名指さない
  - _Boundary: C5 採取の道具の拠り所_
  - _Depends: 1.2_
  - _Dispatch: mechanical — 照合の中身と書き換える文を設計が与える_
  - _Requirements: 4.1, 4.2, 4.3_

- [x] 2.3 引き継ぎの表の右の列の試験が在って緑であることを確かめる
  - design.md の「引き継ぎの表」の 16 行のうち「引き継ぐ」行の後継の試験（helper の選び分け・helper の読み込みの失敗の記録・相対パスの断り・応答の読み分け・SecurityLevel の生の値・helper の道の起動〜挨拶〜終了・本番の Helper の結線・`file` が無いときの即失敗・spine の S2）を、名前で探して実在を確かめ、そのクレートの試験で回す
  - 後継が見つからない・赤の行があれば、消す前にその行を固める試験を残る道に足す
  - 「引き継がない」行（`shiori_factory` の解決・HRESULT の写し・`IShioriHost` の 4 本・COM の DLL の中身・COM の往復）が対象ごと消えるものだけであることを確かめる
  - 完了の姿: 表の「引き継ぐ」行の後継の試験がすべて在り緑（helper が建っていない机では建て方を案内して止まる試験は、helper を建てて回す）
  - _Depends: 2.1_
  - _Dispatch: mechanical — 表が試験の名前を与え、実在と緑を確かめる_
  - _Requirements: 3.1, 3.2, 3.3, 3.4, 3.5, 3.7_

- [x] 3. 撤去: 同じプロセスの道と COM の面
- [x] 3.1 同じプロセスの結線と、その実装・試験を消し、結線の選択肢を 2 つにする（統合の作業）
  - 結線の選択肢から同じプロセスの腕とその説明を外し、起動の `match` から同じ腕を外す。helper の腕と差し替え口の腕は 1 文字も変えない
  - 同じプロセスの実装と単体試験 4 本を消し、crate の公開（`pub mod`・`pub use`）とその注釈・`//!` の構成の行を外す
  - 結線の統合試験から、試験用の COM の DLL で起動する InProc の試験とその節の注釈を外す（直前の `use std::sync::Arc;` は後の試験が使うので残す）
  - 同じプロセスの道の e2e と資料の 2 ファイルを消し、試験のバイナリの mod 宣言と注釈から外す（`recorder` の注釈の使い手の名も直す）
  - 腕を全部数える試験 2 本（areka-session と areka 本体）から同じ腕の 1 行ずつを外す。areka 本体の側は同じプロセスの腕の 1 行だけを外し、`multi-ghost-runtime` が触る `tx` の引数の行には触らない
  - helper の中身を試験のプロセスで回す道具（areka-shiori-client の `tests/v4_inproc.rs`）は変えない
  - 完了の姿: `areka-ghost`・`areka-session`・`areka` が建ち、それぞれの試験が緑で、`ShioriWiring::InProc` と `inproc_connect` の当たりがコメントの外のコードに無い（コメントの当たりは 4.5 と 5.1 が片づける）
  - _Boundary: C2 結線の 2 腕化_
  - _Depends: 2.1, 2.2, 2.3_
  - _Dispatch: standard — 3 つのクレートにまたがる統合の削除（形は設計が与える）_
  - _Requirements: 1.3, 2.1, 2.2, 2.3, 2.4, 2.5, 2.6, 7.4, 8.1, 8.2, 8.3_

- [x] 3.2 COM の面と試験用の COM の DLL のクレートを消し、`areka-ghost` の依存を整える
  - 2 つのクレートのフォルダを丸ごと消す（workspace の `Cargo.toml` は members が `crates/*` なので触らない）
  - `areka-ghost` の `[dependencies]` から COM の面・`windows`・`windows-core`、`[dev-dependencies]` から試験用の COM の DLL を注釈ごと外す（workspace の `windows-core` の項は残す）
  - `cargo check --workspace --all-targets` に `Cargo.lock` を書かせ（手で書かない）、2 項と `areka-ghost` の依存の行が抜けたことを確かめる。第三者の告知は `cargo about generate`（`tools/test-all.ps1 -License` の道）で作り直す
  - 完了の姿: ワークスペースが建ち、`Cargo.lock` と `THIRD-PARTY-NOTICES.md` に 2 つのクレートの項が無く、検査に未使用依存の警告が出ない
  - _Dispatch: mechanical — 消すものと外す依存を設計が与える_
  - _Requirements: 1.1, 1.2, 1.3, 1.4, 1.5, 1.6, 7.4_

- [x] 4. 文書と注記をそろえる
- [x] 4.1 (P) SHIORI の契約の文書の封筒と `[meta]` を v4 のペイロードの記述へ書き換える
  - `[envelope]` を全部置き換え、`protocol`・`payload`・`encoding`・`description` の 4 キーにする（JSON-RPC 2.0 のキーと `IShiori`／`IShioriHost` への写しを置かない・shiori4 を名前で指すだけで細部を写さない）
  - `[meta]` の `internal_encoding` を `utf-8` に、`description` の UTF-16（HSTRING）の文を UTF-8 の文に直し、`high_rate_safe` のキーとその説明の文を消す。冒頭の注の 3 行目を手で保守する旨へ直す
  - `[mapping]`・`[reserved_headers]`・`silence_ruling`・`events/`・`resources/`・`_manifest.toml` とフォルダ・ファイルの名前はバイトも変えない
  - 完了の姿: 書き換えた文書が TOML として読め、`git diff main -- doc/shiori/fragments/` の変化が封筒・`[meta]` の 3 か所・冒頭の注だけ
  - _Boundary: C6 契約の文書の封筒_
  - _Depends: 3.2_
  - _Dispatch: mechanical — キーと値と直す文を設計が与える_
  - _Requirements: 5.1, 5.2, 5.3, 5.4, 5.6_

- [x] 4.2 (P) COMPAT の SHIORI ホスティングの節（§5）を C ABI と別プロセスの helper で書き直す
  - §5 を「SHIORI4 は shiori4 の C ABI」「実体はどの版でも別プロセスの helper」「v4 と過去互換を helper の道に並べる」の 3 つの小見出しにし、今の「過去互換経路」の正しい項は 3 つ目へ残す。HSTRING の項は Charset ヘッダの解析の項へ直し、「文字列と WinRT の切り分け」の小見出しは外す
  - §5 の外は §7 の SHIORI の 1 行（メソッド面の句）と §8「プロパティの名前の英字の大小」の行の `InProcHost` の 1 文だけを直し、§8 のほかの行とファイルの名前には触らない
  - 完了の姿: §5 が C ABI・別プロセス・並べる道を述べ、「内部唯一 ABI＝`IShiori`」「in-proc COM 直結」「`IShioriHost` による push」「HSTRING の取り回し」を今の作りとして述べず、`git diff` の §5 の外の変化が 2 か所だけ
  - _Boundary: C7 COMPAT §5_
  - _Depends: 3.2_
  - _Dispatch: mechanical — 節の構成と直す文を設計が与える_
  - _Requirements: 6.1, 6.2, 6.3, 6.4, 6.5_

- [x] 4.3 (P) steering とロードマップの今の作りを述べる所を直す
  - `structure.md`（内部唯一 ABI の文・SHIORI ABI Crate の節・試験用の DLL の節の `shiori4-testdll`）・`tech.md`（32bit 可搬性の範囲・SHIORI の ABI の文）・`logging.md`（クレートの並び）を design.md の「直す（文書）」のとおりに直す
  - `roadmap.md` は 477 行・184 行・478 行（経緯の括弧書きを外し、「本番は未配線」を本番の起動の設定が `ShioriWiring::Helper` を選ぶ事実へ）・1504 行・1530 行だけを直し、計画の行（108・112・255・325・352 行）と `roadmap-history.md` には触らない
  - 完了の姿: 直した steering とロードマップに、消えたクレートと同じプロセスの道を今あるものとして述べる文が無く、計画の行の差分が 0
  - _Boundary: C8 文書と注記の掃除（steering）_
  - _Depends: 3.2_
  - _Dispatch: mechanical — 直す行と言い換えを設計が与える_
  - _Requirements: 7.1, 7.2, 7.6_

- [x] 4.4 (P) README・doc・網羅台帳の備考を直す
  - `README.md`・`crates/areka-shiori-client/README.md`・`crates/pilot/README.md`・`doc/shiori/README.md`・`doc/README.md`・`doc/emo2-conformance-scope.md`・網羅台帳の `assets.toml` と `shiori.toml` の `note` を design.md の「直す（文書）」のとおりに直す
  - 履歴の文書・`doc/ideas/`・`crates/pilot/examples/`・`doc/ukadoc-coverage/` の調査文書（`briefing.md`・`linkage.md`・`roadmap-draft.md`）には触らない
  - 完了の姿: 直した文書と台帳の備考に `shiori-abi`・`shiori4-testdll`・`IShiori`・同じプロセスの道を今あるものとして述べる文が無く、台帳は `note` の文のほかが変わらない
  - _Boundary: C8 文書と注記の掃除（README・doc・台帳）_
  - _Depends: 3.2_
  - _Dispatch: mechanical — 直す行と言い換えを設計が与える_
  - _Requirements: 4.3, 5.5, 7.3, 7.6_

- [x] 4.5 (P) 残るコードの注記から消えた道とクレートの名指しを外す
  - `areka-ghost`（`shiori_wiring.rs`・`tests/ghost/recorder.rs`・`tests/ghost/spine_e2e_test.rs`）・`areka-shiori-client`（`client.rs`・`request_headers.rs`・`charset.rs`）・`areka-shiori-host`（`shiori_proxy.rs`）・kanade（`shiori/probe.rs` の記録の文・`shiori/real.rs`）の注記を design.md の「直す（注記）」のとおりに直す
  - ロジック・公開の口（`map_get_reply`・`request_of` は `pub` のまま）・記録の `event` の名前は変えない。`pub` の項目の `///` の 1 行目は日本語 1 行のまま残し、経緯・spec の名前・要件の番号を書かない
  - 完了の姿: 触ったクレートが建ち試験が緑で、差分がコメントと記録の文 1 つだけ
  - _Boundary: C8 文書と注記の掃除（コードの注記）_
  - _Depends: 3.2_
  - _Dispatch: mechanical — 直す文を設計が与えるコメントだけの直し_
  - _Requirements: 7.4, 7.5_

- [x] 5. 検証
- [x] 5.1 検証フック V1〜V6 を回し、撤去が警告・試験・検索・目録・ukadoc-survey に漏れていないことを確かめる
  - V1: `cargo check` と `cargo clippy` の `--workspace --all-targets` の警告を main と比べ、増えていない（未使用依存の警告 0）
  - V3・V4: design.md の 2 つの `git grep` を回し、V3 は 0 件・SHIORI の DLL を読むのが helper の実行体と試験の道具だけ、V4 の当たりは `roadmap.md` の計画の行だけ
  - V5: `git diff main -- doc/shiori/fragments/` が封筒・`[meta]` の 3 か所・冒頭の注だけ（4.1 の範囲）
  - V2・V6: 全体の試験（`tools/test-all.ps1`）を 1 回回し、消した試験を除いて緑、ukadoc-survey の段が撤去の前と同じ結果
  - 完了の姿: V1〜V6 がすべて期待どおりで、外れた所は持ち場の作業へ戻して直してある
  - _Depends: 4.1, 4.2, 4.3, 4.4, 4.5_
  - _Dispatch: mechanical — 回す検査と期待の値を設計が与える_
  - _Requirements: 1.4, 2.2, 2.3, 3.8, 4.3, 5.4, 5.5, 7.7, 8.1, 8.4_

## Implementation Notes
- 全体の試験（commit `4aa23f0c7`）で赤は `areka-runtime` の `film_playback_e2e_tests` の 2 本（`balloon_films_play_from_the_real_reader_to_the_composer`・`shell_films_play_from_the_real_reader_to_the_composer`、`alpha.webp` のコマの色が `BLUE_254`/`GREEN_254` でなく 255）だけ。本 spec の触らないクレートで、赤の 2 本だけの回し直しでも、main（`d16eee65`）をそのまま取り出した作業木でも同じく赤＝main の既存の赤。完了の棚卸で持ち主（合成・動く絵の spec）へ申し送る。ほかの段はすべて緑。
- 範囲外の古い記述（完了の棚卸で申し送る）: `property-ipc-transport`・`clippy-199-lints`・`windows-rs-migration`・`windows-rs-boundary-prep`・`makoto-dll-host`・`mcp-shiori-query`・`temp-path-exceptions-to-target` の brief が `shiori-abi`／in-proc の道を前提や触るファイルとして挙げている（`master-folder-resolve`・`multi-ghost-runtime` の brief は中身を見て決める）。
- 完了の棚卸: その場で解決 0 件・申し送り 7 件（`property-ipc-transport`・`clippy-199-lints`・`windows-rs-migration`・`windows-rs-boundary-prep`・`makoto-dll-host`・`mcp-shiori-query`・`temp-path-exceptions-to-target` の brief.md）・起票 0 件。`film_playback_e2e_tests` の赤は main の PR#546（`film-e2e-overlay-rounding`）が直した（完了の全体テストで確かめる）。`master-folder-resolve`・`multi-ghost-runtime` の brief は数の概数と別件の記述で、申し送るものは無い。
