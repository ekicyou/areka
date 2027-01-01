# クレートごとの最大のスレッドの数とメモリ（直しの後）

測った日: 2027-01-01。コミット: `fcd4c125a`。debug ビルド。窓は出していない。4 回を 1 つずつ走らせた。各 1 回の値である。

前の値は `peak-before.md`（コミット `e6816dd7d`）に在る。

## 前と後の値

| 走り | 最大のスレッドの数（前 → 後） | 最大のプライベートメモリ（前 → 後） | 走りの時間（前 → 後） |
|---|---|---|---|
| `areka`（3 組を外す） | 474 → **165**（-65%） | 2,873.6 → **991.2 MB**（-66%） | 337.3 → 376.9 秒 |
| `areka-session` の組 1（`ghost_`） | 402 → **176**（-56%） | 3,563.2 → **1,435.3 MB**（-60%） | 332.6 → 314.6 秒 |
| `areka-session` の組 2（`ghost_` 以外） | 694 → **158**（-77%） | 4,596.2 → **1,320.2 MB**（-71%） | 183.9 → 252.7 秒 |
| `areka-session` の通し（参考） | 1,016 → **200**（-80%） | 7,512.0 → **1,450.5 MB**（-81%） | 745.3 → 769.4 秒 |

どの走りも、2 つの値が前より小さい。

通しの走りでは、メモリの最大は 769.4 秒のうちの 150.8 秒の所で出た。前は走りの終わり近く（729.7 秒）で出ていた。走りが進むほど積み上がる形は、この走りには出ていない。

走りの時間は、ほかの作業場のビルドの量で変わる。この値から、直しが時間を変えたかどうかは言えない。

## 最大を出した所

| 走り | 実行ファイル | スレッドの最大の時点 | メモリの最大の時点 | OS が持つメモリの最大 |
|---|---|---|---|---|
| `areka` | `areka-877481b18d574691.exe` | 184.9 秒 | 126.5 秒 | 1,055.5 MB |
| 組 1 | `areka_session-44978f2c7c1621aa.exe` | 33.7 秒 | 98.9 秒 | 1,484.8 MB |
| 組 2 | `areka_session-44978f2c7c1621aa.exe` | 177.2 秒 | 174.1 秒 | 1,369.0 MB |
| 通し | `areka_session-44978f2c7c1621aa.exe` | 626.4 秒 | 150.8 秒 | 1,466.6 MB |

OS が持つ最大（`PeakPagedMemorySize64`）と 0.5 秒ごとの値との差は、`areka` で 64.3 MB（6.5%）、ほかは 3.8% 以下である。前の値の差（1.1% 以下）より大きい。OS の値で比べても、4 回とも前より小さい。

## テストの結果

| 走り | 成功 | 失敗 | 無視 | 外した数 | 終了コード |
|---|---|---|---|---|---|
| `areka` | 2,581 | 0 | 21 | 25 | 0 |
| 組 1 | 580 | 0 | 2 | 842 | 0 |
| 組 2 | 839 | 0 | 3 | 582 | 0 |
| 通し | 1,418 | **1** | 5 | 0 | 101 |

組 1 と組 2 の合計は 1,424 本で、通しと同じである。

### 通しで失敗した 1 本

`ghost_session::shell_balloon_switch_composite_tests::a_composite_shell_is_switched_to_and_reloaded_with_the_tables_of_its_lenders`

```
panicked at crates\areka-session\src\shell_balloon_switch_composite_tests.rs:175:5:
assertion `left == right` failed
  left: []
 right: [["first", "A", "<作業場>\\target\\nar-samples\\work\\20388-71\\ghost\\A\\shell\\first"]]
```

（`<作業場>` は、作業場の根の絶対パスを置き換えた。）

- 175 行は、シェルを替えた直後に、SHIORI への `OnShellChanged` の呼び出しが在ることを確かめる所である。失敗の時は、呼び出しがまだ 1 つも記録されていなかった。
- 同じテストは、組 1 の走りでは成功した。このテストだけの回し直し（`cargo test -p areka-session --lib a_composite_shell_is_switched_to_and_reloaded -- --test-threads=4`。名前が近い 1 本と合わせて 2 本）でも成功した。
- 計測の後に、原因をコードから読んだ。テストが `OnShellChanged` の届くのを待たずに数えている（`tasks.md` の Implementation Notes の 7.1）。再現はしていない。コードは直していない。

## 走りの間のほかのビルド

ほかの作業場のビルドとテストが続いていた。4 回の待ち時間は、合わせて約 15 分（181・241・241・241 秒）。どの走りも静かな時が来なかったので、そのまま走らせた。

| 走り | 始めた時刻 | 始めの空きメモリ／空きコミット | 始めに動いていた `cargo`・`rustc` | 走りの間に見えた数 |
|---|---|---|---|---|
| `areka` | 19:16:55 | 11,404／3,643 MB | 14 | 167 |
| 組 1 | 19:27:44 | 15,163／10,024 MB | 9 | 65 |
| 組 2 | 19:37:18 | 13,077／8,908 MB | 4 | 101 |
| 通し | 19:46:06 | 10,223／3,593 MB | 18 | 334 |

スクリプトが採るのは、この作業場の実行ファイルだけである。

## 条件

機械・並走の数（`--test-threads=4`）・分け方・採る間隔（0.5 秒。最も空いた所は 0.56 秒）は、前と同じである。スクリプト `target/spine-gpu-device-release/peak.ps1` は、`peak-before.md` に載せた文と同じであることを比べて確かめた。待ち時間の上限だけを引数で変えた（1 本目は 3 分、ほかは 4 分）。

前との違いは次の 3 つである。

- `target\x86_64-pc-windows-msvc\debug\areka-shiori-host.exe` が在る。前はこれが無くて `areka` の 1 本が失敗した。今回、その失敗は無い。
- この spec がテストを足したので、`areka-session` は 1,422 本から 1,424 本になった。`areka` の本数は同じである。
- コミットが違う。

## コマンド

作業場の根で 1 つずつ走らせた。

```
pwsh -NoProfile -Command "& ./target/spine-gpu-device-release/peak.ps1 -Crate areka -Label after -MaxWaitMin 3"
pwsh -NoProfile -Command "& ./target/spine-gpu-device-release/peak.ps1 -Crate areka-session -Label after-ghost -TestArgs 'ghost_' -MaxWaitMin 4"
pwsh -NoProfile -Command "& ./target/spine-gpu-device-release/peak.ps1 -Crate areka-session -Label after-rest -TestArgs '--skip','ghost_' -MaxWaitMin 4"
pwsh -NoProfile -Command "& ./target/spine-gpu-device-release/peak.ps1 -Crate areka-session -Label after -MaxWaitMin 4"
```

テストの出力の全部は、`target/spine-gpu-device-release/` の `peak-after*` に在る（`.out.log`・`.err.log`・`.summary.txt`・`.csv`）。回し直しの出力は同じ場所の `rerun-composite.log` に在る。
