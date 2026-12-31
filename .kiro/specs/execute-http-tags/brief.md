# Brief: execute-http-tags

> 2026-12-31 `/kiro-discovery` で起票。ゴースト「梵鐘2.0/MMOBPG」（https://github.com/ponapalt/bonsyou ）の辞書とシェルを areka と突き合わせ、担当の無いものから起票した 3 本の 1 本目。開発者が 3 本の起票を承認した。

## Problem

- **利用者**: 「梵鐘2.0」の「今まで撞かれた数」が、areka では出ない。鐘を撞いても数えられない。
- **ゴーストの作者**: 台本だけでネットから情報を取れない。`\![execute,http-get,…]` は何も起こさず、完了のイベントも失敗のイベントも来ない。

「梵鐘2.0」は 2 か所で使う（`ghost/master/yaya_all.txt`）。

- 鐘が鳴り終わったとき: `\![execute,http-get,http://ms.shillest.net/resource/bonsyou_count.cgi,--async=OnCountComplete,--file=bonsyou.txt]`
- メニューの「今まで撞かれた数」: 同じ形で `bonsyou_count.txt` を取り、`--async=OnCountCompleteMenu`・`--file=bonsyou_now.txt` を付ける。

どちらも、完了のイベントで `var/` のファイルを読んで数を表示する。

## Current State

起票のときの実測（main `fcbdb80a9`）:

- 受け口の表 `crates/areka-runtime/src/consumer_ledger.rs` にある `execute` の行は `install`・`resetwindowpos`・`resetballoonpos` だけ。`http-*` の受け手は無い。
- 影響の段の表 `crates/areka-runtime/src/impact_table.rs` には、`http-*` の 7 種が「高」で載っている。
- `OnExecuteHTTPComplete`・`OnExecuteHTTPFailure` は `crates/` に 0 件。網羅台帳は `absent`・担当なし。
- HTTP の取得は `crates/areka-update/src/winhttp.rs`（WinHTTP）に在る。境界の `Fetch` は `get(url)` だけで、本文をバイト列で返す。メソッド・要求ヘッダ・応答ヘッダ・ステータス番号・時間切れの指定は渡せない。
- 台本から頼まれた取得を裏のスレッドで行う前例は `crates/areka/src/install/fetch_url.rs`（`\![execute,install,url]`）。通信中の数は `crates/areka-kanade/src/online.rs` の `OnlineCounter` が数える。

正典（ukadoc を 2026-12-31 に引いた・要旨）:

- `\![execute,http-get,URL,オプション…]`（https://ukatech.shillest.net/ukadoc-spec/list_sakura_script.html#bang-execute-http-get-URL-3 ）: 応答を `ghost/master/var` のファイルに入れる。ほかに `http-post`・`http-head`・`http-put`・`http-delete`・`http-patch`・`http-options` がある。
- `--async=識別ID`: 待たずに台本の続きを実行し、終わったらイベントを送る。`On` で始まる ID なら、成功はその名前、失敗はその名前の後ろに `Failure` を付けたイベントになる。`On` で始まらなければ `OnExecuteHTTPComplete`・`OnExecuteHTTPFailure` になる。
- `--sync=識別ID`: 終わるまで台本を止める。どちらも書かないときも止まり、識別 ID は空になる。
- `--file=ファイル名`: 保存する名前。省略すると、URL の最後の `/` より後ろ（`?`・`#` 以降を除く）になり、そこが空なら `index.html`。
- `--param=`・`--param-charset=`・`--param-input-file=`・`--content-type=`・`--header=`・`--authorization=`・`--cookie=`・`--accept=`・`--accept-language=`・`--timeout=`・`--nofile=`（本文を Reference3 に入れる・128KB まで）・`--no-cache`・`--keep-error-body`・`--nodescript` などのオプションがある。一覧は https://ukatech.shillest.net/ukadoc-spec/ の「http/rss/ical/websocket オプション」。
- 完了と失敗の Reference: 0＝メソッド名、1＝識別 ID、2＝URL、3＝保存したファイルのフルパス（`--nofile` なら本文）、4＝結果コード（失敗なら理由かステータス番号）、5＝Cookie、6＝応答ヘッダ（改行の代わりにバイト値 1）。
- 失敗の理由: `timeout`・`fileio`・`readonly`・`artificial`・`parse`・`virusdetect`・`toomanyredirect`・`downloading`・`paramerror`・`error`。同じ URL の取得が進行中なら、後の要求は実行せず `downloading` で失敗する（SSP 2.8.90）。

## Desired Outcome

