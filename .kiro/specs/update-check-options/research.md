# ギャップ分析: update-check-options

2026-12-30 に、`requirements.md`（未承認の下書き）と今のコード（`6f8039d`。コードの中身は `51b6da6` と同じ）を突き合わせた。Linux で読んだだけで、組み立て・テスト・実機の確かめはしていない。選択肢と推しを並べ、決めるのは要件の討議と設計に任せる。

この文書は、次の 2 つの基準を分けて書く。

- **〔今〕**: リポジトリに在るコード。
- **〔前提の後〕**: `network-update-canon-order` の設計どおりに実装が入った状態。設計とタスクは承認済みだが、コードはまだ無い。ここに立つ記述は、すべて設計の文を読んだだけである。

## 1. 要点

- **`recovery` に足す働きは無い**〔今〕。差分の計算は手元の更新定義を開かず、取得した定義に載る全ファイルの MD5 を計算し直す。
- **止める口は 2 か所で足りる**〔前提の後〕。`checkonly` は `DiffDecided`、`testonly` は `CommitBegin` で止められる。ただし、止まった後に締めを送る道が無い。前提の設計では、止まった走行（`UpdateOutcome::Stopped`）は「何も送らない」で終わる（3.3）。
- **いちばん大きな不足は、同梱の物の扱い**である。対象を断るかの判定と、書ける置き場への写しが、1 つの関数（`prepare_target`）に入っている。写さずに確かめるには、判定だけを取り出す必要がある（3.4）。
- **SHIORI への問い合わせは、部品がそろっている**〔今〕。許す名前の表に 1 語、更新の口に 1 メソッド、`descript.txt` の作者名を読む所を足す。
- **着地の順が効く相手は 2 本ある**。`network-update-canon-order`（先に要る）と、`check-script-arg-checks`（要求の型と引数の読み取りを別のクレートへ移す）である。ほかにも同時に進められない相手が在る（3.7）。
- 推しは案 C（既存の流れに「どこまで進めるか」の値を通し、`checkonly` の一周だけを新しいファイルに置く）。規模は M、危険度は中である。

## 2. 今のコードの作り

| 役目 | 場所〔今〕 | 〔前提の後〕の変化 |
|---|---|---|
| 引数の読み取り | `crates/areka/src/update/update_cue.rs` の `parse_update_command`（純粋な関数） | 変わらない |
| 要求の型 | `crates/areka/src/update/mod.rs` の `RawUpdateRequest`（`Current`・`Other` の 2 つ。オプションの欄は無い） | 変わらない |
| 受け付け・断り | 同 `mod.rs` の `judge`、`desk.rs` の `refuse_executing`、`readonly_refusal.rs` | 段 `AutoProbing` が増える。読み取りだけの断りが 2 段になる |
| 対象の解決 | `desk.rs` の `resolve_targets`・`target` | `resolve.rs`・`target_spec.rs` へ移る |
| 要求 1 件・対象 1 つの一周 | `procedure.rs` の `run_order`・`run_target` | 対象 1 つは `target_run.rs` へ移る |
| 外とのやり取りの口 | `procedure.rs` の `UpdatePorts`、本物は `worker.rs` の `KanadePorts` | `ports.rs`・`worker_ports.rs` へ移る |
| イベントの名前と Reference | `refs.rs` | ほぼ同じ。`TargetEnd::Silent` が増える |
| エンジン | `crates/areka-update/src/lib.rs` の `run` | 観測者が `Proceed` を返す。`Progress::CommitBegin`・`UpdateOutcome::Stopped` が増える |

守る決まりは次のとおりである。

- 手続きは `UpdatePorts` だけを通して外に触る。テストは偽の口（`procedure_test_support.rs` の `FakePorts`）で、呼び出しの順ごと判定する。
- エンジンの記録は `lib.rs` だけが書く。失敗の `error!` は 1 か所である。
- テストは兄弟のファイルに置き、1 ファイル 1,000 行以下にする。`worker_tests.rs` は今 980 行なので、書き足せない。

## 3. 確かめた結果

### 3.1 差分の計算と `recovery`（要件 4・議題 10）

要件の「今の差分の決め方は `recovery` の意味と同じ」は**合っている**〔今〕。

- `crates/areka-update/src/diff.rs` の `plan` が受け取るのは、対象のフォルダと、取得した定義（`Manifest`）だけである。定義の項目を順に見て、手元のファイルを全部読み、`md5_hex` を計算して比べる。大きさや日時で省く道は無い。
- `lib.rs` の `walk` で定義を得る所は `fetch_manifest` だけで、手元の `updates2.dau`・`updates.txt` を開く所は無い。
- `run_tests.rs` の `falls_back_to_updates_txt_only_when_updates2_dau_is_absent` は、手元に古い `updates2.dau`（中身は `stale`）を置いたまま更新できることを、すでに判定している。

正典の `recovery` は「ローカル側の全ファイル」と書くが、比べる相手のハッシュ値は取得した定義にしか無い。要件 4.3（定義に載っていないファイルは触らない）の読み方で矛盾しない。

SSP のヘルプ（「設定：ゴースト(1)」）によると、更新のチェック方法は「標準」「厳格」「修復モード（全ファイルチェック）」の 3 つで、`recovery` は 3 つ目に当たる。areka の普通の更新は、もともと 3 つ目と同じ比べ方をしている。

