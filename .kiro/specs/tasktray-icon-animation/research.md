# ギャップ分析: tasktray-icon-animation

調べた日: 2026-12-30。コード・spec 文書・ukadoc・Microsoft の文書・公開クレートのソースを読んで調べた。環境が Linux なので、ビルドもテストも実機の測りもしていない。要件は未承認（`requirements-generated`）のまま分析した。

`tasktray-ghost-icon` は未着地なので、その design.md が決めた型（`parse_tray_icon`・`TrayIconDirective`・`ScriptIcon`・`compose`・`resolve_script`）が在る前提で書く。行番号は今の木のもの。

## 1. 要約

- **使えるもの**: アイコンの表と試し直し、受ける窓の `WM_TIMER`、寸法合わせ（`fit`・`create_icon`）、APNG・WebP の全部のコマの読み手、`tasktray-ghost-icon` の受け口。
- **無いもの**: コマの組を持つ場所、次のコマと次に起きる時刻の計算、時機の語の読み手、GIF と ANI の 2 コマ目から後の読み手、連番の `.ico` の 2 枚目から後を探す所。
- **「始め直す・続ける」が今の型では区別できない**。「同じファイルをもう一度指した」（4.1）と「文言だけ替わった」（4.4）は、どちらも同じ `image` の `TrayIcon` で届く。型の変更が要る。
- **GIF の候補の `image` クレートは、NETSCAPE 拡張の無い GIF を「無限」と答える**。要件 1.4 は「1 回」なので、拡張の有無を別に読む必要がある。
- **SERIKO の `periodic` は意味が違う**。SERIKO は起点から N 秒ごと、アイコンは再生が終わってから N 秒後である。抽選も公開されているのは乱数だけで、使い回せる部分は小さい。
- 規模は M〜L、リスクは中（7 章）。

## 2. 今の実装

### 2.1 アイコンの持ち主とスレッド

1. 主スレッドの `sync_seat` が `TrayIcon { tip, label, image }` を組み、`Foundation::set_icon` へ送る（`crates/areka/src/reactor/seat_icons.rs`、`crates/areka-reactor/src/foundation.rs:195`）。
2. `Job::SetIcon` が reactor のスレッドへ渡り、`TrayInput::Set` として列に積まれる（`crates/areka-reactor/src/reactor_thread/mod.rs:533-569`）。
3. 表 `TrayIcons` は reactor のスレッドだけが持つ（`mod.rs:434-446`）。席ごとの `Slot` が絵を 1 枚（`picture: Option<P>`）持つ（`tray.rs:121-138`）。

### 2.2 `set_icon` 1 回で起きること

- スレッドを 1 回またぐ。
- `set` は `reload = true` にする（`tray.rs:258-262`）ので、**中身が同じでも毎回ファイルを読み、取っ手を作り直す**（`refresh`・`:289-309`）。新しい絵を通知領域へ渡してから前の絵を壊す。
- `Shell_NotifyIconW(NIM_MODIFY)` を、文言と知らせの番号も付けて呼ぶ（`notify_data`・`:708-722`）。その前に `ChangeWindowMessageFilterEx` も毎回呼ぶ（`:660-662`）。
- 通るたびに `info` の記録を 1 行残す（`apply`・`:368-377`）。

したがって brief の「同じ `set_icon` をコマごとに呼ぶ」方法では、5.9（読まない・作り直さない）と 8.2（コマごとに記録しない）を満たせない。表の中に、絵の番号だけを替える道が要る。

### 2.3 時計

- 受ける窓に `SetTimer` の時計が 1 つ在る（試し直し・番号 1・2 秒・`tray.rs:624-705`）。`receiver_proc` は番号で仕分ける（`receiver.rs:207`）。番号 2 を足せば、要るときだけ起きる時計になる。
- `SetTimer`・`KillTimer` の束縛は在る（`crates/areka-reactor/src/bindings.rs:41`・`:52`）。
- 列の汲み取りは入れ子を防いである（`tray.rs:772-785`）。
- エクスプローラーが応えないと `Shell_NotifyIconW` は待たされ、`ERROR_TIMEOUT` で戻る。待つ間は、同じスレッドのメニューも止まる。6.6 のとおり、断られている間はコマを送らないことが、この待ちを増やさないためにも要る。
- `SetTimer` の下限は 10 ミリ秒である（[SetTimer](https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-settimer)）。50 ミリ秒の指定で実際に何ミリ秒おきに届くかは**未計測**。早く届くと 5.3 に反するので、届いた後に経過時間を見て決める必要がある。

### 2.4 絵の読み方

