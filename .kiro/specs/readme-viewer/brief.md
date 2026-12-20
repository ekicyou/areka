# Brief: readme-viewer

> 起票: 2026-12-01（`/kiro-discovery`）。区分 A。windows-reactor の列。
>
> 印の意味: **【決まり】**＝開発者が決めた。**【推す】**＝案で、要件の討議で決める。**【伝聞】**＝ほかのセッションが SSP の実機で見たと報告したもので、areka の側では測っていない。

## Problem
- **利用者**: ゴーストの説明書を読みたい利用者と、説明書を Markdown（`readme.md`）で書きたいゴースト作者。
- SSP は `readme.md` を Markdown として描き、相対パスの画像を埋め込み、URL を押せる。areka の説明書の窓（`version-info-menu`）は説明書を字のまま出すので、Markdown の記号がそのまま見え、画像もリンクも出ない。
- `readme` キーを書かずに md だけを置くゴースト（検体では `claudia`・`konnoyayame`）は、説明書の窓で md を字のまま出す。txt と md の両方を置くゴーストは txt を出す。

## Current State
- **探し方**: descript の `readme` キー → 無ければ `readme.txt` → それも無く `readme.md` が在れば `readme.md`。候補の列は `areka-parsers` の 1 か所の関数（`version-info-menu` が置く）にあり、ゴースト（`crates/areka-session/src/readme.rs`）とシェル・バルーン（`crates/areka-ghost/src/catalog.rs`・最上位のファイル名だけを受ける）が同じ関数を使う。キーの値がゴーストのフォルダの外を指すときは `crates/areka-parsers/src/package/resolve_shell.rs`（`points_outside`）が捨てて既定名へ落とす。
- **開き方**: メニューの「説明書」と `\![open,readme]` は、WinUI3 で描けるときは `version-info-menu` の説明書の窓（ゴースト・シェル・バルーンのタブ・字のまま・写すボタンなし・`areka-reactor` の文章の窓を鍵 `README_WINDOW` で開く）を開く。描けないときは開く処理の 1 か所（`readme/opener.rs`）から OS の関連付け（`ShellExecuteExW`）へ渡す。ゴーストの説明書のファイルが無ければ、メニューは灰色・台本は `warn!`。
- **キーで md を指すゴースト**: 説明書の窓では字のまま出る。Windows App Runtime が無く OS の関連付けへ渡す道では、`.md` の関連付けが無い PC で `ERROR_NO_ASSOCIATION`（1155）で開かず、`error!` の記録だけが残り、画面には何も出ない（`readme/os_port.rs`）。Windows 11 のメモ帳（11.2609.11.0）のパッケージの `FileType` は `.txt` だけで、OS の既定の関連付けにも `.md` は無いので、素の Windows 11 では開かないと見る（素の機械では測っていない）。
- **キーが無く txt と md の両方を置くゴースト**（えも？？・窓際のぱすたさん。2026-12-01 に ghost_dev がこの形で公開）: areka は `readme.txt` を開く。SSP 2.9.39 は `readme.md` を選ぶ【伝聞】。
- **文字コード**: 説明書の窓は、BOM → descript の `readme.charset` → UTF-8 として正しければ UTF-8 → Shift_JIS の順で読む（`areka-parsers` の `decode_readme`・`version-info-menu`）。読み込みと読み解きは専用のスレッドで行い、大きさの上限は置かない。
- **バルーンとシェルの説明書**: 説明書の窓の「シェル」「バルーン」のタブに、今のシェルと今のバルーンの説明書を出す。引数つきの `\![open,readme,種類,名前]` は送出側が警告して捨てる。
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
- 説明書の窓で、`.md` は Markdown として、`.txt` は今のとおり字のまま出る。
- md の中の相対パスの画像が出て、URL を押せる。拡大率を選べる。
- キーを書かずに txt と md の両方を置くゴーストでは、md を出す。
- 説明書に何が書いてあっても、外へ勝手に通信せず、説明書のフォルダの外を読まず、スクリプトを動かさない。

