# Implementation Plan

> 1〜3 は別々のクレートを触るので互いに並走できる。4 から先は `areka-ghost` の結線が続くので順に進める。試験は兄弟のファイルに置き、名前に spec 名や要件の番号を書かない。

- [x] 1. sylphya の鍵の表の判定を正典のフルキーと読めない名前で正す
- [x] 1.1 (P) 運行の値の正典のフルキーの形の表を、ukadoc の原文を逐語で引いて固める
  - 最初に ukadoc の `list_propertysystem` の原文（ukadoc の MCP）で、`surface.num`・`seriko.defaultsurface`・`animation.num`・`balloon.mousecursor` の族の綴りと、`bind.menu` がどの頭（`currentghost` の直下か `scope(*)` の下か）に付くかを逐語で引き、URL と引用を `research.md` に書き足す（関門。引けなければ表を固めずに止まって報告する）
  - 引いた綴りで、`SET_EFFECTIVE` の項目ごとにフルキーの形（選択子は `(*)`・`char*` は 1 桁以上の数字）を組で持つ表を `pub(crate)` で足す。先取りの 2 項（`seriko.cursor.name`・`seriko.tooltip.name`）と、先送りの窓の重なり順の 1 行は載せない（sylphya のソースにその語を書かない）
  - `SET_EFFECTIVE`・`SOUND_PROP_NAMES` の説明文の「是正していない 2 点」と TODO を、是正した点と残した点（末尾形の当て方を残す理由）の記述に改める
  - 表を使うのは 1.4 の `rule_of` なので、1.4 が着くまで試験の外のビルドで `dead_code` の警告が出るのは想定どおり（1.1 の段の lint はこの 1 件を除いて見る）
  - 完了の姿: 先取りの 2 項を除く `SET_EFFECTIVE` の全項目が表に 1 つ以上の形を持つことを確かめる兄弟の試験が緑で、`crates/areka-placement` の公開 const の名簿の試験と窓の重なり順の走査の試験も緑のまま
  - _Boundary: SetEffectiveFullKeys_
  - _Dispatch: standard — 正典の綴りの関門と表の中身を詰める_
  - _Requirements: 2.2, 2.10_

- [x] 1.2 (P) 点つきの名前を括弧の外の `.` だけで区切る
  - `parse_dotted` が括弧の中の `.`・`/`・`:` を選択子の中身として読み、括弧の外の `.` だけで区切る。括弧の中を半角英字だけ小文字へ畳む今の決まりは変えない
  - 括弧の閉じ忘れ・括弧の後に区切り以外の字が続く名前は今と同じく読めない名前として `Err` を返す
  - 完了の姿: 兄弟の試験で `currentghost.sound(bgm.wav).pause`・`currentghost.sound(https://example.com/a.mp3).playing` が 1 つの選択子を持つ 3 段の名前に読め、閉じ忘れと括弧の後の字が `Err` になり、既存の sylphya の読みの試験が緑のまま
  - _Boundary: sylphya key.rs_
  - _Dispatch: standard — 字句の区切り方に新しい分岐を足す_
  - _Requirements: 1.8_

- [x] 1.3 読めない名前を書く前に断る区分を足す
  - 断りの理由に「点つきの名前として読めない」の区分と、当て方に「読めない」の区分を足し、`rule_of` は名前が `parse_dotted` で読めなければ表の外の決まった行（住み場所なし・名前で書くと断る）を返す。`validate` と `KEY_TABLE` の行は変えない
  - 書けるかの 3 分岐の写しは新しい区分を「書けない」へ、番人の SET の腕は「書けない」の効果へ写す。断りの `warn!` に新しい区分の文を 1 つ足し、断りの記録は全体で 1 件のまま
  - `keytable_tests.rs`・`actor_tests.rs` の「読めない名前は自由な鍵（書ける）」の期待を「断る」へ改め、`KeyMatch`・`rule_of`・`canonical_for_write` の説明文を合わせる
  - 完了の姿: `a..b`・`foo(bar`・空の名前が `rule_of(KEY_TABLE, 名前).by_name` で読めない名前の断りになり、改めた既存の試験が緑。振る舞いが変わるので、sylphya の外の `areka-ghost`・`areka` もビルドでき試験が緑のまま（読めない名前を書いていた試験があれば期待を断るへ改める）
  - _Depends: 1.2_
  - _Dispatch: mechanical — 変種と決まった行と記録の腕の形を設計が与える_
  - _Requirements: 2.1, 2.11_

