# Brief: balloon-communicatebox

> 2026-10-23 `areka-P0-pasta-in-windows-verification` のタスク 5.3 で `/kiro-discovery` により起票（本 spec からの申し送り（2026-10-23））。開発者の決め（同日のチャット）「0.1.0までに解決しない場合、独立して起票せよ」「原則として、すべての申し送りが0.1.0に解決するのであれば承認する。申し送り漏れはダメですよ。」。版は **v0.1.0**（ゴールの 2 つ目「ぱすたが SSP と同じに動く」）。

## Problem

- **ゴーストの利用者とバルーンの作者（ぱすた）**: ぱすたの縦書きのバルーン `pasta_tategaki` は、話しかける入力欄（CommunicateBox）の位置と大きさ `communicatebox.x,8`・`communicatebox.y,20`・`communicatebox.width,304`・`communicatebox.height,24` を持つ。areka には CommunicateBox そのものが無く、鍵も読まない。利用者がゴーストに文字で話しかけられない。

## Current State

- **証拠**: `verification.md` 10 節の拾った一覧（縦書きのバルーンの descript の `communicatebox.x/y/width/height`）と突き合わせの表の「バルーン `communicatebox.*`」の欄（absent・持ち主なし・本 spec の範囲の外）。書庫の中身は `target\pasta-verify\root\ghost\pasta-in-windows\pasta_tategaki\descript.txt` の 74〜77 行目。ぱすたの辞書に `OnCommunicate` の受け口は無い（10 節のイベントの一覧に無い）＝ぱすたが答えなくても、入力欄が正しい所に出て、送った・閉じたイベントが届くことが SSP と同じに動く条件。
- **SSP の基準**: ぱすたの測り（`ssp-measurement.md`）では CommunicateBox を開いていない＝見えた答えは無い。基準は ukadoc と、要件の段で SSP の MCP で測る値。
  - バルーンの descript: `communicatebox.x`「入力可能域始点のX座標。」・`.y`・`.width`「入力可能域の横幅。」・`.height`。ほかに `communicatebox.font.name`・`.font.color.r/g/b`（2.5.36）・`.background.color.r/g/b`（2.6.39）・`.placeholder.color.r/g/b`（2.9.10）。
  - `\![open,communicatebox]`「CommunicateBoxを開く。入力決定後はOnCommunicateが発生する。閉じるとOnCommunicateInputCancelが発生する。」（SSP は既定の文字 `\![open,communicatebox,テキスト]`・`--text=`・`--placeholder=` などのオプション）。`\![close,communicatebox]`「CommunicateBoxを閉じる。OnCommunicateInputCancelを発生させないので注意。」
  - `OnCommunicate`: Reference0＝箱からは `user`・Reference1＝入力の中身。`OnCommunicateInputCancel`: Reference1＝閉じられた場合 `cancel`。
  - 利用者が箱を開く操作（右クリックメニューの項目か）は ukadoc で確かめられなかった＝SSP で測る。
- **areka**: 文字を入力する欄が 1 つも無い（`inputbox`・`teachbox` も無い）。kanade の状態の文字列に `opening(communicate/…)` の語の表だけがある（`crates/areka-kanade/src/status.rs`）。網羅台帳: `assets.toml` の `communicatebox.*` 11 行・`sakura-script.toml` の `\![open,communicatebox]`・`\![close,communicatebox]`・`shiori.toml` の `OnCommunicate`・`OnCommunicateInputCancel` は absent・持ち主なし（`shiori.toml` の注記に候補の名前 `areka-P0-communicate-events` があるが起票していない）。
- **隣の spec**: `inputbox-user-input`（v0.3.0）が `\![open,inputbox]` と `OnUserInput` を持ち、`communicatebox`・`teachbox` を「別の系統」として Out にしている。`balloon-font-file` が `communicatebox.font.name` のフォントファイルの読み手を持つ（表示は各担当）。

## Desired Outcome

- 利用者の操作（SSP と同じ入口）と `\![open,communicatebox]` で、今のバルーンの上の `communicatebox.x/y/width/height` の所に入力欄が開く。文字を入れて決めると `OnCommunicate`（Reference0 `user`・Reference1 入力の中身）、閉じると `OnCommunicateInputCancel`（Reference1 `cancel`）が届く。`\![close,communicatebox]` はイベントを送らずに閉じる。
- 縦書きのバルーン（ぱすた）でも、SSP と同じ所に同じ向きで出る。
- 入力欄は日本語の入力（IME）を受ける。