**足りない物**: 無い。`recovery` は受け取って記録に残すだけで済む。要件 7.4 のテストは、手元の更新定義が最新で、ファイルだけが壊れている場合を足す（同じ組み合わせのテストは見つからなかった）。

### 3.2 取得したファイルの置き場と、`testonly` の片付け（要件 3・議題 9）

- 〔今〕取得したファイルは `<対象>/.update-work/<プロセス識別子>-<連番>/new/` に置く（`work.rs` の `WorkArea`）。作るのは差分が 1 件以上と決まった後である。
- 〔今〕片付け `cleanup` は、自分のフォルダを消し、空なら `.update-work` も消す。消せなければ印（`committed`）を置き、次の走行の始めに `purge_committed` が消す。`run` は、失敗のときも片付けて、残った物を 1 件ずつ `warn!` にする。
- 〔前提の後〕`Stopped` でも片付けると設計が書いている。残った物を `warn!` にするかは書いていない。`Stopped { stage }` に残った物の一覧の欄も無い。要件 3.8 の `warn!` をエンジンが残すことを、実装の時に確かめる。

片付けの部品は `testonly` にそのまま使える。ただし次の 2 点が残る。

1. **終了で止まったときの片付けは約束できない**〔前提の後〕。前提の設計は、終了が更新を待つのを「書く段」（置き換えの間）だけにする。取得の途中で終了が始まると、`exit_wait.rs` の `begin_close` は `warn!(exit_wait_abandoned)` を残して待たない。背景スレッドが片付ける前にプロセスが終われば、印の無い作業フォルダが残る。`purge_committed` は印の無いフォルダを消さず、消すのは次に差分が在った走行の `sweep` である。要件 3.8 の「終了による中止」は、このままでは満たせない場合が在る。普通の更新にも同じ残り方が在る。
2. **同梱の物では、作業場所が入れ先の中にできる**（3.4）。

### 3.3 止める所は 2 か所で足りるか（要件 2・3）

〔今〕の観測者は答えを返せない（`FnMut(&Progress)`）ので、止められない。以下は〔前提の後〕の話である。

**止める場所としては足りる**。

| オプション | 止める進捗 | そこまでに起きること |
|---|---|---|
| `checkonly` | `DiffDecided` | 定義の取得と、手元のファイルの読み取りだけ。書き込みは無い。例外は、走行の始めの `purge_committed`（前の成功した走行の残りを消す）で、要件 2.13 が除いている |
| `testonly` | `CommitBegin` | 全ファイルの取得・照合・取り直しが済んでいる。元のファイルは変わっていない |

**止まった後の道が足りない**。設計で次を決める必要がある。

1. **`Stopped` の意味が 2 つになる**。前提の設計の表は「`Stopped`・門が閉じた → 何も送らない → `Abandoned`」である。終了で止まったのか、オプションで止めたのかを、`Stopped { stage }` だけでは見分けられない。観測の閉包が「自分で止めた」ことを覚えれば、エンジンの型を変えずに見分けられる。終了が重なったときは、次の `raise` が「閉じた」を返す。
2. **ファイル名の一覧は `DiffDecided` でしか得られない**。`Stopped` は一覧を持たず、`CommitBegin` が運ぶのは件数だけである。`refs.rs` の `complete_refs` は `UpdateOutcome` から一覧を取るので、`testonly` の締めにはそのまま使えない。閉包が `DiffDecided` の一覧を控える。`Updated` の `placed` は、この一覧と同じ中身と順である。
3. **差分 0 件のとき、`Stop` と `Unchanged` のどちらが返るかが設計に書かれていない**。閉包の控えを見て締めを作れば、どちらでも同じになる。
4. **`CommitBegin` で門に入る順**。前提の設計では、口の側の包みが `CommitBegin` で門の書く段へ入る。手続きの閉包を先に呼べば、`testonly` は書く段に入らずに止まる。後に呼ぶ形でも、すぐ抜けるので害は無い。

〔今〕の `run_order` は、`TargetEnd::Changed` が 1 つでも在ればゴーストを読み直す。〔前提の後〕は、エンジンが置き換えた対象だけを読み直す形に変わる。`testonly` の件数を `Changed(n)` で総括へ渡せるのは、この変更が入った後だけである。

### 3.4 断る判定と写しが分かれていない（要件 2.13・2.14・3.9・議題 6・9）

〔今〕の `worker.rs` の `prepare_target` は、エイリアスとの重なりの判定・書ける置き場への写し・パッケージの入れ先の判定を続けて行う。写しと入れ先の判定は `copy_or_refuse` 1 つの中に在る。写さないためにこの関数を丸ごと飛ばすと、断る対象を見分けられない。

使える部品は `crates/areka-session/src/roots/user_root.rs` に在る。

- `plan_copy`: 何も書かずに、写すか（`Copy { from, to }`）そのままか（`AsIs`）を答える。
- `refuses_install_folder`: フォルダが入れ先の中かを答える（真なら `error!` を 1 件残す）。

気を付ける点が 3 つある。

