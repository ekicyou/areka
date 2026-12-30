# Requirements Document

## Project Description (Input)
ゴーストの作者は、`\![updatebymyself,checkonly]` のように更新のオプションを付けても、areka では何も起きないので、「新しい版があるかを確かめるだけ」の機能を作れない。確かめた結果を知らせるイベント（`OnUpdateCheckComplete` ほか 4 語）も届かない。シェルやバルーンの更新先を SHIORI から差し替える `other_homeurl_override` にも、areka は応えない。

この spec は、更新のオプション（`checkonly`・`testonly`・`recovery`）を受け取って正典 ukadoc の意味で働かせ、確かめた結果のイベントを送る。シェル・バルーンを更新する前に `other_homeurl_override` を SHIORI に問い合わせ、答えがあれば更新先を置き換える。詳細は `brief.md` に在る。後の節（棚卸60の再測定・`network-update-canon-order` からの申し送り）が前の節より優先する。

## Introduction
台本の更新のタグ 3 つ（`\![updatebymyself]`・`\![update,…]`・`\![updateother,…]`）で、次の 2 つをできるようにする。

1. **更新のオプション**: 確かめるだけの `checkonly`（要件 2）、置き換えずに試す `testonly`（要件 3）、手元の更新定義を使わない `recovery`（要件 4）。
2. **更新先の差し替え**: SHIORI リソース `other_homeurl_override`（要件 5）。

この spec は、`network-update-canon-order` の手続き（イベントの順・台詞の終わりを待つ所・総括の 2 段・途中で止める口）の上に作る。その spec は要件から設計・タスクまで承認されているが、**まだ実装されていない**。今のコードの流れとは違うので、以下では出どころを「前提の spec」と「今のコード」に分けて書く。

優先度の区分は C、版は「いつか」である。要件・設計・タスク分解までを文書だけのウェーブで進め、実装と実機の確かめは後で Windows の PC で行う。

正典と brief だけでは決まらない点は、要件の討議（2026-12-30）で決め、末尾の「決めた議題」にまとめた。その決めに立つ基準には「（議題 n）」を付けた。

この文書で使う語（「対象」「締め」「総括」「待つ所」「読み直し」「依頼したゴースト」「紐づくバルーン」「自動更新」は、前提の spec の requirements.md の語と同じ意味で使う）:
- **前提の spec**: `network-update-canon-order`。
- **確かめるだけの更新**: `checkonly` の付いた更新。
- **試すだけの更新**: `testonly` の付いた更新。
- **普通の更新**: オプションの付かない更新。
- **本来の更新先**: `other_homeurl_override` で置き換える前の更新先。シェル・バルーンでは、それぞれの `descript.txt` の `homeurl` である。

### 確かめるだけの更新の流れ（例）
台本が `\![updatebymyself,checkonly]` を再生し、ゴーストに差分 2 件、シェルは差分なし、バルーンは定義ファイルを取得できなかった場合。〔待つ〕は、依頼したゴーストの台詞が終わるまで待つ所を表す。

1. ゴースト: `OnUpdateCheckComplete`（Reference0＝`2`・Reference1＝ファイル名 2 つ・Reference3＝`ghost`・Reference4＝`script`）→〔待つ〕
2. シェル: `OnUpdateCheckComplete`（Reference0＝`none`・Reference3＝`shell`・Reference4＝`script`）→〔待つ〕
3. バルーン: `OnUpdateCheckFailure`（Reference0＝`404`・Reference4＝`script`）→〔待つ〕
4. `OnUpdateCheckResultEx` →（台本が返らなければ）`OnUpdateCheckResult`

ファイルは 1 つも取得せず、対象のフォルダは変わらず、ゴーストの読み直しも起きない。

## 正典の根拠
2026-12-30 に ukadoc の検索サーバーの写しで全文を読んだ。引用は原文のままである。brief が引く `https://ssp.shillest.net/ukadoc/manual/` の版とは URL が違う。

