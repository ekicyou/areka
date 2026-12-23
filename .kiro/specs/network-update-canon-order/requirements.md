# Requirements Document

## Project Description (Input)
ゴーストの作者は、ネットワーク更新の間にゴーストへ届くイベントの順と間合いを前提に台詞を書く（「ダウンロードします」「照合します」「更新したで！」）。完了した `areka-P0-network-update` は、当時の正典（各イベントの定義だけ）と開発者の確定で流れを決めた。その後、正典 ukadoc に「ネットワーク更新イベントの発生順序」（`list_shiori_event.html#caption_updateorder`）が足された。areka の今の流れはこれと食い違い、SSP 向けに書かれた辞書では、台詞が途中で次の台詞に置き換わり、MD5 が合わないファイルを取り直さず、総括が期待と違う形で届く。

この spec は、ネットワーク更新のイベントの順と間合いを正典の発生順序に揃える。MD5 が合わないファイルは同じファイルを取り直す。正典が挙げる所では、それまでのイベントの台詞の再生が終わるまで待ってから次へ進む。対象（ゴースト・シェル・バルーン）ごとに一連のイベントを揃えて送る。総括は `OnUpdateResultEx` を 1 回送り、台本が返らなかったときだけ `OnUpdateResult` を続けて送る。詳細は `brief.md`（特に「Current State」の差 1〜5・「Approach」・各棚卸の再測定と申し送りの節）。

## Introduction
この spec は、ネットワーク更新でゴーストへ届くイベントの順と間合いを、正典 ukadoc の「ネットワーク更新イベントの発生順序」に揃える。手で行う更新の入口（メニュー・`\![updatebymyself]`・`\![update,…]`・`\![updateother,…]`）、更新先の解き方、各イベントの Reference の形、失敗理由の語は変えない。変えるのは次の 7 つである。

1. MD5 が合わないファイルを取り直す（要件 1）。
2. 正典が挙げる所で、台詞の再生が終わるまで待つ（要件 2）。
3. 対象ごとに一連のイベントを揃え、置き換えた中身を読み直してから締めを送る（要件 3）。
4. 総括を `OnUpdateResultEx` →（台本が返らなければ）`OnUpdateResult` の 2 段で送る（要件 4）。
5. 申し送り: 読み直しの後にゴーストの姿が出ないことと、読み直しに `OnGhostChanged` が紛れ込む穴を直す（要件 5）。
6. 起動時の自動更新（理由 `auto`）を足す（要件 9）。
7. ゴーストに紐づくバルーン（正典の「推奨バルーン」）を、まとめた更新の 4 つ目の対象にする（要件 10）。

優先度の区分は C、版は「いつか」（`roadmap.md` の台帳）。要件・設計・タスク分解までを文書だけのウェーブで進め、実装と実機の確かめは後で Windows の PC で行う。

brief だけでは決められなかった 12 点は、要件の討議（2026-12-23）で確定した。6 と 7 は、その討議で開発者が足した（brief は範囲の外に置いていた）。足した 2 つの細かな 7 点も、同じ討議で確定した。どれも末尾の「確定した決め」にまとめた。足した 2 つのギャップ分析（`research.md` の 12 節）で見つけた 1 点（表の 20 番）も確定し、同じ表に載せた。未決の議題は無い。

この文書で使う語:
- **対象**: 更新する物 1 つ。今のゴースト・今のシェル・今のバルーン・紐づくバルーンと、`\![updateother,…]` で名指したシェル・バルーン。
- **紐づくバルーン**: ゴーストの作者が、そのゴーストのバルーンとして示したバルーン（descript.txt の指定か、同梱の最初の 1 個）。正典の発生順序の「推奨バルーン」の位置に当てる（正典が「推奨」と呼び分ける鍵 `recommended.balloon`・`recommended.balloon.path` は読まない。要件 6.4）。利用者が今使っているバルーンとは別の物でありうる。決め方は要件 10.1。
- **自動更新**: 利用者が設定で入にしたとき、ゴーストを起こした後に areka が自分で始める更新。理由は `auto`。
- **手で行う更新**: メニューと台本から始める更新。理由は `manual`・`script`。
- **一連のイベント**: 対象 1 つに届く、始まり（`OnUpdateBegin`）から締めまでのイベント。
- **締め**: 対象 1 つの最後の知らせ。`OnUpdateComplete` か `OnUpdateFailure`。
- **総括**: 要求の最後に送る `OnUpdateResultEx`・`OnUpdateResult`。
- **取り直し**: MD5 が合わなかったファイルを、同じ更新の中でもう一度取得すること。
- **待つ所**: 依頼したゴーストの台詞の再生が終わるまで、更新を先へ進めない所。
- **読み直し**: 置き換えたファイルを使い始めるために、ゴースト・シェル・バルーンをディスクから読み込み直すこと。
- **依頼したゴースト**: 更新の要求を出したゴースト（メニューを開いたゴースト・台本を再生したゴースト）。
- イベント名は、ゴーストが対象のときの名（`OnUpdate*`）で書く。シェル・バルーンが対象のときは `OnUpdateOther*` に読み替える。

### 揃えた後の流れ（例）
メニューから更新し、ゴーストに差分 2 件、シェルに差分 1 件、バルーンは差分なしだった場合。〔待つ〕は、依頼したゴーストの台詞が終わるまで待つ所を表す。

1. `OnUpdateProcessExec`（台本が返らない）
2. `OnUpdateBegin` → `OnUpdateReady` →〔待つ〕
3. ファイル 1: `OnUpdate.OnDownloadBegin` → `OnUpdate.OnMD5CompareBegin` → `OnUpdate.OnMD5CompareComplete` →〔待つ〕
4. ファイル 2: 同じ 3 件 →〔待つ〕
5. 置き換え → ゴーストの読み直し → 読み直した後のゴーストへ `OnUpdateComplete`（`changed`）→〔待つ〕
6. `OnUpdateOtherBegin`（シェル）→ `OnUpdateOtherReady` →〔待つ〕→ ファイル 1 の 3 件 →〔待つ〕→ 置き換え → シェルの読み直し → `OnUpdateOtherComplete`（`changed`）→〔待つ〕
7. `OnUpdateOtherBegin`（バルーン）→ `OnUpdateOtherComplete`（`none`）→〔待つ〕
8. `OnUpdateResultEx` →（台本が返らなければ）`OnUpdateResult`

今の areka は、どこでも待たず、3 つの対象のファイルをすべて置き換えた後に 1 回だけゴーストを読み直し、ゴーストの `OnUpdateComplete` と `OnUpdateResult` を最後にまとめて送る。

### 自動更新の流れ（例）
設定を入にしてゴーストを起こし、ゴーストに差分 1 件、シェル・バルーンは差分なしだった場合。

1. 起動の挨拶（`OnBoot`）の台詞が終わる
2. `OnUpdateProcessExec`（`auto`・台本が返らない）
3. ゴーストの定義ファイルを取得する（この間、イベントは送らない）
4. 差分が在ると分かる → `OnUpdateBegin`（理由 `auto`）→ `OnUpdateReady` →〔待つ〕→ 以後は手で行う更新と同じ
5. シェル・バルーン: 差分なし → イベントは 0 件
6. `OnUpdateResultEx`（ゴーストの 1 つだけを載せる）→（台本が返らなければ）`OnUpdateResult`

3 つとも差分が無ければ、ゴーストへ届くのは 2 の 1 件だけである。

## 正典の発生順序
出どころは ukadoc「SHIORI Eventリスト > ネットワーク更新イベント > ネットワーク更新イベントの発生順序」（https://ukatech.shillest.net/ukadoc-spec/list_shiori_event.html#caption_updateorder ・足されたコミットは https://github.com/ukatech/ukadoc/commit/1ea881a40f9a99821c92b69ded742986de0755b0 ）。2026-12-23 に ukadoc の検索サーバーの写しで読んだ。この spec が根拠にする文を、原文のまま引く。