| 形式 | 今の 1 コマ目の読み方 | 2 コマ目から後 |
|---|---|---|
| `.ico` | `LoadImageW(IMAGE_ICON, LR_LOADFROMFILE)`（`tray_picture.rs` の `read_file`・`load_image`） | 連番のファイルを 1 枚ずつ同じ関数で読める |
| ANI | 同じ `LoadImageW`。実機で 1 コマ目が止まって出た（`completed/tasktray-icon/measurements.md`） | 無い |
| GIF | `icon_image::decode` → WIC の `GetFrame(0)`（`icon_image.rs:70`、`wic_arm.rs:85`） | 無い |
| APNG・WebP | `probe_animation` → `decode_first_frame`（`icon_image.rs:72-75`） | `decode_frames` が全部のコマ・待ち時間・回数を返す（`image_arm.rs:30-64`） |

- `read_file` は、メニューのゴーストの一覧も使う（`menu_picture.rs:440`）。
- `areka-reactor` は areka の型を知らず、読み手を関数 `decode` で受け取る（`api.rs` の `TraySource`）。コマの組を読む関数も同じ形で渡せる。
- メニューの絵には、背景の読み手のスレッドと、できた絵を reactor へ届ける道の先例が在る（`menu_picture.rs:284-371`）。

## 3. 個別の調べ

### 3.1 GIF

**今の状態**: `image` の機能は `png`・`webp` だけである（`crates/areka-emo-atlas/Cargo.toml:14-17`）。動く GIF は 2026-10-04 の裁定で対応しないと決まり、`tech.md:67` は「機能 `gif` は足さない」と書く。`Cargo.lock` に `gif` は無い。brief の「GIF の全部のコマを読む仕組みが在る」は誤りである。在るのは、2 コマ以上かを見分ける `is_animated_gif` だけである（`sniff.rs:118`）。

