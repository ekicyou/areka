# 測りの記録: reactor-cycle-first-open

## 直す前の測り（作業 1.1）

### 走りの条件

| 項目 | 値 |
| --- | --- |
| 日時 | 2026-12-22 08:12:42〜08:23:34（日本時間。下に写した行の時刻は UTC） |
| 測ったコミット | `edf30199cfd81d33d10c6ee67ef9beba0bba5baa`（この枝） |
| main との差 | main の `1626df9686390e46394255fae62115ca514092d6` を取り込み済み。`.kiro/` の外の差は 0 行 |
| ビルドの種類 | 開発用（dev、最適化なし）。32bit の仲介も同じ |
| 机 | 排他テストの机だけ。ひとり占めは取っていない |
| Windows App Runtime | 2.7.2.0（areka が求める版は 2.6.4.0 以上） |
| 走らせ方 | `AREKA_REACTOR_REAL_RUN=1` を付け、9 本を 1 本ずつ続けて回した。回し直しは 0 本 |
| 何もせずに緑になった走り | 0 本（9 本の出力に `skip:` の行は 0 件） |

版は次の行から読んだ。右クリックの試験はこの行を出力しない。同じ PC で続けて回したので、同じ版とみなす。

```text
2026-12-21T23:12:57.585962Z  INFO actor{actor=reactor}: areka_reactor::reactor_thread: [reactor_thread::record_check] Windows App Runtime found event="reactor_runtime_check" outcome="present" found=2.7.2.0 required=2.6.4.0 pretended=false
```

生の記録は `target/reactor-cycle-first-open/` の `before-pick-N.log`・`before-menu-N.log`・`before-cycle-N.log`（N は 1〜3）に置いた。コミットには入らない。

### 筋書き `pick` の 1 回目の `open_ms`（3.1）

| 走り | `open_ms` | 試験の結果 |
| --- | --- | --- |
| 1 | 399 ms | 緑 |
| 2 | 259 ms | 緑 |
| 3 | 211 ms | 緑 |
| 最大 | **399 ms** | |

```text
2026-12-21T23:12:59.227981Z DEBUG actor{actor=reactor}: areka_reactor::reactor_thread::menu: [menu::on_opened] menu opened event="reactor_part_opened" ticket=0 x=960 y=568 rect=Some([940, 564, 1289, 678]) windows=1 open_ms=399 foreground_taken=false
2026-12-21T23:14:16.291633Z DEBUG actor{actor=reactor}: areka_reactor::reactor_thread::menu: [menu::on_opened] menu opened event="reactor_part_opened" ticket=0 x=960 y=568 rect=Some([940, 564, 1289, 694]) windows=1 open_ms=259 foreground_taken=true
2026-12-21T23:15:28.078662Z DEBUG actor{actor=reactor}: areka_reactor::reactor_thread::menu: [menu::on_opened] menu opened event="reactor_part_opened" ticket=0 x=960 y=568 rect=Some([940, 564, 1289, 694]) windows=1 open_ms=211 foreground_taken=false
```

### 本物の右クリックのメニューが開くまでの時間（3.2）

`menu_shown` は、areka がメニューの部品へ開くよう頼んだ直後の記録である。`reactor_part_opened` は、メニューが開いた後の記録である。2 つの行の時刻の差を、頼んでから開くまでの時間とした。

| 走り | 時刻の差 | `open_ms`（参考） | 試験の結果 |
| --- | --- | --- | --- |
| 1 | 174.6 ms | 174 ms | 緑 |
| 2 | 217.6 ms | 216 ms | 緑 |
| 3 | 172.5 ms | 172 ms | 緑 |
| 最大 | **217.6 ms** | 216 ms | |

この値には、右クリックから `menu_shown` までの時間が入っていない。areka はこの間に項目名をゴーストへ問い合わせる（上限 1 秒）。長さはゴーストによって変わる。

```text
2026-12-21T23:16:55.731754Z  INFO areka::menu::trigger: [menu] shown event="menu_shown" scope=0 items=15 via="winui3"
2026-12-21T23:16:55.906340Z DEBUG actor{actor=reactor}: areka_reactor::reactor_thread::menu: [menu::on_opened] menu opened event="reactor_part_opened" ticket=0 x=2498 y=1157 rect=Some([2478, 1153, 2863, 2471]) windows=1 open_ms=174 foreground_taken=true
2026-12-21T23:18:19.001285Z  INFO areka::menu::trigger: [menu] shown event="menu_shown" scope=0 items=15 via="winui3"
2026-12-21T23:18:19.218883Z DEBUG actor{actor=reactor}: areka_reactor::reactor_thread::menu: [menu::on_opened] menu opened event="reactor_part_opened" ticket=0 x=2498 y=1157 rect=Some([2478, 1153, 2863, 2471]) windows=1 open_ms=216 foreground_taken=true
2026-12-21T23:19:46.314158Z  INFO areka::menu::trigger: [menu] shown event="menu_shown" scope=0 items=15 via="winui3"
2026-12-21T23:19:46.486687Z DEBUG actor{actor=reactor}: areka_reactor::reactor_thread::menu: [menu::on_opened] menu opened event="reactor_part_opened" ticket=0 x=2498 y=1157 rect=Some([2478, 1153, 2863, 2471]) windows=1 open_ms=172 foreground_taken=true
```

### 試験 `present_cycle…` の赤と緑（3.3）

3 回のうち 2 回が赤になった。赤の 2 回は、どちらも「開くが 20 件のはず」の判定（`reactor_real_run.rs` の 278 行）で落ちた。