- 「梵鐘2.0」で、メニューの「今まで撞かれた数」に数が出る。
- `http-*` の 7 種が正典のとおりに動き、完了か失敗のどちらかのイベントが必ず 1 回届く。
- 取得の間も、画面と台詞は止まらない（`--sync` で止まるのは台本だけ）。
- 保存先は `ghost/master/var` の外に出ない。

## Approach

提案（未決）:

- `areka-update` の WinHTTP の実装を広げ、メソッド・ヘッダ・本文を渡して、ステータス番号と応答ヘッダを受け取れる口を足す。ネットワーク更新と `\![execute,install,url]` が使う今の `get` は変えない。
- 取得は裏のスレッドで行い、結果をチャンネルのメッセージで返す。`fetch_url.rs` の形に合わせる。
- 名前の決め方・オプションの読み方・保存先の判定は、通信を呼ばない純粋な関数にする。通信は偽の取得口でテストする。

採らなかった案: 外部クレート（`reqwest`・`ureq`）を足す。WinHTTP の実装が既に在り、依存を増やす理由が無い。

## Scope

- **In**: `http-*` の 7 種・`--async`／`--sync` と名前の決まり・`--file` と省略時の名前・要求を組み立てるオプション・`--timeout`・`--nofile`・`--keep-error-body`・`--nodescript`・完了と失敗の 2 つのイベント・`ghost/master/var` への保存・ゴーストの終了と切り替えでの片付け・受け口の表の行・網羅台帳の行・決定論のテスト・「梵鐘2.0」での実機の確かめ。
- **Out**: `rss-*`・`ical-*`・`whois-get`・`rdap-get`・`ping`・`nslookup`・`websocket`。`--http3`・`--http3-only`・`--ipv4`・`--ipv6`。`OnExecuteHTTPProgress`・`OnExecuteHTTPStreaming`・`OnExecuteHTTPSSLInfo`・`OnExecuteHTTPInfo`。

## Boundary Candidates

- 取得の境界（`areka-update` の WinHTTP）。
- 台本の引数を要求に直す純粋な関数と、保存先の判定。
- 裏のスレッドと、kanade へイベントを渡す所。

## Out of Boundary

- 影響の段の決まり（出どころによらず実行し、記録を残す）は変えない。
- 通信中のマーカーの絵は `balloon-markers` が持つ。この spec は `OnlineCounter` を増減するだけにする。

## Upstream / Downstream

- **Upstream**: なし。「梵鐘2.0」で鳴り終わりに数えるところまで確かめるには `sound-canon-tags`（`OnSoundStop`）が要る。メニューの「今まで撞かれた数」は単独で確かめられる。
- **Downstream**: `rss-get` などを後で足すとき、取得の口を使い回せる。

## Existing Spec Touchpoints

- **Extends**: なし。
- **Adjacent**:
  - `balloon-markers`: `--nodescript` の扱いを範囲から外している。この spec が持つ。
  - `file-watch-directives`・`timer-raise-directives` など `consumer_ledger.rs` に行を足す spec とは、同じウェーブに置かない。
  - 完了 `script-impact-tiers`: `http-post` などの記録で秘密を伏せるかは「実装する spec が決める」と残している（議題 1）。

## Constraints

- 区分 C（ukadoc の拾い残し）・版に縛らない。
- 規模の見立て: M〜L（15〜25 タスク）。要件定義は Opus。
- 自動のテストは外のサーバーへ通信しない。「梵鐘2.0」の `bonsyou_count.cgi` は呼ぶたびに全員分の数が増えるので、テストと実機の確かめで繰り返し呼ばない。数だけを見るときは `bonsyou_count.txt` を使う。
- `unsafe` は `winhttp.rs` の中だけに置き、`// SAFETY:` を書く。Rust のファイルは 1,000 行まで。

## 要件の段で決めること（議題の候補）

1. 記録に `--authorization`・`--cookie`・`--param`・URL のクエリをそのまま残すか。推奨は、値を伏せて名前だけを残す。
2. `--file` に `..`・絶対パス・ドライブ名・装置名（`CON` など）が来たとき。推奨は、`var` の外を指すものを保存せずに `paramerror` で失敗させる。
3. `--insecure`（証明書を確かめない）を働かせるか。推奨は、働かせずに記録する。
4. 本文の大きさの上限と、同時に走らせる数の上限。
5. `http`・`https` 以外の URL、省略した `http://`、別のホストへの転送の扱い。
6. 取得の途中でゴーストを終えた・切り替えたとき。推奨は、結果を捨ててイベントを送らない。
