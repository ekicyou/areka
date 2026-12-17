# Brief: tasktray-ghost-icon

> **windows-reactor 待ち**（2026-10-15 `/kiro-discovery`「版の段」）: 着手しない。開発者「タスクトレイと設定画面は、windows-reactor のアプリ化仕様が下りてくるのを待とうと思っています。WinUI3 で設定系・タスクトレイ系を任せられれば、テーマ対応などが何も考えずにできるので。現状のままヘタに設定を進めようとすると問題が出ると思っている」。下の内容は起票のときのもの＝windows-reactor の形が決まってから要件の段で読み直す。アイコンの絵と exe への埋め込み（`app-icon`）は待たずに v0.0.3 で進める。

> **範囲の変更（下の本文より優先）**: descript の `icon` の絵を動かさずに出す分は `tasktray-icon` が持つ。絵を動かす分（`--duration`・`--runcount`・`--interval`・`icon.interval`・連番の `.ico`）は `tasktray-icon-animation` が持つ＝議題 1 は無くなった。この spec に残るのは、台本の `\![set,tasktrayicon,…]` によるアイコンと文言の差し替えと、その取り消し。
>
> **正典の今の形**（ukadoc・SSP 2.9.40 で増えた分）: ファイルには `.ico` のほか静止画（PNG など）と動く画像（ANI・GIF・APNG・WebP）も指せる（議題 4 の答え）。ファイル名を空にした `\![set,tasktrayicon,]` はアイコンだけを既定へ戻し、文言は残す。`\![set,tasktrayicon,--reset]` は絵・文言・再生の指定を全部取り消して descript の指定へ戻し、後ろに書いた引数は無視する。動く画像は、`tasktray-icon-animation` が着地するまで 1 コマ目を出す。

> 2026-10-10 `/kiro-discovery`（開発者「タスクトレイの土台仕様を起票したうえで、上流の ukadoc 項目を後続仕様にせよ」）で起票した。土台は `tasktray-icon`。正典は ukadoc MCP で確かめた。着手時に引き直す。

## Problem

通知領域のアイコンと、マウスを重ねたときの文言を、ゴーストが決められない。ゴーストが descript の `icon,ファイル名` で自分のアイコンを指していても、台本が `\![set,tasktrayicon,…]` で状態に合わせて差し替えようとしても、areka では標準アイコンと既定の文言のままになる。タグは黙って消える。

## Current State

- 正典（要旨）:
  - descript の `icon,ファイル名`: そのゴーストのタスクトレイアイコン。値が無ければベースウェアの標準アイコン（ukadoc「ゴースト descript.txt」）。
  - `\![set,tasktrayicon,ファイル名.ico,テキスト(,--duration=待機時間(,--runcount=繰り返し回数))]`（ukadoc「さくらスクリプト」）:
    - 指したアイコンのファイルを通知領域のアイコンに当てる。ファイル名は、実行したゴーストのフォルダか、その `ghost/master` からの相対パス。
    - テキストはマウスを重ねたときの文言で、省ける。既定は「SSP/[起動中のゴースト名]」。
    - `--duration`（ミリ秒）を付けると、`ファイル名00.ico`・`ファイル名01.ico`…を数字の順に読んで、その間隔でこまを差し替える（SSP 2.5.58 から）。`--runcount` は繰り返しの回数で、無ければ繰り返し続ける（SSP 2.5.59 から）。
  - ukadoc「SHIORI/3.0」の `ValueNotify [SSP拡張 2.5.35]` は、通せるタグの一覧に `\![set,trayicon]` と書く（綴りが違う。別名か誤記かは未確認）。
  - プロパティ `ghostlist(ゴースト名/本体側名/パス).icon`: そのゴーストのアイコンのパス（ukadoc「プロパティシステム」）。
- 網羅台帳（`doc/ukadoc-coverage/ledger/`）: `icon,ファイル名`・`\![set,tasktrayicon,…]` は `absent`・持ち主なし。タグの行は「黙って壊れる・配送先の受け口が担当外の名前として記録を残す」と書いている。
- areka のコード: `.ico` を読む所も、アイコンのハンドルを作る所も無い。土台（`tasktray-icon`）が、アイコンの絵と文言を差し替える口を用意する。`\!` のタグは汎用の運び手 1 本で運び、受け口が名前で選ぶ作り。
- BTS の台帳（`areka-P0-ssp-bts-salvage` の `bts-ledger.md`）: アイコンの動く絵の 3 行（BTS 0000390・0000416・0000418）。0000418 は、台本で毎秒差し替えると `OnSurfaceRestore` が届かなくなるという指摘で、SSP は未対応のまま。

