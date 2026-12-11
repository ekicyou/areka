# 記録: idle-talk-growth-followup

## 1. 走りの一覧

| 名前 | 実行体（sha256・commit） | 窓 | 窓の中のトーク | 失った buffer／event | 結果の行 |
|---|---|---|---|---|---|
| `heap-base` | `exe-base`（`d7cc8c60…`・`1387c3da`） | 記録の始め 01:53:40.665Z（tracestats）〜止めの頼み 01:58:52.409Z（起こし 01:53:45.289Z・起動 01:48:21.097Z から止めの頼みまで 10.5 分） | 31 回（01:53:47〜01:58:47 の `steady_talk`。間隔 10 秒の検体の写し） | 0／0 | `TALK-RIG RESULT code=1 name=heap-base mode=stack reason=heap_map_failed heap_map_code=1`（読みの入口の関数名の定数が未着地で止まった。ETL は残した。`HEAP-MAP RESULT` は 7.1 で足す） |

- `heap-base` の補い: 1 本目の起こしは検体（`target\nar-samples\manual\emo2`）が無く `code=3` で走らずに止まった（`cargo run -p sample-ghost-kit --bin nar-sample-path -- emo2` で作って起こし直した）。`trace_stop_utc` 02:05:28.642Z は仲介役の止めと ETL の合わせ（merge）の終わりの時刻で、記録の出来事は止めの頼みの直後で終わる。走りの終わりの読みは `SCANNED lines=134481721 sec=1729.4 cpu_sec=973.5` まで進んだ。