- [x] 1.4 `rule_of` の 1 段目でフルキーの形も運行の値として当て、両方の書く口で確かめる
  - SET 有効群の当て方に「末尾形に大小を区別せず完全一致」に加えて「名前の形（`PullShape`）がフルキーの形の表のどれかに当たる」を足す。末尾形の当て方と葉の行は残す
  - `keytable_full_key_tests.rs` を足し、`currentghost.shelllist(master).menu`・`CurrentGhost.Sound(BGM).Pause`・`currentghost.scope(0).surface.num`・`currentghost.char2.bind.menu`・`currentghost.seriko.cursor.scope(0).mousedownlist(Head).path` が運行の値の断り、`surface.num`・`menu` が今のとおり運行の値、`currentghost.seriko.cursor.scope(0).mousedownlist(Head).name` が書けない正準の語彙、`myplugin.name` が今のとおりであることを確かめる（1.1 で引いた綴りに合わせて名前を選ぶ）
  - 同じ名前と読めない名前を、本物の番人に名前で書く口（ゴーストの層）と `SylphyaPublisher::set` の両方へ流し、どちらも書かれず、sylphya の `warn!` が名前ごとに 1 件で、断りの区分が同じであることを確かめる
  - 完了の姿: `keytable_full_key_tests.rs` と sylphya の既存の試験が全部緑
  - _Depends: 1.1, 1.3_
  - _Dispatch: standard — 当て方の新しい段と名前の形の照合を組む_
  - _Requirements: 2.1, 2.2, 2.9, 2.10, 2.11, 8.1_

- [x] 2. `%property[名前]` を字句として読み、写しに無い名前を空にする
- [x] 2.1 (P) `%property[名前]` を 1 つの差し込みとして読み、名前を取り出す口を出す
  - `%` の名前が `property` ちょうどで直後に `[` が続き、最初の `]` までの中身が 1 文字以上なら、`]` までを 1 つの差し込みの名前（`property[名前]` の綴り）に取る。中身は手直ししない
  - 中が空・`]` が無いまま台本が終わる・`property` 以外の名前・`%Property` は今の字句のまま。タグの角括弧の中は今のとおり差し込みにならない
  - 台本から `%property[…]` の差し込みの名前を出た順・重複なしで返す口と、`property[名前]` の綴りから名前を取り出す口を足し、`areka-parsers` の sakura の公開の口に出す
  - 完了の姿: `lexer_property_var_tests.rs` で、閉じあり・閉じなし・空の名前・丸括弧を含む名前 `currentghost.scope(0).scaling`・名前の中の `[`・前後の本文・`%Property[x]`・`\q[A%property[x]B,OnX]`・`%property` の後に `[` が無い形・`substitute_system_vars` が同じ所を置き換えること・名前の一覧の順と重複なしが緑で、既存の字句の試験も緑のまま
  - _Boundary: PropertyVarLexing_
  - _Dispatch: standard — 字句の新しい分岐と名前の取り出しを組む_
  - _Requirements: 4.1, 4.4, 4.5, 4.9, 5.1, 5.2, 8.3_

- [x] 2.2 写しに無い `property[…]` の名前を空の文字列にする
  - `resolve_system_var` に「写しに無く、名前が `property[…]` の綴りなら空の本文と `debug!`」の腕を足す。写しに値があれば今のとおりその値、ほかの名前は今の腕
  - 完了の姿: `sysvar_property_tests.rs` で、写しに無い `property[x]` が空の本文・写しにあればその値・`%username` などの今の腕が変わらない・`expand_system_vars` が `%property[…]` を空の値で置き換えても照合で崩れないことが緑
  - _Dispatch: mechanical — 腕の形と期待値を設計が与える_
  - _Requirements: 4.3, 4.6, 4.7, 5.2, 8.3_