- 「MD5が一致しなかった場合は、同じファイルについて OnUpdate.OnDownloadBegin からやり直す。リトライ回数を超えても一致しなかった場合は、OnUpdateFailure（md5 miss）となり、以降のファイルは処理されない。」
- 「全ファイルの取得後、更新ファイルの置き換えとSHIORI・シェルなどの再読み込みを行ってから、OnUpdateComplete が発生する。したがって、OnUpdateComplete は再読み込み後のゴーストが受け取る。」
- 「途中で失敗（中断を含む）した場合は、その時点で OnUpdateFailure が発生して終了する。同じ更新で OnUpdateFailure と OnUpdateComplete の両方が発生することはない。」
- 「OnUpdateReady・各ファイルの処理の後・置き換え前には、それまでに発生したイベントのスクリプトの再生が終わるまで待ってから次へ進む。そのため、これらのイベントでスクリプトを返すと、その再生が終わるまで更新は次の段階に進まない。」
- 「OnUpdateReady のスクリプトの再生が終わり、ファイルの取得を始める時点で早送りキー（…）が押されていた場合、その更新では全てのファイルについて OnUpdate.OnDownloadBegin・OnUpdate.OnMD5Compare* が発生しない（ファイルの取得とMD5の照合そのものは行われる）。」
- 「自動更新（更新理由が auto）の場合、OnUpdateBegin は更新ファイルの有無が確認できた時点、つまり OnUpdateReady の直前に発生する。更新ファイルが無い場合と、更新ファイルの確認前に失敗した場合は、OnUpdateBegin・OnUpdateComplete・OnUpdateFailure のいずれも発生しない。」
- 「ゴースト以外（シェル・バルーンなど）の更新では、上記のイベント名が OnUpdateOther〜（…）に置き換わる。発生順序は同じ。」
- 「ゴースト本体・シェル・バルーンをまとめて更新する場合は、ゴースト → シェル → バルーン（→ 推奨バルーン）の順に、それぞれ上記の一連のイベントが発生する。全ての更新が終わった後に、最後に一度だけ OnUpdateResultEx が発生する。OnUpdateResultEx がスクリプトを返さなかった場合に限り、続けて OnUpdateResult が発生する。」

自動更新については、同じ「ネットワーク更新イベント」の次の 2 文も根拠にする。

- ネットワーク更新理由:「auto: SSPの設定などによる自動更新。」
- `OnUpdateProcessExec` の Reference0:「auto : あらかじめ設定した定期自動更新処理が動いた。」

設定の項目の名前と既定値は、SSP ヘルプ「設定：ゴースト(1)」から取る（`doc/settings-map.md` と同じ出どころ）:「起動時の自動更新を有効にする　設定された日数ごとに、ゴースト起動から少し経った時点で、自動的に更新の有無をチェックします。更新が存在した場合のみ、メニューから更新を実行した場合と同じ動作をします。標準では無効です。」「更新間隔（日）　自動更新の間隔を日数で設定します。1日以上で、標準は7日です。」

意味は ukadoc から取り、SSP の動きを測って合わせない。ukadoc が書いていない点は areka が決め、`doc/COMPAT_ARCHITECTURE.md` §8 に記す。

## 調べて分かったこと
2026-12-23 に `main`（`23fc674`）のコードと文書を読んで確かめた。行数と置き場は brief を書いた後に変わっている。

| 事柄 | 分かったこと | 根拠 |
|---|---|---|
| MD5 が合わないとき | 今は 1 回目の不一致でその対象を失敗にする。取り直さない | `crates/areka-update/src/lib.rs` の `walk` |
| 台詞の待ち | 今はどこでも待たない。イベントを送って返事を受けたら、すぐ次へ進む。返った台詞は、次のイベントの台詞に置き換わる | `crates/areka/src/update/procedure.rs` の `run_target` |
| 締めと読み直し | ゴーストの成功の `OnUpdateComplete` と総括は最後へ回す。どれかが `changed` なら、全対象の後に 1 回だけゴーストを読み直し、読み直した後に送る。シェル・バルーンの `OnUpdateOtherComplete` は、読み直す前のゴーストへその場で送る | 同じファイルの `run_order` |
| 総括 | メニュー・`\![updatebymyself]`・`\![update,…]` は `OnUpdateResult` だけ、`\![updateother,…]` は `OnUpdateResultEx` だけを送る | `crates/areka/src/update/mod.rs` の `judge` |
| 読み取りだけの起動の断り | `OnUpdateResultEx` と `OnUpdateResult` を、返事を見ずに 2 件とも送る | `crates/areka/src/update/readonly_refusal.rs` |
| 対象の順 | メニューと `all` はゴースト → シェル → バルーン。`\![update,balloon+ghost]` は書かれた順のまま | `mod.rs` の `CURRENT_ALL`・`update/update_cue.rs` の `parse_update_command` |
| 台詞の終わりを知る手段 | kanade に「イベントを送り、返事の台詞が終わった時に 1 回知らせる」口がすでに在る。終わり方は、最後まで・別の台詞に置き換わった・台本が返らなかった・利用者が中断した・終了や切替に入った、を区別して返る。brief の見込みどおり、kanade に新しい口を足さずに済む見込み（設計で確かめる） | `crates/areka-kanade/src/schedule/talk_gap.rs`・`change.rs` の `TalkGap` |
| シェル・バルーンだけの読み直し | 台本の `\![reload,ghost｜shell｜balloon]` と MCP の `reload` の窓口がすでに在る。シェル・バルーンは、ゴーストを降ろさずに読み直せる | `crates/areka-session/src/reload.rs`・完了 `areka-P0-mcp-reload` の要件 3・5・6 |
| 読み直しの後の姿 | `\![reload,ghost]` は、読み直しの前に出ていた面を出し直す（完了 `mcp-reload` の要件 3.8）。ネットワーク更新の読み直しは別の道を通り、出し直さない。`OnUpdateComplete`・`OnUpdateResult` に返事をしないゴーストは、更新の後に姿が出ない | 完了 `freeshell-install` の `real-machine.md`・`tasks.md` の Implementation Notes |
| `OnGhostChanged` の穴 | 読み直しの後に送るイベントが 1 件も無いと、切替の扱いになり `OnGhostChanged` を送る。今の流れでは総括が必ず在るので表に出ない | `crates/areka/src/update/desk.rs` の `reload`・`crates/areka-session/src/ghost_switch_boot.rs` |
| バルーン・シェルの写し（棚卸㉗の申し送り） | **`main` ではすでに直っている**。書ける置き場への写しは、対象を扱う直前に行う。`OnUpdateProcessExec` に台本が返ったときと、リソースを照会できなかったときは写さない（完了 `freeshell-install` で入った） | `procedure.rs` の `run_order`（`prepare_target` を呼ぶ位置） |
| 置き場の移動 | brief の `crates/areka/src/emo2_boot/` はもう無い。切替と読み直しは `crates/areka-session/src/`（`ghost_switch.rs`・`shell_balloon_switch.rs`・`reload.rs`）、台本の受け口は `crates/areka/src/update/update_cue.rs` に在る。`update/desk.rs` は 839 行、`procedure.rs` は 430 行、`worker.rs` は 341 行 | `wc -l` |
| 複数のゴースト | ゴーストは席ごとに複数起こせる。更新の要求・知らせ・読み直しは、依頼した席のゴーストに対して行う | `mod.rs` の `UpdateOrder::seat` |
| brief に無い正典の項 | 発生順序の節には、brief の差 1〜5 のほかに「早送りキーが押されていたら、ファイルごとのイベントを送らない」の項が在る。areka に早送りキーの設定は無い | 上の引用の 5 つ目 |
| 網羅台帳 | `doc/ukadoc-coverage/` に、発生順序の節そのものの行は無い（イベントごとの行だけ） | `grep caption_updateorder` が 0 件 |
| 自動更新の設定の置き場所 | 2 項目の置き場所は決まっている（P21・P22・「更新 › ゴーストの更新」・値は areka 全体・扱いは「後で持つ」）。設定画面の項目は、その値を持つ spec が働きと一緒に足す決まりである。先例は `log-file-retention`（P29）。受け持つ spec は決まっていなかった | `doc/settings-map.md` の 3 節・4 節・5.5・`crates/areka/src/settings/` |
| ゴーストに紐づくバルーン | 起動と切替のバルーンは「利用者の記憶 → descript.txt の `default.balloon.path` → `balloon` → 同梱の最初の 1 個 → 唯一 → 既定 → 無作為」の順で決まる。`recommended.balloon`・`recommended.balloon.path` は読まない（切替のときの警告の出し方が決まっていない・`roadmap.md` の覚え書き） | `crates/areka-session/src/boot_config.rs` の `resolve_balloon_for_ghost`・`crates/areka-ghost/src/catalog.rs` |
| 3 つをまとめて更新する入口 | メニュー・`\![updatebymyself]`・引数なしと `all` の `\![update]` が、今のゴースト・シェル・バルーンを対象にする | `update_cue.rs` の `parse_update_command`・`desk.rs` |