| 走り | 結果 | 開いた記録 | 閉じた記録 | 開いた記録が欠けた回 | 1 回目の `open_ms` |
| --- | --- | --- | --- | --- | --- |
| 1 | 緑 | 20 件 | 試験が件数を出力しない | 無し | 196 ms |
| 2 | 赤 | 19 件 | 20 件 | 18 回目（`ticket=17`） | 856 ms |
| 3 | 赤 | 19 件 | 20 件 | 2 回目（`ticket=1`） | 302 ms |

**欠けたのは 1 回目ではなかった。** 要件は、1 回目が遅いために 1 回目の開いた記録が欠けると見込んでいた。今回の赤では、1 回目は 200 ms を越えても開いた記録を残し、後の回が欠けた。

欠けた回の時刻を、直前の回の結果の記録から数えた。次の回はこの記録の後に始まる。

| 走り | 欠けた回 | 直前の結果から閉じるまで | 欠けなかった回の、直前の結果から開くまで（1 回目を除く） |
| --- | --- | --- | --- |
| 2 | 18 回目 | 227.1 ms | 37.7〜109.7 ms の 17 回と、200.5 ms の 1 回（2 回目） |
| 3 | 2 回目 | 561.8 ms | 37.2〜85.4 ms の 18 回 |

- **合う説明**: 欠けた 2 回は、閉じるまでに 200 ms より長くかかり、その間に開いた記録が無い。`cycle` は開くよう頼んでから 200 ms 後に閉じを頼む。メニューが開く前に閉じの頼みが着いた、という要件と同じ競り合いが、1 回目でない回に起きたとすれば合う。
- **直しとの関係**: 設計の直しは、20 回のどの回でも、開いたことを確かめてから閉じる。1 回目だけの直しではないので、欠けた 2 回にも効く見込みである。
- **記録だけでは言えないこと**: 閉じの頼みを待たせれば欠けた回のメニューが後から開いたかどうかは、この記録からは証明できない。直前の結果から閉じるまでの 227.1 ms は、欠けなかった回の値（210.5〜334.0 ms、最初の 2 回を除く）と変わらず、これだけでは開くのが遅れた証拠にならない。直した後の作業 3.1 の走りで確かめる。メニューが開かない回があれば、開かなかった記録 `reactor_trial_not_opened` が残り、試験は赤になる。

走り 1（緑）の 1 回目と 20 回目。

```text
2026-12-21T23:20:53.722597Z DEBUG actor{actor=reactor}: areka_reactor::reactor_thread::menu: [menu::on_opened] menu opened event="reactor_part_opened" ticket=0 x=960 y=568 rect=Some([940, 564, 1289, 694]) windows=1 open_ms=196 foreground_taken=false
2026-12-21T23:20:58.607868Z DEBUG actor{actor=reactor}: areka_reactor::reactor_thread::menu: [menu::on_opened] menu opened event="reactor_part_opened" ticket=19 x=960 y=568 rect=Some([940, 564, 1289, 694]) windows=1 open_ms=58 foreground_taken=false
```

走り 2（赤）の 1 回目。

```text
2026-12-21T23:21:48.096858Z DEBUG actor{actor=reactor}: areka_reactor::reactor_thread::menu: [menu::on_opened] menu opened event="reactor_part_opened" ticket=0 x=960 y=568 rect=Some([940, 564, 1289, 694]) windows=1 open_ms=856 foreground_taken=true
```

18 回目（`ticket=17`）の前後。

```text
2026-12-21T23:21:51.922767Z DEBUG actor{actor=reactor}: areka_reactor::reactor_thread::menu: [menu::on_opened] menu opened event="reactor_part_opened" ticket=16 x=960 y=568 rect=Some([940, 564, 1289, 694]) windows=1 open_ms=50 foreground_taken=false
2026-12-21T23:21:52.092663Z DEBUG actor{actor=reactor}: areka_reactor::reactor_thread::menu: [menu::finish] menu closed event="reactor_part_closed" ticket=16 outcome=Dismissed foreground_restored="not_reactor_window"
2026-12-21T23:21:52.093144Z  INFO areka::reactor::trial: [reactor::trial] closed with nothing selected event="reactor_trial_outcome" outcome="dismissed"
2026-12-21T23:21:52.320287Z DEBUG actor{actor=reactor}: areka_reactor::reactor_thread::menu: [menu::finish] menu closed event="reactor_part_closed" ticket=17 outcome=Dismissed foreground_restored="not_reactor_window"
```

走り 3（赤）の 1 回目と 2 回目。2 回目（`ticket=1`）には開いた記録が無い。

```text
2026-12-21T23:22:58.636700Z DEBUG actor{actor=reactor}: areka_reactor::reactor_thread::menu: [menu::on_opened] menu opened event="reactor_part_opened" ticket=0 x=960 y=568 rect=Some([940, 564, 1289, 694]) windows=1 open_ms=302 foreground_taken=true
2026-12-21T23:22:58.737313Z DEBUG actor{actor=reactor}: areka_reactor::reactor_thread::menu: [menu::finish] menu closed event="reactor_part_closed" ticket=0 outcome=Dismissed foreground_restored="restored"
2026-12-21T23:22:58.751445Z  INFO areka::reactor::trial: [reactor::trial] closed with nothing selected event="reactor_trial_outcome" outcome="dismissed"
2026-12-21T23:22:59.313216Z DEBUG actor{actor=reactor}: areka_reactor::reactor_thread::menu: [menu::finish] menu closed event="reactor_part_closed" ticket=1 outcome=Dismissed foreground_restored="not_reactor_window"
```

### 線との比べ