| 番号 | 正典の文 | 出どころ |
|---|---|---|
| C1 | `checkonly`:「普通の更新イベントの代わりに」「更新の有無を判定でき次第処理を中断する。」 | [更新オプション指定](https://ukatech.shillest.net/ukadoc-spec/list_sakura_script.html#event-note-1) |
| C2 | 総括:「updateotherの時はOnUpdateCheckResultEx、そのほかはOnUpdateCheckResultが発生する。」 | C1 と同じ |
| C3 | `testonly`:「更新ファイルのダウンロードを行うが、実際のファイルの置き換えは行わない。」 | C1 と同じ |
| C4 | `recovery`:「ローカル側にある更新定義ファイルを全部無視し」「ローカル側の全ファイルのハッシュ値と比較し、異なるものをダウンロードする。」 | C1 と同じ |
| C5 | 題「`\![updatebymyself(,オプション,オプション...)]`」 | [updatebymyself](https://ukatech.shillest.net/ukadoc-spec/list_sakura_script.html#bang-updatebymyself) |
| C6 | 題「`\![update,更新対象(,オプション,オプション...)]`」 | [update](https://ukatech.shillest.net/ukadoc-spec/list_sakura_script.html#bang-update) |
| C7 | 「--option=で指定できるオプション指定はSSPのみ。」「以下の指定をいくつでも追加できる。」 | [updateother](https://ukatech.shillest.net/ukadoc-spec/list_sakura_script.html#bang-updateother) |
| C8 | `OnUpdateCheckComplete` の Reference0:「更新を行うファイルの総数（OnUpdateReady と異なり、1は引かれない）。」「更新ファイルが無かった場合は none。」 | [OnUpdateCheckComplete](https://ukatech.shillest.net/ukadoc-spec/list_shiori_event.html#OnUpdateCheckComplete) |
| C9 | 同じイベントの Reference1＝ファイル名のリスト（カンマ区切り）、Reference3＝更新対象種別、Reference4:「更新実行理由。scriptのみ。」 | C8 と同じ |
| C10 | `OnUpdateCheckFailure` は、Reference0＝失敗理由と Reference4（「scriptのみ。」）だけを挙げる | [OnUpdateCheckFailure](https://ukatech.shillest.net/ukadoc-spec/list_shiori_event.html#OnUpdateCheckFailure) |
| C11 | 「更新チェックのみオプションをつけた時に最後に発生。」 Reference は「OnUpdateResultと同じ」 | [OnUpdateCheckResult](https://ukatech.shillest.net/ukadoc-spec/list_shiori_event.html#OnUpdateCheckResult) |
| C12 | 上と同じ文で、Reference は「OnUpdateResultExと同じ」 | [OnUpdateCheckResultEx](https://ukatech.shillest.net/ukadoc-spec/list_shiori_event.html#OnUpdateCheckResultEx) |
| C13 | 「更新チェックのみの場合は、それぞれ OnUpdateCheckResultEx・OnUpdateCheckResult となる。」（`OnUpdateResultEx` に台本が返らなかったときだけ `OnUpdateResult` を続ける、という文の直後） | [発生順序](https://ukatech.shillest.net/ukadoc-spec/list_shiori_event.html#caption_updateorder) |
| C14 | 確かめるだけのとき、`OnUpdateBegin`〜`OnUpdateFailure` は「発生せず、代わりに OnUpdateCheckComplete または OnUpdateCheckFailure が発生する。」 | C13 と同じ |
| C15 | `other_homeurl_override`:「`\![updateother]`やシェル・バルーン同時更新機能において、」「更新対象の更新先URL(homeurl)を強制的に置き換える。」「204を返すか空文字列とすること。」 | [other_homeurl_override](https://ukatech.shillest.net/ukadoc-spec/list_shiori_resource.html#other_homeurl_override) |
| C16 | 同じ項の Reference: 0＝種類「(shell,balloon,headline,plugin,languageなど)」、1＝名前、2＝作者名「(descript.txtのcraftmanname)」、3＝フォルダ名、4「本来更新に使用すべきだったhomeurl。」 | C15 と同じ |
| C17 | `OnUpdateProcessExec` の Reference0:「testonly : 開発用パレットのUpdate Full Checkを実行した。」 | [OnUpdateProcessExec](https://ukatech.shillest.net/ukadoc-spec/list_shiori_event.html#OnUpdateProcessExec) |
| C18 | 種別 `homeurl`:「そのURLをhomeurlとみなしてネットワーク更新を実行する」 | [execute,install,url](https://ukatech.shillest.net/ukadoc-spec/list_sakura_script.html#bang-execute-install-url-URL) |

読んで分かったこと:
- **オプションの書き方はタグで違う**。`\![updatebymyself]` と `\![update,…]` は語をカンマで並べ（C5・C6）、`\![updateother,…]` は `--option=` を使う（C7）。
- **確かめるだけのイベントはタグでも対象でも変わらない**。ゴースト以外が対象でも `OnUpdateOtherCheck…` という名は正典に無く、対象は Reference3 で見分ける。タグで変わるのは総括だけである（C2。ただし次の項）。
- **総括の文は 2 か所で食い違う**。C2 はタグでどちらか 1 つ、C13 は 2 段と書く（議題 2）。

正典が書いていないこと:
- オプションを 2 つ以上並べたときの優先順。1 つの `--option=` に語を 2 つ以上書けるか。知らないオプションの扱い。
- `OnUpdateCheckFailure` が、どの対象の失敗かを知らせる方法（C10 に種別の欄が無い）。
- `testonly`・`recovery` で起きるイベントと、締めの Reference0。
- `other_homeurl_override` を問い合わせる時機、対象に更新先が無いときに問い合わせるか、URL として読めない答えの扱い。
- `\![update,shell]` のように、シェルかバルーンだけを更新するときに `other_homeurl_override` を問い合わせるか（C15 が挙げる場面は、`\![updateother]` とシェル・バルーンの同時更新の 2 つ。議題 15）。
- C16 の `craftmanname`。`descript.txt` の項目には無く、在るのは `craftman` と `craftmanw` である。

## 調べて分かったこと
2026-12-30 にコード（`51b6da6`）と文書を読んだ。組み立てとテストは走らせていない。

| 事柄 | 分かったこと | 根拠 |
|---|---|---|
| オプションの今の扱い | 今のコードは、3 つの語か `--option=` が 1 つでもあれば要求ごと断り、`warn!` を 1 件残す。`\![updateother,…]` では裸の語（`checkonly`）も断る | `crates/areka/src/update/update_cue.rs` |
| 差分の決め方 | 今のコードは、手元の更新定義を読まない。取得した定義に載る全ファイルについて、手元のファイルの MD5 を計算して比べる。**`recovery` の意味（C4）と同じ**である | `crates/areka-update/src/diff.rs` の `plan` |
| 途中で止める口 | 今のコードには無い。前提の spec の設計が足す。差分が決まった所と、置き換えの直前で止められる | 同 spec の `design.md`「EngineRetryStop」 |
| 止まるまでに書く物 | 前提の spec の設計では、差分が決まるまで新しい物を書かない。取得したファイルは対象のフォルダの中の作業場所（`.update-work`）に置く。今のコードは、始めに前の更新の作業場所の残りを消す | 同上・`crates/areka-update/src/lib.rs`・`work.rs` |
| `other_homeurl_override` | 今のコードは問い合わせない。Reference つきでリソースを 1 件問い合わせる口は、ツールチップのために入った。網羅台帳の備考の「Reference の欄が無い」と「引ける名前の表は username 1 つ」は古い | `crates/areka-kanade/src/actor_resources.rs` |
| 断る対象 | 今のコードは、開発用のエイリアス由来の対象に加えて、パッケージの入れ先を書くことになる対象も `readonly` の失敗にする。後の方は前提の spec の文書に無い | `crates/areka/src/update/procedure.rs` の `refuse_alias` |
| 読み取りだけの起動 | 今のコードは、成否の欄が空の総括だけを送り、ネットワークへ行かない | `crates/areka/src/update/readonly_refusal.rs` |
| 説明書の 2 行 | brief の書く `dist/README.txt` には**もう無い**。マニュアル `book/src/authors.md`（節「更新のオプションは使えない」「シェルとバルーンの更新先は差し替えられない」）と `book/src/trouble.md` の制限の 2 行へ移っている | 左の 2 つのファイル・`.kiro/steering/structure.md` |
| イベントの許可表 | brief の「`events.rs` が 1,000 行ちょうど」は古い。表は別のファイルへ分かれている（200 行） | `crates/areka-kanade/src/schedule/events_allowed.rs` |
| 台本の検査 | 後続の `check-script-arg-checks` は、更新オプションを「未対応」と診断する前提で書かれている | 同 spec の `requirements.md` の要件 2 の表の 6 行目 |

## Boundary Context
- **In scope**:
  - 台本の更新のタグ 3 つで、`checkonly`・`testonly`・`recovery` を受け取ること。
  - `OnUpdateCheckComplete`・`OnUpdateCheckFailure`・`OnUpdateCheckResult`・`OnUpdateCheckResultEx` の 4 語を送ること。
  - シェル・バルーンを更新する（確かめる・試すを含む）前の `other_homeurl_override` の問い合わせと置き換え。
  - 記録、`doc/compat-architecture.md` §8、網羅台帳、マニュアルの章、決定論のテスト、実機の確かめ。
- **Out of scope**:
  - メニューと自動更新にオプションを付けること。修復モードの切り替えキー、開発用パレット、`OnUpdateProcessExec` の理由 `testonly`。
  - `OnUpdateResultExplorer` と、更新用のファイルを作る側の `OnUpdatedata*`。
  - 本体の更新 `\![update,platform]`、`--plugin=`・`--headline=`・`--language=` の対象。
  - `\![execute,install,url,URL,homeurl]`（議題 1）。今の動き（`warn!` を残して何もしない）を変えない。
  - ゴースト自身の更新先の決め方（SHIORI リソース `homeurl` → `descript.txt` の `homeurl`）。
  - 取得・差分・確定・`delete.txt` の規則。
- **Adjacent expectations**:
  - 前提の spec が先に実装されていること。待つ所、総括の 2 段、対象の順、紐づくバルーン、取り直し、読み直し、途中で止める口は、その spec の要件と設計に依る。この spec は変えない。
  - 前提の spec の要件のうち、この spec が改めるのは 6.2（送るのは 19 語だけ）と 6.6（オプションの付いた要求を断る）である。完了 `areka-P0-network-update` の要件 1.8・2.15・10.8 も改める。完了した spec の文書は書き換えない。
  - `check-script-arg-checks` とは、更新オプションの診断が重なる。後に着地する方が、もう一方に合わせる（要件 6.6）。

## Requirements

### Requirement 1: 更新のオプションを受け取る

**Objective:** As a ゴーストの作者, I want 正典の書き方で更新のオプションを付けられること, so that SSP 向けに書いた台本が areka でも同じ意味で働く

#### Acceptance Criteria

1. When 台本が `\![updatebymyself,オプション,…]` を再生する, the areka shall 2 番目以降の語をオプションとして読み、`checkonly`・`testonly`・`recovery` を受け取る。
2. When 台本が `\![update,更新対象,オプション,…]` を再生する, the areka shall 更新対象の後の語をオプションとして読み、同じ 3 語を受け取る。
3. When 台本が `\![updateother,…]` に `--option=オプション` を書いて再生する, the areka shall 同じ 3 語を受け取り、オプションを、書かれた位置によらずその要求の全対象に効かせる。
4. When オプションが 2 つ以上並ぶ, the areka shall 全部を読み、同じ語のくり返しは 1 つと同じに扱う。
5. When `checkonly` が `testonly` か `recovery` と一緒に付く, the areka shall `checkonly` だけが付いたときと同じに動く（議題 3）。
6. When `testonly` と `recovery` が一緒に付く, the areka shall `testonly` だけが付いたときと同じに動く（差分の決め方は要件 4.1 により同じになる。議題 3）。
7. If 知らないオプションの語が 1 つでも付いている, then the areka shall 要求ごと断り、イベントを 1 件も送らず、断った語の分かる `warn!` を 1 件残す（知っているオプションが並んでいても、普通の更新を始めない）。
8. If タグに合わない書き方のオプションが付いている（`\![updatebymyself]`・`\![update,…]` に `--option=…`、`\![updateother,…]` に裸の語）, then the areka shall 要件 1.7 と同じに断る（議題 4）。
9. The areka shall オプションの付かない要求の動きを、要件 5 の問い合わせのほかは変えない。

### Requirement 2: `checkonly` で確かめるだけの更新をする

**Objective:** As a ゴーストの作者, I want 更新せずに新しい版の有無だけを知ること, so that 「新しいのが出てるで。更新する？」のように、利用者に尋ねてから更新できる

#### Acceptance Criteria

1. When `checkonly` の付いた要求を始める, the areka shall 対象ごとに更新定義を取得して手元のファイルと比べ、差分の有無が決まった時点でその対象の処理を終える（差分のファイルの取得は 0 件）。
2. When 対象に差分が 1 件以上ある, the areka shall `OnUpdateCheckComplete` を 1 回送る。Reference0 は差分のファイルの数（1 を引かない）、Reference1 はファイル名のカンマ区切りの一覧、Reference3 は対象の種別、Reference4 は `script` とする。
3. When 対象に差分が無い, the areka shall `OnUpdateCheckComplete` を、Reference0＝`none`・Reference1＝空・Reference3＝対象の種別・Reference4＝`script` で 1 回送る。
4. The areka shall `OnUpdateCheckComplete` の Reference0 の数に、SHIORI リソース `useorigin1` の答えを効かせない。
5. If 差分の有無が決まる前に失敗する, then the areka shall `OnUpdateCheckFailure` を、Reference0＝普通の更新と同じ失敗理由の語・Reference4＝`script` で 1 回送り、次の対象へ進む。
6. The areka shall `OnUpdateCheckFailure` の Reference3 に対象の種別を載せ、Reference1・Reference2 を空にする（正典はこの 3 欄を書いていない。議題 5）。
7. The areka shall 対象がシェル・バルーンでも、要件 2.2〜2.6 と同じイベント名を使う（`OnUpdateOther` で始まる名に置き換えない）。
8. The areka shall `checkonly` の付いた要求で、始まりから締めまでの普通の更新のイベント（`OnUpdateBegin`・`OnUpdateReady`・`OnUpdate.OnDownloadBegin`・`OnUpdate.OnMD5Compare*`・`OnUpdateComplete`・`OnUpdateFailure` と、`OnUpdateOther*` の対応する名）と、`OnUpdateResult`・`OnUpdateResultEx`・`OnUpdateProcessExec` を送らない（0 件）。
9. The areka shall 対象の解き方・順・飛ばし方（更新先の無い対象にはイベントを送らず、総括にも載せない）と、紐づくバルーンを足すかどうかを、オプションの付かない同じタグと同じにする。
10. When 対象 1 つの `OnUpdateCheckComplete` か `OnUpdateCheckFailure` を送った, the areka shall 依頼したゴーストの台詞が終わるまで待ってから、次の対象か総括へ進む（待ちの終わり方は前提の spec の要件 2 と同じ）。
11. When 飛ばした対象を除く全対象を確かめ終えた, the areka shall 入口のタグによらず `OnUpdateCheckResultEx` を 1 回送り、台本が返らなかったときだけ続けて `OnUpdateCheckResult` を 1 回送る（議題 2）。
12. The areka shall `OnUpdateCheckResultEx`・`OnUpdateCheckResult` の Reference を、それぞれ `OnUpdateResultEx`・`OnUpdateResult` と同じ形にし、件数の欄には差分のファイルの数（差分なしは `0`）を載せる。
13. The areka shall `checkonly` の付いた要求で、対象のフォルダのファイルを足さず・書き換えず・消さず、同梱のバルーンとシェルを書ける置き場へ写さず、ゴースト・シェル・バルーンを読み直さない（前の更新が残した作業場所の片付けは除く）。比べる相手は、普通の更新が書き換えるのと同じフォルダとする（同梱の物の写しが書ける置き場にもう在れば、その写し。無ければ元のフォルダ）。
14. When 普通の更新なら断る対象（開発用のエイリアス由来・パッケージの入れ先）を確かめる, the areka shall ネットワークへ行かずに `OnUpdateCheckFailure`（Reference0＝`readonly`）を送る（議題 6）。
15. If ほかの更新が走っているために `checkonly` の付いた要求を断る, then the areka shall `OnUpdateFailure` の代わりに `OnUpdateCheckFailure`（Reference0＝`executing`）を送る。
16. While 読み取りだけの起動（`--option readonly`）である, the areka shall `checkonly` の付いた要求を普通の更新と同じに断り（ネットワークへ行かない）、成否の欄が空の `OnUpdateCheckResultEx` と、台本が返らなかったときだけ同じ形の `OnUpdateCheckResult` を送る（議題 7）。
17. While 確かめるだけの更新が走っている, the areka shall 新しい更新の要求・切替・終了・ゴーストが居なくなった場合の扱いを、手で行う更新と同じにする（終了では、以後のイベントを送らずにやめる）。自動更新が更新の有無を確かめている間に来た `checkonly` の要求も、手で行う更新と同じ扱いにする（議題 16）。

### Requirement 3: `testonly` で置き換えずに試す

**Objective:** As a ゴーストの作者, I want 配布先のファイルが全部取れて MD5 も合うかを、手元の物を変えずに通しで試せること, so that 壊れた更新用ファイルを利用者より先に見つけられる

#### Acceptance Criteria

1. When `testonly` の付いた要求を始める, the areka shall 差分のファイルを全部取得して MD5 を照合し、対象のファイルを置き換えずに終える。
2. The areka shall 締めの前までのイベント・待つ所・MD5 が合わないファイルの取り直しを、普通の更新と同じにする。
3. When 全ファイルの MD5 が合った, the areka shall 普通の更新が成功したときと同じ Reference の締め（`OnUpdateComplete` か `OnUpdateOtherComplete`・Reference0＝`changed`・Reference1＝試したファイル名の一覧）を、今のゴーストへ送る（議題 8）。
4. When 差分が無い、または途中で失敗した, the areka shall 普通の更新と同じ締めを送る。
5. The areka shall 総括を、普通の更新と同じ `OnUpdateResultEx` →（台本が返らなければ）`OnUpdateResult` で送り、件数の欄には試したファイルの数を載せる（`OnUpdateCheck*` は 0 件）。
6. The areka shall Reference4（更新の理由）を `script` とし、`OnUpdateProcessExec` を送らない。
7. The areka shall `testonly` の付いた要求の前と後で、対象のフォルダの元のファイルを 1 バイトも変えず、`delete.txt` による削除をせず、ゴースト・シェル・バルーンを読み直さない。
8. When 試すだけの更新が成功か失敗で終わる, the areka shall 取得したファイルを片付ける。片付けられなければ `warn!` を残す。areka の終了で途中でやめたときの残りは、普通の更新の残りと同じ扱いにする（次に差分の在った更新が消す）。
9. The areka shall `testonly` の付いた要求では、同梱のバルーンとシェルを書ける置き場へ写さない。写しがもう在れば、その写しを対象にして試す。写しが無ければ、入れ先の中に何も作らず、ネットワークへ行かずに、失敗理由 `readonly` の締めを送る（議題 9）。

### Requirement 4: `recovery` で手元の更新定義に頼らず更新する

**Objective:** As a ゴーストの作者, I want 壊れたファイルを、手元の更新定義の記録に関わらず取り直せること, so that ファイルの欠けや壊れを台本から直せる

#### Acceptance Criteria

1. When `recovery` の付いた要求を始める, the areka shall 手元の更新定義の有無と中身に関わらず、取得した更新定義に載る全ファイルについて手元のファイルのハッシュ値を比べ、無いファイルと違うファイルを取得して置き換える。
2. The areka shall `recovery` の付いた要求のイベント・総括・待つ所・読み直しを、普通の更新と同じにする（areka の普通の更新は、すでに 4.1 と同じ比べ方をするので、動きに差は無い。議題 10）。
3. The areka shall 取得した更新定義に載っていない手元のファイルを、`recovery` を理由に変えたり消したりしない。

### Requirement 5: シェル・バルーンの更新先を SHIORI が差し替える

**Objective:** As a ゴーストの作者, I want シェルやバルーンの更新先を SHIORI の答えで差し替えられること, so that 配布元が移った物を、`descript.txt` を配り直さずに新しい場所から更新できる

#### Acceptance Criteria

1. When シェルまたはバルーンの更新先を決める, the areka shall 依頼したゴーストへ `other_homeurl_override` を対象 1 つにつき 1 回問い合わせる。
2. The areka shall 要件 5.1 の問い合わせを、シェル・バルーンを更新する全部の入口（メニュー・`\![updatebymyself]`・`\![update,…]`・`\![updateother,…]`・自動更新）と、紐づくバルーン、確かめるだけ・試すだけの更新で行う（議題 15）。
3. The areka shall ゴースト自身の更新では `other_homeurl_override` を問い合わせない。
4. The areka shall 問い合わせに次の Reference を載せる: Reference0＝種別（`shell`・`balloon`）、Reference1＝`descript.txt` の `name`（無ければフォルダの名前。更新のイベントに載せる名前と同じ）、Reference2＝作者名、Reference3＝対象のフォルダの名前（パスでなく名前だけ）、Reference4＝本来の更新先。
5. The areka shall Reference2 の作者名に `descript.txt` の `craftmanw` を使い、無ければ `craftman`、どちらも無ければ空にする（議題 11）。
6. When 空でない答えが返る, the areka shall その対象の更新先を答えの URL に置き換え、更新定義とファイルをその URL から取得する。
7. When 値なし（204）か空の文字列（空白だけを含む）が返る, the areka shall 本来の更新先を使う。
8. If 答えが URL として使えない（`http://`・`https://` で始まらない）, then the areka shall 本来の更新先へ戻さず、失敗（失敗理由は今と同じ `paramerror`）を知らせる（議題 12）。ただし自動更新では、前提の spec の要件 9.10（差分が分かる前の失敗ではイベントを送らない）に従い、`warn!` だけを残す。
9. If 問い合わせに失敗する（時間切れ・SHIORI の異常）, then the areka shall `warn!` を 1 件残し、本来の更新先を使って続ける。依頼したゴーストが終了か切替に入って問い合わせられないときは、前提の spec の「ゴーストが居なくなった場合」と同じ扱いにする。
10. When 対象に本来の更新先が無い, the areka shall 問い合わせず、今のとおりその対象を飛ばす（議題 13）。
11. The areka shall 問い合わせを、その対象の更新定義を取得する前に、そのとき動いている依頼したゴーストへ行う。自動更新が 1 つの対象の定義を 2 回取得するときは、1 回目の答えを 2 回目にも使う（ゴーストを読み直した後の対象では、読み直した後のゴーストが答える。議題 14）。
12. The areka shall 普通の更新なら断る対象では問い合わせない。
13. The areka shall 差し替えた更新先を覚えず、`descript.txt` も書き換えない（次の更新では、もう一度問い合わせる）。
14. The areka shall メニューの「ネットワーク更新」を選べるかどうかの判定を変えない。

### Requirement 6: 記録と文書を新しい動きに揃える

**Objective:** As a 利用者と後続の spec の開発者, I want オプションと差し替えの働いた跡が記録に残り、説明書が実物と合うこと, so that 更新が思った動きをしないときに理由を調べられる

#### Acceptance Criteria

1. When オプションの付いた要求を受け取る, the areka shall どのオプションで動くかを記録に 1 件残す。働きを変えなかったオプション（要件 1.5・1.6・4.2）の名前も載せる。
2. When 更新先を差し替える, the areka shall 対象・本来の更新先・差し替えた更新先を記録に 1 件残す。
3. The areka shall 要求・対象・問い合わせのどの失敗と断りでも、記録を 1 件以上残す（記録の無い失敗の経路は 0 本）。
4. The 本仕様 shall `doc/compat-architecture.md` §8 の更新オプションの行を新しい動きに書き換え、正典が書いていない点の areka の決め（議題 2〜16 の結論）を足す。`testonly` の成功の締めが普通の `OnUpdateComplete`（`changed`）であることも書く。
5. The 本仕様 shall 網羅台帳の、更新のタグ 3 つ・`OnUpdateCheck*` の 4 語・`other_homeurl_override` の行を実装に合わせ、報告書を生成器で作り直す。
6. The 本仕様 shall 台本の検査の答えを再生の動きと合わせる（受け取るオプションに「未対応」の診断を返さない）。`check-script-arg-checks` が先に着地していればこの spec で直し、まだなら申し送る。
7. The 本仕様 shall マニュアルの「更新のオプションは使えない」「シェルとバルーンの更新先は差し替えられない」の節（`book/src/authors.md`）を、使い方と SSP との違いの説明に書き換え、制限の一覧（`book/src/trouble.md`）の該当の 2 行を消す。公開前の機能の版の印は `book/AUTHORING.md` に従う。
8. The areka shall 台本の影響の記録と段（中）を、オプションの有無で変えない。
9. The 本仕様 shall 本番のコードが読む環境変数と外部のクレートを足さず、完了した spec の文書を書き換えない。

### Requirement 7: 決定論のテストと実機の確かめ

**Objective:** As a 開発者, I want オプションと差し替えの分かれ目がテストで固定されていること, so that 「確かめるだけのつもりが更新された」という壊れ方が、後の変更で入り込まない

#### Acceptance Criteria

1. The 本仕様 shall ネットへ出ない偽の取得と偽の SHIORI で、確かめるだけの更新が送るイベントの名前・順・Reference を、次の場合について判定する: ⑴ 差分あり・差分なし・失敗 ⑵ 3 種の対象が混ざる要求 ⑶ `\![updateother,…]` ⑷ 総括に台本が返る・返らない ⑸ 断る場合（`executing`・`readonly`・読み取りだけの起動）。
2. The 本仕様 shall 確かめるだけの更新で、差分のファイルの取得が 0 件であり、対象のフォルダの中身が前と同じであることを判定する。
3. The 本仕様 shall 試すだけの更新で、全ファイルを取得して照合し、対象のフォルダの元のファイルが前と同じで、作業場所が残らず、読み直しが 0 回であることを判定する。
4. The 本仕様 shall `recovery` で、手元の更新定義が最新でも、壊れたファイルを取り直すことを判定する。
5. The 本仕様 shall オプションの読み取りを、タグごとの書き方・並べた場合・くり返し・知らない語・タグに合わない書き方について判定する。断る場合は、普通の更新が始まらないことも判定する。
6. The 本仕様 shall `other_homeurl_override` を、差し替える・値なし・空・使えない URL・問い合わせの失敗・更新先の無い対象・ゴースト自身の対象について判定し、Reference0〜4 の値も判定する。
7. The 本仕様 shall 既存のテストを、置き換え無しに消さない。オプションを断る判定と「問い合わせない」「送らない」の判定は、新しい動きを固定する形へ書き換える。
8. The 本仕様 shall ネットへ出るテストを常時のテストに入れない。
9. When 実機で確かめる, the 開発者 shall 差分を置いたローカルの配布先で次を見て記録する: ⑴ `\![updatebymyself,checkonly]` で、更新されずに差分の数を言う台詞が出る ⑵ 続けて `\![updatebymyself]` を再生すると更新される ⑶ `\![updatebymyself,testonly]` の後もファイルが元のままである ⑷ `other_homeurl_override` で別の配布先を返すと、そこからシェルかバルーンが更新される。
10. The 本仕様 shall Windows でしか動かない確かめ（組み立て・テストの実行・実機）を実装の時に行い、それまでは確かめていないと書く。
11. The 本仕様 shall 実装の最初の確認で、パッケージの入れ先の断り（#798）が前提の spec の実装の後も働くことを確かめ、落ちていれば要件 2.14・5.12 の実装の前に元へ戻す。

## 決めた議題
要件の討議（2026-12-30）で、16 件とも推奨案に決まった。

| 議題 | 決めること | 決めと理由 | 採らなかった案 | 関わる基準 |
|---|---|---|---|---|
| 1 `\![execute,install,url,URL,homeurl]` | この spec に同居させるか（brief の議題 2） | **同居させない**。C18 は 1 文だけで、どの対象を更新するのか、まだ入っていない物を新しく入れるのかを書いていない。今は `warn!` を残して何もしない。その動きを保つ | 今のゴーストの更新先を 1 回だけ URL に替える、と読んで足す | Out of scope |
| 2 確かめるだけの総括 | C2（タグで 1 つ）と C13（2 段）のどちらに従うか | **2 段**。前提の spec からの申し送りに従う。普通の更新の総括とも揃う | `\![updateother]` は `OnUpdateCheckResultEx` だけ、ほかは `OnUpdateCheckResult` だけ（brief の Desired Outcome） | 2.11・2.16 |
| 3 オプションの組み合わせ | 並べたときの優先順 | **`checkonly` ＞ `testonly` ＞ `recovery`**。手元を変えない方を優先する | 矛盾する組み合わせは断る | 1.5・1.6 |
| 4 タグに合わない書き方 | `\![updatebymyself,--option=checkonly]` と `\![updateother,--shell=S,checkonly]` を受けるか | **断る**（正典の書き方だけを受ける）。SSP がどう扱うかは確かめていない | どのタグでも両方の書き方を受ける（brief の Scope の `--option=…` をこう読む余地がある） | 1.8 |
| 5 `OnUpdateCheckFailure` の Reference3 | 正典に無い種別を載せるか | **載せる**。載せないと、どの対象の失敗かを総括まで知れない | 正典のとおり空にする | 2.6 |
| 6 断る対象の `checkonly` | エイリアスなどを確かめるだけなら許すか | **`readonly` の失敗にする**。「新しい版がある」と答えても、続く更新は必ず断られる | 書かないので確かめて答える | 2.14 |
| 7 読み取りだけの起動の `checkonly` | 断るか | **断る**。今の「読み取りだけの起動は更新でネットワークへ行かない」を保つ | 書かないので確かめる | 2.16 |
| 8 `testonly` の成功の締め | `changed` を送るか | **送る**。C3 の「本番と同じように」に合い、成功理由は正典に `none` と `changed` の 2 語しか無い。ゴーストは「更新したで！」と言うが、頼んだ台本の作者は試しだと知っている | 締めだけ `OnUpdateCheckComplete` に替える・`none` を送る | 3.3・3.5・6.4 |
| 9 同梱の物の `testonly` | 書ける置き場に写しがまだ無い同梱の物をどうするか | **写さず、`readonly` の失敗として知らせる**。取得したファイルの置き場は対象のフォルダの中なので、写さずに試すと入れ先の中に書く。それは `structure.md` の「入れ先の守り」に反する。配布元を試す作者の対象は、書けるフォルダに在る | 一時フォルダに置いて試す（エンジンの変更が増える）・普通の更新と同じに写す（試すだけで手元が変わる） | 3.9 |
| 10 `recovery` の扱い | 受けて普通の更新と同じに動かすか | **受ける**。今の areka の比べ方が C4 と同じなので、足す働きが無い | 今のとおり断る | 4.2 |
| 11 Reference2 の作者名 | `craftmanname` をどの項目と読むか | **`craftmanw` → `craftman` → 空**。正典は `craftmanw` の既定値を `craftman` の値とする | `craftman` だけを使う | 5.5 |
| 12 使えない URL の答え | 本来の更新先へ戻すか | **戻さず失敗にする**。C15 は「強制的に置き換える」と書き、戻すと作者が誤りに気付けない | `warn!` を残して本来の更新先を使う | 5.8 |
| 13 更新先の無い対象 | 本来の更新先が無くても問い合わせるか | **問い合わせない**。C15 は「置き換える」で、飛ばす決まりとメニューの判定を変えずに済む | Reference4 を空にして問い合わせ、答えがあれば更新する | 5.10・5.14 |
| 14 問い合わせる時機 | 対象ごとの直前か、要求の始めにまとめてか | **対象ごとの直前**。読み直した後の新しい辞書が答えられる | 要求の始めにまとめる（前提の spec の `homeurl` の照会と同じ時機） | 5.11 |
| 15 問い合わせる入口 | C15 が挙げる 2 つの場面だけか、シェル・バルーンを更新する全部の入口か | **全部の入口**。入口で更新先が変わると、同じシェルが 2 つの場所から更新される | `\![update,shell]`・`\![update,balloon]` では問い合わせない | 5.2 |
| 16 自動更新の確かめと重なる `checkonly` | 自動更新が確かめている間に来たらどうするか | **手で行う更新と同じ**（自動更新を取りやめて `checkonly` を行う）。前提の spec の決まりを変えない。取りやめた自動更新は、次の機会に行われる | `checkonly` を `executing` で断る | 2.17 |

brief の議題 3（`other_homeurl_override` を聞く対象）は、議題に残していない。areka が扱う対象はゴースト・シェル・バルーンだけなので、「シェル・バルーンだけ」と「`\![updateother]` の全対象」は同じになる。

brief と今のコードのずれ（議題ではない）:
- `dist/README.txt` の 2 行は、マニュアルの章へ移った（要件 6.7）。
- `events.rs` を先に分ける作業は要らない。
- `craftmanw`・`craftman` と、パッケージの入れ先の断りは brief に無い。設計で今のコードを確かめる。

確かめていないこと: SSP の実際の動き、組み立てとテスト、前提の spec の設計どおりに実装が入るかどうか。