## Boundary Context
- **In scope**:
  - MD5 が合わないファイルの取り直しと、上限を超えたときの失敗。
  - 正典が挙げる所と、対象の間・総括の前で、依頼したゴーストの台詞が終わるまで待つこと。
  - 対象ごとに一連のイベントを揃えること。ゴースト → シェル → バルーンの順。対象ごとの読み直しと、読み直した後に締めを送ること。
  - 総括の 2 段送り（読み取りだけの起動の断りを含む）。
  - 起動時の自動更新（設定画面の 2 項目・始める時機・理由 `auto`・差分が分かるまでイベントを送らない流れ・確かめた日の記録）。
  - ゴーストに紐づくバルーンを、まとめた更新の 4 つ目の対象にすること。
  - 更新による読み直しの後にゴーストの姿が出ていることと、`OnGhostChanged`・`OnBoot` が紛れ込まないこと。
  - 記録、`doc/COMPAT_ARCHITECTURE.md` §8、網羅台帳の備考、利用者向けの説明、決定論のテスト、実機の確かめ。
- **Out of scope**:
  - 自動更新にかかわる SSP の設定のうち、`doc/settings-map.md` が置かないと決めたもの（置き場ごとに自動更新を外す・テスト版も対象にする）と、areka 自身の新しい版の知らせ（同 P23）。
  - 更新のオプション（`checkonly`・`testonly`・`recovery`・`--option=`）、`OnUpdateCheck*` の 4 語、`other_homeurl_override`（`update-check-options`）。
  - ゴーストの descript.txt の `recommended.balloon`・`recommended.balloon.path` を読むことと、バルーンの切替のときの警告（`roadmap.md` の覚え書き）。
  - 早送りキーによるイベントの省略、更新の途中で利用者が取りやめる操作（理由 `artificial`）。
  - 手で行う更新の入口の増減、更新先の解き方、各イベントの Reference の形、失敗理由の語の表、二重起動の断り方、エイリアスの断り方。
  - 起動と切替のときのバルーンの決め方（完了 `areka-P0-ghost-standard-balloon`・`areka-P0-ghost-inner-balloon`）。
  - 取得・差分・確定・`delete.txt` の規則（完了 `areka-P0-update-engine`）。エンジンで変えるのは、取り直しと、待つ所で止まれるようにすることだけ。
  - ゴースト切替の入口の判定と既定のゴーストへ戻す扱い（完了 `areka-P0-ghost-shell-balloon-switch`）、インストールの手続き、網羅台帳の生成器。
  - 台本の `\![reload,…]` と MCP の `reload` の振る舞い（完了 `areka-P0-mcp-reload`）。
  - 同じシェル・バルーンを使っている、ほかの起動中のゴーストの読み直し。
- **Adjacent expectations**:
  - 完了 `areka-P0-kanade` の「台詞の終わりを 1 回知らせる口」に依る。どの台詞を再生し、どの台詞で置き換えるかという kanade の決まりは変えない。
  - 完了 `areka-P0-mcp-reload` の読み直しの見え方（送らないイベント・面の出し直し・組めなかったときに今の表示を保つ）に依る。
  - 完了 `areka-P0-update-engine` の「全部入るか 1 つも入らないか」の保証に依る。取り直しを足しても保証を変えない。
  - 完了 `areka-P0-network-update` の要件のうち、この spec が改めるのは 1.6（`\![update,…]` の対象の順）・2.7・2.10・2.16（締めを最後へ回す）・3.1（総括の種類）・5.2・5.3・5.5（読み直しの時機と起動の知らせ）である。読み取りだけの起動の断りが送る総括、理由が `manual`・`script` の 2 つであること、`OnUpdateProcessExec` をメニューからだけ送ること、対象が今の 3 つだけであることも改める（要件 4.8・9・10）。ほかは今のまま保つ。完了した spec の文書は書き換えない。
  - 設定画面の骨組みと項目の足し方は、完了 `reactor-settings-window` と `doc/settings-map.md` に依る。
  - 紐づくバルーンの決め方は、完了 `areka-P0-ghost-standard-balloon`・`areka-P0-install-companion-canon`・`areka-P0-ghost-inner-balloon` の今の決まりに依る。
  - `update-check-options` は、この spec の後に、同じ待ちと総括の 2 段の上へ「確かめるだけ」の枝を足す。
  - `update/desk.rs`・`crates/areka-session/src/{ghost_switch.rs, reload.rs}` を触る spec（`update-check-options`・`shell-companion-balloon` ほか）とは、実装を同時に進めない。

## Requirements

### Requirement 1: MD5 が合わないファイルを取り直す

**Objective:** As a ゴーストの作者と更新する利用者, I want 壊れて届いたファイルを同じ更新の中で取り直してもらえること, so that 1 回の取得の乱れで更新全体が失敗せず、照合の失敗と取り直しの台詞が正典の順で出る

#### Acceptance Criteria

1. When 落としたファイルの MD5 が定義ファイルの値と合わず、そのファイルの取り直しが上限に達していない, the areka shall `OnUpdate.OnMD5CompareFailure` を送った後、同じファイルを `OnUpdate.OnDownloadBegin` から取り直す（`OnUpdate.OnDownloadBegin` → `OnUpdate.OnMD5CompareBegin` → `OnUpdate.OnMD5CompareComplete` か `OnUpdate.OnMD5CompareFailure` を、同じファイル名・同じ番号・同じ件数の Reference でもう一度送る）。
2. The areka shall 取り直しの上限を 1 ファイルにつき 2 回（最初の取得と合わせて 3 回）とする。
3. The areka shall 取り直しの回数をファイルごとに数え、次のファイルへ持ち越さない。
4. When 取り直したファイルの MD5 が合った, the areka shall `OnUpdate.OnMD5CompareComplete` を送り、最初から合ったときと同じに次のファイルへ進む（締めと総括の件数・ファイル名の一覧に、取り直しの有無で差を付けない）。
5. If 上限まで取り直しても MD5 が合わない, then the areka shall 最後の `OnUpdate.OnMD5CompareFailure` の後に `OnUpdateFailure`（Reference0＝`md5 miss`・Reference1＝そのファイル名）を送り、残りのファイルを取得せず（残りのファイルの `OnUpdate.OnDownloadBegin` は 0 件）、その対象のフォルダを更新の前のままにする。
6. The areka shall `OnUpdate.OnMD5CompareBegin`・`OnUpdate.OnMD5CompareComplete`・`OnUpdate.OnMD5CompareFailure` の Reference2（落としたファイルの MD5）に、その回に落としたファイルの値を載せる。
7. The areka shall MD5 の不一致のほかの失敗（取得の応答が成功以外・時間切れ・接続できない・手元の読み書きの失敗）では取り直さず、今のとおりその時点で対象を失敗にする。
8. The areka shall 取り直しの前に、決まった長さの待ち時間を置かない（挟むのは要件 2 の台詞の待ちだけ）。
9. When シェル・バルーンが対象である, the areka shall 同じ取り直しを `OnUpdateOther*` の名で行う。

### Requirement 2: 台詞の再生が終わるまで待ってから次へ進む

**Objective:** As a ゴーストの作者, I want 更新のイベントに返した台詞が最後まで再生されてから次の段へ進むこと, so that 「ダウンロードします」「照合します」「更新したで！」が、途中で次の台詞に置き換わらない

#### Acceptance Criteria