| 値 | 最大 | 線 | 比べ | 次にすること |
| --- | --- | --- | --- | --- |
| `pick` の 1 回目の `open_ms` | 399 ms | 337 ms | 越えた（3 回のうち 1 回） | 作業 1.2 で測り直す |
| 右クリックで頼んでから開くまで | 217.6 ms | 1 秒 | 線の内 | 無し |

- **`pick`**: 線を越えたので、「1 回目の時間は `version-info-menu` より前からあった幅の内だ」という結論（3.6）は、この測りでは出せない。作業 1.2 で測り直した値で判断する。
- **右クリック**: 1 秒以内なので、利用者向けの直しは要らない（3.8）。
- **筋書き `block`**: この測りの `pick` の最大は 700 ms 以内だった。`block` の扱い（3.9）も、測り直した値で判断する。なお、走り 2 の `cycle` の 1 回目は 856 ms で、700 ms を越えている。3.9 の線と比べるのは `pick` の値なので、この値は判断に使わず、事実として残す。

### 開発者の決めが要るもの

この測りの時点では無し。

## 線を越えた `pick` の測り直し（作業 1.2）

測り直したのは `pick` だけである。右クリックは作業 1.1 で線の内だったので、測り直しも内訳の測りもしていない（3.7 は当てはまらない）。

### 走りの条件

| 項目 | 値 |
| --- | --- |
| 日時 | 2026-12-22 09:47:37〜10:01:37（日本時間。下に写した行の時刻は UTC） |
| 測った版 | 今の枝 `091bbc6e3000b7173af61085cdd303823a4f60d1`（`.kiro/` の外は作業 1.1 で測ったコミットと差が 0 行）、`version-info-menu` の着地の直前 `deea66d73`、直後 `f4274d0dd` |
| ビルドの種類 | 開発用（dev、最適化なし）。32bit の仲介も同じ。3 つの版とも走りの前にビルドを済ませ、走りの間の作り直しは 0 件 |
| 机 | 排他テストの机だけ。ひとり占めは取っていない |
| ほかのセッション | 机を取った後に、ほかの 7 つのセッションへ、新しいビルドと試験を待つようメッセージで頼んだ |
| 始めた時の CPU | 09:47 に、50% 未満が 30 秒続いたのを確かめて始めた（最後の値は 37%）。先に始まっていた 2 つの試験（`freeshell-install` の `cargo test` と、pasta の `cargo test --workspace`）は、まだ動いていた |
| Windows App Runtime | 2.7.2.0 |
| 走らせ方 | 作業 1.1 と同じ `present_pick`。12 本を 1 本ずつ続けて回した。回し直しは 0 本 |
| 何もせずに緑になった走り | 0 本（12 本の出力に `skip:` の行は 0 件） |

CPU の値は PC 全体の使用率で、2 秒ごとに取った。「開く前後」は、開いた記録の 4 秒前から 2 秒後までの平均である。「直前の `cargo`」は、走りを始める直前に動いていた `cargo` の数である。生の記録は `target/reactor-cycle-first-open/` の `remeasure-run-*.log`・`*.cpu.csv`・`remeasure-summary.txt` に置いた。コミットには入らない。

### 今の枝の測り直し（3.4）

| 走り | `open_ms` | CPU 開く前後 | CPU 走り全体の平均 | CPU 最大 | 直前の `cargo` | 試験の結果 |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | 398 ms | 77% | 77% | 91% | 4 | 緑 |
| 2 | 547 ms | 88% | 87% | 91% | 4 | 赤（下の「申し送り」） |
| 3 | 284 ms | 85% | 82% | 91% | 4 | 緑 |
| 最大 | **547 ms** | | | | | |

最大が 337 ms を越えたので、同じ持ち時間の中で 3 つの版を比べた。

```text
2026-12-22T00:48:04.949675Z DEBUG actor{actor=reactor}: areka_reactor::reactor_thread::menu: [menu::on_opened] menu opened event="reactor_part_opened" ticket=0 x=960 y=568 rect=Some([940, 564, 1289, 694]) windows=1 open_ms=398 foreground_taken=false
2026-12-22T00:49:53.660414Z DEBUG actor{actor=reactor}: areka_reactor::reactor_thread::menu: [menu::on_opened] menu opened event="reactor_part_opened" ticket=0 x=960 y=568 rect=Some([940, 564, 1289, 678]) windows=1 open_ms=547 foreground_taken=false
2026-12-22T00:50:50.069319Z DEBUG actor{actor=reactor}: areka_reactor::reactor_thread::menu: [menu::on_opened] menu opened event="reactor_part_opened" ticket=0 x=960 y=568 rect=Some([940, 564, 1289, 678]) windows=1 open_ms=284 foreground_taken=false
```

### 3 つの版の比べ（3.5）

今の枝、`deea66d73`、`f4274d0dd` の順に 1 本ずつ回し、これを 3 巡した。9 本とも緑だった。

| 巡 | 版 | `open_ms` | CPU 開く前後 | CPU 走り全体の平均 | CPU 最大 | 直前の `cargo` |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | 今の枝 | 378 ms | 75% | 39% | 82% | 4 |
| 1 | `deea66d73` | 172 ms | 53% | 41% | 87% | 0 |
| 1 | `f4274d0dd` | 196 ms | 22% | 15% | 33% | 0 |
| 2 | 今の枝 | 161 ms | 37% | 11% | 39% | 0 |
| 2 | `deea66d73` | 51 ms | 14% | 6% | 14% | 0 |
| 2 | `f4274d0dd` | 90 ms | 16% | 5% | 16% | 0 |
| 3 | 今の枝 | 39 ms | 17% | 4% | 17% | 0 |
| 3 | `deea66d73` | 39 ms | 16% | 4% | 16% | 0 |
| 3 | `f4274d0dd` | 41 ms | 19% | 3% | 19% | 0 |

