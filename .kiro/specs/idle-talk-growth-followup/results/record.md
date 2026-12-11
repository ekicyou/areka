# 記録: idle-talk-growth-followup

## 1. 走りの一覧

| 名前 | 実行体（sha256・commit） | 窓 | 窓の中のトーク | 失った buffer／event | 結果の行 |
|---|---|---|---|---|---|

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

## 10. 開発者へのコマンド

- 2026-12-11 仲介役の入れ直し（管理者の権限・メインの作業コピーの install）:
  `Start-Process powershell -Verb RunAs -ArgumentList '-NoProfile','-ExecutionPolicy','Bypass','-File','C:\home\maz\git\areka\tools\perf\heap-trace-broker-install.ps1'`
  - 渡した時点の `install.txt` の最後の行は `code=0 uninstall=True detail=removed`（外れている）。