1. The areka shall 対象 1 つの更新で、正典が挙げる次の所に達したら、依頼したゴーストが再生している台詞が終わるまで待ってから先へ進む: ⑴ `OnUpdateReady` を送った後、最初のファイルの取得の前 ⑵ ファイルごとの照合の結果（`OnUpdate.OnMD5CompareComplete`・`OnUpdate.OnMD5CompareFailure`）を送った後、次のファイル・取り直し・失敗の知らせへ進む前 ⑶ 最後のファイルの照合の結果を送った後、対象のフォルダを置き換える前（⑵ と同じ 1 回の待ち）。
2. While 待っている, the areka shall 次のファイルの取得・対象のフォルダの置き換え・次のイベントの送信を始めない。
3. When 待つ所に達した時点で、依頼したゴーストが台詞を再生していない（イベントに台本が返らなかった・台詞がもう終わっている）, the areka shall 待たずに先へ進む（決まった長さの待ち時間を足さない）。
4. The areka shall 待ちの終わりを「依頼したゴーストが再生中の台詞を持たなくなった時」とする。更新のイベントの台詞が別の台詞（撫でられたときの返事など）に置き換わったときは、置き換えた台詞が終わるまで待つ。
5. When 利用者が再生中の台詞を中断した, the areka shall 台詞が終わったものとして先へ進み、更新を取りやめない。
6. The areka shall 待ちに時間の上限を置かない（選択肢で止まる台本を返したゴーストでは、利用者が選ぶか台詞が終わるまで、更新は先へ進まない）。
7. The areka shall 正典が挙げていない次の所でも、同じ待ちを挟む: ⑴ 対象 1 つの締め（`OnUpdateComplete`・`OnUpdateFailure`）を送った後、次の対象の始まりを送る前 ⑵ 最後の対象の締めを送った後、総括を送る前。
8. The areka shall 要件 2.1 と 2.7 のほかの所では待たない: `OnUpdateBegin` と `OnUpdateReady` の間、`OnUpdate.OnDownloadBegin` と `OnUpdate.OnMD5CompareBegin` の間、`OnUpdate.OnMD5CompareBegin` と照合の結果の間、差分が 0 件のときの `OnUpdateBegin` と `OnUpdateComplete`（`none`）の間、MD5 の不一致のほかの失敗（取得・読み書き）が起きた時点と `OnUpdateFailure` の間。
9. While 待っている, the areka shall ゴーストの描画・台詞の再生・マウスへの反応・メニュー・終了の操作を止めない。
10. While 待っている, the areka shall 更新が走っている間の今の扱いを変えない。断るのは、メニューの「ネットワーク更新」（選べない）・新しい更新の要求（`executing`）・シェルとバルーンの切替（台本とメニューの両方）・メニューからのゴースト切替・MCP の読み直しである。台本の `\![reload,…]` と台本からのゴースト切替は、今のとおり止めない。自動更新が差分を確かめている間だけは、要件 9.20 の例外に従う。
11. If 待っている間にアプリまたは Windows の終了が始まる, then the areka shall 待ちをやめ、まだ置き換えていない対象のフォルダには何も書かず、以後のイベントを送らない（終了で更新を待つ上限 3 秒は今のまま）。
12. If 待っている間に依頼したゴーストが居なくなる（別のゴーストへの切替・ゴーストを閉じる）, then the areka shall 待ちをやめ、今の「更新の途中でゴーストが居なくなった」ときの扱いに従う（その対象はファイルの上で最後まで進め、以後のイベント・残りの対象・総括・読み直しを行わない）。

### Requirement 3: 対象ごとに一連のイベントを揃え、読み直してから締めを送る

**Objective:** As a ゴーストの作者, I want ゴースト・シェル・バルーンのそれぞれで、始まりから締めまでのイベントがまとまって届き、成功の締めは新しい中身を読み直した後に届くこと, so that 「更新したで！」を新しい辞書が言い、シェルやバルーンの更新の台詞がゴーストの更新の台詞と混ざらない

#### Acceptance Criteria

1. The areka shall 対象 1 つの一連のイベント（始まり → 差分の一覧 → ファイルごとの知らせ → 締め）を送り終えてから、次の対象の始まりを送る（ある対象の締めが、後の対象のイベントより後に届くことは 0 件）。
2. When 要求が今のゴースト・今のシェル・今のバルーンのうち 2 つ以上を対象にする（メニュー・`\![updatebymyself]`・`\![update,…]`）, the areka shall 台本に書かれた順によらず、ゴースト → シェル → バルーンの順に更新する（紐づくバルーンを足すときは、その後に置く。要件 10）。
3. The areka shall `\![updateother,…]` の対象を、今のとおり台本に並んだ順に更新する。
4. When 今のゴーストの更新で、差分のファイルの置き換えと削除が済んだ, the areka shall 同じゴーストを読み直し、読み直した後のゴーストへ `OnUpdateComplete`（Reference0＝`changed`）を送る（読み直す前のゴーストへは送らない）。
5. The areka shall 更新によるゴーストの読み直しを、台本の `\![reload,ghost]` と同じ見え方にする: 降ろす側へ `OnGhostChanging`・`OnClose` を送らず、終了の挨拶を再生せず、窓は同じゴーストを起動し直したときと同じ位置に並べる。違いは、起こした後に `OnUpdateComplete` を 1 回送ることだけとする。
6. When 今使っているシェルの更新で、差分のファイルの置き換えと削除が済んだ, the areka shall ゴーストを降ろさずにそのシェルを読み直して表示を新しい中身に替え、その後で `OnUpdateOtherComplete`（`changed`）を送る。
7. When 今使っているバルーンの更新で、差分のファイルの置き換えと削除が済んだ, the areka shall ゴーストを降ろさずにそのバルーンを読み直して表示を新しい中身に替え、その後で `OnUpdateOtherComplete`（`changed`）を送る。
8. When `\![updateother,…]` で名指したシェル・バルーンが今使っている物でない, the areka shall 読み直さず、置き換えと削除が済んだ時点で `OnUpdateOtherComplete` を送る。名指した物が今使っている物なら、要件 3.6・3.7 と同じに読み直す。
9. When 対象の更新が差分 0 件（`none`）または失敗で終わった, the areka shall その対象では読み直さず、締めをその場で今のゴーストへ送る（ゴーストの `OnUpdateComplete`〔`none`〕を全対象の後へ回す今の形をやめる）。
10. The areka shall ゴーストを読み直した後に続く対象のイベントと総括を、読み直した後のゴーストへ送る。
11. The areka shall 読み直した後に送るイベント（締め・次の対象のイベント・総括）を、読み直したゴーストがイベントを受け取れる状態になってから送り、1 件も落とさない。
12. The areka shall 読み直しを、そのとき依頼したゴーストが再生している台詞が終わってから始める（今のまま）。
13. The areka shall 対象 1 つにつき、締めを `OnUpdateComplete` か `OnUpdateFailure` のどちらか 1 件だけ送る（両方を送ることは 0 件）。途中で依頼をやめた場合（要件 2.11・2.12・3.14）と、初回の起動の記録が無いゴーストを読み直した場合（要件 5.4）だけは 0 件とする。
14. If ゴーストの読み直しでゴーストを起こせない, then the areka shall 今の切替の失敗と同じく既定のゴーストへ戻し、`OnUpdateComplete`・残りの対象の更新・総括を行わず（既定のゴーストへ送る更新のイベントは 0 件）、`warn!` を 1 件残す。
15. If シェルまたはバルーンの読み直しで新しい中身を組めない、または読み直しを始められない（同じ時にゴーストの台本が `\![reload,…]` を出している など）, then the areka shall 今の表示を保ち、ファイルの置き換えは済んでいるので `OnUpdateOtherComplete`（`changed`）を送り、理由を記録に 1 件残す（組めなかったときは `error!`、始められなかったときは `warn!`。更新した中身は、次に読み込むときに効く）。
16. If ゴーストの読み直しを始められない（切替の予約が在る・切替の入口が受け付けない）, then the areka shall 読み直さずに `OnUpdateComplete`（`changed`）を今のゴーストへ送り、残りの対象と総括を続け、`warn!` を 1 件残す（更新した中身は次の起動で効く）。
17. The areka shall 読み直すのを、依頼したゴーストと、そのゴーストが使っているシェル・バルーンだけにする。同じシェル・バルーンを使っているほかの起動中のゴーストは読み直さない（今のとおり記録だけ残す）。
18. The areka shall 更新の確定で消せなかった古いファイル（読み込み中の SHIORI の DLL の古い写しなど）を、ゴーストの読み直しで古い SHIORI を降ろした後に消す今の扱いを保つ。
19. The areka shall SHIORI リソース `homeurl`・`useorigin1` の照会を要求の始めの 1 回のままとし、ゴーストを読み直した後のイベントにも同じ値を使う。
20. The areka shall コマンドライン引数で起こしたゴーストも、台本の `\![reload,ghost]` と同じ道で読み直す（今は読み直さず、更新した中身は次の起動で効く）。