- [x] 3. (P) 受け取り手の表に `\![set,property]` を登記する
  - 担当の種類 `PropertySet` を足し、`("set", Some("property"), PropertySet)` の行を `set` の他の選別子の行の並びに置く
  - 試験の見本に `("set", Some("property"), ["property", "名前", "値"])` を足し、`consumer_of("set", Some("property"))` の期待・制限の表の試験の網羅の `match`・本体の合意の試験の `runtime_sink_of`（runtime の外の担当なので届け先なし）を追随させる
  - 完了の姿: `areka-runtime` の受け取り手の表の試験と本体の合意の試験が緑で、`\![set,property,…]` が「誰も拾わない `\!`」と判じられず、runtime の受け口のどれにも届かないことが確かめられている
  - _Boundary: ConsumerLedgerRow_
  - _Dispatch: mechanical — 変種と行と見本を既存の並びに足す_
  - _Requirements: 6.1, 6.2, 6.3_

- [x] 4. `\![set,property]` の書きの列と受け口を作る
- [x] 4.1 (P) 書きを届いた順に 1 本のスレッドで書く「書きの列」を作る
  - ゴーストの実行系ごとに 1 本のアクターを起こし、「書く」と「待ち合わせ」の 2 つの電文を届いた順に片づける。書く口は起動のときに 1 つ渡され、本番の口はゴースト自身の問い手でゴーストの層へ名前で書く
  - 書きの結果ごとに記録を残す（書けた `debug!`・断った `debug!` だけ・控えた `info!`・失敗 `error!`）。値そのものはどの記録にも載せない
  - 待ち合わせは、それより前に積んだ書きが全部返事まで済んでから返る。列が止まっていれば積みも待ち合わせも止まったことを示す `Err` を返す。送信端が全部落ちたら残りを片づけてから抜ける
  - 完了の姿: `prop_write_queue_tests.rs`（偽の書く口）で、4 つの結果それぞれの記録の水準と件数（断ったときの列の側の `warn!` が 0 件）・3 件が積んだ順に書かれる・遅い書く口でも積みがすぐ返る・待ち合わせが前の書きの済むまで返らない・送信端が全部落ちると抜ける、が緑
  - _Boundary: PropWriteQueue_
  - _Dispatch: standard, effort high — 順と待ち合わせの保証を持つアクターを組む_
  - _Requirements: 1.1, 1.5, 1.6, 2.1, 2.2, 2.3, 2.4, 2.9, 3.1, 3.2, 3.3, 8.1_

- [x] 4.2 `\![set,property,名前,値]` を選んで書きの列へ積む受け口を作る
  - 運搬名 `set` で第 1 引数がちょうど `property` の合図だけを扱い、担当外は `debug!`、名前 `set` の非正準は `warn!`（`\![get,property]` の受け口と同じ段の分け方）。出どころを見ず、名前を手直しせずに積む
  - 名前なし・空・空白だけは `warn!`、値の引数なしは `warn!` で積まない。空の値は積む。余分な引数は 3 つ目までで積み `debug!`。列が止まっていれば `error!`。どの場合も再生を止めずに返る
  - 完了の姿: `prop_set_script_sink_tests.rs`（偽の列）で上の分かれ方が全部緑で、`\![set,zorder,…]`・`\![get,property,…]`・`areka.prop.set` を積まず、`\![get,property]` の受け口と `areka.prop.set` の受け口が `\![set,property,…]` を拾わないことも確かめられている
  - _Dispatch: mechanical — 既存の受け口の雛形と設計の分かれ方の表どおり_
  - _Requirements: 1.1, 1.2, 1.7, 2.4, 2.5, 2.6, 2.7, 2.8, 2.12, 5.3, 6.3, 8.1_

- [x] 5. 写しの源が台本を受け取り、`%property[…]` の値を写しへ入れる
- [x] 5.1 写しの源の形を「組む台本を受け取る」に変え、呼び手と試験の注入口を追随させる
  - 写しの源の型を、組む台本を受け取って写しを返す形にする。dispatcher はトークを起こすときに台本を渡し、翻訳の前の展開は展開する台本を渡す。源を分ける関数も追随する
  - 試験の注入口（`test_support`・`translate_wiring_tests`・`dispatcher_slot_tests`・`runtime_tests`・`tests/ghost/` の共通部・`real_pasta_online`・本体の `install/names_tests`）は閉包が台本の引数を受けるだけの直しにとどめ、振る舞いは変えない
  - 完了の姿: `areka-ghost` と `areka` がビルドでき、既存の試験が全部緑のまま
  - _Dispatch: mechanical — 型の引数の追随だけ_
  - _Requirements: 4.8, 5.5_