## Desired Outcome

- descript に `icon,ファイル名` を持つゴーストを起動すると、通知領域のアイコンがその絵になる。ゴーストを切り替えると、切り替え先の絵（無ければ標準アイコン）になる。
- 台本の `\![set,tasktrayicon,ファイル名.ico,テキスト]` で、アイコンと文言が替わる。テキストを省けば文言は既定のまま。
- 読めないファイル・フォルダの外を指すパスは、記録を残して何も替えない。
- 網羅台帳の 2 行が実物と合う。

## Approach

土台の「絵と文言を差し替える口」に、2 つの入り口をつなぐ。descript の `icon` は起動と切替のたびに読んで当てる。タグは `\!` の受け口を 1 つ足して当てる。`.ico` の読み込みは OS に任せる（自前で解かない）。

## 議題（要件の段で決める）

1. **動く絵の指定（`--duration`・`--runcount`）をどう扱うか**。開発者は 2026-10-10 に「今はタスクトレイは基本隠れるので、動く意味は無い」と述べた。OS は通知領域のアイコンを動画として受け取らず、動かすにはアプリがこまを差し替え続けるしかない。候補は「動かさず、最初のこま（`ファイル名00.ico`）だけ出す」「タグごと受けない」。網羅台帳には「対応しない」と理由を書く。
2. **タグで替えた絵と文言がいつまで効くか**。正典は書いていない。ゴーストの切替・終了で descript の絵と既定の文言に戻すのが自然。
3. **ファイル名の解き方**。ゴーストのフォルダと `ghost/master` のどちらを先に見るか、フォルダの外を指すパスをどう断るか（ほかのタグのファイルの解き方に合わせる）。
4. **`.ico` 以外の画像**（PNG など）を受けるか。正典は `.ico` と書く。
5. **`ValueNotify` の一覧の `\![set,trayicon]`** を別名として受けるか。
6. **文言の長さ**。OS の上限を超えた分の扱い。

## Scope

- **In**: descript の `icon,ファイル名` の読み取りと適用／`\![set,tasktrayicon,ファイル名.ico,テキスト]` の受け口／`.ico` の読み込み／切替・終了での戻し／議題 1 の結論の実装（動かさないなら、指定の読み捨てと記録）／網羅台帳の 2 行／決定論テストと実機の確かめ。
- **Out**: 土台そのもの（`tasktray-icon`）／`icon.minimize,ファイル名`（`tasktray-minimize`）／`\![set,trayballoon,…]`（`tasktray-balloon`）／プロパティ `ghostlist(…).icon`（プロパティの一覧の spec）／`ValueNotify` そのもの（BTS の台帳の候補）。

## Boundary Candidates

- descript の読み取り（`icon` のキー）。
- `\!` の受け口（`set,tasktrayicon`）と引数の判定。
- `.ico` の読み込みとパスの解き方。

## Out of Boundary

- 通知領域の部品（土台が持つ。足りない口が在れば土台の側へ戻して足す）。
- メニュー。

## Upstream / Downstream

- **Upstream**: `tasktray-icon`。
- **基準のフォルダ**（2026-10-25 起票の `talk-script-metadata`・v0.2.0）: ファイルを指すタグの相対パスは、台本の付帯情報（実行したゴーストの置き場）と、その spec の解く関数 1 つで読む。この spec が先に着地するなら、受け手が自分で `GhostSlot` を引く形にしない（`talk-script-metadata` へ乗り換えやすい口に留める）。
- **Downstream**: `tasktray-icon-animation`（台本からの絵を動かす）・`tasktray-minimize`（`icon.minimize` が同じ読み込みを使う）。

## Existing Spec Touchpoints

- **Extends**: なし。
- **Adjacent**: 引数の判定を純粋な関数へ取り出す `check-script-arg-checks`（受け口を足すときの形を合わせる）。台本が外へ影響する度合いを段に分ける `script-impact-tiers`（アイコンと文言の差し替えをどの段に置くか）。

## Constraints

- 黙って壊れる経路を残さない（読めない・断った・読み捨てたを記録する）。
- ゴーストのフォルダの外のファイルを読ませない。
- 動く GIF に対応しない方針（roadmap「動く画像」）と同じく、対応しないものは網羅台帳に理由を書く。


## 申し送り（talk-script-metadata より・2026-11-28 着地）

