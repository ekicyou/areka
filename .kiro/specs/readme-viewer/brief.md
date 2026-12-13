# Brief: readme-viewer

> 起票: 2026-12-01（`/kiro-discovery`）。区分 A。windows-reactor の列。
>
> 印の意味: **【決まり】**＝開発者が決めた。**【推す】**＝案で、要件の討議で決める。**【伝聞】**＝ほかのセッションが SSP の実機で見たと報告したもので、areka の側では測っていない。

## Problem
- **利用者**: ゴーストの説明書を読みたい利用者と、説明書を Markdown（`readme.md`）で書きたいゴースト作者。
- SSP は `readme.md` を Markdown として描き、相対パスの画像を埋め込み、URL を押せる。areka は説明書を自分で描かず、OS の関連付けへ渡すだけなので、Markdown は描けない。
- 名前を探すのも `readme.txt` だけなので、`readme` キーを書かずに md だけを置くゴースト（検体では `claudia`・`konnoyayame`）は、メニューの「説明書」が灰色のまま開けない。

## Current State
- **探し方**: descript の `readme` キー → 無ければ `readme.txt`。ゴーストの説明書は `crates/areka-session/src/readme.rs`（`DEFAULT_README`・`resolve_path`・起動と descript の読み直しのときに決める）、一覧の素性（ゴースト・シェル・バルーン）は `crates/areka-ghost/src/catalog.rs`（`DEFAULT_README`・最上位のファイル名だけを受ける）。同じ既定名が 2 か所にある。キーの値がゴーストのフォルダの外を指すときは `crates/areka-parsers/src/package/resolve_shell.rs`（`points_outside`）が捨てて既定名へ落とす。
- **開き方**: メニューの「説明書」と `\![open,readme]` は、開く処理の 1 か所（`readme/opener.rs`）から OS の関連付け（`ShellExecuteExW`）へ渡す。ファイルが無ければ、メニューは灰色・台本は `warn!`。
- **キーで md を指すゴースト**: 名前は解決できる。`.md` の関連付けが無い PC では `ERROR_NO_ASSOCIATION`（1155）で開かず、`error!` の記録だけが残り、画面には何も出ない（`readme/os_port.rs`）。Windows 11 のメモ帳（11.2609.11.0）のパッケージの `FileType` は `.txt` だけで、OS の既定の関連付けにも `.md` は無いので、素の Windows 11 では開かないと見る（素の機械では測っていない）。
- **キーが無く txt と md の両方を置くゴースト**（えも？？・窓際のぱすたさん。2026-12-01 に ghost_dev がこの形で公開）: areka は `readme.txt` を開く。SSP 2.9.39 は `readme.md` を選ぶ【伝聞】。
- **文字コード**: `readme.charset` は読まない。網羅台帳 `doc/ukadoc-coverage/ledger/assets.toml` では、ゴーストとバルーンの行が `absent`・持ち主なし。
- **バルーンとシェルの説明書**: 所在は一覧の素性に持っているが、開く道が無い。引数つきの `\![open,readme,種類,名前]` は送出側が警告して捨てる。
- **利用条件**: インストールの途中で `terms.txt` → `terms.md` の順に探し、Markdown の記号のまま、25 行・1200 字で切って受諾を尋ねる（`crates/areka/src/install/terms.rs`）。`\![open,terms]` は `absent`・持ち主なし。
- **ukadoc**: `readme,ファイル名` の既定値は `readme.txt`。Markdown の語は無い。`readme.charset` の既定値は OS の標準設定か SSP の国際化の設定。

### SSP について分かっていること
- 変更履歴: 2.8.62（https://changelog.de10.moe/entry/2026/07/31/050953 ）＝タブ・`readme.md`・URL のクリック。2.8.63（https://changelog.de10.moe/entry/2026/07/31/083140 ）＝readme のフォルダを基準に実在する JPEG / PNG の埋め込み。2.8.64 で `terms.md`、2.9.08 でステータスバー（ファイル名・文字コード）と拡大率のコンボ（まとめ: https://meatlog.de10.moe/entry/claudia_2026 の 8 章）。
- 2.9.39 の実機【伝聞】: 見出し 1〜3・段落・箇条書きと入れ子・太字・相対の PNG・リンクが出る。ラベルつきのリンクは「文字 (URL)」に開かれる。行内コードは下線つき。キーが無く md だけなら md、両方あれば md。ゴーストの説明書を開くと ghost・shell・balloon の 3 つのタブが並ぶ。窓を開いた最初の 1 回は飾りと画像の大きさが崩れ、読み直すと直る（SSP のくせで、まねない）。
- 未確認: 候補の名前の全部と探す順（ssp.exe の文字列には `readme.md`・`readme.markdown`・`read me.md`・`readme.1st`・`readme.rtf`・`ghost\master\readme.md` などが在る）・表・引用・コードブロック・改行の扱い・`readme.charset` が md に効くか。