1. **写し先がもう在る場合**。`plan_copy` は、写し先が在っても `Copy` を答える。普通の更新は、`copy_for_write` が「写し先が在ればそれを使う」ので、写し先を更新する。`checkonly` が元のフォルダを見ると、普通の更新と違う差分を答えうる。写し先が在れば写し先を、無ければ元を確かめる形なら合う。前提の spec の自動更新の「確かめの走行」も、元のフォルダで回すと書いているので、同じ点を見直す材料になる。
2. **MSIX 版の `testonly`**。`.kiro/steering/structure.md`「入れ先の守り」は、入れ先の中のフォルダを使う答えを断ると定める。同梱の物を写さずに `testonly` を行うと、入れ先の中に `.update-work` を作ろうとする。要件 3.9 の仮の決め（書けなければ `fileio`）は、書けるかをまず試す形なので、この決まりと合わない。入れ先が書ける zip 版では、作れてしまい、試しが通る。
3. **前提の spec の文書に、入れ先の断りが 1 度も出てこない**（`in_install_folder`・`install_side`・「入れ先」で 0 件）。`msix-app-identity`（#798）が後から入ったためである。前提の設計が示す `TargetSpec` と `UpdateJob` の型にも、この欄が無い。前提の spec の実装で欄が落ちると、この spec の要件 2.14・5.12 が立たない。

### 3.5 SHIORI への問い合わせ（要件 5）

Reference つきで 1 件を問い合わせる道は、**在る**〔今〕。

- 送る側は `KanadeMsg::ReferencedResourceQuery`（`crates/areka-kanade/src/msg.rs`）で、名前・Reference の列・返信端を持つ。答えるのは `actor_resources.rs` の `answer_referenced` である。使っているのは、ツールチップ（`crates/areka-input/src/tooltip_turn.rs` の `ask`）だけである。
- 許す名前の表は `crates/areka-kanade/src/schedule/resources.rs` の `ALLOWED_RESOURCE_IDS`（29 語）である。`other_homeurl_override` は載っておらず、同じファイルのテストが「載せない」と固定している。

足す物と、決める物は次のとおりである。

| 項目 | 今 | 足す・決めること |
|---|---|---|
| 更新の口 | `resources()` は `homeurl`・`useorigin1` を 1 回で聞く。Reference は無い | 対象 1 つを聞くメソッドを `UpdatePorts` に足す |
| 答えの種類 | 値・値なし・失敗・`None`（会話できる状態でない、終了か切替の保留中）の 4 つ | 要件 5.9 は「時間切れ・SHIORI の異常」だけを書く。`None` と、返信端が落ちた場合の扱いを決める。同じ場面の `raise` は「閉じた」として扱っている |
| 空の答え | `ResourceOutcome::Value("")` は空のまま届く | `mod.rs` の `trimmed_homeurl` がそのまま使える（要件 5.7） |
| URL の検査 | エンジンの入口が `http://`・`https://` を見て `InvalidHomeurl` を返し、`refs.rs` が `paramerror` に写す。大文字の `HTTP://` は断る | 要件 5.8 は、置き換えた値をそのまま渡すだけで満たせる |
| 作者名 | `TargetSpec` に無い。`catalog.rs` の `balloon_descript_names` は、バルーン用の名前だが、読むのは `descript.txt` 1 つで、`craftman`・`craftmanw` を返す | シェルにも使うか、鍵を 1 つ読む関数を足すかを決める |
| 名前 | `TargetSpec::name` は、`name` が無ければフォルダ名になる | 要件 5.4 は「`descript.txt` の `name`」と書く。無いときに空を送るか、フォルダ名を送るかを決める |
| 待ちの長さ | SHIORI の応答の時間切れは既定 60 秒（`areka-shiori-client`） | 応えない SHIORI では、対象ごとに最長 60 秒延びる |

**自動更新では、要件 5.11 の時機が成り立たない**〔前提の後〕。自動更新は、差分が在ると分かってから始まりのイベントを送る。更新先は、その前の定義の取得で要る。「始まりのイベントを送る直前」でなく「その対象の定義を取得する前」と書けば、手で行う更新にも自動更新にも合う。写す必要が在る対象では、前提の設計がエンジンを 2 回回すので、1 回目の答えを 2 回目にも使う（要件 5.1 の「対象 1 つにつき 1 回」）。

### 3.6 イベントの許す名前・台帳・マニュアル（要件 2・6・7）

**許す名前の表**〔今〕

- 表は `crates/areka-kanade/src/schedule/events_allowed.rs`（200 行）の `ALLOWED_EVENT_IDS` である。4 語を足す。1 語ごとに `// ukadoc: <URL>` の行を付ける。この行は、網羅台帳の「実装済み」の証拠になる。
- 表に無い名前を送ると、`raise` は `error!` を残して「返事なし」として進む。足し忘れても止まらないので、テストで固定する必要が在る。

**書き換えるテスト**（要件 7.7。「送らない・聞かない・断る」を固定している物）

| ファイル | テスト |
|---|---|
| `crates/areka-kanade/src/schedule/events_tests.rs` | `allowed_event_ids_are_exactly_the_listed_set_and_exclude_ontalk_onhour`（並びの完全一致） |
| 同 `events_change_tests.rs` | `allowed_static_returns_the_table_spelling_and_none_off_the_table` |
| 同 `resources.rs` | `allowed_resource_ids_are_exactly_the_listed_names`・`unqueried_menu_names_are_not_allowed` |
| `crates/areka/src/update/refs_tests.rs` | `nineteen_names_are_distinct_allowed_by_kanade_and_exclude_unsent_events` |
| 同 `update_cue_tests.rs` | `refused_forms_send_nothing_and_warn_once`・`refusal_kinds`・`refused_form_reaches_no_order` |
| `crates/areka/src/runtime_tests/script_impact_tests.rs` | 断りの表の `checkonly` の 2 行。オプション付きでも影響の記録が 1 件残る形へ替える（要件 6.8） |

