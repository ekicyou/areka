# Implementation Plan

- [x] 1. kanade の道（伝言・判断・札・殻の写し）
- [x] 1.1 `\![raise]` の出どころの札を語彙に足す
  - `ScriptOrigin` に `internal,raise`・SSTP でない・`local` の定数 `RAISE` を、前例 `PROPERTY` の隣に足す
  - 語の組が `internal,raise` と描かれ、SSTP でなく、外からと扱わないことを語彙の試験で固める
  - 完了: `areka-talk` の試験が緑で、`RAISE.sender_type.render()` が `internal,raise` になる
  - _Dispatch: mechanical — 設計が定数の形と前例を与える_
  - _Requirements: 3.1, 3.4, 6.4_

- [x] 1.2 台本が名前を書いたイベントの伝言と、送るかの判断を kanade に足す
  - 伝言 `ScriptRaise`（名前・Reference・GET/NOTIFY・トークの番号・安全度）と `KanadeMsg::ScriptRaise`・`EventId::ScriptRaise`（wire 形は名前そのもの）・運行表の入力 `Input::ScriptRaise` を足し、`lib.rs` から伝言を公開する
  - 運行表に判断の module を新しく置く: 「相と終了・切替の保留（`drop_reason` を写さずに使い回す）→ 今のトークの番号の照合 → 名前と Reference の検査」の順に止め、止めた道ごとに設計の記録の表どおりの段で 1 件残し、送るときは GET か NOTIFY を 1 つ返す。`EventId::ScriptRaise` を組むのはこの module だけ
  - 返事の名札 `SCRIPT_RAISE_ORIGIN` を定め、振り分けに 2 腕（伝言の入力と、名札が `SCRIPT_RAISE_ORIGIN` で 200 の値が空の返事を何もせずに返す腕）を、控えの腕より後・汎用の返事の腕より前に足す
  - 殻の網羅の `match` 3 か所（伝言→入力・返事の名札・送出の檻を `Sstp`・`Property` と同じ名前の検査の腕に入れる）と、出どころの札の腕（送り手 `areka`・`RAISE` を伝言の安全度で下げる）を足す
  - 許可したイベントの表と定常の返事の腕・`events.rs`・`steady.rs` は触らない
  - 完了: kanade がビルドでき、既存の kanade の試験が全部緑のまま（使わない台本の振る舞いが変わらない）
  - _Dispatch: standard — 設計が形を与えるが判断の分岐と振り分けの腕は書き起こす_
  - _Requirements: 1.1, 1.2, 1.3, 1.8, 1.9, 2.1, 2.2, 2.4, 2.6, 3.5, 4.2, 5.2, 5.3, 5.4, 6.1, 6.2, 6.3, 8.1, 8.2, 8.3_

- [x] 1.3 送るかの判断と札を運行表と札の試験で固める
  - 運行表の `step` を直に駆動する兄弟の試験: 今のトークが無い・同じ番号なら GET を 1 つ（NOTIFY の伝言は NOTIFY）・名前と安全度と Reference が伝言のまま、別の番号なら行動なしで `script_raise_replaced`（info）
  - 伝言の後にそのトークの完了が並ぶ順でも伝言が送られること、起動の各相・終了と切替の相・終了と切替の保留では行動なしで `script_raise_not_steady`（warn）、検査を破る伝言は `script_raise_invalid`
  - 名札 `SCRIPT_RAISE_ORIGIN` の返事: 200 で空なら今のトークが残る・204 も行動なし・台本なら翻訳を経て新しい番号で置き換え・空白だけは台本扱い。ほかの名札の 200 で空は今の扱いのまま（変えていないことの檻）
  - 外からの伝言への台本の返事で始まるトークの出どころが `External` のまま上がらないこと
  - 札の試験: `EventId::ScriptRaise` の wire が `areka`・`internal,raise`・`local`／`external`、応答の基本の出どころが `RAISE` を伝言の安全度で下げた値
  - 完了: 追加した試験が全部緑で、記録の有無は `log-capture-kit` で確かめている
  - _Dispatch: mechanical — 期待値を設計の試験の節が与える_
  - _Requirements: 1.8, 1.9, 2.2, 2.4, 3.1, 3.5, 4.2, 5.3, 5.4, 8.1, 8.2, 8.4_