### 使う部品について分かっていること
- **windows-reactor 0.101.0**（docs.rs の公開の型を読んだだけ・プレビューで公開の口は変わりうる）: `RichTextBlock` は太字・斜体・リンク・改行を持つ。段落ごとの文字の大きさ・等幅・文中の画像は無い。`RichTextHyperlink` は文字と URI だけを持ち、押したことをアプリへ知らせる口が無い。`ImageSource` は符号化された画像のバイト列（`EncodedImage`）から作れる。`TabView`・`ScrollView`・`ComboBox`・`Grid` は在る。`ScrollView` に拡大率の口は見当たらない。`WebView2` は本体（`CoreWebView2`）を受け取る口があり、中身を渡せる（下の「描き方の調べ直し」）。窓は先に宣言しておき、`show_window` で開く。プログラムから 1 枚だけ閉じる口は見当たらない。Markdown を描く部品は無い。
- **Markdown を読む crate**: `pulldown-cmark`（MIT・純 Rust・読んだ時点の版は 0.13.6・`default-features = false` で実行ファイルを外せる）。生の HTML は `Event::Html`・`Event::InlineHtml` として別に届くので落とせる。今の areka の依存には Markdown を読む crate が無い。

## Desired Outcome
- メニューの「説明書」と `\![open,readme]` で、areka の説明書の窓が開く。`.md` は Markdown として、`.txt` は字のまま、同じ窓に出る。`.md` の関連付けが無い PC でも読める。
- md の中の相対パスの画像が出て、URL を押せる。ゴースト・シェル・バルーンの説明書をタブで切り替えられる。拡大率を選べる。
- キーを書かずに md を置くゴーストの説明書が開く。
- 説明書に何が書いてあっても、外へ勝手に通信せず、説明書のフォルダの外を読まず、スクリプトを動かさない。

## Approach
- **読むところと描くところを分ける**: Markdown を、areka が描ける塊の並び（見出し・段落・箇条書き・引用・コード・表・画像・区切り）へ直す純粋な関数を置き、窓なしでテストする。描くところは、塊ごとに reactor の部品を縦に積む（見出しの文字の大きさは塊ごとの部品で持つ・画像は文の外の `Image`）。
- **リンクは areka の開く処理を通す**: `RichTextHyperlink` に任せると行き先を絞れず、記録も残らない。押した知らせを受けられる部品で組むか、reactor の外の手を使うかは設計で決める。文の途中のリンクを保てるかが見どころ。
- **`WebView2` で HTML を描く形は採らない**【推す】: 作れるが、第三者の中身を出す窓には持ち物が増えすぎる。比べた表は下の「描き方の調べ直し」。
- **名前の決め方を 1 か所にする**: `areka-session` と `areka-ghost` の既定名の写しを、窓が使う 1 つの関数へ寄せる。

## Scope
- **In**:
  - 説明書の窓（1 つ・開いていれば前へ出す）と、Markdown・字のままの 2 つの出し方。
  - 相対パスの JPEG / PNG の画像・URL のクリック・タブ（ゴースト・シェル・バルーンのうち説明書が在るものだけ）・拡大率・ファイル名と文字コードの表示。
  - 既定の名前に md などの候補を足すこと、キーが無いときの順、`readme.charset`。
  - メニューの「説明書」・`\![open,readme]` を窓へつなぎ替えること。既定の名前を固定している今のテストの書き替え。
  - `dist/README.txt` の説明書の記載・網羅台帳の行（`readme`・`readme.charset`・`\![open,readme]`）の更新。
  - 決定論テスト（塊への直し・名前の順・画像とリンクの絞り・文字コード）。
- **Out**: 下の「Out of Boundary」。

## Boundary Candidates
- 名前の決め方と文字コード（純粋・窓に依らない）。
- Markdown から塊への直しと、安全のための絞り（純粋・窓に依らない）。
- 塊を描く部品（reactor・ほかの窓でも使える形）。
- 説明書の窓（タブ・拡大率・開く入口のつなぎ替え）。

## Out of Boundary
- **利用条件**【決まり】: `terms.txt`・`terms.md` の窓、受諾と拒否、`\![open,terms]`、`termsbutton.caption`。塊への直しと描く部品は、後で使い回せる形にだけしておく。
- インストールの直後に説明書を出すこと。
- 引数つきの `\![open,readme,種類,名前]`（ヘッドライン・プラグイン・カレンダーを含む）。
- `.rtf`・`.html` を描くこと。
- バルーンの中の Markdown。
- 説明書を編集すること。
- 窓ができるまでの間、`.md` の関連付けが無い PC で開けるようにする手当て【決まり】（Current State のまま）。