- 台本の付帯情報は `areka_talk::TalkMeta`（`runner: TalkRunner { name, place: Option<GhostPlace { master, root }> }`・`sender: TalkSender`）。受け手は `BootCueSink::begin_talk(talk_id, origin, &TalkMeta)` でトークごとに受け取り、そのトークの最初の合図より前に届く。`GhostSlot` を引かずにこれを覚えて使う（作りの例は `crates/areka-session/src/readme/readme_cue.rs` の `ReadmeCueSink`）。
- 相対パスは `areka_sakura::talk_path::resolve(place, written, SearchOrder)`（在る無しを差し替えてテストするなら `resolve_in`）（`areka_ghost::sink` からも再公開）で解く。`SearchOrder::MasterOnly` は ghost/master だけ、`MasterThenRoot` は ghost/master の次にゴーストの最上位を探す。解けないときは `Unresolved::{Empty, NoPlace, NotFound { last_tried }}`（`reason()` が `empty_path`・`no_place`・`not_found`）で、ログに残してから断る。どちらの探し方を使うかはこの spec の要件の段で決める。

## 申し送り（tasktray-icon より・2026-12-17 着地）

- 通知領域のアイコンはゴーストの席ごとに 1 つ在り、絵は descript の `icon`（ghost/master の次にゴーストのフォルダ・フォルダの外は断る）、文言は `areka/<ゴースト名>`。席の変化で全部を出し直す所は `crates/areka/src/reactor/seat_icons.rs`（`sync_seat`・`sync_all`）で、台本による差し替えはここが持つ席の値を上書きする形になる。取り消したとき・ゴーストの切り替えのときに descript の値へ戻す時点を決める必要がある。
- 拡大率の変化と立ち上げ直しでは、reactor の側が今の絵の元（ファイル）から読み直す。差し替えた絵も同じ元の形で渡せば追従する。
- 文言の `&` はそのまま出る（下線にならない・実機の測り）。
- 参照先: `.kiro/specs/completed/tasktray-icon/design.md` の `seat_icons`・`icon_image` の節。

## 2026-12-18 棚卸57の再測定（main 94a0b0fa3）
- 前提の変化: `tasktray-icon`（PR#643）が着地した＝先頭になった。本文のうち、descript の `icon` を起動と切り替えで当てる所（Desired Outcome の 1 つ目・Approach の前半）と絵の読み込み（PNG なども・`crates/areka/src/reactor/icon_image.rs`）は `tasktray-icon` が済ませた。Current State の「`.ico` を読む所も無い」は古い。残るのは、台本の `\![set,tasktrayicon,…]` の受け口・空のファイル名と `--reset` の戻し・文言・取り消しの時点・網羅台帳のタグの 1 行（`sakura-script.toml`）。議題 1（動く絵）と 4（`.ico` 以外）は冒頭の「範囲の変更」で答えが出ている。
- 触るファイル: `crates/areka-runtime/src/{consumer_ledger.rs(424), consumer_ledger_test_support.rs(170), lib.rs}`＋新しい受け口のファイルと試験・受け口を並べる `crates/areka-session/src/runtime_boot.rs`(229)・`crates/areka/src/runtime_tests/consumer_ledger_agreement_tests.rs`・席の値を上書きする `crates/areka/src/reactor/{seat_icons.rs(148), mod.rs(26)}`＋受け取りの新しいファイル・`doc/ukadoc-coverage/ledger/sakura-script.toml`。`areka-reactor` は触らない見込み（差し替えの口 `TrayIcon` は在る）。`Cargo.lock` は使わない。`\!` の名前の表は `emo2_boot/` から `crates/areka-runtime/src/consumer_ledger.rs` へ移った。
- 規模: 6〜9 タスク。分割の案: なし。畳む候補: なし。
- 先に要るもの: 無し（先頭）。後ろに待つのは `tasktray-icon-animation`・`tasktray-minimize`。
- 同じウェーブに置けない相手: `consumer_ledger.rs` に行を足す spec＝v0.4.0 の `other-ghost-talk`（`runtime_boot.rs` も）・`parallel-visual-script`・`window-timed-directives`、タスクトレイの列の `tasktray-balloon`・`tasktray-minimize`（3 本は 1 度に 1 本・働きの順はこの spec → `tasktray-minimize`）。`version-info-menu` とは、相手が `crates/areka/src/reactor/` に新しいファイルを置かないなら重なり 0。
- 優先度の区分: A。要件定義のモデル: Opus（`\!` の受け口を 1 つ足す先例どおり・台本の相対パスは `talk_path::resolve` が在る）。
