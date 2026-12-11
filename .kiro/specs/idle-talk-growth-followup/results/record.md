# 記録: idle-talk-growth-followup

## 1. 走りの一覧

| 名前 | 実行体（sha256・commit） | 窓 | 窓の中のトーク | 失った buffer／event | 結果の行 |
|---|---|---|---|---|---|

実行体の組:
- `exe-base`（`target\perf\talk-rig\exe-base\`）: 組んだ commit `1387c3dabb2254f66b159f62724a5e427ac9d5ed`（今の main `c742bb6ff` を含む枝の先頭。製品のコードは main と同じ）。作業木の根で `CARGO_PROFILE_RELEASE_DEBUG=line-tables-only` を環境変数だけで与え、`cargo build -p areka --release` と `cargo build -p areka-shiori-host --release --target i686-pc-windows-msvc`。`Cargo.toml`・`Cargo.lock` は変えていない。
  - `areka.exe` `d7cc8c60662eb687d7a0781d850f3341e387a50934ad154e588d6f644558f508`
  - `areka.pdb` `a3ad21c775485fd15b59c44940af9b693ba98fbb0f997a924da8fa739f8f28a6`
  - `areka-shiori-host.x86.exe` `447168d547283a37733c0209d433689cef785be85c0193d842831051edaf640d`

## 2. 読みの速さ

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

## 10. 開発者へのコマンド

- 2026-12-11 仲介役の入れ直し（管理者の権限・メインの作業コピーの install）:
  `Start-Process powershell -Verb RunAs -ArgumentList '-NoProfile','-ExecutionPolicy','Bypass','-File','C:\home\maz\git\areka\tools\perf\heap-trace-broker-install.ps1'`
  - 渡した時点の `install.txt` の最後の行は `code=0 uninstall=True detail=removed`（外れている）。