## Approach
- **読むところと描くところを分ける**: Markdown を、areka が描ける塊の並び（見出し・段落・箇条書き・引用・コード・表・画像・区切り）へ直す純粋な関数を置き、窓なしでテストする。描くところは、塊ごとに reactor の部品を縦に積む（見出しの文字の大きさは塊ごとの部品で持つ・画像は文の外の `Image`）。
- **リンクは areka の開く処理を通す**: `RichTextHyperlink` に任せると行き先を絞れず、記録も残らない。押した知らせを受けられる部品で組むか、reactor の外の手を使うかは設計で決める。文の途中のリンクを保てるかが見どころ。
- **`WebView2` で HTML を描く形は採らない**【推す】: 作れるが、第三者の中身を出す窓には持ち物が増えすぎる。比べた表は下の「描き方の調べ直し」。
- **名前の順を替える所は 1 か所**: `version-info-menu` が `areka-parsers` に置いた候補の関数の順を替えれば、ゴースト・シェル・バルーンのすべてに効く。

## Scope
- **In**:
  - 説明書の窓（`version-info-menu`）のタブで、`.md` を Markdown として出すこと。`.txt` は今のとおり字のまま。
  - 相対パスの JPEG / PNG の画像・URL のクリック・拡大率・ファイル名と文字コードの表示。
  - キーが無く txt と md の両方が在るときに md を先にすること、`readme.md` のほかの名前の候補と順。
  - 既定の名前を固定している今のテストの書き替え。
  - `dist/README.txt` の説明書の記載・網羅台帳の行（`readme`・`\![open,readme]`）の更新。
  - 決定論テスト（塊への直し・名前の順・画像とリンクの絞り）。
- **Out**: 下の「Out of Boundary」。

## Boundary Candidates
- 名前の決め方と文字コード（純粋・窓に依らない）。
- Markdown から塊への直しと、安全のための絞り（純粋・窓に依らない）。
- 塊を描く部品（reactor・ほかの窓でも使える形）。
- 説明書の窓に足すもの（md のタブを塊の部品で描くこと・拡大率）。

## Out of Boundary
- **利用条件**【決まり】: `terms.txt`・`terms.md` の窓、受諾と拒否、`\![open,terms]`、`termsbutton.caption`。塊への直しと描く部品は、後で使い回せる形にだけしておく。
- インストールの直後に説明書を出すこと。
- 引数つきの `\![open,readme,種類,名前]`（ヘッドライン・プラグイン・カレンダーを含む）。
- `.rtf`・`.html` を描くこと。
- バルーンの中の Markdown。
- 説明書を編集すること。
- Windows App Runtime が無く OS の関連付けへ渡す道で、`.md` の関連付けが無い PC でも開けるようにする手当て【決まり】（Current State のまま）。

## Upstream / Downstream
- **Upstream**: `version-info-menu`（説明書の窓・タブ・名前の候補の関数・文字コードの読み方・窓を開く・前へ出す・閉じる口と、長い文章の窓の測りの答え）・✅ `reactor-foundation`（reactor のスレッド・起動と終了・重さ・ランタイムの配布の判定を受け取る。座標指定のメニューは使わない）。✅ `windows-rs-migration` は着地済み。
- **Downstream**: 利用条件の窓・設定画面など、文章を出す reactor の窓。ghost_dev のゴースト（えも？？・窓際のぱすたさん）の `readme.md`。

## Existing Spec Touchpoints
- **Extends**: `version-info-menu` の説明書の窓（`crates/areka/src/menu/readme_window.rs`・`readme_load.rs`・`crates/areka-reactor/src/reactor_thread/window/text.rs`）。
- **Adjacent**: 完了 `areka-P0-popup-menu-minimal`（「説明書」の項目）・完了 `areka-P0-open-external-tags`（開く処理の 1 か所）・完了 `areka-P0-baseware-root-layout`（一覧の素性の readme）・完了 `areka-P0-ghost-install`（利用条件）・`backlog-viewer`（reactor の一覧の窓・窓の持ち方をそろえる）・`script-impact-tiers`（開く処理の同意の窓）・`popup-menu-shell-look`（メニューの作り直し）。

## Constraints

### 順と名前
- **【決まり】** md を先に選ぶのは、Markdown を描けるようになるのと同時にする（先に入れると、txt と md の両方を置くゴーストの説明書が Markdown の記号のまま出る）。
- **【決まり】** `readme` キーがあればキーの名前。キーが無く txt と md の両方があれば md を先にする（SSP と同じ）。候補の全部と正確な順は、要件の段で SSP を測って決める。ukadoc の既定値 `readme.txt` は、md が無いときの名前として守る。
- 要件の議題の前に SSP で測るもの: 上の「未確認」の全部と、【伝聞】の優先順。