**網羅台帳**（`doc/ukadoc-coverage/ledger/`）

- 1 行の形は、`[entry."ukadoc:…"]` の下に `status`・`introduced`・`owner`・`priority`・`values`・`links`・`note`（複数行の文）である。
- `shiori.toml`: `OnUpdateCheck*` の 4 行は `absent`、`other_homeurl_override` は `vocabulary-only` で、どれも `owner` が空である。`other_homeurl_override` の備考は、「Reference の欄が無い」のほかに「引ける名前の表は username 1 つ」も古い。
- `sakura-script.toml`: 更新のタグ 3 行はもう `implemented` なので、直すのは備考だけである。
- 前提の spec も `OnUpdateCheck*` の 4 行の備考を直す（同 要件 7.5）。
- 報告書は `report`・`report-summary` の 2 つの副手続きで作り直し、`cargo test -p ukadoc-survey` で確かめる。
- `briefing-shiori.md`（821・924 行目ほか）に「いまも送らない」と日付つきで書いた文が在る。要件 6.5 はこの文書に触れていない。
- `doc/shiori/fragments/` には、4 語と `other_homeurl_override` の欄の定義がもう在る。`OnUpdateCheckComplete` の Reference0 の説明は「成功理由」で、正典の「ファイルの総数」と合わない。頭に「手で直さない」と書かれた生成物である。

**マニュアル**

- `book/src/authors.md`: 節「更新のオプションは使えない」「シェルとバルーンの更新先は差し替えられない」（352〜373 行目あたり）。同じ章の頭の「5 つ説明します」と、`check_script` が「更新や `\![execute,install]` のオプション」を調べないという文も見直す。
- `book/src/trouble.md`: 217・218 行目の 2 行。
- 節の見出しを変えると、`trouble.md` などからの見出しへのリンクが切れうる。
- 版の印は `book/AUTHORING.md`「7. 版の印」に従う。この spec の版は「いつか」なので、書く版は着地の時に決まる。

**対応表** `doc/compat-architecture.md` §8 に在るのは、更新オプションの 1 行（375 行目）だけである。`other_homeurl_override` の行は無いので、新しく足す。

### 3.7 同じファイルを触る未完了の spec

> 今の形: `crate-tangle-interface` は着地済みで、並べられない相手ではない。

`.kiro/specs/`（`completed/` を除く）を `grep` した。

| spec（段階） | 重なる所 | 影響 |
|---|---|---|
| `network-update-canon-order`（タスク済み） | `update/` のほぼ全部・`areka-update` | **先に着地させる**。この spec は、その上でしか作れない |
| `check-script-arg-checks`（タスク済み） | `RawUpdateRequest`・`TargetKind`・`parse_update_command`・`UPDATE_OPTIONS` を `areka-runtime` の `update_args.rs` へ移す | **並べられない**。診断の表の 6 行目が「更新オプション＝未対応」で、後の側が直す（下の説明） |
| `balloon-markers`（タスク済み） | `UpdatePorts` に `file_started`、`procedure.rs`・`worker.rs`・`desk.rs` | 並べられない。`testonly` でも進み具合が出るかは、`DownloadBegin` を見て出す作りなので出る見込み |
| `balloon-delete`（タスク済み） | `update/mod.rs` の `judge` に断りを 1 つ足す | 同じ断りが `checkonly` にも掛かるかを決める |
| `crate-tangle-interface`（タスク済み） | `update_cue.rs`・`desk.rs`、口の束 | 並べられない |
| `ghost-material-metadata`・`property-catalog-lists`（タスク済み） | `worker.rs` の仕事の型と、依頼が終わる所 | 欄を足し合う |
| `master-folder-resolve`（タスク済み） | `desk.rs` の `Here`・`target` | 作者名を足す所と重なる |
| `minute-hour-events`・`os-state-events`・`overlap-offscreen-events`・`dressup-change-events`・`surface-restore-event`・`tasktray-balloon`・`ghost-communicate`・`ghost-fmo` | `events_allowed.rs` の末尾 | 行を足すだけだが、`events_tests.rs` の並びも一緒に変わる |
| `surface-restore-event`・`balloon-link-hover` | `resources.rs` の表 | 行と、説明の中の語数 |
| `makoto-reload-directives`（brief だけ） | `update/procedure.rs` | 起こすときに見直す |

**`check-script-arg-checks` との突き合わせ**

- この spec が後なら、要求の型を変える場所は `areka-runtime` になる。先なら、相手の設計（`update_args` の型の一覧と、対応の表の 6 行目・24〜26 行目）が古くなる。
- 相手は、タグに合わない書き方（`\![updatebymyself,--option=checkonly]` など）も「未対応」と返すと決めている。要件 1.8 で断る形にすると、areka は `checkonly` 自体には対応しているので、この答えは合わなくなる。「断り」へ変える必要が在る。
- 相手は `Refusal` の型を変えない約束（記録の字面を保つため）をしている。知らない語とタグに合わない書き方を `Refusal` で分けると、この約束に触れる。

## 4. 要件ごとの不足

状態の「不足」は今も〔前提の後〕も無い物、「前提」は前提の spec が作る物、「在る」はそのまま使える物を指す。