実行体の組:
- `exe-base`（`target\perf\talk-rig\exe-base\`）: 組んだ commit `1387c3dabb2254f66b159f62724a5e427ac9d5ed`（今の main `c742bb6ff` を含む枝の先頭。製品のコードは main と同じ）。作業木の根で `CARGO_PROFILE_RELEASE_DEBUG=line-tables-only` を環境変数だけで与え、`cargo build -p areka --release` と `cargo build -p areka-shiori-host --release --target i686-pc-windows-msvc`。`Cargo.toml`・`Cargo.lock` は変えていない。
  - `areka.exe` `d7cc8c60662eb687d7a0781d850f3341e387a50934ad154e588d6f644558f508`
  - `areka.pdb` `a3ad21c775485fd15b59c44940af9b693ba98fbb0f997a924da8fa739f8f28a6`
  - `areka-shiori-host.x86.exe` `447168d547283a37733c0209d433689cef785be85c0193d842831051edaf640d`

## 2. 読みの速さ

基準の記録 `heap-base`（`on\heap.etl`、dumper の行 134,481,721 行）で測った。目標は `read_sec` ≤ 300 秒。

| 測り | 中身 | 秒 |
|---|---|---|
| ⑴ | 記号の控えを空の `target\perf\symcache-cold` にして `xperf -i heap.etl -symbols -quiet -a dumper` を捨て先へ | 1928 |
| ⑵ | 同じく `-symbols` なしの dumper を捨て先へ | 1467 |
| ⑶ | 今の読み（入口＋核、記号つき）。`HEAP-MAP SCANNED lines=134481721 sec=1729.4 cpu_sec=973.5` | 1729 |

- ⑵ が 300 秒以上なので、分かれ道 S も P も当てずに開発者の裁定を仰いだ（2026-12-11）。記号を外しても dumper の流しだけで 1467 秒あり、入口の解きを軽くする P も記号を後から解く S も、この床より速くはならない。
- 記号なしの dumper の `Stack` の行の形（分かれ道 S の読み方の前提）:
  `Stack, TimeStamp, ThreadID, No., Address, Image!Function` の `Image!Function` が `ntoskrnl.exe!0xfffff8079d54d834` のように「像の名!番地」になる。像の名はそのまま出るので種別（`classify`）は記号なしでも決まり、関数の名は像の読み込みの番地から相対の番地を出して DbgHelp で解くことになる。

## 3. 時刻の対応

## 4. 項目 1〜3 の帰属

### 項目 1

### 項目 2

### 項目 3

## 5. 判定表

| 持ち主 | 確保の場所 | 寿命 | 解放の仕組み | 使い回しの仕組み | 定期的な回収 | 待機の中で起きるか | 判定 | 根拠 | 引き継ぎ |
|---|---|---|---|---|---|---|---|---|---|

## 6. 直しと申し送り

## 7. 完了の判定

## 8. 重点改修項目

## 9. 決めの記録

- 2026-12-11 `TALK-RIG STACK` の行の廃止の前の確かめ: tools/・.claude/skills・crates の追跡されたファイル 4447 本を、PowerShell の `` `u{XXXX} `` の逃がしを解いた（逃がしを含むファイルは 8 本）うえで grep し、その文を字面で読む道具は 0 本（当たりは書き手の `talk-rig.ps1` の自分の見出しと出力の行だけ）。読み手が無いので廃して `TALK-RIG RESULT … mode=stack` へ寄せた。
- 2026-12-11 トークの読みのまとめと書き出しの読み方の決め: ⑴ `growing_live_of` は、増えを最後の 2 控えを除いた並びで数え（2 回以上）、「一度も減らない」は並び全体で確かめる（最後の 2 控えで減る並びも `growing-live` にしない）。⑵ `heap-map-talks.txt` の `pathlive` の行は、量が一度でも 1 KB を超えたまとめに加え、`growing-live` のまとめを 1 KB の下でも必ず書く（RESULT の `growing_live_groups`・`growing_areka_groups` の数とファイルの行を合わせるため。設計の Data Models の「1 KB を超えたまとめだけ」からの外れ）。`rule` の行に `pathlive_shown=over_min_bytes_or_growing_live` を書いて規則をファイルに示す。⑶ 書き出しの関数の形は設計から変えた: `render_survivors(hm, base, cycles, meta: TraceMeta, zero: ZeroCheck)`（頭の範囲の確かめと 0 の確かめの欄のため `alignment` の代わりに `meta` と `zero` を受ける）、`render_talks(groups, path_live, cycles, frees)`（`path_live` を足した）。RESULT の末尾の欄は `counts(groups, path_live, survivors, frees, cycles)` が欄の並びで返す（`read_sec` を除く）。
- 2026-12-11 `HEAP-MAP SCANNED` の行に `cpu_sec` を足す前の確かめ: tools/・.claude/skills・crates の追跡されたファイル 4449 本を、PowerShell の `` `u{XXXX} `` の逃がしを解いた（逃がしを含むファイルは 8 本）うえで `SCANNED|lines_per_sec` で grep し、その文を字面で読む道具は 0 本（当たりは書き手の `heap-map.py` の行と、無関係な Rust の定数 `SCANNED_VOCAB_TABLES` だけ。`HEAP-MAP` を読む道具も `RESULT` の行のほかに無い）。読み手が無いので行の末尾に `cpu_sec=` を足した。
- 2026-12-11 読みの出力先の決まり: 手で読み直すたびに、走りの `on\` の下へ新しいフォルダ `heap-map-<印>`（`<印>` は読みの道と回を表す短い名。例 `heap-map-sym1`・`heap-map-s1`・`heap-map-p1`）を作って `--out` に渡す。既に在るフォルダへは書かない（`heap-map.py` は `--out` が在れば終了コード 3 で断る）。走りの起こし役が走りの終わりに読む出力先は `heap-map` のまま。

## 10. 開発者へのコマンド

- 2026-12-11 仲介役の入れ直し（管理者の権限・メインの作業コピーの install）:
  `Start-Process powershell -Verb RunAs -ArgumentList '-NoProfile','-ExecutionPolicy','Bypass','-File','C:\home\maz\git\areka\tools\perf\heap-trace-broker-install.ps1'`
  - 渡した時点の `install.txt` の最後の行は `code=0 uninstall=True detail=removed`（外れている）。
  - 2026-12-11 開発者が実施。AI の確かめ: `install.txt` の最後の行 `HEAP-TRACE-BROKER INSTALL RESULT code=0 uninstall=False detail=installed task=areka-heap-trace dir=C:\ProgramData\areka-heap-trace user=NAGI\maz-o`、`schtasks /query /tn areka-heap-trace` にタスク `areka-heap-trace` が在る。