### 第三者の中身の扱い【決まり】
説明書は第三者のゴーストの中身で、信用しない。検体 `claudia` の `README.md` は、相対の画像（`thumbnail.png`）のほかに `[GHOST.md](GHOST.md)`・`[LICENSE]`・`[site/](site/)` のような相対リンクを持つ。
- **画像**: 相対パスだけ。シンボリックリンクとジャンクションを解いた後も説明書のフォルダの中に在る、実在する JPEG / PNG だけを読む（拡張子だけでなく中身で見分ける）。ファイルの大きさと画素数に上限を置く。絶対パス・`..`・UNC・装置の名前・`http(s)`・`data:`・`file:` は読まない。
- **通信**: 表示のために外へ取りに行かない。URL を開くのは利用者が押したときだけ。
- **リンク**: 押せるのは `http`・`https`・`mailto` だけ。開く前に行き先が見えるようにし、開く処理の 1 か所（`readme/opener.rs`）を通して記録を残す。相対リンク・見出しへの `#`・`file:`・そのほかのスキームは、ただの文字として出す。
- **生の HTML**: 解釈も実行もせず、落とす。
- **読み込み**: ファイルの大きさ・塊の数・入れ子の深さに上限を置き、超えたら途中までを出して、その旨を窓の中に示す。読むのと画像の復号は UI スレッドを塞がない（説明書の窓の読み込みのスレッドに乗る）。文字コードは説明書の窓の読み方に従う。
- 読めない・描けないときは黙らない（記録と、窓の中の文）。メッセージボックスは使わない。