- [x] 2. 台本の受け口
- [x] 2.1 `\![raise]`・`\![notify]` の受け口を作り、実行系へ登録する
  - 汎用キャリアの名前が `raise` なら GET、`notify` なら NOTIFY。ほかの名前は担当外として `debug!` で捨て、自分宛の非正準のキャリアは `warn!`
  - 引数列の先頭をイベント名、残り全部を Reference にする（空の引数も 1 つ・字句の層の今の逃がしのまま）。名前を比べて特別扱いしない
  - `begin_talk` で受けたトークの番号と出どころを控え、`is_external_treated()` なら `External`・ほかは `Local` を伝言に載せる。相は見ず、送出を待たない
  - 名前が無い・空・空白だけ、名前か Reference に CR・LF・NUL、`begin_talk` の前、kanade の受け手が落ちている、のそれぞれで伝言を出さずに設計の記録の表どおり `warn!` を 1 件残す
  - ゴーストの実行系の `PropGetCueSink` の隣で受け口を積む（`windows` を使わない・`areka-session` と `areka-runtime` には登録しない）
  - 完了: `areka-ghost` がビルドでき、既存の `areka-ghost` の試験が緑のまま（本番の結線に積まれていることは 5.1 の通しの試験で確かめる）
  - _Depends: 1.2_
  - _Dispatch: standard — 受け口の新しい分岐と登録の結線を書き起こす_
  - _Requirements: 1.1, 1.3, 1.4, 1.5, 1.6, 1.7, 2.3, 2.5, 3.2, 3.3, 4.1, 5.1, 5.2, 5.5, 5.6, 6.1, 6.3_

- [x] 2.2 受け口を決定論の試験で固める
  - `raise`・`notify` を選び、`get`・`raiseother`・`notifyother` は送らない。伝言の GET/NOTIFY が名前どおり
  - `["OnX", "a", "", "b,c"]` が名前 `OnX`・Reference `["a", "", "b,c"]` になる。`On` で始まらない名前・許可表に無い名前もそのまま
  - 2 つ続けて着くと伝言が同じ順に並ぶ。伝言の番号は `begin_talk` の番号
  - 出どころ `GHOST`・`HOST_POST`・`MCP_SEND`・`MCP_NOTIFY` は `Local`、`GHOST` を外からで下げたものと Owned でない SSTP は `External`
  - 読めない形・`begin_talk` の前・kanade が落ちている、のどれも伝言なしで `warn!` がちょうど 1 件
  - 完了: 兄弟の試験ファイルが緑
  - _Dispatch: mechanical — 期待値を設計の試験の節が与える_
  - _Requirements: 1.5, 1.7, 3.2, 3.3, 4.1, 5.1, 5.2, 5.6, 8.4_

- [x] 3. 初回起動の記録を挨拶の終わりで書く
- [x] 3.1 kanade の見張りと殻に起動の記録の指示を足す
  - 書き手の型 `BootRecordSink` と設定の欄 `boot_record`（既定 `None`）を足す。この task では `first_boot_epilogue` はまだ残す
  - 運行表の指示に `RecordBoot` を足し、見張りを立てる時に「書き手が在るか」を控え、挨拶が今のトークでなくなった同じ所で `BootTalkEnded` の前に `RecordBoot` を 1 つ出す（終了・切替の相で見張りが外れたら出さない）
  - 殻の指示の実行に書き手を渡す引数を `choice_wake` の隣に足し（試験の入口は `None`）、`RecordBoot` で書き手を同期に 1 回呼ぶ。書き手が無ければ `boot_record_no_sink`（warn）で続ける。既存の行の変更はこの引数の 3 か所に限る（同じウェーブの `mcp-user-response` と後着の側が並べて合わせる約束）
  - 見張りの試験: 書き手が在る起動で、挨拶が最後まで流れた・台本の返事で置き換えられた・利用者が打ち切った、のどれでも `[RecordBoot, Notice(BootTalkEnded)]` がちょうど 1 回でその後は出ない。挨拶が無い起動・読み直しの起動も 1 回。書き手が無ければ今と同じ通知だけ。挨拶の途中で終了・切替へ入ったら（切替が中止されても）出ない
  - 殻の試験: `RecordBoot` で書き手が 1 回呼ばれ通知の送出端へは何も流れない・書き手が無ければ warn を残して残りの指示を続ける
  - 完了: kanade の試験が全部緑で、上の試験が加わっている
  - _Dispatch: standard — 見張りと殻の分岐を書き起こし、形は設計が与える_
  - _Requirements: 5.7_