| 要件 | 使える物 | 不足 | 状態 |
|---|---|---|---|
| 1.1〜1.8 オプションの読み取り | `parse_update_command`・`Refusal`・`Parsed` | 読んだオプションを運ぶ欄。タグごとの書き方の判定 | 不足 |
| 1.9 普通の更新を変えない | 既存のテスト一式 | — | 在る |
| 2.1 差分で止める | `Proceed`・`DiffDecided` | `Stopped` の後に締めを送る道 | 前提＋不足 |
| 2.2〜2.8 `OnUpdateCheck*` | `refs.rs` の `five`・`failure_refs`・`failure_word` | 名前 4 つ、件数を送る Reference の関数。`EventNames` の組には合わない（始まり・途中のイベントが無い） | 不足 |
| 2.9 対象と順 | `canonical_kinds`・`linked_balloon` | 紐づくバルーンを今のバルーンと比べる所が、写す前提である。写さずに比べる形は、自動更新の道を使う | 前提 |
| 2.10 待ち | `wait_gap` | — | 前提 |
| 2.11・2.12 総括 | `summary_refs`、2 段の送り方 | 名前の組を選ぶ分岐 | 前提＋小 |
| 2.13・2.14 写さずに判定 | `plan_copy`・`refuses_install_folder`・`overlaps_alias` | 判定だけの道（3.4） | 不足 |
| 2.15 `executing` | `refuse_executing` | 要求のオプションを見て名前を選ぶ。預かった要求（`held`）にもオプションを持たせる | 不足 |
| 2.16 読み取りだけの起動 | `readonly_refusal.rs` | 名前の組を選ぶ分岐。後から送る側（`readonly_followups`）にも名前を持たせる | 前提＋小 |
| 2.17 走っている間の扱い | 段 `Running` | 自動更新が確かめている間に `checkonly` が来ると、手で行う更新と同じに自動更新を取りやめる（7 節の 8） | 前提 |
| 3.1〜3.7 `testonly` | 取得・照合・取り直し・`CommitBegin` | 締めの Reference を控えから作る。読み直さない分岐 | 前提＋不足 |
| 3.8 片付け | `WorkArea::cleanup` | 終了のときの約束（3.2） | 制約 |
| 3.9 同梱の物 | `plan_copy` | 入れ先を使わない決まりとの整理（3.4） | 制約 |
| 4 `recovery` | `diff::plan` | 記録とテストだけ | 在る |
| 5 更新先の差し替え | `ReferencedResourceQuery`・`trimmed_homeurl` | 許す名前 1 語・口 1 つ・作者名（3.5） | 不足 |
| 6 記録と文書 | `tracing`・台帳の道具 | 3.6 の一覧 | 不足 |
| 7 テスト | `FakePorts`・`FakeFetch`・偽の kanade（`worker_tests.rs`） | 偽の口に「聞く」と「止まる」を足す。〔今〕の `FakePorts` は観測者の答えを受けない | 前提＋不足 |

## 5. 作り方の案

どの案も〔前提の後〕に立つ。前提を待たずに〔今〕のコードへ直に作る道は、エンジンの止める口・待ち・2 段の総括をこの spec でも作ることになり、前提の spec とほぼ同じ所を 2 度書くので、案に入れない。

### 案 A: 既存の流れに分岐を足す

`target_run.rs`・`procedure.rs`・`refs.rs`・`readonly_refusal.rs`・`desk.rs` のそれぞれに、オプションを見る分岐を足す。

- ✅ 新しいファイルが無い。`testonly` は普通の更新とほとんど同じなので、差が最も小さい。
- ❌ `checkonly` は、始まり・途中のイベント・締め・読み直しがどれも違う。`target_run.rs`（見込み 450 行）の表には、自動更新の枝がもう在り、分岐が重なる。
- ❌ 「確かめるだけのつもりが更新された」を防ぐ所が、多くの分岐に散る。

### 案 B: 確かめる・試すを別の手続きにする

`checkonly` と `testonly` のそれぞれに、要求 1 件の一周から総括までを新しいファイルで書く。

- ✅ 普通の更新のコードにほぼ触らない。置き換えの道を通らないことが、読めば分かる。
- ❌ 対象の順・飛ばし方・紐づくバルーン・待ち・2 段の総括をもう 1 度書く。前提の spec が決めた順を 2 か所で守ることになる。
- ❌ `testonly` は「締めの前までは普通の更新と同じ」（要件 3.2）なので、写しがいちばん大きくなる。

### 案 C: 流れは共有し、`checkonly` の対象 1 つだけを分ける（推し）

1. オプションを、どこまで進めるかの値 1 つ（普通・確かめるだけ・試すだけ）に畳んで、要求と依頼に持たせる。`recovery` は記録に残すだけで、値にしない。
2. 要求 1 件の一周（順・紐づくバルーン・総括の 2 段）は共有し、総括の名前の組だけを値で選ぶ。
3. 対象 1 つの一周は、`checkonly` だけ新しいファイル（約 100 行の見込み）に置く。始まりを送らず、`DiffDecided` で必ず止め、締めを 1 件送って待つ。
4. `testonly` は `target_run.rs` の観測の閉包に、`CommitBegin` で止める 1 か所と、止まった後の締めを足す。
5. 更新先を決める所は、断る判定の後・始まりの前に関数 1 つで置き、3 つの進め方が同じ関数を通る。