- [x] 5.2 源が台本に出た `%property[…]` の名前だけを引いて写しへ入れる
  - 再生用と翻訳用の 2 つの源が、台本から `%property[…]` の名前を拾い、名前ごとに 1 回だけ `\![get,property]` と同じ層を重ねた読みで引いて、`property[名前]` の綴りを鍵に写しへ入れる。値が無ければ空、名前として読めなければ空と `debug!`（`warn!` を出す読み口は使わない）
  - 台本に `%property[` が無ければ sylphya へ聞かない。写しは源の 1 回の呼び出しで作って返す。固定の記録「talk snapshot from sylphya reader」「translate snapshot from sylphya reader」の文と水準は変えない
  - 完了の姿: `sylphya_wiring_property_tests.rs`（本物の sylphya）で、自由な名前を書いた後の `%property[My.Flag]` が写しに値を持ち、無い名前・読めない名前が空、`\![get,property]` の受け口が同じ名前で返す値と一致し、再生用と翻訳用の源が同じ値を返すことが緑
  - _Depends: 2.1_
  - _Dispatch: standard — 名前の拾い出しと層を重ねた読みを源に結ぶ_
  - _Requirements: 1.3, 1.4, 4.2, 4.3, 4.6, 4.8_

- [x] 6. 実行系に書きの列を結線し、書いて読み返す道を通す
- [x] 6.1 実行系で書きの列を起こし、源に待ち合わせを被せ、受け口を登録して畳む順を決める
  - 書きの列の部品（`prop_write_queue.rs`）に、源を呼ぶ前に待ち合わせを行う源を返す関数 `settled_source` を足す（5.1 の新しい源の形の上に組む）。待ち合わせが失敗したら `error!(event = "property_write_settle_failed")` を残して読みに進む。兄弟の試験で、遅い書く口に積んだ直後に被せた源を呼ぶと書きが済んでから源が呼ばれること・列が止まっていても源が呼ばれて `error!` が 1 件残ることを確かめる
  - ゴーストの実行系の起動で書きの列を本番の書く口で起こし、再生用と翻訳用の 2 つの源の前に `settled_source` を被せる（結線の種類に依らず被せる）
  - `\![set,property]` の受け口を `\![get,property]` の受け口の隣に登録する。実行系のハンドルの束に列の join ハンドルだけを持たせる（送信端は持たせない）
  - 畳むときは kanade・dispatcher の join の後、sylphya を畳む前に列を join し、列の失敗は畳みの失敗の段として集める
  - 完了の姿: 実行系の試験で、起動して畳むと列のスレッドが残らず、積んだ書きが sylphya の止まる前に済み、`tests/ghost/` のハンドルを分解する試験が新しい欄に追随して緑
  - _Depends: 4.1, 4.2, 5.1, 5.2_
  - _Dispatch: standard — 起こし・被せ・畳む順の結線_
  - _Requirements: 1.1, 1.3, 1.5, 3.1, 3.3_

- [x] 6.2 `\![get,property]` の受け口が読む前に書きの列の待ち合わせを待つ
  - `\![get,property]` の受け口が書きの列の送信端を持ち、読む前に待ち合わせを呼ぶ。失敗したら `error!(event = "property_get_settle_failed")` を残して読みに進む。返すイベント・Reference・`SenderType` は変えない
  - 作る口が送信端を受けるので、呼び手を追随させる（引数を足すだけで振る舞いは変えない）: `crates/areka-ghost/src/runtime.rs` の登録（6.1 で起こした列を渡す）・`crates/areka-ghost/src/prop_get_sink_tests.rs`・`crates/areka-ghost/src/sylphya_wiring_property_tests.rs`・`crates/areka/src/mcp/get_property_tests.rs`・`crates/areka/src/session_tests/ghost_session_scope_scale_boot_tests.rs`。着手のときに `PropGetCueSink::new` の呼び手を grep し直し、ほかにあれば同じく追随させる
  - 完了の姿: 受け口の兄弟の試験で、遅い書く口の列に積んだ直後の読みが書いた後の値を返し、列が止まっていても読みが返って `error!` が 1 件残り、既存の `\![get,property]` の試験が緑のまま
  - _Dispatch: mechanical — 送信端を持たせて読む前に 1 回待つだけ_
  - _Requirements: 3.4, 5.4_

