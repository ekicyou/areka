# 実機の確かめ（R1〜R4・M5）

`overflow-probe` で emo2 のキャラクターを 1 体出し、余白と後から当てる値を替えて確かめる。結果の欄は、走らせた後に環境・倍率・日付つきで埋める。環境が無い項目は「確かめていない」と書き、合格に数えない。

窓を出すので、排他テストの机を取り、警告帯を出してから走らせる。

## 用意

机を取る前に組んでおく。

```powershell
$root = git rev-parse --show-toplevel
cargo build --release --manifest-path "$root\Cargo.toml" -p areka-runtime --example overflow-probe
```

以下のコマンドは、同じ PowerShell 7 の画面で、次の準備を済ませてから使う。

```powershell
$root = git rev-parse --show-toplevel
$exe = "$root\target\release\examples\overflow-probe.exe"
$out = "$root\target\overflow-probe"
New-Item -ItemType Directory -Force $out | Out-Null
$env:RUST_LOG = 'info,wintf::transition=debug,wintf::ecs::graphics::systems::surface_tone=debug'
function Invoke-Probe($Name, $Script) { & $exe --script $Script *> "$out\$Name.log" }
```

- 台本の最後の段が済むと、自分から終わる。描画の用意が整わないときも、台本の待ちの合計に 30 秒を足した時刻に、`ERROR` の行を残して終わる。
- 台本の段とキーは、`crates/areka-runtime/examples/overflow-probe.rs` の頭に書いてある。
- 手で動かすときは `& $exe` で始め、絵を 1 度クリックしてからキーを押す。`Esc` で終わる。
- 走っている間は、OS の画面の設定を変えない。この道具は、画面の設定の変更を読み直さない。
- 座標は画面の物理 px で、主モニタが 200%・その左が 150% の並びを前提にしている。並びが違うときは `move` の値を替える。
- 画面の録画と写しには、別の道具を使う。
- **写しと録画には、後ろの画面が写り込む**（窓は透明で、置き場所のリポジトリは公開）。次の 3 つを守る。
  - 撮る前に、撮る範囲の全部を覆う単色の窓を後ろに敷く。R4 では 2 枚の画面の両方を覆う。その窓は最前面にしないか、`overflow-probe` より先に出す。
  - 撮るのはその範囲だけにし、残すコマは 1 枚ずつ目で確かめる。
  - デスクトップ・ほかのアプリ・通知が写ったコマはコミットしない。撮ったままの物は `target\overflow-probe`（版管理の外）に置き、確かめたコマだけを `verification/` へ移す。
- `--script` なしで始めた窓が `Esc` で終わらないときは、始めたときのプロセス番号を指して止める。

emo2 の `surface1000` は原寸 382×547 で、絵の上に 66 行、左に 91 列の透明な所が在る。上へ 96 px ずらすと、頭が外形の上へ 30 px 出る。上へ 30 px ずらすだけでは外へ出ない。

記録の行:

| 行 | 中身 |
|---|---|
| `overflow-probe: step` | 当てた段と、替えた元（`script` か `key`） |
| `overflow-probe: margin` | 渡した余白（`requested`）・使う余白（`used`）・上限で減らしたか（`reduced`）・物理の幅（`physical`）・替えた元（`by`） |
| `overflow-probe: window` | OS の矩形（`os`）・立つ矩形（`standing`）・余白・倍率（`dpi`）・モニタ（`hmonitor`）・白の倍率（`white_scale`）。どれかが変わるたびに 1 行。余白を替えた直後の 1 行は、窓へ書く前に読むので `os` が古いままで、次のフレームの行で新しくなる。遅れではない |
| `overflow-probe: press` | この窓が受けたクリックの点。立つ矩形の左上から数える。`dx`・`dy` はカーソルから読み直した点との差 |
| `overflow-probe: drop` | この窓が受けたファイルの数 |

どの項目でも、次の 2 つを先に見る。外れたら、その走りの結果は使わない。

- `ERROR` の行が無い。
- 段を当て終えた後の `overflow-probe: window` の行で、`os` が `standing` を `insets` の幅だけ外へ広げた矩形になっている。

## R1 はみ出した頭が見える

```powershell
Invoke-Probe r1 'move:1000,500;wait:1000;shift:0,-96;wait:3000;margin:0,30,0,0;wait:3000'
```