### Requirement 4: 総括を `OnUpdateResultEx` → `OnUpdateResult` の 2 段で送る

**Objective:** As a ゴーストの作者, I want 一括の結果がまず `OnUpdateResultEx` で届き、それに応えない辞書には `OnUpdateResult` で届くこと, so that 新しい形に対応した辞書は 1 回だけ話し、古い形の辞書も今までどおり結果を話せる

#### Acceptance Criteria

1. When 要求の対象（飛ばした対象を除く）をすべて終えた, the areka shall 入口（メニュー・`\![updatebymyself]`・`\![update,…]`・`\![updateother,…]`）によらず、`OnUpdateResultEx` を 1 回送る。
2. When `OnUpdateResultEx` に台本が返らなかった（返事なし・空の台本）, the areka shall 続けて `OnUpdateResult` を 1 回送る。
3. When `OnUpdateResultEx` に台本が返った, the areka shall `OnUpdateResult` を送らない（0 件）。
4. The areka shall 2 つの総括の Reference を今の形のまま、実行した順に対象 1 つにつき 1 つ載せる（`OnUpdateResultEx`＝`名前\x01種別\x01OK|NG\x01件数または理由`、`OnUpdateResult`＝`種別\x01OK|NG\x01件数または理由`。失敗の原因のファイルが分かれば `\x01ファイル名` を足す）。
5. The areka shall 総括を、最後の対象の締めの台詞が終わってから（要件 2.7）、依頼したゴースト（読み直していれば読み直した後のゴースト）へ送る。
6. The areka shall 総括を送らない場合を今のままにする: 対象が全部飛ばされた・二重起動を断った・`OnUpdateProcessExec` に台本が返った・途中でゴーストが居なくなった・終了が始まった・読み直しでゴーストを起こせなかった。
7. The areka shall ゴーストがどちらの総括にも台本を返さなかったとき、代わりの台詞や画面を出さない（今のまま）。
8. When 読み取りだけの起動（`--option readonly`）で更新を断る, the areka shall 成否の欄が空の `OnUpdateResultEx` を送り、台本が返らなかったときだけ同じ形の `OnUpdateResult` を続けて送る（今は、返事を見ずに 2 件とも送る）。

### Requirement 5: 読み直しの後も姿が出ていて、切替や起動の知らせが紛れ込まない

**Objective:** As a ゴーストを更新した利用者, I want 更新の後にゴーストの姿が消えたままにならないこと, so that 更新の知らせに応えないゴーストでも、更新の後に右クリックのメニューを開いて使い続けられる

#### Acceptance Criteria

1. The areka shall 更新によるゴーストの読み直しの後、読み直しの前に各スコープに出ていた面・着せ替え・非表示の状態を、台本の `\![reload,ghost]` と同じ決まり（完了 `areka-P0-mcp-reload` の要件 3.8）で出し直す。
2. When 読み直した後のゴーストが `OnUpdateComplete` に台本を返さなかった, the areka shall 出し直した姿をそのまま保つ（姿が 1 つも出ていない状態で更新を終えることは 0 件）。
3. When 読み直した後のゴーストが `OnUpdateComplete` に台本を返した, the areka shall 出し直した姿の上でその台本を再生する（面は台本の指定が後から勝つ）。
4. The areka shall 更新による読み直しで、`OnBoot`・`OnGhostChanged`・`OnGhostChanging`・`OnClose`・`OnShellChanging`・`OnShellChanged`・`OnBalloonChange` を送らない（0 件）。読み直した後に送るイベントが 1 件も無い場合も同じとする（今は、その場合に `OnGhostChanged` を送る）。初回の起動の記録がまだ無いゴースト（初回の挨拶が終わる前に更新した場合）だけは、完了 `areka-P0-kanade` の決まりのとおり `OnFirstBoot` が読み直した後の最初の知らせになる（今のまま。このとき `OnUpdateComplete` は送らない）。
5. The areka shall 読み直した後のゴーストが `OnUpdateComplete` に台本を返さなくても、`OnBoot` へ続けない（今のまま）。

### Requirement 6: 変えないことと、持たないこと

**Objective:** As a ゴーストの作者と後続の spec の開発者, I want この spec が変える範囲がイベントの順と間合いに限られていること, so that 今動いている辞書の Reference の読み方や入口の使い方が変わらず、隣の spec と持ち場が重ならない

#### Acceptance Criteria

1. The areka shall 手で行う更新について、次を今のまま変えない: 入口 4 つ、今のゴースト・シェル・バルーンと名指した対象の解き方、更新先の解き方（SHIORI リソース `homeurl` → `descript.txt` の `homeurl`）、更新先の無い対象を飛ばすこと、`OnUpdateProcessExec`（台本の入口では送らない・台本が返れば標準の手続きをしない）、二重起動の断り（`OnUpdateFailure` の `executing`）、エイリアスの断り、各イベントの Reference の形、`useorigin1` の数え方、失敗理由の語の表。
2. The areka shall この spec で新しいイベント名を作らない（0 個）。送るのは今の 19 語だけとする。
3. The areka shall 更新の理由を `manual`・`script`・`auto` の 3 つにし、`auto` を要件 9 の自動更新にだけ使う（手で行う入口の理由は今のまま）。
4. The areka shall ゴーストの descript.txt の `recommended.balloon`・`recommended.balloon.path` を読まず、バルーンの切替のときの警告も足さない（紐づくバルーンは要件 10.1 の決め方で解く）。
5. The areka shall 早送りキーによるイベントの省略を持たず、キーの状態によらず `OnUpdate.OnDownloadBegin`・`OnUpdate.OnMD5CompareBegin`・照合の結果を送る。
6. The areka shall 更新のオプション（`checkonly`・`testonly`・`recovery`・`--option=`）の付いた要求を今のとおり断り、`OnUpdateCheckComplete`・`OnUpdateCheckFailure`・`OnUpdateCheckResult`・`OnUpdateCheckResultEx` を送らない。
7. The areka shall 更新の途中で利用者が更新を取りやめる操作を足さない（失敗理由 `artificial` を送ることは 0 件）。
8. The areka shall 同梱のバルーンとシェルを書ける置き場へ写す処理を、その対象を扱う直前に行い、依頼をやめた後（`OnUpdateProcessExec` に台本が返った・リソースを照会できなかった・前の対象の途中でゴーストが居なくなった）は 1 つも写さない（`main` の今の順を、順を組み替えた後も保つ）。
9. The areka shall 失敗した対象のフォルダを更新の前のままにする保証（全部入るか 1 つも入らないか）を、取り直しと待ちを足した後も保つ。

### Requirement 7: 記録と文書が新しい流れに揃う

**Objective:** As a 利用者と後続の spec の開発者, I want 待った所・取り直し・読み直しが記録から追え、説明書と対応表が実物と食い違わないこと, so that 更新が止まって見えるときに理由を調べられ、次の作業が古い前提に立たない

#### Acceptance Criteria