## Approach

- 入力欄は areka で初めての文字の入力の部品＝作りを要件の段で決める（Windows の編集の窓を子として置くか・wintf で描いて IME を受けるか）。`inputbox-user-input` が後から同じ部品を使えるようにする。
- 開く・閉じるの命令は受け手の表に 1 行（`open`・`close` の第 1 引数 `communicatebox`）。イベントは kanade の許可の表に 2 語。

## Scope

- **In**: `communicatebox.*` の鍵の読み取り（位置・大きさ・字の色・地の色・案内の字の色・字の名前）・入力欄の表示と入力（IME）・`\![open,communicatebox]`（既定の文字と SSP の主なオプションは要件の段で範囲を決める）・`\![close,communicatebox]`・`OnCommunicate`・`OnCommunicateInputCancel`・利用者が開く入口（SSP で測ってから）・決定論のテスト・ぱすたの実機の確かめ（`ghost-inner-balloon` の着地の後）・網羅台帳の行。
- **Out**: `\![open,inputbox]` などほかの入力欄と `OnUserInput`（`inputbox-user-input`）・`teachbox`・ほかのゴーストからの `OnCommunicate`（SSTP の Communicate・複数ゴースト）・`sstp.allowcommunicate`・フォントファイルの読み手（`balloon-font-file`）。

## Boundary Candidates

- 入力欄の部品（新しい窓か wintf の部品・IME）
- 命令の受け手とイベント（`emo2_boot` の受け手の表・kanade の許可の表）
- バルーンの鍵の読み手（areka-parsers）

## Out of Boundary

- バルーンの面と寿命（完了 `balloon-lifecycle-events`）
- 右クリックメニューの組み立てそのもの（入口に項目を足すなら `popup-menu-shell-look`・`popup-menu-residue` と調整）

## Upstream / Downstream

- **Upstream**: なし（働きの上で）。実機でぱすたの縦書きのバルーンを見るには: `ghost-inner-balloon` は完了（main #364）。ぱすたの縦書きのバルーンは、ぱすたの書庫の直し（ghost_dev の `c32229e`・未リリース）で入る。それまでは手順書 `doc/pasta-real-run.md` の入れ方で入れる。
- **Downstream**: `inputbox-user-input`（v0.3.0・同じ入力欄の部品を使う）・`mcp-user-response`（利用者の入力をエージェントへ返す）・複数ゴーストの `OnCommunicate`（`multi-ghost-runtime` の後）。

## Existing Spec Touchpoints

- **Extends**: `inputbox-user-input`（`communicatebox` を本 spec が持つ・入力欄の部品は本 spec が先に作る＝同 brief に 1 行）。
- **Adjacent**: `balloon-font-file`（`communicatebox.font.name`）・`popup-menu-shell-look`（入口をメニューに足すなら `menu/mod.rs`）・`balloon-scroll-arrows`（同じバルーンの鍵の読み手の新しいファイル）。

## Constraints

- 入力の部品は areka で初めて＝IME とフォーカス（ゴーストの窓は普段フォーカスを取らない）の扱いを先に確かめる。
- 受け手の表 `consumer_ledger.rs` に行を足す spec は 1 本ずつ。
- 決定論のテストは必達・実機の確かめは排他テストの机を持ってから。

## 起票時の見立て（2026-10-23・ブランチ `claude/areka-p0-pasta-windows-d4ed7a`）

- 触るファイル: `crates/areka-parsers/src/balloon/`（鍵の新しいファイル）・入力欄の部品（新しいファイル・`crates/areka/src/` か wintf）・`crates/areka/src/emo2_boot/consumer_ledger.rs`＋受け手の新しいファイル・kanade の `schedule/events.rs`（許可の表に 2 語）・入口をメニューに足すなら `crates/areka/src/menu/`・網羅台帳 `assets.toml`・`sakura-script.toml`・`shiori.toml`。
- 規模: M〜L（12〜18）。
- 優先度の区分: A（開発者の指示＝v0.1.0 のゴール・ぱすた）。段: 優先（バルーン）。
- 要件定義のモデル: Fable（areka で初めての文字の入力の部品＝先例の無い境界・IME とフォーカス）。
- 議題（答えで作業が変わるものだけ）: ⑴ 入力欄の作り（Windows の編集の窓か wintf の部品か）。⑵ SSP の MCP で測る: 利用者が開く入口・縦書きのバルーンでの入力欄の向き・既定の大きさ（鍵の既定は ukadoc で「不明」）。⑶ SSP のオプション（`--text=`・`--placeholder=` ほか）をどこまで入れるか。