### そのほか
- 外部クレートはフォークも `[patch]` もせず、そのまま使う。新しい依存を足すなら `THIRD-PARTY-NOTICES.md` と依存の監査を更新する。
- **ghost_dev の取り込み**: キーが無く txt と md の両方を置く形なら、今の `emo2.nar` の取り込みで直すものは無い見込み。もし `readme` キーを書く・`readme.txt` を外す形に変わったら、その `emo2.nar` を差し替える chore の PR の中で直す（先例 PR#390・PR#326・PR#213）。直す場所は、`tools/package.ps1` の検査 7・`tools/package.selftest.ps1`・`crates/areka-ghost/src/catalog_tests.rs` の `sample_root_emo2_lists_one_ghost_one_balloon`・`crates/areka-session/src/readme_script_e2e_tests.rs` の 2 本・`dist/README.txt` の `ghost\emo2\readme.txt` の 3 か所。本 spec で md を先にすると、両方を置く `emo2.nar` では後ろの Rust のテスト 3 本の期待値が変わる。`konnoyayame` と `claudia` の素性を固定しているテストが在れば同じ。
- **検体**: `claudia`（太字・相対の画像・相対リンク・キーなし・md だけ）・`konnoyayame`（md だけ）・両方を置く新しい `emo2.nar`。危ない中身の検体（`..`・UNC・ジャンクション・巨大な画像・生の HTML・深い入れ子）はテストの中で作り、置き場は `target\` の下だけ。
- **触るファイル**（今の形）: `crates/areka-parsers/src/package/readme_names.rs`（名前の候補の順）、`crates/areka/src/menu/{readme_window.rs, readme_load.rs}`（md のタブ）、`crates/areka-reactor/src/reactor_thread/window/`（塊を描く部品）、`crates/areka-reactor/src/api.rs`（タブの中身の型）、兄弟のテスト、`Cargo.toml`・`Cargo.lock`。
- 規模の見立て: M（8〜12 タスク・reactor の形しだい）。Opus。
- 置く波は棚卸で決める。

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

- **【推す】WinUI の部品で組む**: 説明書の要る物は見出し・段落・箇条書き・引用・コード・表・画像・リンクに限られ、部品で足りる。信用しない中身を出す窓なので、止める設定を積むより、する口が無い形の方が確か。ファイルも別のプロセスも増えない。窓と部品は `windows-reactor` の上流の口で作る（開発者の決まり）。上流の口に無い所（段落ごとの文字の大きさ・文中の画像・リンクを押した知らせ）の扱いは、要件の段で上流の版の口を調べ直して決める。
- **`WebView2` へ変える条件**: 生の HTML や CSS まで描くことにしたとき。または、部品で組んだ表・長い文章が実用にならないと測りで分かったとき。Markdown を塊へ直す関数と安全の絞りは、どちらの描き方でも使える。
- **設計の前に測る**: 検体 `claudia` の `README.md` を部品で出した見た目と、開くまでの時間。
- **窓の土台**: `version-info-menu` の説明書の窓（タブ・字のまま・文字コード）に乗る。Markdown・画像・リンク・拡大率をこの spec が足す。「説明書」の項目は「情報」サブメニューの中に在る。
- **順**: `tasktray-icon` → `version-info-menu` → この spec。`reactor-settings-window` とは働きの前後は無いが、`areka-reactor` の同じファイルを触るので同じウェーブに置かない。
- **規模**: M（10〜14 タスク）。自前の束縛で部品を組む分を足した。**優先度の区分**: A（開発者が起票を頼んだ）。

## 2026-12-20 棚卸59の再測定（main 7cbe977fa）
- 前提の変化: `reactor-settings-window` が着地した。窓の部品から主スレッドへ知らせを返す道ができた（`crates/areka-reactor/src/api.rs` の `Notice` に腕を足し、窓の部品が `send_notice` で送り、`crates/areka/src/reactor/icon_actions.rs` の `dispatch` が受ける）。リンクを押した知らせは同じ形で返せるので、`foundation.rs`・`bridge.rs`・`reactor_thread/{app.rs, mod.rs}` に触らずに済む。説明書の窓・候補の関数 `readme_candidates`・文字コードの読み・タブは `version-info-menu` の着地でできている。先に要るものは無い。
- 描き方の前提（前の測りから引き継ぐ）: 窓と部品は上流の windows-reactor の公開の口だけで作る（番人 `windows_reactor_is_spelled_only_in_app_and_window_area`）。上の「描き方の調べ直し」の「自前の束縛で組めば」は取れない。0.101.0 には、塊ごとの `TextBlock` の `font_size`・`font_family`、`Image`、押した知らせを持つ `HyperlinkButton`（`on_click`）が在る。文の途中のリンク（`RichTextHyperlink`）は文字と URI だけで、押した知らせが無い＝要件の議題。
- 触るファイル: `crates/areka-parsers/src/package/readme_names.rs`（12）・`crates/areka/src/menu/{readme_window.rs 204, readme_load.rs 208}`・`crates/areka/src/reactor/icon_actions.rs`（177）・`crates/areka-reactor/src/{api.rs 398, lib.rs 31}`・`reactor_thread/window/{mod.rs 21, text.rs 318}` と塊を描く新しいファイル・開く処理 `crates/areka-session/src/readme/opener.rs`（呼ぶだけ）・Markdown を塊へ直す新しいファイル・`Cargo.toml`・`Cargo.lock`。期待値が変わる試験: `readme_names_tests.rs`・`crates/areka-ghost/src/catalog_tests.rs`・`crates/areka-session/src/{readme_tests.rs, readme_script_e2e_tests.rs}`。`crates/areka-parsers` の `shell/` と `sakura/` には触らない。
- 1 本だけの席: `pulldown-cmark` を足すので `Cargo.lock` を取る（Markdown を読むクレートは今も木に無い。入れ子の箇条書きと危ない入力を手書きで読む案は採らない）。同じ席を取る `flele` とは同じウェーブに置かない。emo-text の新しいファイルは無い。
- `reactor-cycle-first-open` と同じウェーブに置くときの約束: この spec は `foundation.rs`・`bridge.rs`・`reactor_thread/{mod.rs, menu.rs}`・`crates/areka/src/reactor/trial.rs`・`crates/areka/tests/reactor_real_run.rs`（862 行）に触らず、実機の試験を足すなら新しいファイルに置く。この約束なら重なりは 0。v0.4.0 の残り 4 本とも 0。
- 規模: 10〜14 タスク。分割の案: なし。畳む候補: なし。
- 優先度の区分: A。要件定義のモデル: Opus（窓・タブ・読み込みのスレッドと、知らせを返す道のどちらも先例が在る）。
- 名前の順だけを先に直す案は取らない: `readme.txt` と `readme.md` の両方を置くゴーストは、今は整った txt が出ている。順だけを替えると Markdown の記号のままの md に替わり、見え方が悪くなる（Constraints の決まりのとおり、描けるようになるのと同時に替える）。
- 見つけた穴・古くなった記述: ⑴ 検体 `emo2.nar` は、もう両方を置く形になっている（「ghost_dev の取り込み」の「新しい `emo2.nar`」は済み）。その `readme.md` は先頭で `thumbnail.jpg` を埋め込むので、JPEG の検体にも使える。⑵ 画素数の上限を復号の前に確かめる手が決まっていない。木の `image` クレートは PNG と WebP だけで、JPEG は Windows の画像の読み手（`WicDecoderArm`）か見出しの読み取りになる＝設計の議題。