| 版 | 最小 | 最大 |
| --- | --- | --- |
| 今の枝（この 3 本だけ） | 39 ms | 378 ms |
| `deea66d73` | 39 ms | 172 ms |
| `f4274d0dd` | 41 ms | 196 ms |

次の行は、上の表と同じ順に並べた。

```text
2026-12-22T00:51:59.379423Z DEBUG actor{actor=reactor}: areka_reactor::reactor_thread::menu: [menu::on_opened] menu opened event="reactor_part_opened" ticket=0 x=960 y=568 rect=Some([940, 564, 1289, 678]) windows=1 open_ms=378 foreground_taken=false
2026-12-22T00:53:11.807438Z DEBUG actor{actor=reactor}: areka_reactor::reactor_thread::menu: [menu::on_opened] menu opened event="reactor_part_opened" ticket=0 x=960 y=568 rect=Some([940, 564, 1289, 678]) windows=1 open_ms=172 foreground_taken=false
2026-12-22T00:54:20.145732Z DEBUG actor{actor=reactor}: areka_reactor::reactor_thread::menu: [menu::on_opened] menu opened event="reactor_part_opened" ticket=0 x=960 y=568 rect=Some([940, 564, 1289, 694]) windows=1 open_ms=196 foreground_taken=false
2026-12-22T00:55:24.131293Z DEBUG actor{actor=reactor}: areka_reactor::reactor_thread::menu: [menu::on_opened] menu opened event="reactor_part_opened" ticket=0 x=960 y=568 rect=Some([940, 564, 1289, 678]) windows=1 open_ms=161 foreground_taken=false
2026-12-22T00:56:26.345651Z DEBUG actor{actor=reactor}: areka_reactor::reactor_thread::menu: [menu::on_opened] menu opened event="reactor_part_opened" ticket=0 x=960 y=568 rect=Some([940, 564, 1289, 694]) windows=1 open_ms=51 foreground_taken=false
2026-12-22T00:57:29.224421Z DEBUG actor{actor=reactor}: areka_reactor::reactor_thread::menu: [menu::on_opened] menu opened event="reactor_part_opened" ticket=0 x=960 y=568 rect=Some([940, 564, 1289, 694]) windows=1 open_ms=90 foreground_taken=false
2026-12-22T00:58:31.716542Z DEBUG actor{actor=reactor}: areka_reactor::reactor_thread::menu: [menu::on_opened] menu opened event="reactor_part_opened" ticket=0 x=960 y=568 rect=Some([940, 564, 1289, 694]) windows=1 open_ms=39 foreground_taken=false
2026-12-22T00:59:34.498936Z DEBUG actor{actor=reactor}: areka_reactor::reactor_thread::menu: [menu::on_opened] menu opened event="reactor_part_opened" ticket=0 x=960 y=568 rect=Some([940, 564, 1289, 694]) windows=1 open_ms=39 foreground_taken=false
2026-12-22T01:00:37.328872Z DEBUG actor{actor=reactor}: areka_reactor::reactor_thread::menu: [menu::on_opened] menu opened event="reactor_part_opened" ticket=0 x=960 y=568 rect=Some([940, 564, 1289, 694]) windows=1 open_ms=41 foreground_taken=false
```

### 結論

**どの着地で遅くなったかは、特定できない。**

- **CPU が空いていた 3 巡目は、3 つの版がそろった**: 39 ms・39 ms・41 ms で、差は 2 ms だった。`version-info-menu` の着地でも、その後の着地でも、遅くなったことを示す差は出ていない。
- **版の差は、同じ版の中の揺れより小さい**: `f4274d0dd` は 3 巡とも `deea66d73` より遅かったが、差は 24 ms・39 ms・2 ms だった。`deea66d73` だけでも 39〜172 ms の幅がある。
- **今の枝が 1・2 巡目に遅いのは、版のせいとは言えない**: どちらの巡でも、開く前後の CPU は今の枝が最も高かった（1 巡目は 75% に対し 53% と 22%、2 巡目は 37% に対し 14% と 16%）。
- **低い CPU でも遅い走りがある**: 1 巡目の `f4274d0dd` は、開く前後の CPU が 22% と低いのに 196 ms かかった。
- **遅い値は、CPU が混んでいた時に重なっている**: 337 ms を越えた 3 本（398・547・378 ms）は、どれも開く前後の CPU が 75% 以上だった。開く前後の CPU が 20% 未満だった 5 本は、39〜90 ms だった。

この測りから言えないことは次のとおり。

- **混んだ CPU が原因だとは証明していない**: 12 本の値が重なっているというだけである。CPU の使用率は走りが進むとおおむね下がったので、続けて回したことの影響とも分けられない。CPU が 85% でも 284 ms の走りがあり、使用率だけで値が決まるわけでもない。
- **古い 2 つの版が混んだ CPU でどうなるかは、わからない**: 今の枝は CPU が 75% 以上で 4 本測ったが、古い 2 つの版は 0 本である。

起動した時に CPU が混んでいる PC では、1 回目のメニューが開くまでに、今も 337 ms より長くかかることがありうる。

### 線との比べ

| 値 | 最大 | 線 | 比べ | 結論 |
| --- | --- | --- | --- | --- |
| `pick` の 1 回目の `open_ms`（今の枝の 6 本） | 547 ms | 337 ms | 越えた（6 本のうち 3 本） | 「前からあった幅の内だ」という結論（3.6）は出せない。遅くなった着地は特定できない（3.5） |
| 同じ値 | 547 ms | 700 ms | 線の内 | `block` の扱いを決めてもらう必要は無い（3.9） |
| 右クリックで頼んでから開くまで（作業 1.1） | 217.6 ms | 1 秒 | 線の内 | 利用者向けの直しは要らない（3.8） |