1. The areka shall 待つ所ごとに、どのイベントの後で待ったかと、待ちの終わり方（台詞が最後まで流れた・別の台詞に置き換わった・利用者が中断した・台詞が無かった・終了が始まった・ゴーストが居なくなった）を記録に残す。
2. The areka shall 取り直すたびに `warn!` を 1 件残す（更新先・ファイル名・何回目か・定義ファイルの MD5・落としたファイルの MD5）。
3. The areka shall 対象ごとの読み直しの始まりと結果、総括の 2 段のどちらを送ったか（`OnUpdateResultEx` に台本が返ったか）を記録に残し、記録の無い分かれ目を作らない（0 本）。
4. The 本仕様 shall `doc/COMPAT_ARCHITECTURE.md` §8 の「更新の後に読み直す時機と、読み直した後の起動の知らせ…」の行、「MD5 の照合の始まりと結果の知らせ」の行、「`--option readonly` で断ったインストールと更新でゴーストへ送る物」の行、「更新の進捗の知らせの返事どうしの台詞の置き換え」の行を新しい流れに書き換え、正典が書いていない点の areka の決め（取り直しの上限・待ちの終わり方・対象の間と総括の前の待ち・待ちに上限が無いこと・読み直しの後の姿・早送りキーを持たないこと・自動更新を始める時機と確かめた日の数え方・自動更新の総括に載せる対象・紐づくバルーンの決め方）を記す。
5. The 本仕様 shall 網羅台帳 `doc/ukadoc-coverage/ledger/shiori.toml` の、流れが変わるイベントの行の備考を新しい流れに合わせ、報告書を生成器で作り直す（`OnUpdateCheck*` の 4 行の備考「エンジンに途中で止める口が無い」も、止める口が入って古くなるので直す。行の状態は動かさない。発生順序の節の行は、台帳に無い間は足さない）。
6. The 本仕様 shall 利用者向けの説明の「更新のしかた」を、着地の時点で説明の元になっている文書（`dist/README.txt` か、引っ越した後はマニュアルの章）で新しい見え方に合わせる（台詞が終わるまで次へ進まない・ゴースト・シェル・バルーンごとに読み直す・更新の後も姿が出ている）。読み取りだけの起動で更新を断ったときにゴーストへ送る物の説明も、要件 4.8 に合わせる。自動更新の 2 つの設定と、紐づくバルーンも更新されることの説明を足す。
7. The 本仕様 shall 完了した spec の文書を書き換えない。
8. The 本仕様 shall 本番のコードが読む環境変数と、外部のクレートを足さない（どちらも 0 個）。
9. The 本仕様 shall 完了時に次を申し送る: `update-check-options` へ、確かめるだけの更新も同じ待ちと 2 段の総括（`OnUpdateCheckResultEx` → `OnUpdateCheckResult`）に乗せること。`recommended.balloon`・`recommended.balloon.path` を読む仕様（未起票・`roadmap.md` の覚え書き）へ、紐づくバルーンの決め方の先頭に推奨の指定を足すこと。
10. The 本仕様 shall `doc/settings-map.md` の P21・P22 の扱いを「持つ」に直し、同 1.3 が挙げる所のうち、直す必要の在る所（3 節の段・4 節の行・7.2 の行・7.6 の数）を合わせる。
11. The areka shall 自動更新を始めたこと、始めなかった理由（間隔の内・読み取りだけの起動）、ほかの更新が終わるのを待ったこと、差分が無く何も送らなかったこと、確かめた日時を書いたことを記録に残す。

### Requirement 8: 決定論のテストと実機の確かめ

**Objective:** As a 開発者, I want イベントの順・待ち・読み直しの分かれ目がテストで固定され、本物の配布サイトで 1 周を通してあること, so that 後の変更で順が黙って崩れず、作者が頼る間合いが実機でも成り立つ

#### Acceptance Criteria

1. The 本仕様 shall ネットへ出ない偽の取得と偽の SHIORI で、送られるイベントの名前・順・Reference・宛先（読み直す前のゴーストか後のゴーストか）を、次の場合について判定する: ⑴ 対象 1 つの 4 経路（`none`・`changed`・取得の失敗・上限まで取り直しても MD5 が合わない） ⑵ 取り直しで MD5 が合う ⑶ ゴースト・シェル・バルーンの 3 つをまとめた更新で、成功・失敗・`none` が混ざる ⑷ `\![updateother,…]`（今使っている物と、使っていない物）。
2. The 本仕様 shall 待ちを、実時間を待たない形で、次の 3 点について判定する: ⑴ 台本を返したイベントの後は、台詞が終わるまで次のイベントと置き換えが 0 件である ⑵ 台本を返さなければ待たずに進む ⑶ 別の台詞への置き換わり・利用者の中断・終了の始まり・ゴーストが居なくなった場合は、それぞれ要件 2.4・2.5・2.11・2.12 のとおりに進む。
3. The 本仕様 shall 総括の 2 段を判定する: `OnUpdateResultEx` に台本が返れば `OnUpdateResult` は 0 件、返らなければ 1 件。入口 4 つと、読み取りだけの起動の断りの両方で判定する。
4. The 本仕様 shall 読み直しを、次の 4 点について判定する: ⑴ 対象ごとの読み直しの順（要件 3.4・3.6・3.7） ⑵ 要件 5.4 のイベントが 0 件である ⑶ 読み直した後に面が出ている（要件 5.1・5.2） ⑷ ゴーストを起こせなかったとき（要件 3.14）と、シェル・バルーンを組めなかったとき（要件 3.15）の進み方。
5. The 本仕様 shall エンジンの取り直し（回数・上限・上限を超えたら対象のフォルダが更新の前のままであること）を `crates/areka-update/` のテストで判定する。
6. The 本仕様 shall 要件 6.8 の写しの時機（依頼をやめた後は 1 つも写さない）を判定する。
7. The 本仕様 shall 既存のテストを、置き換え無しに消さない。振る舞いが変わる判定（`crates/areka/src/update/` の `worker_path_tests.rs`・`desk_reload_tests.rs`・`procedure_reload_tests.rs` ほか）は、新しい順を固定する形へ書き換える。
8. The 本仕様 shall 完了した `kanade`・`mcp-reload`・`ghost-shell-balloon-switch` の既存のテストが通ることで、更新の外の振る舞いが変わっていないことを確かめる。
9. The 本仕様 shall ネットへ出るテストを常時のテストに入れない。
10. When 実機で確かめる, the 開発者 shall emo2 の配布サイトに差分を置いて 1 周し、次を見て記録する: ⑴ 進み具合の台詞が最後まで再生されてから次の台詞が出る ⑵ ゴーストが引っ込んで戻った後に「更新成功」の台詞が出て、その台詞が終わってから総括が届く ⑶ 差分の無い 2 回目は読み直さず、「更新無し」の台詞が出る ⑷ 更新の知らせに応えない試験用のゴーストでも、更新の後に姿が出ていてメニューを開ける ⑸ MD5 の合わないファイルを置いた更新で、取り直しの後に `md5 miss` で失敗し、ゴーストのフォルダが元のままである（ローカルの http でよい） ⑹ 自動更新を入にして起動し、差分が在るときは挨拶の後に更新の台詞が出て、差分が無いときは何も話さない ⑺ 紐づくバルーンと別のバルーンを使っている間に更新し、紐づくバルーンのフォルダも新しくなる。
11. The 本仕様 shall Windows でしか動かない確かめ（組み立て・テストの実行・実機の 1 周）を、実装の時に行う。文書だけのウェーブの間は、確かめていない事を確かめていないと書く。
12. The 本仕様 shall 自動更新を、時計を差し替えられる形で、次の場合について判定する: ⑴ 設定が切なら始めない（0 回） ⑵ 間隔の内なら始めず、間隔が経っていれば 1 回始める ⑶ 差分が 0 件の対象と、差分が分かる前に失敗した対象のイベントが 0 件である ⑷ 差分が在る対象では `OnUpdateBegin` が `OnUpdateReady` の直前に届き、理由が `auto` である ⑸ 総括に載る対象（要件 9.12・9.13） ⑹ 確かめた日時を書く場合と書かない場合（要件 9.14） ⑺ ほかの更新が走っているときと、読み取りだけの起動のとき（要件 9.15・9.16） ⑻ 更新先が 1 つも無いゴーストでは始めない（要件 9.19） ⑼ 差分を確かめている間に切替か手の更新を求められたら取りやめ、`OnUpdateBegin` を送った後は断る（要件 9.20・9.21）。
13. The 本仕様 shall 紐づくバルーンを、次の場合について判定する: ⑴ 3 つをまとめた更新で 4 つ目として最後に更新される ⑵ 今のバルーンと同じなら足さない ⑶ 当たらない・更新先が無いなら飛ばす ⑷ 3 つを全部対象にしない要求では足さない。

### Requirement 9: 起動時の自動更新（理由 `auto`）

**Objective:** As a 利用者とゴーストの作者, I want 設定で選べば、起こしたゴーストが自分で更新を確かめ、新しい中身が在るときだけ更新すること, so that 手で更新を選ばなくても新しい中身で使え、作者は理由 `auto` を見て台詞を変えられる

#### Acceptance Criteria