- 単色の窓を後ろに敷いてから撮る（「用意」の決まり）。
- 見る所: 始めてから 2 秒ほど（余白 0）と、5 秒ほど（上の余白 30）の画面を写し、頭の上の端を比べる。
- 合格: 余白 0 では頭が外形の上端（画面の y = 500）で切れ、余白 30 ではその上の 60 物理 px（200% のとき）まで続けて見える。

| 日付 | 環境・倍率 | 結果 | 証拠 |
|---|---|---|---|
| | | | |

## R2 見えている間に左か上の余白を替える

余白を 400 ms ごとに 0 と 30 で替える。単色の窓を後ろに敷き（「用意」の決まり）、画面の更新を 1 回ずつ読める道具で録画する。

```powershell
$top = 'margin:0,30,0,0;wait:400;margin:0,0,0,0;wait:400;' * 10
$left = 'margin:30,0,0,0;wait:400;margin:0,0,0,0;wait:400;' * 10
Invoke-Probe r2-200 "move:1000,500;wait:2000;$top$left"
Invoke-Probe r2-100 "scale:50;move:1000,500;wait:2000;$top$left"
Invoke-Probe r2-150 "move:-1800,600;wait:2000;$top$left"
```

`r2-100` は、200% の画面で絵を原寸に縮めて出す。絵の倍率は 100% になるが、画面の設定は 200% のままである。100% の画面で確かめたことにはならないので、結果にそう書く。

- 見る所: `overflow-probe: margin` の時刻の前後のコマで、絵の同じ点（たとえば右目の端）の位置を比べる。
- 判定: ずれが見えないことは約束していない。余白を替えた回数・ずれた回数・ずれた幅（物理 px）・続いたコマの数を、上と左、倍率ごとに書けば、この項目は済みである。次の場合は合格にしない。
  - 替え終えた後も、絵が元の場所に戻らない。
  - `overflow-probe: window` の `standing` が変わる。

| 日付 | 環境・倍率 | 替えた辺 | 替えた回数 | ずれた回数 | ずれた幅・コマ数 | 証拠 |
|---|---|---|---|---|---|---|
| | | | | | | |

## R3 余白の透明な所のクリックとドロップ

`overflow-probe` の窓は手前に留まる。先に、クリックとファイルのドロップを受けて記録する、単色の別の窓を、画面の (850, 150)〜(2300, 1700) を覆う大きさで置く。その窓を最前面にするなら、`overflow-probe` より先に出す。

```powershell
Invoke-Probe r3 'move:1200,500;margin:150,150,150,150;shift:0,-96;wait:30000'
```

`Invoke-Probe` は終わるまで戻らないので、マウスの操作は別の画面から送る。始めてから 2 秒待ち、次の 4 点を 1 度ずつクリックする。続けて、同じ 4 点へファイルを 1 つずつ落とす。手で操作するなら、台本の `wait` を `90000` に延ばす。カーソルを動かしてから 200 ms 待って押す。

| 点（200% のとき） | 画面の座標 | 受けるはずの窓 |
|---|---|---|
| 余白の角（透明） | (950, 250) | 後ろの窓 |
| 余白の左の辺（透明） | (1000, 820) | 後ろの窓 |
| 体 | (1570, 1000) | `overflow-probe` |
| 外形の上へはみ出した頭 | (1564, 480) | `overflow-probe` |

- 見る所: 後ろの窓の記録と、`r3.log` の `overflow-probe: press`・`overflow-probe: drop` の行。
- 合格: 透明な 2 点のクリックとドロップを後ろの窓が受け、`r3.log` に行が出ない。体と頭の 2 点は `overflow-probe` が受け、`press` の `dx`・`dy` が 0 である。頭の点の `y` は負（−20）で、`region` は `None` である。

| 日付 | 環境・倍率 | 点 | クリックを受けた窓 | ドロップを受けた窓 | 証拠 |
|---|---|---|---|---|---|
| | | | | | |

## R4 倍率の違う 2 枚の境

立つ矩形を 200% の画面に置いたまま、左の余白を 150% の画面へ載せる。`r4-margin` は余白だけが隣に載り、`r4-over` は立つ矩形も 200 px だけ隣に載る。`r4-over` では、広げた窓の面積の約 70% が隣に載る。どちらも、左へずらした絵を余白の中に出す。