`pick` の値ではないが、作業 1.1 の走り 2 では `cycle` の 1 回目が 856 ms だった。筋書き `block` が頼んでから閉じるまでの 700 ms より長い。3.9 の線と比べるのは `pick` の値なので、判断には使わず、事実として残す。

どの結果でも、`cycle` の直しは変わらない（3.10）。

### 開発者の決めが要るもの

無し。

### 申し送り（作業 3.2 で見るもの）

測り直しの 2 本目は、`present_pick…` が「閉じた後の前面の窓が開く前の窓に戻っていない」という判定（`reactor_real_run.rs` の 375 行）で赤になった。

- **判定が見た値**: 子の areka を起こす前の前面の窓は `0x53118e`、メニューが閉じた後は `0x30576` だった。作業 1.1 の `pick` の 3 本と、この測りのほかの 11 本は、どれも前と後の両方が `0x30576` だった。この 1 本だけ、始める前の前面が別の窓だったことになる。
- **そのほかの記録**: メニューは開き、項目も選ばれた。`open_ms` も取れているので、値は表に入れた。開く時に前面を取る頼みは断られ（`SetForegroundWindow on the host was refused`）、閉じた後の記録は `foreground_restored="not_reactor_window"` だった。
- **わからないこと**: `0x53118e` がどの窓か、いつ前面が移ったかは、記録に無い。原因は調べていない。
- **`cycle` との関係**: この走りは筋書き `pick` で、落ちたのは前面の判定である。開いた記録の欠けとは別の件である。
- **次にすること**: 作業 3.2 で `reactor_real_run` を全部走らせる時に、同じ赤が出るかを見る。

```text
assertion `left == right` failed: 閉じた後の前面の窓が開く前の窓に戻っていない: 2026-12-22T00:49:54.626171Z DEBUG actor{actor=reactor}: areka_reactor::reactor_thread::menu: [menu::finish] menu closed event="reactor_part_closed" ticket=0 outcome=Selected(ItemId(1)) foreground_restored="held_for_action"
  left: 5443982
 right: 198006
2026-12-22T00:49:54.629216Z DEBUG actor{actor=reactor}: areka_reactor::reactor_thread::menu: [menu::release_foreground] held foreground released foreground_restored="not_reactor_window"
```

## 直した後（作業 3.1）

### 走りの条件

| 項目 | 値 |
| --- | --- |
| 日時 | 2026-12-22 12:13:37〜12:18 ごろ（日本時間。下に写した行の時刻は UTC） |
| 測ったコミット | `fd1d9beea`（この枝） |
| ビルドの種類 | 開発用（dev、最適化なし） |
| 机 | 排他テストの机だけ。ひとり占めは取っていない。ほかのセッションに停止は頼んでいない |
| Windows App Runtime | 2.7.2.0（5 回とも、出力の `reactor_runtime_check` の行で読んだ。areka が求める版は 2.6.4.0 以上） |
| 走らせ方 | `AREKA_REACTOR_REAL_RUN=1` を付け、`present_cycle` を 5 回続けて回した。回し直しは 0 回 |
| 何もせずに緑になった走り | 0 回（`skip:` の行は 0 件） |

生の記録は `target/reactor-cycle-first-open/` の `after-cycle-N.log`（N は 1〜5）と `after-cycle-summary.txt` に置いた。コミットには入らない。

### 結果

5 回とも緑だった。赤は 0 回である。

| 走り | 結果 | 1 回目の `open_ms` | 20 回目の `open_ms` | 開いた記録 | 閉じた記録 | `reactor_trial_not_opened` |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | 緑 | 905 ms | 70 ms | 20 件 | 20 件 | 0 件 |
| 2 | 緑 | 197 ms | 55 ms | 20 件 | 20 件 | 0 件 |
| 3 | 緑 | 208 ms | 87 ms | 20 件 | 20 件 | 0 件 |
| 4 | 緑 | 208 ms | 41 ms | 20 件 | 20 件 | 0 件 |
| 5 | 緑 | 165 ms | 71 ms | 20 件 | 20 件 | 0 件 |

件数は試験の判定が確かめた値である。緑の出力に出るのは 1 回目と 20 回目の開いた記録だけである。

- **開いた回**: 5 回 × 20 回の 100 回のうち 100 回が開いた。開かなかった回は 0 件である。作業 1.1 で残した問い（閉じを待たせれば欠けた回のメニューが開くか）には、200 ms を越えて開いた 3 回、つまり走り 1 の 1 回目（905 ms）、走り 3 の 1 回目（208 ms）、走り 4 の 1 回目（208 ms）が「開いた」例になる。残りの 90 回の `open_ms` は出力に出ないので、200 ms を越えた回がほかに何回あったかは分からない。
- **走り 1・3・4 の 1 回目**: 905 ms、208 ms、208 ms かかった。どれも直す前に閉じを頼んでいた 200 ms を越えているが、緑だった。
- **走り 5**: 出た矩形が `[940, 564, 1289, 678]` で、走り 1〜4 の `[940, 564, 1289, 694]` より下の端が 16 px 上だった。1 回目は `foreground_taken=false` で、走り 1〜4 の 1 回目は `true` だった。原因は調べていない。

走り 1〜5 の順に、1 回目と 20 回目の開いた記録（色の指定だけを除いた）。