| 案 | 内容 | 良い点 | 悪い点 |
|---|---|---|---|
| G1 `image` の機能 `gif` | `Cargo.lock` に `gif`（0.14.2）・`color_quant`（1.1.0）・`weezl`（0.1.12）の 3 つが増える。ライセンスは MIT か、MIT と Apache-2.0 の選択で、`deny.toml` の許可の内 | コマの重ね合わせ（disposal）が済んでいる。`image_arm.rs` の `open` に分岐を足す形で済む | 裁定と `tech.md` の書き換えに開発者の承認が要る。回数の答えが 1.4 と違う（下） |
| G2 WIC | `GetFrameCount`・`GetMetadataByName` で `/grctlext/Delay`・`/grctlext/Disposal`・`/imgdesc/*`・`/appext/Data` を読む（[WIC の GIF の問い合わせ](https://learn.microsoft.com/windows/win32/wic/-wic-native-image-format-metadata-queries#gif-metadata)） | クレートが増えない | コマは切れ端で返るので、重ね合わせを自分で書く。`PROPVARIANT` を扱う `unsafe` と束縛が増える。Windows でしか試せない |
| G3 動かさない | GIF は 1 コマ目で止める | 作業なし | 正典と 1.3 に反する |

- **WIC の先例**: 1 枚を読む道は `areka-emo-atlas` と `wintf` に、`HICON` から画素を取る道は `areka-reactor` に在る（`menu_picture.rs:449-`）。メタデータの値を読む先例は無い。束縛の `GetMetadataByName`・`GetFrameCount` は空の欄である（`crates/areka-emo-atlas/src/bindings.rs:132`・`:494`）。
- **回数の食い違い**: `gif` は拡張が無いと `Repeat::Finite(0)` を返し（`encoder.rs:109-113`）、`image` 0.25.10 はそれを `LoopCount::Infinite` にする（`codecs/gif.rs:427-434`）。1.4 を満たすには、`sniff.rs` の GIF のたどりに NETSCAPE 拡張の見分けを足す。
- **1 コマ目の寸法**: 1 コマ目が画面全体より小さい GIF では、WIC の `GetFrame(0)` は切れ端の寸法、重ね済みのコマは画面全体の寸法になる。このとき 1.6 の「1 コマ目をこの spec の前と同じ見え方にする」は、正しい重ね合わせと両立しない。
- **シェルを変えないこと**（7.3）: `probe_animation` が GIF に答えるとシェルの GIF も動く。GIF の読み手は別の関数にし、アイコンの側だけが呼ぶ必要がある。`icon_image::decode` はメニューの一覧とも共用なので、これも変えない。
- NETSCAPE の回数 N を「N 周」と読むか「N 回くり返す＝N+1 周」と読むかは、ukadoc に無い。`image` は N をそのまま返す。要件にも書かれていない。

### 3.2 ANI

| 案 | 内容 | 良い点 | 悪い点 |
|---|---|---|---|
| A1 OS に描かせる | `LoadImageW` で動くカーソルとして読み、`DrawIconEx` の `istepIfAniCur` でコマを選んで描き、画素を取る | 絵の解釈を OS に任せられる | 待ち時間と枚数を得る文書化された関数が見つからない。見出しは結局自分で読む。描いた画素の透明度の扱いも要る |
| A2 自分で RIFF を開く | `anih`・`rate`・`seq `・`LIST fram` の `icon` を読む。`icon` の中身（`.ico` の形）から寸法に合う 1 枚を選び、`CreateIconFromResourceEx` に渡す | 見出しの読みは純粋な関数で、Linux でも試せる。`CreateIconFromResourceEx` は束縛済み（`bindings.rs:8`） | `.ico` の中の 1 枚の選び方が `LoadImageW` と同じになるかが未計測（1.6）。旗によっては `icon` の中身が `.ico` でない形も在る |
| A3 A2 で割り、読むのは `LoadImageW` | コマを一時ファイルに書いて `LoadImageW` で読む | 1 コマ目と同じ読み方になる | 一時ファイルの後始末が要る |

- `DrawIconEx` の文書は、`istepIfAniCur` を「動くカーソルのときのコマの番号」とだけ書く（[DrawIconEx](https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-drawiconex)）。`GetCursorFrameInfo` は公開の文書に見つからず、使う根拠が無い。
- 待ち時間の単位は 60 分の 1 秒で、`rate` が在ればコマごとに替わり、`seq ` が在れば並べ替えと重複が起きる。要件は `seq ` に触れていない。`seq ` を展開した段の数と、絵の枚数は別に数える（6.3 の上限をどちらに当てるか）。
- 試験の部品は在る。`tray_picture_tests.rs:184` の `ani_file` が、`anih` と `icon` だけの ANI を組む。

### 3.3 時計の置き場

| 案 | 内容 | 良い点 | 悪い点 |
|---|---|---|---|
| T1 reactor のスレッド | 受ける窓に時計を 1 つ足し、表が席ごとの再生を持つ | 差し替えでスレッドをまたがない。ゴーストの切り替えの間（4.7）も拡大率の変化（4.5）も、表の中で続けられる。アイコンが無いとき（7.4）は表が無いので動かない | `tray.rs` が 1,000 行に近づく。乱数を外から渡す口が要る |
| T2 主スレッドの刻み | `TickWaker::wake_after` で World を起こし、コマの番号を送る | 主スレッドの試験の足場が使える | コマごとに World の刻みが回る。描画の遅れがアイコンに出る。brief が退けた案に近い |
| T3 専用のスレッド | 時刻だけを数え、reactor を起こす | 計算が独立する | スレッドが 1 本増え、終了の順も決めることになる |

### 3.4 SERIKO の語と抽選

- 公開されているのは乱数の `LoopRng` と `seeded_rng` だけである（`crates/areka-seriko/src/lib.rs:98`）。`should_fire`・`LotteryBoundary` は外から呼べない（`timeline.rs:45-85`）。
- 語の読み手 `read_interval` は `areka-parsers` の内側だけに見え、行の欄の並びを受け取る（`shell/interval.rs:22`）。`runcount,N` と、`random:5` のコロンの形は無い。数の省略は 0 になり、既定値（2 と 1）にならない。
- 意味の違い:

| 語 | SERIKO | アイコン（正典） |
|---|---|---|
| `periodic,N` | 見え始めの時刻から N 秒ごと（`trigger.rs:174-181`） | 再生が終わってから N 秒後 |
| `random,N`・`sometimes`・`rarely` | 毎秒 1 回の抽選。遅れても抽選は 1 回（`timeline.rs:78-84`） | 毎秒の抽選。同じ考え方で 5.2 を満たせる |
| 待ち時間 | そのコマに**替わるまで**の待ち（`timeline.rs:107`） | そのコマを**出している**時間 |

- 依存の向き: `areka-reactor` が引く areka のクレートは `areka-actor` だけである。`areka-seriko` を引くと `dola`・`areka-sakura`・`areka-emo-compose` まで入る。`areka` 本体は `areka-seriko` を既に引いている（`crates/areka/Cargo.toml:60`）ので、乱数を本体で作って関数で渡す形なら、依存は増えない。

### 3.5 通知領域について Windows が文書に書いていること

- **呼ぶ頻度の上限**: [Shell_NotifyIconW](https://learn.microsoft.com/windows/win32/api/shellapi/nf-shellapi-shell_notifyiconw) に記述は無い。上限が在るかは不明で、50 ミリ秒の間隔の負荷は未計測。
- **「隠れているインジケーター」の中か**: 答える関数は見つからない。[Shell_NotifyIconGetRect](https://learn.microsoft.com/windows/win32/api/shellapi/nf-shellapi-shell_notifyicongetrect) は矩形を返すだけで、隠れているときの値を書いていない。
  - 実機では、隠れたアイコンの矩形が `^` のボタンの矩形と同じだった（`completed/tasktray-icon/measurements.md`）。推測には使えるが、文書に無い動きに頼る。
  - 利用者が後から出し入れしたことを知る知らせも見つからない。推測で止めるなら、定期的に問い合わせることになる。
- **デザインの指針**: Windows 7 向けの指針は、続く動きを長い動画で示さないことと、点滅させないことを勧める（[Notification Area](https://learn.microsoft.com/windows/win32/uxguide/winenv-notification#guidelines)）。正典と違う向きなので、要件を変える根拠にはしない。説明書で `periodic` などを勧める材料になる。
- **画面のロック・休止**: ロックや電源の知らせを受ける所は、コードに見つからない（`WTSRegisterSessionNotification`・`WM_POWERBROADCAST` を検索して 0 件）。ロック中に止めるなら新しい仕組みが要る。`WM_TIMER` が休止の後にどう届くかは未計測。

### 3.6 取っ手の数

- 1 プロセスの USER の取っ手には既定の上限が在り、レジストリで 200〜18,000 に変えられる（[User Objects](https://learn.microsoft.com/windows/win32/sysinfo/user-objects)）。既定値は広く 10,000 と言われるが、今回引いた文書には数が無かった。セッション全体の理論上の上限は 65,536 である。アイコンは USER の物、ビットマップは GDI の物に数えられる。
- コマごとに取っ手を 1 つ持つと、1,024 コマで USER が 1,024 増える。
  - 10,000 を上限とすると、9 体で 9,216 になり、窓などの分を足すと尽きうる。
  - 今の `refresh` は新しい絵を読んでから前の絵を壊すので、差し替えと寸法の変化の間は 1 体につき 2 倍になる。
- `HICON` 1 つが GDI の取っ手をいくつ使うかは未計測。色と抜きの 2 枚を持つので、GDI の側が先に尽きる可能性が在る。

| 案 | 内容 | 影響 |
|---|---|---|
| H1 上限を下げる | アイコンのコマだけ、たとえば 256 枚にする | 簡単。長い動画を断る。6.3 の「シェルと同じ」を変える |
| H2 縮めた画素を持ち、出すコマだけ取っ手にする | 32×32 で 1 コマ 4 KiB、1,024 コマで 4 MiB。取っ手は 2 つで済む | 5.9 の「絵を作り直さず」に触れる。文を「復号と縮小をくり返さない」に緩めれば両立する |
| H3 全部のアイコンの合計に上限を置く | 合計を越えた絵は 1 コマ目で止める | 1 体の絵がほかの体に影響し、1.7 とぶつかる |

### 3.7 読む時間とメモリ

- 上限の 67,108,864 画素は、復号した画素で 256 MiB になる（`limits.rs:26-28`）。`read_frames` は全部のコマを元の寸法のまま持つ（`image_arm.rs:36-52`）。1 コマずつ縮めて捨てる形にすれば、山は小さくなる。
- 読む間は reactor のスレッドが止まり、メニューも止まる。`reapply` は全部の席を続けて読む（`tray.rs:211-219`）。時間は未計測。背景のスレッドで縮めるなら、メニューの絵の道が先例になる。
- 上限の値は、環境変数と設定で変えられる（`limits.rs:137-152`）。「シェルと同じ」（6.3）が既定の数を指すのか、変えた値にも従うのかが、要件からは決まらない。

## 4. 要件とコードの対応

| 要件 | 使えるもの | 不足 | 印 |
|---|---|---|---|
| 1.1・1.3 | APNG・WebP の `decode_frames` | GIF・ANI の読み手、コマの組を渡す口 | Missing |
| 1.2・2.2 | `tasktray-ghost-icon` の `ParsedTag.playback` | 値の型。`TrayIconDirective::Set` と `ScriptIcon` に並べて持つ | Missing |
| 1.4 | — | NETSCAPE 拡張の有無の見分け | Constraint |
| 1.5・2.3〜2.10・5.1・5.2 | — | 再生の計算（純粋な関数） | Missing |
| 1.6 | `fit`・`LoadImageW` | ANI の 1 枚の選び方、GIF の 1 コマ目の寸法 | Unknown |
| 1.7 | 席ごとの `Slot` | 席ごとの再生の状態 | Missing |
| 2.1 | `tray_icon_keys` が `icon.interval` を返す（`catalog.rs:396`）。`random,5` のカンマも値に残る（`kv/parse.rs:19`） | 語の読み手と受け渡し | Missing |
| 2.7 | `seeded_rng` | 抽選と、乱数を渡す口 | Missing |
| 3.5・3.9 | `resolve_script` の `numbered` は先頭の 1 枚だけを返す | 2 枚目から後を探し、1 枚ずつ囲いを確かめる所 | Missing |
| 4.1〜4.4・4.9 | `Applied::changed`・`compose` | 始め直すかを reactor へ伝える印（5 章） | Constraint |
| 4.5・4.6 | `reapply` | 再生の位置を残して絵だけを作り直す道 | Missing |
| 4.7・4.8 | 席の番号の鍵、据え直しで捨てる observer | — | 使える |
| 4.10 | 窓を見ずに動く作り | 何も足さない | 使える |
| 5.3・5.4・5.7・5.8 | `SetTimer` | 番号 2 の時計、次に起きる時刻の計算 | Missing |
| 5.9・5.10 | `OwnedIcon` の `Drop` | コマの組。取っ手の数は未計測 | Unknown |
| 6.1・6.3 | `read_frames` は途中で失敗すると全体を `Err` にする | 1 コマ目へ落とす道。`judge` はクレートの内側だけに見え、アトラスのページの寸法も見る（`limits.rs:243`） | Missing |
| 6.4・6.5 | — | 読み手と記録 | Missing |
| 6.6・6.7 | 2 秒の試し直し、2 回目からは `debug`（`tray.rs:380-401`） | 断られている間はコマを送らない判定 | Missing |
| 6.8 | 読めなければ標準のアイコン（`load`・`:543-`） | 再生をやめる所 | Missing |
| 7.1 | `NIM_MODIFY` は登録を保つ | 重ねたツールチップが、コマごとの書き直しでちらつくか | Unknown |
| 7.3 | — | `probe_animation` と `icon_image::decode` を変えない制約 | Constraint |
| 8.2 | — | `apply` の `info` をコマの差し替えでは出さない道 | Constraint |
| 8.3 | 代役 `IconShell`（`tray.rs:108-119`） | 時計と乱数の代役 | Missing |
| 8.5 | — | CPU と取っ手の数を測る道具。実機の試験 `window_reopen_real_run/child.rs:160` は、メモリと、カーネルの取っ手の数（`HandleCount`）を読む。USER と GDI の数を読む `GetGuiResources` の先例は無い | Missing |
| 9.1〜9.3 | `book/src/authors.md:330-347`・`doc/compat-architecture.md:577` | 書き換え | Missing |

## 5. 「始め直す・続ける」の伝え方

4.1・4.3・4.4・4.9 は、同じファイルを指す `TrayIcon` でも結果が違う。今の表は中身を比べず、必ず読み直す。

| 案 | 内容 | 良い点 | 悪い点 |
|---|---|---|---|
| R1 再生の番号 | `TrayIcon` に番号を足し、主スレッドが始め直すたびに増やす。表は番号が同じなら再生も絵も残す | 1 つの値で全部の場面を表せる。同じ番号なら読み直しも省ける | 増やす所を間違えると静かに壊れるので、場面ごとの試験が要る |
| R2 文言だけの口を足す | `set_tip` を別に作る | 意味がはっきりする | `sync_seat` は descript の読み直しで絵と文言を一緒に送るので、分ける所が増える |

どちらでも、`tasktray-ghost-icon` の「差し替えていない側が替わっても、差し替えた側は残る」を保つ必要がある。たとえば descript の読み直しで元の値が替わっても、台本の絵が出ていれば番号は増やさない（4.9）。

## 6. 進め方の案

| | 案 A: 今のファイルを広げる | 案 B: 新しい部品を足す | 案 C: 計算と読みは新しく、表は小さく直す |
|---|---|---|---|
| 再生の計算 | `tray.rs` に書く | 新しいクレート | `areka-reactor` の新しいファイル（純粋な関数） |
| コマの読み | `tray_picture.rs` を広げる | 同左のクレートに読み手も置く | ANI は `areka-reactor`、GIF は `areka-emo-atlas` の新しいファイル |
| 語の読み | `tray_icon_cue.rs` | 新しいクレート | `areka-runtime` の新しいファイル（台本と descript の両方が呼ぶ） |
| 良い点 | ファイルが増えない | 単独で試せる | 直す行が少なく、`tray.rs` が上限に収まる。計算を Linux でも試せる形にできる |
| 悪い点 | `tray.rs` が 1,000 行を超える見込み | 呼び手が 1 つのクレートを増やす | 3 つのクレートに手が入る |

**設計で先に検討する案**: C に、時計 T1・印 R1 を組み合わせる形。GIF は G1、ANI は A2 が最も短い見込みだが、G1 は開発者の承認しだいである。取っ手の持ち方は、測ってから H1 か H2 を選ぶ。

## 7. 規模とリスク

- **規模: M〜L（5〜10 日）**。計算・GIF・ANI・連番・語の読み・表の直しがそれぞれ独立した仕事になる。brief の 8〜12 タスクでは、上の端か、少し超える見込み。
- **リスク: 中**。計算と読みは純粋な関数で固められる。残るのは、エクスプローラーの負荷・取っ手の数・ツールチップのちらつきで、どれも実機でしか分からない。

## 8. ファイルの行数と、ほかの spec との重なり

| ファイル | 今の行数 | 重なる未着地の spec |
|---|---|---|
| `areka-reactor/src/reactor_thread/tray.rs` | 793 | `tasktray-balloon`（845 行になる見込み） |
| `…/tray_tests.rs` | 918 | `tasktray-balloon`（935 行になる見込み）。新しい試験は別のファイルへ |
| `…/tray_picture.rs`・`tray_picture_tests.rs` | 271・327 | `tasktray-ghost-icon`（`probe_icon`） |
| `…/reactor_thread/mod.rs` | 674 | `tasktray-ghost-icon`・`tasktray-balloon` |
| `…/receiver.rs` | 234 | `tasktray-balloon` |
| `areka-reactor/src/api.rs` | 543 | `tasktray-balloon` |
| `areka/src/reactor/seat_icons.rs`・`icon_image.rs`・`desk.rs` | 142・102・132 | `tasktray-ghost-icon`・`tasktray-minimize` |
| `areka-emo-atlas/src/decode.rs`・`decode/image_arm.rs`・`decode/sniff.rs` | 612・207・200 | 見つからない |
| `areka-ghost/src/catalog.rs` | 702 | `tasktray-minimize`（`icon.minimize` の鍵をここで読む見込み。brief には書かれていない） |
| `areka/tests/reactor_real_run/tray.rs` | 802 | `tasktray-ghost-icon` |
| `areka-runtime/src/tray_icon_cue.rs`・`areka/src/reactor/icon_override.rs` | 未着地 | `tasktray-ghost-icon` が作る。その後に直す |

- `start-menu-entry` は `menu/` を触る spec で、重なるファイルは見つからない。`double-boot-guard` は名前の似た別の `desk.rs` を触る。
- `tasktray-ghost-icon` の design.md の行数は 2026-12-23 のもので、`mod.rs`（595 → 674）と `tray_picture.rs`（240 → 271）は既に増えている。`UnusablePicture` への変換も後から入ったので、`IconUnusable::describe` の案は着手のときに読み直す必要がある。
- `areka-reactor` の束縛を足すときは `crates/tool-bindings/src/areka-reactor.txt` から作り直す。

## 9. 要件について見つかったこと

| 要件 | 見つかったこと |
|---|---|
| 1.4 | 満たせる。ただし `image` の答えをそのまま使うと外れる（3.1）。NETSCAPE の回数 N の数え方が書かれていない |
| 1.6 | 1 コマ目が画面全体より小さい GIF では、「前と同じ見え方」と正しい重ね合わせが両立しない。例外を書く必要がある |
| 4.1 と 4.4 | 矛盾はしないが、今の `TrayIcon` では区別できない（5 章） |
| 5.7 | 満たせる。当たるまでの秒数を先に引けば、毎秒起きずに済み、確率も同じになる。今の文は「毎秒の抽選か、次の再生の時刻」なので、どちらも許す |
| 5.9 | 取っ手を減らす案 H2 を選ぶなら、「絵を作り直さず」を緩める必要がある |
| 6.3 | 1,024 コマは、複数のゴーストで取っ手の上限に届きうる（3.6）。「シェルと同じ」が、利用者の変えた上限も含むのかが決まらない。連番の `.ico` は 100 枚が上限なので当たらない |
| 6.8 | 寸法の変化だけを書いている。エクスプローラーの立ち上げ直しでも、今のコードはファイルを読み直す（`tray.rs:211-216`）。同じ扱いにするか、寸法が同じなら読み直さないかを決める必要がある |
| 8.4・8.5 | 実機と、測る道具が要る。Linux の環境では満たせない |

技術的に実現できないと分かった要件は無い。

**話し合いの後の追記（2026-12-30）**: 動く GIF は動かさないと決まった（G3）。3.1 と 11 章の 1〜3 は検討が要らなくなり、`image` の機能 `gif` も WIC の読み手も足さない。コマの上限はアイコン専用に 256 と決まった（H1）。残る設計の決めは 11 章の 4〜12 である。

## 10. 未決の議題 9 つと調べた結果

| 番号 | 仮の決め | 調べた結果 |
|---|---|---|
| 1 `icon.minimize.interval` | `tasktray-minimize` が結ぶ | **支持する**。最小化の状態も `icon.minimize` を読む所も無い。`compose` に別の元の値を渡す約束も `tasktray-ghost-icon` に在る |
| 2 動く GIF | アイコンでは動かす | **できる**。G1 はクレート 3 つ、G2 は 0。G1 は裁定と `tech.md` の書き換えに承認が要る |
| 3 `periodic` の最初 | 絵を出してから N 秒後 | **矛盾する証拠は無い**。正典は書いていない。SERIKO も、見え始めから 1 周期の後に始める |
| 4 連番の細部 | 2 桁・00 から・99 まで | **矛盾する証拠は無い**。正典は「後ろの数字順」とだけ書く。50〜10000 の範囲は、正典では「アニメーション画像の指定」の中に在る |
| 5 始め直す場面 | 絵を指したときだけ始め直す | **実現できる**。ただし印が要る（5 章） |
| 6 見えていない間 | 動かし続ける | **支持する**。隠れているかを知る文書化された方法も、ロックを知る今の仕組みも見つからない |
| 7 短い待ち時間と 0 | 1 周の長さを守って飛ばす・全部 0 は動かさない | **実現できる**。シェルも、待ちの合計が 0 の絵は動かさない（`table_import.rs:75`）。一部のコマだけ 0 のときは、そのコマが出ない。50 ミリ秒の根拠になる Windows の上限は見つからない |
| 8 壊れた絵と上限 | 1 コマ目で止める・シェルと同じ上限 | **前半は支持する**（`read_frames` は途中の失敗で全体を断る）。**後半は支持できない**。取っ手の数を測ってから決める必要がある |
| 9 読めない指定 | その指定だけを無いものとする | **矛盾する証拠は無い**。`tasktray-ghost-icon` の要件 6.5 と向きが同じ |

## 11. 設計で決めること

1. GIF の読み手（G1・G2・G3）。G1 なら依存の追加の承認。
2. GIF の 1 コマ目の寸法を、重ね済みの画面全体に替えてよいか（1.6 の例外）。
3. NETSCAPE の回数 N を N 周と読むか、N+1 周と読むか。
4. ANI の読み手（A1・A2・A3）と、`seq ` を展開するか。
5. 時計の置き場（T1・T2・T3）と、乱数の渡し方。
6. 始め直す印（R1・R2）と、増やす場面の一覧。
7. 取っ手の持ち方とコマの上限（H1・H2・H3）。上限が利用者の設定に従うか。
8. 読みと縮小を reactor のスレッドで行うか、背景へ出すか。
9. 語の読み手を置くクレート。SERIKO から使うのは乱数だけにするか。
10. 立ち上げ直しで寸法が同じとき、ファイルを読み直すか（6.8）。
11. コマの差し替えで `NIM_MODIFY` に渡す欄を絵だけにするか。今は知らせの番号を必ず渡す決まりが在る（`tray.rs:707`）。
12. `tray.rs` の分け方と、`tasktray-balloon` との順。

## 12. Research Needed（実機で測る）

| 番号 | 測ること | 結果で変わる決め |
|---|---|---|
| M1 | 50 ミリ秒ごとの差し替えを 1 つ・3 つで続けたときの、areka とエクスプローラーの CPU | 5.3 の下限 |
| M2 | `HICON` 1 つあたりの USER と GDI の取っ手の数 | 議題 7 |
| M3 | 上限いっぱいの絵を読んで縮める時間と、メモリの山 | 議題 8 |
| M4 | コマの差し替えの間、ツールチップがちらつくか・消えるか | 議題 11・7.1 |
| M5 | `WM_TIMER` の実際の間隔と、メニューを開いている間・休止の後の届き方 | 5.1〜5.3 |
| M6 | `CreateIconFromResourceEx` で読んだ ANI の 1 コマ目が、`LoadImageW` の絵と同じか | 議題 4・1.6 |

## 13. 設計の段の追記（2026-12-30）

- **調べの種類**: 今ある仕組みの拡張（軽い調べ）。コードと文書だけを読んだ。ビルドも測りもしていない。
- **参照したスキル**: `kiro-spec-design`（手順・統合・見直しの関門）、`japanese-writing`（文体）、`ponytail`（一番小さい設計を選ぶ）。

### 13.1 新しく分かったこと

> 今の形: 席の名前を入れ直すのは `areka-interface` の `SeatGhost::set_names` である。

| 分かったこと | 出どころ | 設計への影響 |
|---|---|---|
| `LoadImage` は、`.ico` の中の 1 枚を `LookupIconIdFromDirectoryEx` と同じ決まりで選ぶ | [About Icons](https://learn.microsoft.com/windows/win32/menurc/about-icons#icon-creation) | ANI の 1 枚の選び方を自分で書かず、この関数に任せる。M6 が外れる見込みが下がる。`areka-reactor` の束縛には無いので足す |
| `LookupIconIdFromDirectoryEx` は、渡した中身を確かめない | [LookupIconIdFromDirectory](https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-lookupiconidfromdirectory) | 見出しは、確かめた値から組み直して渡す |
| ANI の `anih`・`rate`・`seq ` の並びを書いた、今の Microsoft の文書は見つからなかった。`.ani` が RIFF の形であることだけが書かれている | [Resource File Formats](https://learn.microsoft.com/windows/win32/menurc/resource-file-formats#cursor-and-icon-resources) | 欄の意味は広く知られた形に従う。M6 と実機の確かめで裏付ける |
| 版 4 では、`NIF_SHOWTIP` が無いと標準のツールチップが抑えられると書かれている。書き直しで省いたときにどうなるかは書かれていない | [NOTIFYICONDATAW](https://learn.microsoft.com/windows/win32/api/shellapi/ns-shellapi-notifyicondataw) | コマの差し替えを `NIF_ICON` だけにできるかは M4 で決まる |
| メニューが開いている間も、同じスレッドの `SetTimer` が 100 ミリ秒ごとに働いている | `menu.rs` の `LeaveTimer` | M5 のうち、メニューの間の届き方は届く見込みが高い |
| descript の読み直しは、名前が同じでも席の名前を入れ直す | `reload.rs` の `reload_names`、`ghost_session_handle.rs:116` の `set_names` | 4.9 は、`sync_seat` で再生の番号を増やすだけで満たせる |
| 標準ライブラリの `RandomState` で乱数を引く先例が在る | `areka-runtime/src/lib.rs:805` の `entropy_seed` | 抽選のために `areka-seriko` も、乱数を渡す口も要らない |

### 13.2 11 章の 4〜12 の決着

| 番号 | 決め |
|---|---|
| 4 | A2（自分で RIFF を開く）。`seq ` を展開し、同じ絵の取っ手は使い回す。1 枚の選び方は OS の関数に任せる |
| 5 | T1（reactor のスレッドの 2 つ目の `WM_TIMER`）。乱数は表の代役の口 `roll` で差し替える |
| 6 | R1（再生の番号）。増やすのは、台本の絵が替わったときと、台本の絵が無いときの `sync_seat` の 2 か所 |
| 7 | H1（絵 1 枚に取っ手 1 つ・256 枚の固定の値） |
| 8 | reactor のスレッド。M3 が目安を越えたら背景へ出す |
| 9 | 本体の `reactor/icon_playback.rs`。SERIKO からは何も使わない |
| 10 | 今と同じに読み直す |
| 11 | 絵だけ（`NIF_ICON`） |
| 12 | 計算は `tray_player.rs`、コマの持ち方は `tray.rs` の子モジュール `tray_film.rs`、ANI は `ani.rs` |

### 13.3 統合（まとめる・使い回す・減らす）

- **まとめる**: 台本・descript・（後の）最小化の指定は、1 つの型 `IconPlayback` になる。連番・ANI・APNG・WebP は、読んだ後は 1 つの形 `Frames` になる。`rarely`・`sometimes` は `Random` に、`runonce`・`runcount`・`--runcount` は `Laps` にまとまる。
- **使い回す**: APNG・WebP の `decode_frames`、連番の `load_file`、寸法合わせの `fit`・`create_icon`、断られたときの試し直しと記録。
- **減らす**: `never` は動かない絵として扱い、変種を作らない。語の読み手を `areka-runtime` に置く案（6 章の案 C）は、`areka-reactor` の型への写し替えが要るのでやめ、本体に置いた。ANI の画素の上限は、枚数の上限の中に必ず収まるので数えない。連番は、1 枚ずつ読んで縮めては捨てるので当てない。

### 13.4 残る危険

- M3（読む時間）だけが、設計の骨組みを変えうる。変わるのは `tray_film` の読み込みの段だけで、計算・ANI の読み・主スレッドの側は変わらない。
- M1・M2 が外れると、要件に書いた値（50 ミリ秒・256 コマ）を変えることになるので、開発者に諮る。