## 2026-10-23 棚卸㉙の追記
- **台帳の注記を直すのは本 spec のタスク**: 網羅台帳 `doc/ukadoc-coverage/ledger/shiori.toml` の `Status [SSP拡張]` の項目（16142 行目）の注記（16163〜16165 行目）は、状態 `opening` の宛先に、一度も起票していない候補 `areka-P0-communicate-events` を挙げる。本 spec が `shiori.toml` の行（`OnCommunicate`・`OnCommunicateInputCancel`）を直すタスクで、この注記も一緒に直す（communicate の `opening` の宛先は本 spec の名前へ。並んで挙がる候補 `areka-P0-inputbox-dialog` は、今の `inputbox-user-input` へ）。
- 状態の語 `opening(communicate)` を本 spec では立てないと決めたときも、注記の宛先は本 spec のままにして、決めた理由を注記に書く。
- 直すのは注記の文だけで、`Status` の項目の持ち主の欄は変えない。
- 上の再測定の「見つけた穴」の 3 つ目（16165 行の注記）を、作業の約束にした。台帳はこの棚卸では直していない。

## 2026-11-01 棚卸㉝の後の開発者の決め

2026-11-01 開発者「コミュニケーションボックスはリアクター待ちです」＝v0.1.0 から windows-reactor 待ちの段へ移した（入力の部品は WinUI3 の側に任せる見込み）。棚卸㉝の C16 で `/kiro-wave` が始めたセッションは止めて消した＝マージしない。windows-reactor のアプリ化の仕様が下りてきたら、この brief を測り直してから要件の段へ進む。ぱすたの申し送りの 1 本であることは変わらない。

## 申し送り（other-ghost-talk より）

- コミュニケートボックスから送った話しかけに返った台本を喋ったとき、`OnOtherGhostTalk` の Reference2 に `communicate` を付ける。`other-ghost-talk` は印の入れ物 `SpokenKinds`（`crates/areka-talk/src/spoken.rs`）を作り、今は `sstp-send,owned`（MCP の `sakurascript`）だけを立てている。印を足す場所と書き方は `.kiro/specs/completed/other-ghost-talk/design.md` の「Revalidation Triggers」と要件 6.6 を見る。

## 2026-12-22 申し送り: コンパクトなレイアウト（要件に入れる）

開発者の指示で、WinUI3 で作る画面はマウスで触ることを前提にした詰まったレイアウトにする（手本は Windows 11 のタスクマネージャー）。次を要件に入れる。

- 寸法は自分で決めず、`reactor-compact-settings` が `areka-reactor` に作る共通の寸法の表・行の部品・密度の辞書を使う。
- 入力の吹き出しは、入力欄とボタンを 1 行に並べる。題名や案内の文が要るときだけ、上に 1 行を足す。
- 押せる所の高さは 24（拡大率 100% の画素）を下回らない。Windows の「テキストのサイズ」を大きくしても、文字が切れない。
- **先に要るもの**に `reactor-compact-settings` を足す。

## 2026-12-23 棚卸60の再測定（main 4a5ba9dd）
- **前提の変化**: 入力の部品は windows-reactor で描く（棚卸54の決め）。`reactor-foundation` は着地した。
- **設計の前に実機の試しが要る**: 入力欄をバルーンの中の `communicatebox.x/y/width/height`（ぱすたは 304×24）に置くには、題の帯の無い小さい面が要る。`windows-reactor` 0.101.0 の `WindowVisuals` に、題の帯と枠を消す口は無い。候補は 3 つで、どれを選ぶかで骨組みが変わる。⑴ 今の土台の窓（`WS_EX_NOACTIVATE`・`WS_EX_TRANSPARENT`）から `TextBox` 入りの `Flyout` を出す ⑵ 自前の Win32 の窓に XAML の島を載せる ⑶ reactor の普通の窓から枠を外す。
- **試しで見ること**: 日本語の変換と候補の窓の位置・焦点を取れるか・外を押したときに消えずに残せるか・閉じた後に前面が戻るか。メニューでは、島の中でアクセスキーが効かなかった（`reactor-popup-menu-followup` の件 1）ので、キーが届くとは決めてかかれない。
- **利用者が開く入口**: SSP ヘルプ「ゴーストとあそぶ」は、ゴーストのメニュー（ダブルクリック）の「話しかける」で開くと書き、「右クリックメニュー」の一覧に項目は無い。`\![open,communicatebox]` を作れば足りる見込み。
- **SSP で見ること**: 縦書きのバルーンでの向き・鍵が無いときの大きさ（ukadoc は「不明」）。
- **先に要るもの**: `reactor-compact-settings`（寸法の表・密度の辞書）。
- **触るファイル**: `crates/areka-reactor/`・`crates/areka-parsers/src/balloon/`（新しいファイル）・`crates/areka-runtime/src/consumer_ledger.rs`（462・2 行）・kanade の `schedule/events.rs`（1,000 行ちょうど＝新しいファイルへ）・状態の語 `opening(communicate)` を立てるなら `crates/areka-kanade/src/status.rs`・網羅台帳（`communicatebox.placeholder.color.*` は行が無い）。
- **規模**: 14〜19。**優先度の区分**: A。**要件定義のモデル**: Opus（試しで 3 つの候補から 1 つに決まってから設計する）。