```text
2026-12-22T03:13:59.703936Z DEBUG actor{actor=reactor}: areka_reactor::reactor_thread::menu: [menu::on_opened] menu opened event="reactor_part_opened" ticket=0 x=960 y=568 rect=Some([940, 564, 1289, 694]) windows=1 open_ms=905 foreground_taken=true
2026-12-22T03:14:06.935435Z DEBUG actor{actor=reactor}: areka_reactor::reactor_thread::menu: [menu::on_opened] menu opened event="reactor_part_opened" ticket=19 x=960 y=568 rect=Some([940, 564, 1289, 694]) windows=1 open_ms=70 foreground_taken=false
2026-12-22T03:14:38.864609Z DEBUG actor{actor=reactor}: areka_reactor::reactor_thread::menu: [menu::on_opened] menu opened event="reactor_part_opened" ticket=0 x=960 y=568 rect=Some([940, 564, 1289, 694]) windows=1 open_ms=197 foreground_taken=true
2026-12-22T03:14:44.910140Z DEBUG actor{actor=reactor}: areka_reactor::reactor_thread::menu: [menu::on_opened] menu opened event="reactor_part_opened" ticket=19 x=960 y=568 rect=Some([940, 564, 1289, 694]) windows=1 open_ms=55 foreground_taken=false
2026-12-22T03:15:35.766258Z DEBUG actor{actor=reactor}: areka_reactor::reactor_thread::menu: [menu::on_opened] menu opened event="reactor_part_opened" ticket=0 x=960 y=568 rect=Some([940, 564, 1289, 694]) windows=1 open_ms=208 foreground_taken=true
2026-12-22T03:15:41.757761Z DEBUG actor{actor=reactor}: areka_reactor::reactor_thread::menu: [menu::on_opened] menu opened event="reactor_part_opened" ticket=19 x=960 y=568 rect=Some([940, 564, 1289, 694]) windows=1 open_ms=87 foreground_taken=false
2026-12-22T03:16:38.568856Z DEBUG actor{actor=reactor}: areka_reactor::reactor_thread::menu: [menu::on_opened] menu opened event="reactor_part_opened" ticket=0 x=960 y=568 rect=Some([940, 564, 1289, 694]) windows=1 open_ms=208 foreground_taken=true
2026-12-22T03:16:45.240736Z DEBUG actor{actor=reactor}: areka_reactor::reactor_thread::menu: [menu::on_opened] menu opened event="reactor_part_opened" ticket=19 x=960 y=568 rect=Some([940, 564, 1289, 694]) windows=1 open_ms=41 foreground_taken=false
2026-12-22T03:17:49.198764Z DEBUG actor{actor=reactor}: areka_reactor::reactor_thread::menu: [menu::on_opened] menu opened event="reactor_part_opened" ticket=0 x=960 y=568 rect=Some([940, 564, 1289, 678]) windows=1 open_ms=165 foreground_taken=false
2026-12-22T03:17:57.582601Z DEBUG actor{actor=reactor}: areka_reactor::reactor_thread::menu: [menu::on_opened] menu opened event="reactor_part_opened" ticket=19 x=960 y=568 rect=Some([940, 564, 1289, 678]) windows=1 open_ms=71 foreground_taken=false
```

## 直した後の全部の走り（作業 3.2）

### 走りの条件

| 項目 | 値 |
| --- | --- |
| 日時 | 2026-12-22（日本時間）。`reactor_real_run` は 12:21:05〜12:47:31、`reactor_menu_real_run` は 12:47:31〜12:53:00。下に写した行の時刻は UTC |
| 測ったコミット | `fd1d9beea`（この枝）。走りの途中で記録だけのコミット `38937f23f` が入ったが、`crates` の差分は 0 行 |
| ビルドの種類 | 開発用（dev、最適化なし） |
| 机 | 排他テストの机だけ。ひとり占めは取っていない |
| Windows App Runtime | 2.7.2.0（`reactor_runtime_check` の行の `found`） |
| 走らせ方 | `AREKA_REACTOR_REAL_RUN=1` を付け、`--test-threads=1 --nocapture` で 1 本ずつ、全部を 1 回ずつ回した |
| 何もせずに緑になった走り | 0 回（`skip:` の行は、走らせ直しも含めて 0 件） |

生の記録は `target/reactor-cycle-first-open/` に置いた。全部の走りは `after-all-*.log`、走らせ直しは `after-all-rerun-*.log`、前面の窓の記録つきの 3 回は `after-pick-trace-*` である。コミットには入らない。

### 結果のまとめ

| 試験の実行ファイル | 緑 | 赤 | 走らせない印つき | 終了コード |
| --- | --- | --- | --- | --- |
| `reactor_real_run` | 61 本 | 2 本 | 2 本 | 101 |
| `reactor_menu_real_run` | 4 本 | 2 本 | 0 本 | 101 |

赤は 4 本だった。走らせ直すと 3 本が緑になり、1 本（`win32_fallback…`）は赤のまま残った。`present_cycle` は緑で、赤は 0 本である。

### `reactor_real_run` の全結果

実機の試験は 26 本で、緑 22 本、赤 2 本、走らせない印つき 2 本だった。印つきの 2 本は開発者の同意が要るので、要件 4.6 の「すべて」に数えない。画面を使わない補助の単体テスト 39 本は全部緑だった。

