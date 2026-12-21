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
- **記録だけでは言えないこと**: 閉じの頼みを待たせれば欠けた回のメニューが後から開いたかどうかは、この記録からは証明できない。直前の結果から閉じるまでの 227.1 ms は、欠けなかった回の値（210.5〜334.0 ms、最初の 2 回を除く）と変わらず、これだけでは開くのが遅れた証拠にならない。直した後の 3.1 の走りで確かめる。メニューが開かない回があれば、開かなかった記録 `reactor_trial_not_opened` が残り、試験は赤になる。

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
| `pick` の 1 回目の `open_ms` | 399 ms | 337 ms | 越えた（3 回のうち 1 回） | 1.2 で測り直す |
| 右クリックで頼んでから開くまで | 217.6 ms | 1 秒 | 線の内 | 無し |

- **`pick`**: 線を越えたので、「1 回目の時間は `version-info-menu` より前からあった幅の内だ」という結論（3.6）は、この測りでは出せない。ひとり占めの机で測り直した値で判断する。
- **右クリック**: 1 秒以内なので、利用者向けの直しは要らない（3.8）。
- **筋書き `block`**: この測りの `pick` の最大は 700 ms 以内だった。`block` の扱い（3.9）も、測り直した値で判断する。なお、走り 2 の `cycle` の 1 回目は 856 ms で、700 ms を越えている。3.9 の線と比べるのは `pick` の値なので、この値は判断に使わず、事実として残す。

### 開発者の決めが要るもの

この測りの時点では無し。