- [x] 3.2 ゴーストの側で起動の記録の書き手を据え、挨拶の末尾の cue をやめる
  - 起動の記録の門で、記録が無い（初回の）ときだけ `boot_record` に書き手を据える。書き手は Ghost の範囲へ `BootCount="1"` を待たずに書き、`boot_record_written`（info）を残す。挨拶の末尾の cue（`first_boot_epilogue`）はもう据えない
  - 門の単体の試験: 記録が無ければ書き手が在り、呼ぶと Ghost の範囲に `BootCount="1"` が読める。記録が在れば書き手は無い
  - 挨拶の列の末尾に `areka.prop.set` の cue を期待していた通しの試験（emo2 の挨拶・spine の初回起動の成功）を、その cue を期待から除き、記録が書かれたことを置き場で確かめる形に直す
  - 完了: `areka-ghost` の試験が全部緑で、初回起動の後に置き場の `BootCount` が `1` になっている
  - _Depends: 3.1_
  - _Dispatch: standard — 書き手の結線と通しの試験の期待の直しを伴う_
  - _Requirements: 5.7_

- [x] 3.3 挨拶の末尾に添える cue の仕組みを撤去する
  - `EpilogueCommand`・`StartTalk::epilogue`・`KanadeConfig::first_boot_epilogue`・`append_epilogue`（`areka-sakura` の台本の組み立てと、その兄弟の試験）とその呼び出し、初回で挨拶が無いときに空の台本で記録だけを流すトークの腕を消す（挨拶が無い初回の起動は `basewareversion` を `talk: None` で送り、`Status` の行が無い）
  - `StartTalk` を組む行から `epilogue:` を消す（`areka-talk`・`areka-sakura`・`areka-kanade`・`areka-ghost` の試験・`areka-seriko` の試験の共通部品の 1 行）。epilogue を据える・確かめる試験は消すか、書き手と `RecordBoot` の確かめに置き換える。注記だけの所（翻訳・spine・本体の試験の支え）も直す
  - `idle-alloc-churn` が先に着地していれば `areka-seriko` の 1 行はその上に合わせる。`windows` クレートを使うファイル・`Cargo.toml`・`Cargo.lock` は触らない
  - 完了: `git grep -n -e EpilogueCommand -e first_boot_epilogue -e append_epilogue -e "epilogue:"` が `crates/` で 0 件で、触ったクレート（`areka-talk`・`areka-sakura`・`areka-kanade`・`areka-ghost`・`areka-seriko`・本体）の試験が緑
  - _Dispatch: mechanical — 欄・腕・試験を消すだけで一覧を設計が与える_
  - _Requirements: 5.7, 8.2_

- [ ] 4. 道具の台帳と文書
- [x] 4.1 (P) `check_script` の消費者台帳に `\![raise]`・`\![notify]` の担当を足す
  - 担当 `CommandConsumer::ScriptRaise`（doc comment に ukadoc の URL の裸の行を 2 つ・設計の綴りのまま）と行 `("raise", None, …)`・`("notify", None, …)`、見本の行 2 つを足す
  - `ukadoc-survey` は担当の doc comment の URL の行を字面で読むので、ほかの行と同じ裸の形で書く
  - 担当の網羅の `match` 2 か所（strict の表の試験・本体の合わせの檻の `None` の腕）に足す
  - 本体の `check_script` の判断の試験で、`\![raise]` を担当が無いと固めた試験を担当の無い別の正典の命令（`\![raiseother,…]` など）へ差し替え、`\![raise]`・`\![notify]` が知っている命令として黙ることを確かめる試験を足す
  - 完了: `areka-runtime`・`ukadoc-survey`・本体の台帳と `check_script` の試験が緑で、`\![raise,OnX]` が知らない命令として答えられない
  - _Boundary: ConsumerLedger_
  - _Dispatch: mechanical — 前例の行に沿って行と腕を足す_
  - _Requirements: 7.1, 7.2, 8.4_