- ✅ `checkonly` の「書かない・読み直さない」を、短いファイル 1 つで読める。
- ✅ `testonly` は、普通の更新のテストをそのまま引き継げる。
- ❌ 前提の spec の口（`ports.rs`）と型に欄を足すので、前提の実装が設計から外れると手直しが要る。

**要求の型の変え方**は 2 つある。`RawUpdateRequest` を組む所と読む所は、テストを含めて 15 ファイル・42 行である。

| 形 | 良い所 | 悪い所 |
|---|---|---|
| 型を構造体にして、対象と進め方の 2 欄にする | 断り・預かり・記録のすべてに進め方が必ず付いて回る | 42 行の多くを直す |
| 今の型を残し、進め方を隣に添えて運ぶ | 直す所が少ない | 席の受け口・預かり・`refuse_executing`・`refuse` に引数が 1 つずつ増える。渡し忘れると、普通の更新として断る |

## 6. 規模と危険度

- **規模: M（3〜7 日）**。新しい仕組みは無く、既存の口とテストの足場に乗る。`roadmap.md` の見込み（10〜14 タスク）と合う。前提の spec の実装は含まない。
- **危険度: 中**。新しい技術は無い。危険は、前提の実装が設計とずれること、写さずに確かめる道が普通の更新と違うフォルダを見ること、`check-script-arg-checks` との着地の順の 3 つである。

## 7. 設計で決めること

1. **`Stopped` の見分け方**: 観測の閉包が控えるか、エンジンの `Stopped` に理由か一覧の欄を足すか。推しは閉包で、エンジンに触らずに済む。
2. **進め方の値を運ぶ形**: 5 節の表の 2 つ。
3. **写さずに確かめるフォルダ**: 写し先が在れば写し先、無ければ元にするか、いつも元にするか。推しは前者である。
4. **断る判定の取り出し方**: `prepare_target` を「判定」と「写し」の 2 つに分けるか、進め方を引数で渡すか。前提の spec の `needs_copy` との役目の分け方も合わせて決める。
5. **同梱の物の `testonly`**（議題 9）: 入れ先の中では作業場所を作らずに断るか、一時の置き場を使うか、普通の更新と同じに写すか。断るときの語を `fileio` と `readonly` のどちらにするかも決める。
6. **問い合わせの時機と 2 回の走行**: 「定義を取得する前」に直し、自動更新では答えを使い回すか。
7. **問い合わせに `None` が返ったとき**: 本来の更新先で続けるか、ゴーストが居なくなったとして依頼をやめるか。
8. **自動更新が確かめている間に来た `checkonly`**: 前提の spec のとおりに自動更新を取りやめると、更新しない要求のために、その回の自動更新が消える。取りやめるか、`checkonly` を `executing` で断るか。
9. **終了のときの片付け**（要件 3.8）: 「終了のときは次の更新が消す」と書いて約束を緩めるか、片付けを待つ形にするか。印の無い残りは、差分の無い走行では消えない。
10. **作者名の読み方**と、名前が無いときの Reference1。
11. **`check-script-arg-checks` との順**: どちらを先に実装するか。タグに合わない書き方の診断を「未対応」から「断り」へ変える側も決める。
12. **エンジンの失敗の記録**: `checkonly` の失敗を、今のとおり `error!` にするか、`EarlyFailureLog::Warn` を使うか。要件は決めていない。
13. **文書の範囲**: `briefing-shiori.md` と `doc/shiori/fragments/` を直すか。

## 8. 未決の議題への材料