- [x] 6.3 本物の実行系で、書いて次の台本と同じ台本で読み返す試験を通す
  - `runtime_property_set_tests.rs`（本物の実行系と sylphya・時計の刻みなし）で、台本 A の `\![set,property,my.flag,v]` の後の台本 B の `%property[MY.FLAG]` と `\![get,property,OnX,my.flag]` が `v`、同じ台本の中の `%property[my.flag]` は書く前の値、A を `\![set,property]` に達する前に打ち切ると書かれない、同じ名前を 2 回書くと後の値、を確かめる
  - 書く口を遅くした列でも、B の値が A の書きの後であることと、同じ台本の `\![set,property,my.flag,v]\![get,property,OnX,my.flag]` の `OnX` の `Reference0` が `v` であることを確かめる
  - `currentghost.sound(bgm.wav).pause` が書きでは運行の値として断られ、読みでも同じ名前として引かれることを確かめる。読み返しは再生の源の道と翻訳の前の展開の道の両方を通す
  - 完了の姿: `runtime_property_set_tests.rs` が全部緑
  - _Depends: 1.4_
  - _Dispatch: standard — 実行系を通した決定論の試験を組む_
  - _Requirements: 1.1, 1.2, 1.3, 1.8, 3.2, 3.3, 3.4, 4.6, 8.2_

- [x] 7. 網羅台帳と互換の文書を本 spec の後の状態に合わせる
  - `sakura-script.toml` の `\![set,property,…]`・`%property[…]` を実装済みにし、壊れ方とログを本 spec の後の働きに書き直す。`\![embed,…]` の持ち主を `sakura-embed-directive` へ
  - `shiori.toml` の `property.get`・`property.set` の 2 行の持ち主と note を `property-ipc-transport` へ。`property.toml` のサウンドの 18 行の注記を `areka-P0-sylphya-set-ledger` へ直し、分かれ方が変わる 4 行（`sticky-window`・`pause`・`playing`・`position`）の「書き込み」の文を他の SET 有効の行と同じ形へ
  - `doc/COMPAT_ARCHITECTURE.md` §8 に本 spec の決めを 1 行書く。`doc/ssp-mcp/areka-tools.md` には触らない
  - 完了の姿: `ukadoc-survey` の台帳の検査と一貫性の試験が緑で、`git diff --stat` に `doc/ssp-mcp/areka-tools.md` が無い
  - _Depends: 1.4, 6.3_
  - _Dispatch: mechanical — 文言と行の付け替えを設計が与える_
  - _Requirements: 7.1, 7.2, 7.3, 7.4_

- [x] 8. 同じウェーブとの突き合わせと全体の確かめ
- [x] 8.1 `mcp-set-property` との合流を確かめ、後に着地する側の仕事を果たす
  - `origin/main` を取り込み、`mcp-set-property` が着地済みかを確かめる。着地済みなら、MCP の断りの理由の写しに読めない名前の腕を足して、もとからある「理由が引けない」の答え（`NG:this property cannot be written by name`）に当て、本体の `runtime_tests/` に MCP の `set_property` と `\![set,property]` の両方の口を通す試験（フルキーの運行の値・読めない名前・括弧の中に `.` のある名前で同じ結果と同じ区分）を足す
  - 着地していなければ、これらは後に着地する `mcp-set-property` の仕事として、同じ日付で `mcp-set-property` のセッションへ知らせ、本 spec の `research.md` に申し送りを 1 行残す
  - 完了の姿: 着地済みなら本体の新しい試験が緑で `doc/ssp-mcp/areka-tools.md` の答えの表が変わっていない。着地前なら申し送りの 1 行と相手への知らせが残っている
  - _Depends: 6.3_
  - _Dispatch: standard — 他 spec の着地の有無で分かれる結線_
  - _Requirements: 2.9, 8.1_

