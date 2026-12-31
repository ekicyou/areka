# 設計の検証レポート: balloon-delete

> 2026-12-23。`/kiro-validate-design` を対話なしで行った。対象は `f9eb4ee` の `requirements.md`・`design.md`・`research.md`・`brief.md` と、先に着地する `shell-companion-balloon`・`surface-restore-event`、隣の `network-update-canon-order`・`property-catalog-lists` の `design.md`。
> コードは Linux で読んだだけで、ビルド・テスト・Windows と SSP の測定はしていない。Windows の API の働きは確かめていない。
> パスの `ghost`・`session`・`runtime` は `crates/areka-ghost/src`・`crates/areka-session/src`・`crates/areka-runtime/src`、`areka` は `crates/areka/src` を指す。

## 判定

**GO（条件付き）**。タスク分解の前に、重大な指摘 1 を `design.md` に入れることが条件である。直すのは `claim` の手順 5 と相手へ渡す文で、部品の分け方は変わらない。

`brief.md` の重大な指摘 3 件（作業フォルダ・ごみ箱へ移せないとき・入口を通らない道）は、どれも設計に入っていて、今のコードとも合う。

## 重大な指摘

### 1. `network-update-canon-order` の後では、更新の途中でも削除が始まりうる

> 今の形: `update_yield` は、印 `BUSY_UPDATE_RUNNING` と `areka-session` の `ghost_switch::yield_auto_update` に分かれた。中身は `design.md` が正本。

- **問題**: `claim` の手順 5 は、`update_yield` が在ればそれだけを見る（`design.md`「`claim`」）。相手の設計が `update_yield`（`yield_to`）の答えを決めているのは、段が `AutoProbing` のときと `Idle` のときだけで、手で頼んだ更新がゴーストの答えを待つ段 `AwaitingExec` の答えは書かれていない（`network-update-canon-order/design.md:702`）。`AwaitingExec` と `Running` を断るのは、別の口 `update_refuses_switch` の役目である（同 `:701`）。切り替えの入口は 2 つを順に呼ぶ。
- **影響**: `AwaitingExec` で `update_yield` が真を返す実装になると、削除が始まった後に更新が `Running` へ進む（同 `:293`）。受け付けの判定 `update::judge` はもう通り過ぎているので、足した断りは効かない。`\![updateother,…]` は使っていないバルーンも更新するので、ごみ箱へ移している途中のフォルダへ、更新がファイルを書きうる。要件 5.1・5.2 に反する。
- **直し方**:
  1. 手順 5 を「`update_refuses_switch` が真なら断る → `update_yield` が偽なら断る。2 つの口が無ければ `update_busy` が真なら断る」に替える。
  2. 「ほかの spec との順」の `network-update-canon-order` の行（先と後の両方）と、判断 4 も同じ順に直す。今の「`update_busy` を `update_yield` に替え」をそのまま渡すと、後に着地する側が同じ穴を作る。
  3. `desk_tests` に、更新の段が `AwaitingExec` と `Running` のとき断り、`update_yield` を呼ばないことを足す。
- **要件**: 5.1・5.2
- **根拠**: `design.md`「`claim`」の 5・「設計の判断」4・「ほかの spec との順」

## 軽い指摘

| # | 指摘 | 直し方 |
|---|---|---|
| 1 | **名前の終わりが点か空白のフォルダで、別のバルーンを消しうる。** `RealPath` の鍵は `root_key` で作ると決めている。`root_key` は `std::path::absolute` を通る（`ghost/catalog_roots.rs:581`）ので、Windows では終わりの点と空白が落ちる見込みである（未確認）。`areka-balloon.` という名前で一覧に載ったものは、実体が `areka-balloon` になり、順 1 の名前の比べを抜け、順 6 の `is_at` も通る。測ること 1〜3 の「一緒に控える」では、判定の穴は見えない | `RealPath` の鍵は、`real_dir` の答えをそのまま `fold_key` に掛けて作る。`is_at` は名前を 1 つずつ `fold_key` で比べ、`absolute` を通さない。食い違えば `Linked` で断られる。順 1 は、実体の末尾の名前も見る。`real_path_tests` に 1 件足す |
| 2 | **`areka.exe` の場所が分からないときの扱いが無い。** `exe_dir` は `Option` で、`session/roots/user_root.rs` の `exe_dir()` は `None` を返しうる。順 7 は比べる相手が無いと通るので、利用者ごとの置き場を使っている間に隣のバルーンを消せる（要件 2.6・2.7） | 順 2 に「`exe_dir` が `None` なら `Unresolved`」と書き、`judge_tests` に足す |
| 3 | **使えないとされたエイリアスが判定に入らない。** 置き場の中を指すエイリアスは、起動のときに `inside_root` で落とされ（`ghost/catalog_roots.rs:313` の `vet_aliases`・`session/roots/mod.rs:85`）、`BootContext` の並びに残らない。`overlaps_alias` は残ったものだけを見るので、作者がエイリアスに書いたフォルダでも、置き場の直下に在れば消せる。要件の用語の「エイリアス」は置き場の外を指すので、違反とまでは言えない | 今の形でよいなら、Open Questions と `compat-architecture.md` の行に「置き場の中を指すエイリアスは、ふつうの置き場のバルーンとして扱う」と書く。守るなら、落とした行のフォルダを `JudgeInputs` に渡す |
| 4 | **線が切れただけでは次の巡が起きない。** `WakingSender` は `send` のときだけ起こし、落ちたときは起こさない（`wintf/src/ecs/world/tick_waker.rs` の `send`）。スレッドが答えを送らずに終わると、画面が静かな間は `poll` が呼ばれず、断りが次の巡まで残る。調べの段も同じである | スレッドの閉包に、`Drop` で `TickWaker::new().wake()` を呼ぶ札を、送信端より後に落ちる順で持たせる。`desk_tests` の「送信端が落ちた場合」で起床も見る |
| 5 | **途中まで移った後に止めた場合の知らせが足りない。** `PreDeleteItem` が 2 つ目より後の項目で断ると、一部だけがごみ箱に在って `NotRecyclable` になる。「一部が欠けているかもしれません」を出すのは `Failed`・`Com` だけである（「画面の文」）。要件 4.5 は一部が移ったときの知らせを求める | 受け手が「1 つでも移した」を控え、真なら `NotRecyclable` でも同じ文を出す。`settle` の表と `recycle_tests` に 1 行足す |
| 6 | **要件 6.2 の「移せると事前に確かめる」手段が決まっていない。** `Ground` に条件を足すとだけ書かれ、何を見て確かめるかが無い。測定が外れたとき、もう一度 Windows で測り直すことになる | 測ること 1 で、事前に見る方法の候補（ドライブの種別、ごみ箱の設定、試しの小さいフォルダを 1 つ移すこと）も同じ回に測る |
| 7 | **テストの表に載っていない要件が在る。** 3.7（調べとダイアログの間に止めない）・4.7（次の一覧から外れる・`rescan`）・1.6（台本と MCP の口が無い）の行が無い | `desk_tests` に、調べの間に `poll` が待たずに戻ることと、成功の後の `balloons_for` に載らないことを足す。1.6 は「口を足さないので確かめない」と書く |
| 8 | **作る順の 6 が、7 で作る関数を指す。** 口 `balloon_being_deleted` の中身は `desk::being_deleted` で、窓口は 7 で作る | 6 では `BODY_SYSTEMS` に「いつも `None`」を結び、7 で差し替えると書く |