| 議題 | 材料 |
|---|---|
| 1 `\![execute,install,url,URL,homeurl]` | 受け口は `install/` の `InstallCueSink` で、`nar` 以外の種別を `warn!(install_cue_unsupported_kind)` で断る。更新の窓口とはつながっていない。同居させると、`install/` と、`install_args` を移す `check-script-arg-checks` にも重なりが広がる |
| 2 総括の 1 段か 2 段か | 2 段と書く発生順序の節は「全ての更新が終わった後に」の文に続けて「更新チェックのみの場合は、それぞれ…となる」と書く。1 段と読める C2 と同じ書き方は、普通の更新の `\![update]`・`\![updateother]` の項にも在る（`OnUpdateResult`・`OnUpdateResultEx` が発生する、とだけ書く）。前提の spec は、そちらでも 2 段を採ると決めた。確かめるだけの更新だけを 1 段にすると、`OnUpdateCheckResult` と `OnUpdateCheckResultEx` の片方しか辞書に無いゴーストで、応えの有無がタグで変わる |
| 3 組み合わせ | 正典に記述は無い。3.1 のとおり `recovery` は比べ方を変えないので、実際に順を決めるのは `checkonly` と `testonly` だけである。SSP の動きは測っていない |
| 4 タグに合わない書き方 | さくらスクリプトの引数はカンマで切られる。`\![updateother,--shell=S,--option=checkonly,testonly]` の `testonly` は裸の語として届くので、仮の決めでは要求ごと断る。〔今〕の `update_cue_tests.rs` は裸の `checkonly` を断ると固定している。`check-script-arg-checks` は両方の書き方を「更新オプション」とみなす |
| 5 `OnUpdateCheckFailure` の Reference3 | 普通の更新の失敗（`failure_refs`）は、種別をいつも Reference3 に載せる。同じ関数を使えば、載せる側が既定になる。正典に無い欄を足すので、`compat-architecture.md` への登記が要る |
| 6 断る対象の `checkonly` | 正典の `readonly` は「読み取り専用フラグによる更新対象への書き込み失敗。」で、書かない確かめに使うと正典の意味から外れる。〔今〕の普通の更新も、エイリアスをこの語で断っている |
| 7 読み取りだけの起動 | `readonly_refusal.rs` は、`submit` の早い所で段に触れずに断る。確かめる道を通すと、ネットワークへ行かないという今の約束と、MCP・自動更新の判定まで見直しになる |
| 8 `testonly` の締め | SSP のヘルプ（開発用パレット）に材料が 2 つ在る。「更新チェックのみ」のスイッチは「更新イベントは発生しますが、実際にはファイルが上書きされません」、`testonly` と同じと正典が書く Update Full Check は「結果を更新ログに出します」。どちらも締めの Reference0 は書いていない。成功理由は `none` と `changed` の 2 語だけである |
| 9 書けない置き場の `testonly` | 3.4 の 2 番目。書ける zip 版では、仮の決めでも入れ先の中に作業場所ができる |
| 10 `recovery` | 3.1。受けて何も足さないことを、コードが裏づける |
| 11 作者名 | `Identity`・`BalloonDescriptNames` は、`craftman` と `craftmanw` を別々に持つ。`craftmanname` を読む所は無い |
| 12 使えない URL | 〔今〕SHIORI の `homeurl` が使えない URL を返したときも、`descript.txt` へは戻さず、エンジンが `paramerror` で失敗にする。仮の決めはこれと揃う |
| 13 更新先の無い対象 | 〔今〕`prepare_target` は、更新先の無い対象を写さない。`can_update` は 3 つの `descript.txt` と `homeurl` だけを見る。問い合わせる案は、この 2 つと自動更新の始める判定も変える |
| 14 時機 | 対象の直前に聞く案は、前提の spec が送出端を入れ替えた後の口をそのまま使える。`homeurl` は要求の始めに 1 回だけ聞くと前提の spec が決めているので、2 つの時機が並ぶ |

## 9. 要件の文で直した方がよい所

| 要件 | 指摘 | 根拠 |
|---|---|---|
| C15・5.2 | 引用が「`\![updateother]`やシェル・バルーン同時更新機能において、」を落としている。正典が挙げる場面は 2 つで、`\![update,shell]` のようにシェルだけを更新する場面は書いていない。全部の入口で問い合わせるのは areka の決めなので、議題か `compat-architecture.md` の登記に入れる | ukadoc `other_homeurl_override` の全文 |
| 5.11 | 自動更新では、始まりの直前には更新先がもう要っている | 3.5 |
| 3.8 | 終了のときの片付けは、前提の設計では約束できない | 3.2 |
| 3.9 | 入れ先の中に作業場所を作ることが在り、MSIX 版の決まりと合わない | 3.4 |
| 5.4 | Reference1 の「`descript.txt` の `name`」は、無いときの値を決めていない | 3.5 |
| 5.9 | 問い合わせを送れなかった場合（`None`）が無い | 3.5 |
| C11・C12 | 正典の項には「OnUpdateResultのエクスプローラ版。」「OnUpdateResultExのエクスプローラ版。」も在る。台本からの確かめに使ってよいことは C2 が裏づけるので、結論は変わらない | ukadoc の 2 項 |
| 「調べて分かったこと」の更新先の行 | 台帳の備考の古い所は、もう 1 つ在る（「引ける名前を決める表は username 1 つ」） | `shiori.toml` の `other_homeurl_override` の行 |

ほかの「調べて分かったこと」の行（オプションの今の扱い・差分の決め方・止める口・断る対象・読み取りだけの起動・説明書の 2 行・許可表・台本の検査）は、読んだ範囲でコードと文書に合っていた。

## 10. 設計へ持ち越す調べ物

- 前提の spec が着地した後に、`Proceed`・`CommitBegin`・`Stopped`・`wait_gap`・2 段の総括の実物を読み、3.3 と 4 節を見直す。前提の spec が `in_install_folder` を残したかも見る。
- `Stopped` の片付けで残った物に、エンジンが `warn!` を出すか。
- 写し先が在るのに、席が同梱の側のフォルダを指したままになる場面が、前提の spec の読み直しの後も残るか（7 節の 3 の重さが変わる）。
- SSP の実際の動き: `checkonly` の総括が 1 段か 2 段か、`testonly` の締めの Reference0、オプションの組み合わせ、`other_homeurl_override` の Reference2 の中身。Windows の PC が要る。
- 組み立て・テスト・実機の確かめ。

調べた範囲（ギャップ分析の時）: `crates/areka/src/update/`・`crates/areka-update/src/` の本番のソース（`commit.rs` は前半だけ。`manifest.rs`・`winhttp.rs`・`delete.rs`・`error.rs` は `grep` だけ）、kanade の問い合わせと許す名前の表、`user_root.rs`・`exit_wait.rs`・`catalog.rs` の関わる所、前提の spec の `requirements.md`・`design.md` の関わる節、`tasks.md` の見出しと境界。未完了の spec は `grep` で拾い、`check-script-arg-checks` のほかは当たった行だけを読んだ。

## 11. 設計の段の調べ（2026-12-30）