- [x] 8.2 触ったクレートの試験と整形・lint を回し、今の道が変わらないことを確かめる
  - `areka-parsers`・`areka-sakura`・`areka-sylphya`・`areka-ghost`・`areka-runtime`・`areka`・`areka-placement`・`ukadoc-survey` の試験と、`cargo fmt --check`・`cargo clippy` を回す。赤が出たテストだけを絞って回し直す
  - 今ある `%` の差し込み・`\![set,…]` の他の第 1 引数・`\![get,property]`・emo2 の実走の試験が緑のままであることを記録に残す
  - 完了の姿: 上のクレートの試験・整形・lint が全部緑
  - _Dispatch: mechanical — 既存の試験を回して緑を確かめる_
  - _Requirements: 5.1, 5.2, 5.3, 5.4, 5.5, 8.4_

## Implementation Notes
- `parse_dotted` は `index(*)` を断るので、`SET_EFFECTIVE_FULL_KEYS` の文字列を `PullShape::parse` に通さない。1.4 の当て方は `PullShape::of(&path)` と表の文字列を比べ、`(*)` と `char*`（1 桁以上の数字）は手で当てる
- `cargo test -p areka` の実走系の結合試験（`emo2_mcp_real_run`・`smoke_boot_loop_exit`・`startup_install_real_run`）は i686 の helper が組まれていない作業木では赤になる（`tools/test-all.ps1` が先に組む）。本 spec の変更とは無関係
- 範囲外: `crates/areka-parsers/src/sakura/lexer.rs` の `legacy_q_title_end` は `]` の無い `\q[ID][` が並ぶ台本で二乗の走査になる（`%property[` で直したのと同じ形）。完了の棚卸で起票する
- `areka` はバイナリだけのクレート。単体の試験は `cargo test -p areka --bins <名前の絞り>` で回す（`--lib` は無い・素の `cargo test -p areka` は実走の結合試験まで回す）
- 自由な名前は鍵の表で `Home::Memory`（揮発）に住むので、畳んで起こし直すと読めない。書きの列の試験は畳む前に読み返す
- dispatcher が panic で落ちるとトークの join が抜け、トークが持つ受け口の写しが残るあいだ列の join が待つ（通常はトークが自ら終わる）。上限つきの待ちは無い
- 範囲外: `doc/ukadoc-coverage/ledger/property.toml` の全行が引く `crates/areka-sylphya/src/actor.rs:302-307`・`374-379` は今の行（433・439 付近）からずれている（main でも同じ）。完了の棚卸で起票する
- 8.2 の記録: `areka-parsers` 615・`areka-sakura` 189・`areka-sylphya` 307・`areka-ghost` 327・`areka-runtime` 1140・`areka-placement` 1105・`ukadoc-survey` 641 が緑、`cargo fmt --check` と clippy は緑（警告は本 spec の差分の外だけ）。`cargo test -p areka --bins` は 1 回目に `spine_harness_boots_scripted_ghost_and_reaches_attach_ready` がゴーストの畳みの 30 秒の待ちで赤、単独 3 回と全体の回し直しで緑（1264 件）。emo2 の実走は `/kiro-validate-impl` の全体テストで確かめる
- 完了時にその場で解決: `property.toml` が引く番人の警告の行を `actor.rs:429-434`・`435-440` へ直した（`0a3697846`）
- 完了時にその場で解決: main の取り込みで食い違った `roadmap-draft.md` の `[briefs].count` を `[[spec]]` の 71 行へ合わせた（`abccf4a41`）
- 完了時に取り下げ: `legacy_q_title_end` の二乗の走査は起きない。`]` を探すのは引数 1 つの閉じたタグの後だけで、見つかれば探した所を食べ、見つからなければ後のタグがすべて閉じなしの `Raw` になって探しに戻らない（20 万回の繰り返しで 0.2〜0.4 秒）
- 完了時に直さない: dispatcher の panic で書きの列の join が待つ件は、ほかの役の join もどれも上限を持たない今の畳み方と同じ扱い
- 完了時の記録: 8.2 で一度だけ赤になった `spine_harness_boots_scripted_ghost_and_reaches_attach_ready` は、その後の単独 3 回・`--bins` の回し直し・最終検証の全体テストで緑。再現しないので起票しない