## 申し送り（`config-parse-diagnostics` より・2026-12-24）

- `balloonc*s.txt` を読むのはこの spec なので、読めない行と知らないキーの記録も、この spec がこのファイルへ広げる。`config-parse-diagnostics` は、このファイルを調べない。
- 決めることは、設定の種類を足すか、今の `Face` を使うかである。ukadoc は、`communicatebox.*` を `descript.txt` から引き継がないと決めている。読むキーを登録し、読み込みの所で `findings()` を `log_records` に渡す。
- 出どころ: `config-parse-diagnostics/design.md`「ほかの spec との順」。

## 申し送り（`ghost-communicate` より・2026-12-24）

- `OnTranslate` に渡す種類の語は、`translate_kind` の 1 か所で決める。利用者の入力の種類は、この spec がその関数に足す。先に着地した側が語を足す。
- 出どころ: `ghost-communicate/design.md`「ほかの spec との順」。

## 決め: 文字の入力の部品は `inputbox-user-input` が作る（開発者）

- この spec は、`inputbox-user-input` が `areka-reactor` に作る部品を使う。同 spec の後に置く。上の本文に「本 spec が先に作る」とある所は、この決めで読み替える。
- この spec に残るのは、バルーンの中の決まった位置に欄を置く面（再測定の 3 つの候補から実機で選ぶ）・`communicatebox.*` の鍵・開け閉めの命令・2 つのイベント。
- 並べ方と寸法は、開発者が承認した `.kiro/specs/completed/reactor-compact-settings/layout.md` の 3 節と 8 節（入力の吹き出し）に従う。

## 申し送り（reactor-compact-settings より）

`reactor-compact-settings` は着地した。使える共通の部品（どれも `crates/areka-reactor/src/reactor_thread/`）:

- `metrics.rs`: 寸法の表。小さい部品の寸法（`COMPACT_SIZES`）はアプリ全体に効くので、窓ごとに当て直さない。足りない寸法はここへ足す。
- `window/rows.rs`: 「題名が左、部品が右」の行・見出し・注。
- `metrics.rs` の `fit_to_work_area`・`minimum_size`: 開いた窓を作業域に収める計算と、最小の大きさ。
- 大きさは「テキストのサイズ」の倍率を掛けて決める（`text_width_scale`）。

参照先: `.kiro/specs/completed/reactor-compact-settings/design.md`・`layout.md`・`tasks.md` の Implementation Notes（選択欄の癖と実機の確かめ方）。

## 申し送り（reactor-window-reopen-growth より）

- **WinUI のタイトルバーを付けた窓は、開いて閉じるたびに約 0.75 MB（ハンドル約 34 個）増える**。上流（WinUI）の問題と確かめ、areka の側では手当てしないと決まっている。この spec の窓で同じ増えを見つけても、起票し直さない。
- **この spec で考えること**: 窓の開け閉めの頻度。1 日に何十回も開け閉めする使い方になるなら、タイトルバーを付けない窓か、閉じずに隠して使い回す形も比べる。
- **閉じた窓の中身**: 文章の窓は、閉じた知らせを受けて `reactor_thread/app.rs` の記述を手放す（`window/held.rs`）。新しい窓が大きな中身を持つなら、同じように手放すかを設計で決める。
- **測り方**: `crates/areka/tests/window_reopen_real_run.rs`（使い方は `doc/testing.md`）。
- 参照先: `.kiro/specs/completed/reactor-window-reopen-growth/research.md` の 24・28 節と、`design.md` の「Revalidation Triggers」。