- [ ] 4.2 (P) 網羅台帳と互換の文書を実装に合わせる
  - 網羅台帳の `\![raise,イベント名,r0,r1,r2...]` と `\![notify,…]` の行を、実装した状態・持ち主・互いへの `same-feature` の links・壊れ方とログの note に直す
  - `doc/COMPAT_ARCHITECTURE.md` §8 に設計の「互換の文書」の 8 行を、出典と根拠の欄つきで足す
  - 完了: 網羅台帳の検査（台帳を読む既存の試験・道具）が通り、§8 に 8 行が在る
  - _Boundary: 網羅台帳と互換の文書_
  - _Dispatch: mechanical — 行の文言を設計が与える_
  - _Requirements: 7.3, 7.4_

- [ ] 5. 本番の結線での通しの試験と仕上げ
- [ ] 5.1 台本から SHIORI へ送り、返事で置き換える通しの試験を足す
  - mock の SHIORI（spine の通しの試験の部品）で、起動の挨拶の台本 `\0A\![raise,OnX,a,,"b,c"]B\e` から `OnX` の GET が Reference0＝`a`・Reference1＝空・Reference2＝`b,c` で届く
  - `OnX` が台本を返すとその台本が再生され、204 なら `B` まで再生される。置き換えた後に古い台本の後ろの `\![raise,OnZ]` は届かない
  - `\![notify,OnY]` で `OnY` が NOTIFY で届き、台本は止まらない
  - 完了: `areka-ghost` の通しの試験に新しいファイルが登録され、緑
  - _Depends: 2.1_
  - _Dispatch: standard — 本番の結線を組んで通す試験を書き起こす_
  - _Requirements: 1.1, 1.4, 1.5, 2.1, 2.2, 2.3, 2.4, 5.4, 6.1, 6.2, 8.4_

- [ ] 5.2 初回起動の挨拶が置き換えられた・打ち切られた後の次の起動を通しの試験で固める
  - 起動の記録の無い一時のゴーストで、`OnFirstBoot` が `\0A\![raise,OnX]\0B\e` を返し `OnX` の台本で挨拶が置き換えられる。降ろして起こし直すと SHIORI に `OnFirstBoot` が届かず `OnBoot` が届く
  - 同じ作りで長い挨拶の途中に利用者の打ち切りを送り、起こし直すと `OnBoot` が届く
  - 完了: 2 つの通しの試験が緑
  - _Dispatch: standard — 2 回起こす通しの試験を書き起こす_
  - _Requirements: 5.7, 8.4_

- [ ] 5.3 全体の回帰を確かめる
  - 触ったクレートの試験・整形・clippy を通し、`\![raise]`・`\![notify]` を含まない台本の送出と置き換え・許可したイベントの表が変わっていないことを既存の試験の緑で確かめる
  - 差分に `windows` クレートの新しい使用・`Cargo.toml`・`Cargo.lock` の変更が無いこと、試験の名前と文に spec の名前・要件の番号が無いことを確かめる
  - 完了: 上の確かめが全部通っている
  - _Dispatch: mechanical — 走らせて確かめるだけ_
  - _Requirements: 3.4, 8.2, 8.3_

## Implementation Notes
- `areka-ghost` の `tests/ghost` の shiori4 系は x86 の helper と試験用 DLL を先に建てないと赤になる（`cargo build -p areka-shiori-host -p areka-shiori-testdll-v4 --target i686-pc-windows-msvc` と `cargo build -p areka-shiori-host --target x86_64-pc-windows-msvc`）。この作業木では建て済み
- areka 本体の統合の試験の一部は i686 の `shiori_loadu.dll` を先に建てないと赤になる（`cargo build -p areka-shiori-testdll-loadu --target i686-pc-windows-msvc`）。この作業木では建て済み
- `cargo clippy ... -D warnings` は wintf と areka-runtime・areka の触っていないファイルに前からある lint（新しい clippy）で赤になる。本 spec の変更のファイルには出ていない（棚卸で扱う）