| 試験 | 結果 |
| --- | --- |
| `absent_cycle_answers_unavailable_once_without_any_window` | 緑 |
| `present_block_opens_and_closes_while_the_main_thread_is_blocked` | 緑 |
| `present_cycle_opens_twenty_times_near_the_point_and_stops_cleanly` | 緑 |
| `present_info_closes_with_areka_while_the_window_is_open` | 緑 |
| `present_info_opens_raises_and_closes_only_the_window_on_close_request` | 緑 |
| `present_pick_click_inside_the_shown_rect_selects_the_item_and_returns_foreground` | 緑 |
| `present_readme_close_request_closes_only_the_readme_window` | 緑 |
| `present_readme_opens_a_one_megabyte_readme_while_the_character_keeps_drawing` | 緑 |
| `present_settings_closes_with_areka_while_the_window_is_open` | 緑 |
| `present_settings_opens_raises_and_closes_only_the_window_on_close_request` | 緑 |
| `probe::heading::probe_empty_heading_does_not_open_when_hovered` | 緑 |
| `probe::probe_access_keys_are_recorded` | 緑 |
| `probe::probe_alt_tab_windows_key_and_another_window_close_the_menu` | 緑 |
| `probe::probe_escape_returns_foreground_and_keeps_the_stacking` | 緑 |
| `probe::probe_keys_stacking_and_submenu_choice` | 緑 |
| `probe::probe_menu_on_a_monitor_with_another_dpi` | 緑 |
| `probe::probe_outside_click_on_the_character` | 緑 |
| `probe::probe_work_area_corner_keeps_the_menu_and_submenu_inside` | 緑 |
| `probe::theme::probe_theme_follows_the_dark_setting_and_a_switch_while_running` | 緑 |
| `tray::actions::a_close_request_to_the_host_window_ends_every_ghost` | 緑 |
| `tray::actions::a_close_request_to_the_icon_receiver_window_ends_every_ghost` | 緑 |
| `tray::actions::a_delayed_caption_still_opens_the_menu_from_the_icon_and_an_outside_click_closes_it` | 赤 → 走らせ直して緑 |
| `tray::actions::right_click_and_keys_open_the_menu_left_click_raises_only_that_ghost_and_taskkill_ends_all` | 赤 → 走らせ直して緑 |
| `tray::icons_follow_two_ghosts_across_a_switch_and_are_gone_after_exit` | 緑 |
| `tray::restart::icons_come_back_after_an_explorer_restart` | 走らせていない（開発者の承諾が要る印つき） |
| `tray::restart::icons_follow_a_scale_change_and_its_restore` | 走らせていない（開発者の承諾が要る印つき） |

### `reactor_menu_real_run` の全結果

実機の試験は 3 本で、緑 1 本、赤 2 本だった。補助の単体テスト 3 本は全部緑だった。

| 試験 | 結果 |
| --- | --- |
| `winui3_menu_opens_on_right_click_and_a_clicked_item_acts_once` | 赤 → 前面の窓の記録をつけて 3 回走らせ、3 回とも緑 |
| `winui3_menu_closes_on_a_character_click_escape_and_alt_tab_without_choosing` | 緑 |
| `win32_fallback_puts_the_guide_first_and_a_chosen_item_acts_once` | 赤 → 走らせ直しても赤 |

### 約 1MB の説明書（5.1〜5.3）

- **5.1**: 約 1MB の説明書の試験は緑だった。読み込んだ大きさは 1,051,488 バイトで、1 MiB（1,048,576 バイト）以上である。
- **5.2**: 元の検体 `vendors/sample_ghost/emo2.nar` は変わっていない。走りの後の `git status` に出ず、中身のハッシュ（`96749ffe89b3659479298d632a9a0254e1533198`）は main のものと同じである。
- **5.3**: `readme.md` を消すのは、`spawn_readme` に約 1MB の説明書を頼んだときだけである。頼む試験は 1 本だけで、頼まない `present_readme_close_request…` は緑だった。

```text
2026-12-22T03:26:51.007045Z DEBUG areka::menu::readme_load: event="readme_window_loaded" tabs=2 bytes=1051488 elapsed_ms=152
```

### 本物の右クリックのメニュー（4.1）

`winui3_menu_opens…` は、全部の走りの 1 回が赤、後の 3 回が緑だった。緑の 3 回は、どれもメニューとサブメニュー 2 つが開き、押した「シェル位置初期化」が 1 回だけ動いて、終了コード 0 で終わった。`winui3_menu_closes…` は 1 回走らせて緑で、キャラクターのクリック・Esc・Alt+Tab のどれでも、何も選ばずに閉じた。

緑の 3 回の、開いた記録と選んだ記録。

```text
2026-12-22T04:02:23.678924Z DEBUG actor{actor=reactor}: areka_reactor::reactor_thread::menu: [menu::on_opened] menu opened event="reactor_part_opened" ticket=0 x=2498 y=1157 rect=Some([2478, 1153, 2863, 2471]) windows=1 open_ms=484 foreground_taken=true
2026-12-22T04:03:10.043632Z  INFO areka::menu::trigger: [menu] selected event="menu_selected" scope=0 frame=ResetPosition id=4
2026-12-22T04:03:51.526935Z DEBUG actor{actor=reactor}: areka_reactor::reactor_thread::menu: [menu::on_opened] menu opened event="reactor_part_opened" ticket=0 x=2498 y=1157 rect=Some([2478, 1153, 2863, 2471]) windows=1 open_ms=236 foreground_taken=true
2026-12-22T04:04:35.338118Z  INFO areka::menu::trigger: [menu] selected event="menu_selected" scope=0 frame=ResetPosition id=4
2026-12-22T04:05:28.700288Z DEBUG actor{actor=reactor}: areka_reactor::reactor_thread::menu: [menu::on_opened] menu opened event="reactor_part_opened" ticket=0 x=2498 y=1157 rect=Some([2478, 1153, 2863, 2471]) windows=1 open_ms=496 foreground_taken=true
2026-12-22T04:06:14.190228Z  INFO areka::menu::trigger: [menu] selected event="menu_selected" scope=0 frame=ResetPosition id=4
```