1. The areka shall 設定画面の「更新 › ゴーストの更新」に、「起動したときにゴーストを自動で更新する」（入・切。既定は切）と「更新を確かめる間隔」（日数。1 以上・既定は 7）の 2 項目を足す。値の単位は areka 全体とし、値は次の起動の後も保つ。
2. While 「起動したときにゴーストを自動で更新する」が切である, the areka shall 自動更新を始めない（0 回）。
3. While 「起動したときにゴーストを自動で更新する」が切である, the areka shall 「更新を確かめる間隔」を入力できない表示にする。
4. When 設定が入で、ゴーストを起こし（areka の起動・ゴーストの切替・ゴーストの呼び出し）、そのゴーストの前回の自動の確かめから間隔の日数が経っている（一度も確かめていないゴーストは、経っているとみなす）, the areka shall 起動の知らせ（`OnBoot`・`OnFirstBoot`・`OnGhostChanged` ほか）の台詞が終わってから、そのゴーストの自動更新を 1 回始める。「終わった」は要件 2.4 と同じく、そのゴーストが再生中の台詞を持たなくなった時とする（起動の知らせの台詞が別の台詞に置き換わったときは、置き換えた台詞の終わり）。間隔は、前回の確かめの日時から 24 時間 × 日数が経ったかで数える。
5. The areka shall 読み直し（更新による読み直し・台本の `\![reload,…]`・MCP の `reload`）では、自動更新を始めない。
6. The areka shall 自動更新の対象を、メニューの「ネットワーク更新」と同じ（今のゴースト → 今のシェル → 今のバルーン → 紐づくバルーン）にし、理由を `auto` とする。
7. When 自動更新を始める, the areka shall 最初に `OnUpdateProcessExec`（Reference0＝`auto`）を送り、台本が返れば標準の手続きをしない（メニューからの更新と同じ）。
8. The areka shall 自動更新では、対象ごとに、差分の有無が分かるまでイベントを送らない。差分が 1 件以上と分かった時に `OnUpdateBegin` を送り、続けて `OnUpdateReady` を送る（2 件の間にネットワークの取得を挟まない）。
9. When 自動更新で、対象の差分が 0 件である, the areka shall その対象の `OnUpdateBegin`・`OnUpdateComplete`・`OnUpdateFailure` を送らない（0 件）。
10. If 自動更新で、差分の有無が分かる前に失敗する（定義ファイルを取得できない・エイリアスで断る など）, then the areka shall その対象の `OnUpdateBegin`・`OnUpdateComplete`・`OnUpdateFailure` を送らず（0 件）、記録を `warn!` で残し、`error!` を残さない（つながらない PC で、起こすたびに `error!` が残ることを避ける）。
11. When 自動更新で `OnUpdateBegin` を送った, the areka shall その後を手で行う更新と同じに進める（待つ所・取り直し・置き換え・読み直し・締め。失敗すれば `OnUpdateFailure` を送る）。
12. When 自動更新で、一連のイベントを送った対象が 1 つ以上在る, the areka shall 全対象の後に総括（要件 4）を 1 回送り、Reference には一連のイベントを送った対象だけを載せる。
13. When 自動更新で、一連のイベントを送った対象が 1 つも無い, the areka shall 総括を送らない（ゴーストへ届くイベントは `OnUpdateProcessExec` の 1 件だけになる）。
14. The areka shall ゴーストごとに、前回の自動の確かめの日時を覚える。書くのは、ゴーストの定義ファイルを取得できた時（差分の有無・その後の成否によらない）と、`OnUpdateProcessExec` に台本が返った時とする。ゴーストに更新先が無いときは、最初に定義ファイルを取得できた対象で書く。どの対象の定義ファイルも取得できなかったときは書かず、次にそのゴーストを起こしたときにもう一度確かめる。
15. If 自動更新を始める時に、ほかの更新が走っている, then the areka shall その更新が終わってから始める（`executing` の `OnUpdateFailure` は送らない）。自動更新を待つゴーストが 2 体以上のときは、1 体ずつ順に行う。
16. While 読み取りだけの起動（`--option readonly`）である, the areka shall 自動更新を始めず、ゴーストへ何も送らない（0 件）。
17. The areka shall 自動更新で、利用者に尋ねる画面や告知を出さない。
18. If 自動更新の途中でゴーストが居なくなる、または終了が始まる, then the areka shall 手で行う更新と同じ扱い（要件 2.11・2.12）に従う。始まるのを待っていただけのゴーストの自動更新は、何も送らずに取りやめる。
19. When メニューの「ネットワーク更新」を選べないゴースト（更新先が 1 つも無い）を起こした, the areka shall 自動更新を始めず、`OnUpdateProcessExec` も送らない（0 件）。
20. While 自動更新が差分の有無を確かめている（どの対象の `OnUpdateBegin` もまだ送っていない）, when 利用者または台本がゴースト・シェル・バルーンの切替か、手で行う更新を求める, the areka shall 自動更新を取りやめて、その求めを受ける（取りやめた後に送る自動更新のイベントは 0 件。先に送った `OnUpdateProcessExec` は取り消さない。確かめた日時は書かず、次にそのゴーストを起こしたときにもう一度確かめる）。
21. When 自動更新が `OnUpdateBegin` を 1 件でも送った, the areka shall それより後は、手で行う更新と同じに切替と新しい更新の要求を断る（要件 2.10）。

### Requirement 10: ゴーストに紐づくバルーンも更新する

**Objective:** As a ゴーストの作者と利用者, I want ゴーストが自分のバルーンとして示したバルーンが、利用者が別のバルーンを使っている間も新しくなること, so that バルーンを元に戻したときに古い中身が出ず、まとめた更新の順が正典の「ゴースト → シェル → バルーン（→ 推奨バルーン）」に揃う

#### Acceptance Criteria

1. The areka shall 紐づくバルーンを、ゴーストの descript.txt の `default.balloon.path` → `balloon` → 同梱の最初の 1 個の順で、最初に当たったバルーンとする（起動と切替のときの今の決め方から、利用者の記憶と、同梱より後ろの段〔唯一・既定・無作為〕を除いたもの）。
2. When 要求が今のゴースト・今のシェル・今のバルーンの 3 つを全部対象にする（メニュー・`\![updatebymyself]`・引数なしまたは `all` の `\![update]`・3 つを全部名指した `\![update,…]`・自動更新）, the areka shall 今のバルーンの後に、紐づくバルーンを 4 つ目の対象として更新する（3 つを対象にしているかは要求で決める。更新先が無くて飛ばした対象が在っても足す）。
3. The areka shall 3 つを全部対象にしない要求（`\![update,ghost]`・`\![update,balloon]` など）と `\![updateother,…]` では、紐づくバルーンを足さない。
4. When 紐づくバルーンが今使っているバルーンと同じである（書ける置き場へ写した後のフォルダで比べる）, the areka shall 4 つ目の対象を足さない（同じバルーンを 1 つの要求で 2 回更新することは 0 件）。
5. When 紐づくバルーンが 1 つも当たらない、当たったバルーンに更新先が無い、または当たったバルーンがエイリアスである, the areka shall 4 つ目の対象を飛ばす（イベントは 0 件。総括にも載せない。今の「更新先の無い対象を飛ばす」と同じ）。
6. The areka shall 紐づくバルーンを、ゴーストの更新と読み直しが済んだ後に解く（更新で descript.txt や同梱が変わったときは、新しい中身で解く）。
7. The areka shall 紐づくバルーンの更新を、`OnUpdateOther*` の名と種別 `balloon` で、ほかの対象と同じ一連のイベント（待つ所・取り直しを含む）として送り、総括の Reference にも実行した順で 1 つ載せる。
8. The areka shall 紐づくバルーンを読み直さず、置き換えと削除が済んだ時点で `OnUpdateOtherComplete` を送る（今使っている物でないため。要件 3.8 と同じ）。
9. The areka shall 紐づくバルーンを書ける置き場へ写す処理を、要件 6.8 と同じ時機と条件で行う。
10. The areka shall 起動と切替のときのバルーンの決め方を変えない（紐づくバルーンを解くのは、更新の対象を決めるためだけである）。