- **種類**: 既存の仕組みの拡張である。軽い調べ（`design-discovery-light.md`）を行った。外部のクレートと API は足さないので、Web の調べはしていない。
- **使ったスキル**: `kiro-spec-design`（手順と検査）、`japanese-writing`（文章）。`yomiyasu` の推敲はしていない。
- **読んだ物**: 前提の spec の `design.md` と `tasks.md` の全部・`requirements.md` の要件 3〜7・9、`check-script-arg-checks` の `design.md` の更新に関わる節、〔今〕の `update/` の本番のソース、`areka-update` の `lib.rs`・`outcome.rs`、`user_root.rs`、`actor_resources.rs`、`resources.rs`、`events_allowed.rs`、`catalog.rs` の関わる所、`seat_cues.rs`、`exit_wait.rs` の門、テストの支え。Linux で読んだだけである。

### 11.1 新しく分かったこと

| 事柄 | 分かったこと | 根拠 | 設計への影響 |
|---|---|---|---|
| 作者名を読む関数 | `read_descript` は空の値を落とす。`craftmanw` → `craftman` は `remove` 2 回で済む | `areka-parsers` の `parse_kv_lowercased`、`catalog.rs` の `homeurl` | `descript_author` を 1 つ足す |
| 許す名前の表に無いリソース | `ResourceOutcome::Failed` で返る。更新の側は「失敗」として本来の更新先で続くので、足し忘れは `error!` と `warn!` だけに出る | `actor_resources.rs` の `query_one` | 許可表に在ることをテストで固定する |
| 自動更新の断りの印 | 前提の設計は、自動更新の `prepare_target` を差分が在ると分かった後に呼ぶ。エイリアスとの重なりと入れ先の印は、それまで付かない | 前提の `design.md`「OrderProcedure」の 4・「TargetRun」の確かめの走行 | 問い合わせの前に、写さない見定めが自動更新にも要る（要件 5.12） |
| 確かめの走行が見るフォルダ | 〔今〕の `plan_copy` は写し先が在っても `Copy` を答える。前提の `needs_copy` をそのまま使うと、写しがもう在る対象でも元のフォルダで確かめる。元と写しの中身が違えば、差分の有無を取り違える | `user_root.rs` の `plan_copy`・`copy_for_write` | `locate_target` が先にフォルダを写しへ替えると、この取り違えも起きない |
| 診断の対応の表 | 相手の表の 6 行目は `Err(Option)` を、語が更新オプションなら「未対応」と分ける。この spec の後は、知っているオプションが `Err` になるのは合わない書き方だけになる | `check-script-arg-checks` の `design.md` の 306・327・464・511 行目 | 語によらず「断り」にすれば済む。`Refusal` の型は変えずに済む |
| `RawUpdateRequest` を使う所 | 対象を解くテストは要求だけを受ける。受け端・受付・預かり・断りだけが進め方を要る | `grep` | 外側を `RawOrder` で包む |

### 11.2 まとめ直し（synthesis）

- **一般化**: `checkonly` と `testonly` は「どこで止めるか」の違いだけなので、値 1 つ（`UpdateMode`）で表す。`recovery` は今の動きと同じなので、値にしない。
- **使う・作る**: 止める口・待ち・総括の 2 段は前提の spec、Reference つきの問い合わせは kanade、写しの判断は `user_root.rs` に在る物を使う。新しく作るのは、確かめるだけの一周と、写さない見定めだけである。
- **減らした物**: エンジンの型の変更、`TargetSpec` の作者名の欄、`TargetEnd` の新しい変種、`Refusal` の新しい変種、`TargetKind` ごとの `OnUpdateCheck*` の名前の組。どれも無くても要件を満たせる。

### 11.3 設計の決めと、採らなかった案

| 決め | 採らなかった案 | 理由 |
|---|---|---|
| `RawOrder` で包む | `RawUpdateRequest` を 2 欄の構造体にする | 解決のテストを含む約 42 行を直すことになる |
| 同上 | 進め方を隣の引数で渡す | 受け端の型と預かりでは引数が使えず、組の並びが増える |
| 口に既定の実装を付けない | 前提の `needs_copy` などと同じく既定を付ける | 本物の口の実装を忘れても組み立てが通り、断りが効かなくなる |
| 2 つ目の守りを `KanadePorts` に置く | 手続きの観測者だけで止める | 観測者の書き忘れで置き換えに届く |
| 同上 | エンジンの `UpdateRequest` に「置き換えない」の欄を足す | エンジンを変えずに同じ所で止められる |
| `Changed(件数)` を使い回す | `TargetEnd` に「確かめた」「試した」を足す | 総括の形は同じ（要件 2.12・3.5）で、前提の後は読み直しがこの値を見ない |
| 作者名は問い合わせる時に読む | `TargetSpec` に欄を足す | `TargetSpec` を組むテストが 8 ファイルに在る |
| `checkonly` の失敗は `error!` | `EarlyFailureLog::Warn` | 台本の作者が頼んだ確かめで、手で行う更新と水準を変える理由が無い |

### 11.4 設計の検査（review gate）

- 機械の検査: 要件の番号 72 件がすべて追跡の表に在る。境界の 4 節・ファイルの計画に空欄は無い。部品はすべて置き場を持つ。
- 読んでの検査: 直したのは 1 回で、自動更新で `error!` が残りうることを Risks に足した。要件の欠けや食い違いは見つからなかった。解釈が要った所は、`design.md` の Open Questions に 4 件挙げた。