## 確かめたこと（問題が無かった所）

| 観点 | 結果 |
|---|---|
| 作者の作業フォルダ | エイリアスのゴーストの中は順 4、`--ghost` の一時の置き場は順 5、引数で渡した置き場の外のゴーストは順 6 で断る。順 6 は消してよい場所を挙げる形なので、挙げ漏れは「消さない」に倒れる |
| 使用中のバルーン | 席の表は隠れた席と呼ばれた席を含む（`areka-placement/src/seat.rs:74`）。切り替えの途中の行き先は席の決めに無いが、`claim` が全部の席の 4 つの印を見て断る |
| 印が残る・早く消える | 段と受信端が 1 つの値で、`PerformOperations` の途中に送信端が落ちる道は無い。尋ねている間を段にしないので、`AskDesk` が答えを捨てても残らない |
| 終了の門 | `begin`・`enter_write` は、終了が始まっていれば偽を返す（`session/exit_wait.rs`）。スレッドを起こせない場合も、札が閉包と一緒に落ちて門が下りる。門を下ろしてから答えを送る順も正しい |
| `DuringDelete` と前回のバルーン | 起動の直後（`boot_seam.rs` の `record_last_used_at_boot`）・定常（`ghost_switch_notice.rs:227`）・SHIORI の読み直しの 3 つは、どれも `LastUsed::record` で `writes_memory` を見る。バルーンの読み直しは、経路を `Memory` に替える前に戻る（`runtime/frame/switch.rs:858` の下）ので、経路の印も消えない |
| `DuringDelete` とシェルの履歴 | 履歴を書くのは、メニューと `\![change,balloon]` の完了だけである（`shell-companion-balloon/design.md`「ShellHistory の書きと読み」）。戻しは書かない。ほかに前回のバルーンを書くのは、利用者の切り替え・着替えに続く切り替え・インストールで、どれも戻しの後の別の操作である |
| 入口を通らない起動 | `boot_into` を印の外で呼ぶのは `fall_back_seat` だけである。最後の手段の `Kept` は使用中のバルーンなので、消す対象にならない |
| 読み直し | `overlap_or_context` は `start_shiori` より前に在り、台本と MCP の両方が通る。先頭に置けば `OnDestroy` は送られない |
| 名前と形 | 設計の判断が頼る関数・型・腕と、変える Rust のファイルのうち 26 個の今の行数を引いた。見た範囲の食い違いは `ghost/lib.rs` の 1 行（86 でなく 85）だけだった。束縛の生成物と、生成器に名前が在るかは見ていない。`SwitchVerdict` の全部の腕を並べる `match` は `install/overwrite.rs` だけである |
| 制限モード | `refused`・`refuse` の形と `limits_operation` は、`surface-restore-event/design.md:828-838` と合う |
| 渡す文 | 渡す先の spec はどれも在る。`property-catalog-lists` の表には削除の行がまだ無いので、設計どおり文を渡す必要が在る |

## 良い所

1. **確かめられないものを全部「消さない」に倒している。** 消してよい場所を挙げ、実体のパスだけで比べ、`Deletable` を `judge` しか作れない型にした。同じ判定をごみ箱へ渡す直前にもやり直す。
2. **記憶を書かない印を、書く時でなく決めた時の経路に付けた。** 削除が終わった後に定常へ入る場合も守れることを、コードの 3 つの書き手で確かめられた。

## 残る危険

ごみ箱の守りは `PreDeleteItem` に届く旗に頼っていて、効くかは測るまで分からない。設計は、測定が済むまで枠を登記せず（要件 6.1）、どのドライブでも頼れなければ止めて報告する（要件 6.3）。この順をタスクでも変えないこと。

## 次にすること

1. 重大な指摘 1 を `design.md` に入れる。軽い指摘 1・2・4・5 は、同じ回に直せる大きさである。
2. 軽い指摘 3 は、どちらにするかを設計の話し合いで決める。
3. `/kiro-spec-tasks balloon-delete` へ進む。