```powershell
$s = 'shift:-191,0;margin:547,0,0,0;wait:10000;margin:0,0,0,0;wait:2000;margin:547,0,0,0;wait:10000'
Invoke-Probe r4-margin "move:10,400;wait:2000;$s"
Invoke-Probe r4-over "move:-200,400;wait:2000;$s"
Select-String -Path "$out\r4-*.log" -Pattern 'overflow-probe: (margin|window)|kind=windpi|output white|WARN|ERROR'
```

- 見る所: 最初の `overflow-probe: margin` より後の、上の `Select-String` が出す行。
- 合格: `overflow-probe: window` の `dpi`・`hmonitor`・`white_scale` が、最初の余白の前と同じ値のまま 1 度も変わらない。`kind=windpi` と `output white scale changed` の行が 1 本も出ない（`window` の行はフレームごとの値なので、フレームの間に行って戻った変化はこの 2 つで見る）。`output white re-read` の行が在れば、その `hmonitor` と `white_scale` も同じである。
- 併せて見る所（要件 7.2。撮るなら、2 枚の画面に単色の窓を敷く）: `r4-over` の画面で、隣の画面にはみ出した絵が、境で大きさを変えずに続いて見える。

| 日付 | 環境・倍率 | 走り | 倍率・色の変化の回数 | 結果 | 証拠 |
|---|---|---|---|---|---|
| | | | | | |

## M5 上限まで広げたときの GPU のメモリと負荷

`scale:200` で 200% の画面の絵を 400% にし、面積の上限（2^25 px）まで余白を広げる。400% にしないと、emo2 は小さいので、1 辺の上限（外形の長い方の辺）が先に効いて面積の上限に届かない。負荷は、待っている間と、絵を 100 ms ごとに動かす間に分けて測る。負荷の数値を採るときは、ひとり占めの机も要る。

```powershell
$move = 'shift:0,-96;wait:100;shift:0,0;wait:100;' * 100
$cases = [ordered]@{
    'm5-zero' = "scale:200;move:300,300;wait:20000;$move"
    'm5-max'  = "scale:200;move:300,300;margin:max;wait:20000;$move"
}
foreach ($name in $cases.Keys) {
    $p = Start-Process $exe -ArgumentList '--script', "`"$($cases[$name])`"" -PassThru -NoNewWindow -RedirectStandardOutput "$out\$name.log"
    foreach ($phase in 'idle', 'moving') {
        Start-Sleep -Seconds $(if ($phase -eq 'idle') { 8 } else { 12 })
        $c = "\GPU Process Memory(pid_$($p.Id)_*)\Dedicated Usage", "\GPU Process Memory(pid_$($p.Id)_*)\Shared Usage", "\GPU Engine(pid_$($p.Id)_*)\Utilization Percentage"
        Get-Counter $c -SampleInterval 1 -MaxSamples 5 | ForEach-Object CounterSamples |
            Group-Object { ($_.Path -split '\\')[-1] } |
            ForEach-Object { '{0} {1} {2}: total of 5 samples / 5 = {3:N1}' -f $name, $phase, $_.Name, (($_.Group | Measure-Object CookedValue -Sum).Sum / 5) }
    }
    $p.WaitForExit()
}
```

- メモリの値はバイト、負荷は全部のエンジンの百分率の和である。メモリを CPU と分け合う GPU では `Shared Usage` に出る。DWM の側で使われるメモリは、この値に入らない。
- 見る所: `m5-max.log` の `overflow-probe: margin` の `used` と `physical`。広げた窓の面積を `overflow-probe: window` の `os` から計算し、2^25 = 33,554,432 px に近いことを確かめる。`m5-zero` と `m5-max` の差が、余白のための分である。
- 判定: 設計に合否の値は無い。計算では、1000×1500 の 200% で約 820 MB である。測った値を書き、大きすぎれば面積の上限を開発者に相談する。

| 日付 | 環境・倍率 | 走り | 広げた窓の大きさ | メモリ（待ち・動き） | 負荷（待ち・動き） | 証拠 |
|---|---|---|---|---|---|---|
| | | | | | | |