## 確定した決め（2026-12-23 の討議）
議題 1〜12 は brief では決まらなかった点、議題 13〜19 は討議で足した自動更新（要件 9）と紐づくバルーン（要件 10）の細かな点、議題 20 は足した 2 つのギャップ分析で見つけた点である。議題 2・10 は開発者が結論を指定し、ほかは推奨案（13〜19 は仮の決め）のとおりに確定した。

| 議題 | 決めたこと | 経緯 | 関わる基準 |
|---|---|---|---|
| 1 読み直しの単位 | **対象ごとに読み直す**。ゴーストが `changed` ならゴーストを読み直してから `OnUpdateComplete`、シェル・バルーンはゴーストを降ろさずにそれぞれを読み直してから `OnUpdateOtherComplete` | 推奨案を承認。採らなかった案は「最後に 1 回だけ読み直す」（正典の順と違う）と「2 本の仕様に割る」 | 3.4・3.6〜3.10 |
| 2 自動更新 | **この spec で足す** | 開発者の指定（下書きは「持たない」）。申し送る先の仕様が無かった | 要件 9・6.3 |
| 3 取り直し | **1 ファイルにつき 2 回（合わせて 3 回の取得）**。取り直すのは MD5 の不一致だけ。間を空けない | 推奨案を承認。正典は回数を書いていない | 1.2・1.7・1.8 |
| 4 置き換わり・中断 | **依頼したゴーストが話し終えるまで待つ**（置き換えた台詞の終わりまで）。利用者の中断は「終わった」と見て進み、更新は取りやめない | 推奨案を承認 | 2.4・2.5 |
| 5 待ちの上限 | **置かない** | 推奨案を承認。選択肢の待ちは、台本が無効にしない限り既定 30 秒で解ける | 2.6 |
| 6 正典が挙げていない待ち | **対象の締めの後（次の対象の前・総括の前）は待つ。ほかは待たない** | 推奨案を承認 | 2.7・2.8 |
| 7 対象の順 | **今のゴースト・シェル・バルーンは、書かれた順によらずゴースト → シェル → バルーン**。`\![updateother,…]` は書かれた順のまま | 推奨案を承認。完了 `network-update` の要件 1.6 を改める | 3.2・3.3 |
| 8 総括の 2 段の範囲 | **手で行う入口 4 つすべてと、読み取りだけの起動の断り** | 推奨案を承認 | 4.1・4.8 |
| 9 読み直しの後の姿 | **読み直しの前に出ていた面を出し直す**。**コマンドライン引数で起こしたゴーストも読み直す** | 推奨案を承認（下書きは「引数のゴーストは読み直さない」）。`OnBoot` へは続けない | 5.1〜5.3・3.20 |
| 10 推奨バルーン | **対象にする**。ゴーストに紐づくバルーンを 4 つ目の対象にする | 開発者の指定（下書きは「しない」）。「インストールの時に、固定のバルーンは分かっている」 | 要件 10 |
| 11 早送りキー | **持たない**。ファイルごとのイベントは必ず送る | 推奨案を承認 | 6.5 |
| 12 読み直せなかったときの締め | **`OnUpdateOtherComplete`（`changed`）を送る**。読み直しを始められなかったときも同じ | 推奨案を承認 | 3.15 |
| 13 自動更新を始める時機 | **ゴーストを起こしたとき（areka の起動・切替・呼び出し）に、起動の挨拶の台詞が終わってから**。間隔は、ゴーストごとに前回の自動の確かめから数える。SSP ヘルプの「ゴースト起動から少し経った時点」を、決まった秒数でなく台詞の終わりに当てる | 仮の決めを承認。採らなかった案: areka の起動で起こしたゴーストだけにする（切替・呼び出しでは始めない）。手で行った更新も「確かめた日」に数える（確かめる回数は減るが、手の更新が自動の記録を書くことになる） | 9.4・9.5 |
| 14 自動更新の `OnUpdateProcessExec` | **送る（Reference0＝`auto`）**。正典の `OnUpdateProcessExec` の項が `auto` を挙げている。台本を返したゴーストは、自分で更新を進められる | 仮の決めを承認。採らなかった案: 送らない（発生順序の節の「メニューなどからの実行時のみ」を字のとおりに読む）。差分が無いとき、ゴーストへ届くイベントが 0 件になる | 9.7 |
| 15 自動更新の総括 | **一連のイベントを送った対象だけ**。1 つも無ければ総括を送らない。イベントを送らなかった対象が総括にだけ現れることを避ける | 仮の決めを承認。採らなかった案: 差分が 1 つでも在れば、メニューと同じく全対象を載せる（差分なしは `OK`・0 件、確かめる前の失敗は `NG`）。イベントを送らなかった失敗が、総括で初めて見える | 9.12・9.13 |
| 16 確かめた日時を書く条件 | **ゴーストの定義ファイルを取得できたとき**（差分の有無・その後の成否によらない）と、`OnUpdateProcessExec` に台本が返ったとき。つながらなかった日は書かず、次に起こしたときにもう一度確かめる | 仮の決めを承認。ゴーストに更新先が無いときは、最初に定義ファイルを取得できた対象で書く（ギャップ分析で見つけた穴を塞いだ）。採らなかった案: 始めたら必ず書く（つながらない日が続いても、間隔が経つまで確かめない）。更新が成功したときだけ書く（失敗する配布先に、起こすたびに取りに行く） | 9.14 |
| 17 自動更新が重なったとき | **待って、1 体ずつ順に行う**。同時に起こした 2 体目が、いつまでも確かめられないことを避ける | 仮の決めを承認。採らなかった案: ほかの更新が走っていたら取りやめ、次に起こしたときに確かめる（待つ仕組みは要らないが、いつも一緒に起こすゴーストの 2 体目が後回しになり続ける） | 9.15 |
| 18 紐づくバルーンの決め方 | **descript.txt の `default.balloon.path` → `balloon` → 同梱の最初の 1 個**。起動のときの今の決め方から、利用者の記憶と後ろの段を除く。`recommended.balloon`・`recommended.balloon.path` は読まない（切替のときの警告と一緒に、別の仕様が決める） | 仮の決めを承認。採らなかった案: 同梱の最初の 1 個だけにする（インストールの時に紐づいた物だけ。descript.txt が指す根のバルーンは対象にならない）。`recommended.balloon`・`recommended.balloon.path` を、更新の対象を解くためにだけ先頭で読む（正典の「推奨」に字のとおり合うが、警告は出ないまま鍵だけ読むことになる） | 10.1・6.4 |
| 19 紐づくバルーンを足す要求 | **今のゴースト・シェル・バルーンの 3 つを全部対象にする要求だけ**（メニュー・`\![updatebymyself]`・引数なしと `all` の `\![update]`・3 つを全部名指した `\![update,…]`・自動更新）。正典の「まとめて更新する場合」に当てる | 仮の決めを承認。採らなかった案: 今のバルーンを対象にする要求すべて（`\![update,balloon]` でも紐づくバルーンを足す）。メニューと自動更新だけ（台本の入口には足さず、作者が書いた対象だけを更新する） | 10.2・10.3 |
| 20 自動更新が差分を確かめている間の切替・手の更新 | **自動更新を取りやめて、求めを受ける**。`OnUpdateBegin` を送った後は、手で行う更新と同じに断る。確かめている間はゴーストへ何も送っていないので、やめても作者と利用者に見える食い違いが無い | 仮の決めを承認（ギャップ分析 `research.md` の 12.4 C で見つけた）。採らなかった案: 今の作りのまま断る（起動の直後に、利用者が何もしていないのに切替が断られる） | 9.20・9.21・2.10 |

brief と今の `main` のずれ（議題ではない。設計で前提を直す）:
- 棚卸㉗の申し送り「同梱のバルーンの写しが、更新をやめるかどうかの判断より先に走る」は、`main` ではすでに直っている。この spec は順を保ち、テストで固定する（要件 6.8・8.6）。
- 棚卸㉘の申し送り「後に送るイベントが無いと `OnGhostChanged` を送る」は今も残っている（要件 5.4）。
- brief の「触るファイル」の `crates/areka/src/emo2_boot/` は、`crates/areka-session/src/` へ移っている（「調べて分かったこと」の表）。
- brief の Scope は、自動更新と推奨バルーンを範囲の外に置いていた。討議で開発者が範囲に入れた（議題 2・10）。規模は brief の見立て（10〜14 タスク）を超える（`research.md` の「討議の結果」）。