## Upstream / Downstream
- **Upstream**: `version-info-menu`（窓を開く・前へ出す・閉じる口と、長い文章の窓の測りの答え）・✅ `reactor-foundation`（reactor のスレッド・起動と終了・重さ・ランタイムの配布の判定を受け取る。座標指定のメニューは使わない）。✅ `windows-rs-migration` は着地済み。
- **Downstream**: 利用条件の窓・設定画面など、文章を出す reactor の窓。ghost_dev のゴースト（えも？？・窓際のぱすたさん）の `readme.md`。

## Existing Spec Touchpoints
- **Extends**: なし。
- **Adjacent**: 完了 `areka-P0-popup-menu-minimal`（「説明書」の項目）・完了 `areka-P0-open-external-tags`（開く処理の 1 か所）・完了 `areka-P0-baseware-root-layout`（一覧の素性の readme）・完了 `areka-P0-ghost-install`（利用条件）・`backlog-viewer`（reactor の一覧の窓・窓の持ち方をそろえる）・`script-impact-tiers`（開く処理の同意の窓）・`popup-menu-shell-look`（メニューの作り直し）。

## Constraints

### 順と名前
- **【決まり】** 全体を windows-reactor 待ちの 1 本とし、名前の候補を足すことだけを先に入れない。md を先に選ぶのは、窓ができるのと同時にする（先に入れると、関連付けの無い PC で今まで開けた説明書が開かなくなる）。
- **【決まり】** `readme` キーがあればキーの名前。キーが無く txt と md の両方があれば md を先にする（SSP と同じ）。候補の全部と正確な順は、要件の段で SSP を測って決める。ukadoc の既定値 `readme.txt` は、md が無いときの名前として守る。
- 要件の議題の前に SSP で測るもの: 上の「未確認」の全部と、【伝聞】の優先順。

### 第三者の中身の扱い【決まり】
説明書は第三者のゴーストの中身で、信用しない。検体 `claudia` の `README.md` は、相対の画像（`thumbnail.png`）のほかに `[GHOST.md](GHOST.md)`・`[LICENSE]`・`[site/](site/)` のような相対リンクを持つ。
- **画像**: 相対パスだけ。シンボリックリンクとジャンクションを解いた後も説明書のフォルダの中に在る、実在する JPEG / PNG だけを読む（拡張子だけでなく中身で見分ける）。ファイルの大きさと画素数に上限を置く。絶対パス・`..`・UNC・装置の名前・`http(s)`・`data:`・`file:` は読まない。
- **通信**: 表示のために外へ取りに行かない。URL を開くのは利用者が押したときだけ。
- **リンク**: 押せるのは `http`・`https`・`mailto` だけ。開く前に行き先が見えるようにし、開く処理の 1 か所（`readme/opener.rs`）を通して記録を残す。相対リンク・見出しへの `#`・`file:`・そのほかのスキームは、ただの文字として出す。
- **生の HTML**: 解釈も実行もせず、落とす。
- **読み込み**: ファイルの大きさ・塊の数・入れ子の深さに上限を置き、超えたら途中までを出して、その旨を窓の中に示す。読むのと画像の復号は UI スレッドを塞がない。`readme.charset` に従う（無いときの読み方は要件で決める）。
- 読めない・描けないときは黙らない（記録と、窓の中の文）。メッセージボックスは使わない。