`winui3_menu_closes…` の閉じた記録（キャラクターのクリック・Esc・Alt+Tab の順）。

```text
2026-12-22T03:49:05.326636Z DEBUG areka::menu::trigger: [menu] dismissed event="menu_dismissed" scope=0
2026-12-22T03:49:08.523915Z DEBUG areka::menu::trigger: [menu] dismissed event="menu_dismissed" scope=0
2026-12-22T03:49:10.403367Z DEBUG areka::menu::trigger: [menu] dismissed event="menu_dismissed" scope=0
```

`reactor_part_closed` の行は、緑の出力には出ない。赤の 1 回の行は下の申し送りに写した。

### 申し送り

#### 1. `winui3_menu_opens…` が 1 回赤になった（原因は特定できていない）

1 回赤になり、その後は続けて 3 回緑だった。原因は特定できていない。

- **起きたこと**: メニューは開いたが、8.5 秒後、サブメニューを確かめる前に何も選ばれずに閉じた。Alt キーを 1 回押した後の画面の写しには、もうメニューが無い。試験は「乗せてもサブメニューが 1 つも開かない」（`reactor_menu_real_run.rs` の 413 行）で止まった。
- **回数**: 直す前は 3 回のうち 0 回、直した後は 4 回のうち 1 回が赤だった。回数が少なく、赤になる割合が変わったかどうかは言えない。

この変更のせいではないと扱う根拠は次のとおり。どれも根拠であって、証明ではない。

- 開いた知らせを送るのは、開いたときの 1 回だけである。閉じたのはその 8.5 秒後だった。
- 知らせは、主スレッドを起こし、受け口に「開いた」の印を立てるだけである。
- 右クリックの道（`crates/areka/src/menu/reactor_show.rs`）は `opened()` を読まない。`git grep` で見ると、試験のほかに読むのは `crates/areka/src/reactor/trial.rs` だけである。
- メニューの開閉のファイル（`reactor_thread/menu.rs`）の変更は、知らせを送る 1 行だけである。
- 赤の回は、閉じた時の前面が reactor のメニューの側の窓ではなかった（`foreground_restored="not_reactor_window"`）。前面の窓を約 50 ms ごとに記録した緑の 3 回では、開いてから項目を選ぶまで、前面は reactor の土台の窓（`areka-reactor-host`）のままだった。

赤の回には前面の窓の記録が無い。どの窓が前面だったかも、前面が移ったのが閉じる前か後かも分からない。

```text
2026-12-22T03:49:47.036531Z DEBUG actor{actor=reactor}: areka_reactor::reactor_thread::menu: [menu::on_opened] menu opened event="reactor_part_opened" ticket=0 x=2498 y=1157 rect=Some([2478, 1153, 2863, 2471]) windows=1 open_ms=247 foreground_taken=true
2026-12-22T03:49:55.571667Z DEBUG actor{actor=reactor}: areka_reactor::reactor_thread::menu: [menu::finish] menu closed event="reactor_part_closed" ticket=0 outcome=Dismissed foreground_restored="not_reactor_window"
```

#### 2. `win32_fallback…` は赤のまま残る（試験が古い）

2 回とも同じ所（`reactor_menu_real_run.rs` の 259 行）で赤になった。「シェル位置初期化」を選ぶはずが、「交代モード」を選んでいる。

- **原因**: この試験は、案内の後でサブメニューを持たない最初の項目を選ぶ。試験を書いた `8db2be083`（2026-12-12）の後に、`a913d0b03`（2026-12-13）が「シェル位置初期化」より上へ「交代モード」を足したので、最初の項目が替わった。
- **この変更と関係が無い根拠**: Windows App Runtime が無いときの Win32 のメニューの試験で、開いた知らせを送る道を通らない。項目の並びも、この変更では触っていない。
- **要る直し**: 最初の項目ではなく、「シェル位置初期化」を名前で探して選ぶように試験を直す。この作業では直していない。

```text
押したのが「シェル位置初期化」でない: 2026-12-22T03:48:25.739351Z  INFO areka::menu::trigger: [menu] selected event="menu_selected" scope=0 frame=GhostSwap id=1
```

#### 3. 通知領域の 2 本は、走らせ直すと緑になった

- **対象**: `a_delayed_caption…`（`tray_actions.rs` の 613 行）と `right_click_and_keys…`（同 524 行）。
- **起きたこと**: 試験はアイコンを押したが、押された記録が areka に無かった（`clicked=None`）。`right_click_and_keys…` では、同じ走りの中で、もう 1 体のゴーストのアイコンを押した記録は残っている。
- **この変更と関係が無い根拠**: 押された記録が無いので、メニューを開くところまで進んでいない。
- **わからないこと**: 記録が無かった原因は調べていない。

```text
delay_caption id=shellrootbutton.caption delay_ms=600 shown_after_ms=None unanswered=false failed=false caption_empty=false answer=not_met
raise_emo2_raise clicked=None before_in_front=0 raised=0 ghost_windows=14 answer=not_met
```

#### 4. 作業 1.2 で見た `present_pick` の赤は出なかった

作業 1.2 の申し送りにある赤（`reactor_real_run.rs` の 375 行だった、閉じた後の前面の窓の判定）は、今回の 1 回では出なかった。前面の窓は、前も後も `0x30576` だった。作業 1.2 で赤になった原因は、今も分かっていない。