### そのほか
- 外部クレートはフォークも `[patch]` もせず、そのまま使う。新しい依存を足すなら `THIRD-PARTY-NOTICES.md` と依存の監査を更新する。
- **ghost_dev の取り込み**: キーが無く txt と md の両方を置く形なら、今の `emo2.nar` の取り込みで直すものは無い見込み。もし `readme` キーを書く・`readme.txt` を外す形に変わったら、その `emo2.nar` を差し替える chore の PR の中で直す（先例 PR#390・PR#326・PR#213）。直す場所は、`tools/package.ps1` の検査 7・`tools/package.selftest.ps1`・`crates/areka-ghost/src/catalog_tests.rs` の `sample_root_emo2_lists_one_ghost_one_balloon`・`crates/areka-session/src/readme_script_e2e_tests.rs` の 2 本・`dist/README.txt` の `ghost\emo2\readme.txt` の 3 か所。本 spec で md を先にすると、両方を置く `emo2.nar` では後ろの Rust のテスト 3 本の期待値が変わる。`konnoyayame` と `claudia` の素性を固定しているテストが在れば同じ。
- **検体**: `claudia`（太字・相対の画像・相対リンク・キーなし・md だけ）・`konnoyayame`（md だけ）・両方を置く新しい `emo2.nar`。危ない中身の検体（`..`・UNC・ジャンクション・巨大な画像・生の HTML・深い入れ子）はテストの中で作り、置き場は `target\` の下だけ。
- **触るファイル**（今の形）: `crates/areka-session/src/readme.rs`（236 行）と `readme/`・`reload.rs`・`runtime_boot.rs`、`crates/areka-ghost/src/catalog.rs`（499 行）、`crates/areka-parsers/src/package/{model.rs, resolve_shell.rs}`、`crates/areka/src/menu/mod.rs`、兄弟のテスト、`Cargo.toml`・`Cargo.lock`。窓と描く部品は新しいファイル（置き場の crate は設計で決める）。
- 規模の見立て: M（8〜12 タスク・reactor の形しだい）。Opus。
- 置く波は棚卸で決める。

## 2026-12-09 棚卸54の再測定（main 57d06c26）
- **前提の変化**: 先進坑 `pilot-reactor-popup` は取り下げ、`reactor-foundation`（reactor のスレッド・起動と終了・重さ・ランタイムの配布）と `reactor-popup-menu` へ畳んだ（棚卸54）。✅ `windows-rs-migration` は着地済み。説明書の窓は `areka-reactor` の上に作る。
- **先に要るもの**: `reactor-foundation`（Upstream の行を直した）。
- **優先度の区分**: C のまま（2026-12-13 に A へ改めた）。

## 2026-12-13 描き方の調べ直し（`/kiro-discovery` 再入・`windows-reactor` 0.101.0 のソースと Microsoft Learn）

どちらの描き方も作れる。要件と設計はこの節を前提にする。

- **`WebView2`**: `ElementRef<WebView2>::request_core_web_view2` が `CoreWebView2` を `IUnknown` で返す（`src/reference.rs`）。要る winmd（`Microsoft.Web.WebView2.Core.winmd`）は `crates/tool-bindings/winmd/winui/` に在るので、自前の束縛で中身を渡せる見込み（動かしてはいない）。
- **WinUI の文章の部品**: 上流の `RichTextBlock` の口は、太字・斜体・リンク・文字の選択まで。段落ごとの大きさ・等幅・文中の画像・押した知らせは無い。ただし WinUI の部品そのものには在る（`Microsoft.UI.Xaml.winmd` に `InlineUIContainer`・`put_FontSize`・`put_FontFamily`・`Hyperlink`・`add_Click`・`put_ZoomMode` の名前がある）。メニューと同じく自前の束縛で組めば、Current State に挙げた上流の不足は妨げにならない。

| 見るところ | WinUI の部品（自前の束縛） | `WebView2` |
|---|---|---|
| Markdown の見た目 | 塊の種類ごとに自分で組む。表がいちばん手がかかる | HTML にすれば、表・入れ子・文中の画像まで任せられる |
| 拡大率・文字の選択 | 拡大は `ScrollViewer`。塊や表をまたぐ選択は弱い | どちらも初めから在る |
| 第三者の中身 | 描く物を areka が 1 つずつ作る。スクリプトも通信も、する口が無い | スクリプト・通信・遷移・新しい窓を 1 つずつ止める設定が要る。止め忘れが穴になる |
| 画像の絞り | areka が確かめたバイト列だけを渡す | `NavigateToString` は 2MB まで。大きな画像は別の渡し方が要り、フォルダを割り当てる形はフォルダの絞りを自分で持てない |
| 動かす物 | areka のプロセスの中だけ | ブラウザ・描画・補助のプロセスが別に立つ |
| 置くファイル | 無い | 利用者のデータのフォルダが要る。既定は exe の隣で、上流の口は環境を渡さずに起こすので置き場を変える手を別に要る。`--option readonly` とも合わせる |
| 要るランタイム | Windows App Runtime だけ | 加えて WebView2 Runtime（Windows 11 には入っている） |

- **【推す】WinUI の部品を自前の束縛で組む**: 説明書の要る物は見出し・段落・箇条書き・引用・コード・表・画像・リンクに限られ、部品で足りる。信用しない中身を出す窓なので、止める設定を積むより、する口が無い形の方が確か。ファイルも別のプロセスも増えない。
- **`WebView2` へ変える条件**: 生の HTML や CSS まで描くことにしたとき。または、部品で組んだ表・長い文章が実用にならないと測りで分かったとき。Markdown を塊へ直す関数と安全の絞りは、どちらの描き方でも使える。
- **設計の前に測る**: 検体 `claudia` の `README.md` を部品で出した見た目と、開くまでの時間。
- **窓の土台**: `version-info-menu` が作る窓を開く口に乗る。タブ・拡大率・画像はこの spec が足す。「説明書」の項目は、その時には「情報」サブメニューの中に在る。
- **順**: `tasktray-icon` → `version-info-menu` → この spec。`reactor-settings-window` とは働きの前後は無いが、`areka-reactor` の同じファイルを触るので同じウェーブに置かない。
- **規模**: M（10〜14 タスク）。自前の束縛で部品を組む分を足した。**優先度の区分**: A（開発者が起票を頼んだ）。
