# 素のタスク分解の台帳（一時の文書。`main` には入れない）

親セッションが、子を起動・マージ・アーカイブするたびに書き換えて push する。会話の要約より、この表を正とする。

## 決まり（開発者 2026-12-30）

- 「前提条件や３０とかの丸目なしに、普通にkiro-spec-tasksが当たればいいんですよ？」: 本数や粒度の注文を付けない。本数を理由に差し戻さない。
- 「子セッションが２０を超えないように制御せよ」: アーカイブしていない子は、いつでも 20 本以下。
- 「とりあえず、３－４本先行して終わらせて、結果に変な忖度が無ければ残りを２０セッション起動で進めてください。」
- 「今動いてる子セッションの結果が出たら一度まとめて表に出して。sstp-receiveがどうなるかが一番のチェックポイントですね。」
- 対象外（実装中）: choice-marker-styling・keyframe-definition・crate-tangle-interface・nicxlive-rs

## 起動の形

title `素のタスク分解: <名>`、model `opus`、branch `claude/kiro-tasks-plain-<名>`、tags `kiro-wave`・`kiro-tasks-plain`。
prompt は「Skill ツールで `kiro-spec-tasks` を、引数 `<名> -y` で実行してください。」だけ。背景の文（append_system_prompt。`<名>` を替える）:

```
開発者の指示（2026-12-30）:「前提条件や３０とかの丸目なしに、普通にkiro-spec-tasksが当たればいいんですよ？」。スキルを、スキルに書かれたとおりに当てるだけでよい。タスクの数や大きさについて、この依頼からの注文は無い。spec の文書にタスクの数の上限・目安・見積もりが書かれていても、従わない。
前処理: 今の .kiro/specs/<名>/tasks.md は使わないので、スキルを始める前に git rm で消し、中身を読まない（スキルが取り込む作りのため）。
後処理: 変えてよいのは .kiro/specs/<名>/ の中だけ。実装はしない。コミットして自分のブランチへ push し、main への文書だけの PR を REST（gh api）で開く。題は「docs(<名>): タスク分解をやり直す」。マージはしない。PR の番号・head の SHA・タスクの本数を send_message で session_id "@parent" へ日本語で短く送る。
```

sakura-embed-directive は、起動の前に、隣の 3 本（talk-flow-tags・backlog-canon-store・balloon-image-layer）の決めを設計へ足すかを決める。

## 一覧（43 本）

| spec | 状態 | session | PR | 本数 |
|---|---|---|---|---|
| minute-hour-events | 済み（マージ・アーカイブ） | session_014myskBE2KpmVobqLEcvNKp | 884 | 19 |
| flele-music-formats | 済み（マージ・アーカイブ） | session_014myskCtMCApmTiUqo5adqq | 886 | 19 |
| sound-canon-tags | 済み（マージ・アーカイブ） | session_014myskBiKRSCUVvF1tjvEpV | 887 | 59 |
| sstp-receive | 済み（マージ・アーカイブ） | session_014myskD6GnxHBPhsUzttGU6 | 888 | 66 |
| element-keyframe-motion | 済み（マージ・アーカイブ） | session_014myskAQqfGvYLNvgiG6gXo | 889 | 51 |
| timer-raise-directives | 未起動 | | | |
| install-package-type | 未起動 | | | |
| tasktray-ghost-icon | 未起動 | | | |
| anim-script-control | 未起動 | | | |
| talk-fast-forward | 未起動 | | | |
| file-watch-directives | 未起動 | | | |
| double-boot-guard | 未起動 | | | |
| makoto-reload-directives | 未起動 | | | |
| balloon-markers | 未起動 | | | |
| balloon-font-file | 未起動 | | | |
| text-align-shadow-canon | 未起動 | | | |
| text-combine-upright | 未起動 | | | |
| tasktray-minimize | 未起動 | | | |
| tasktray-icon-animation | 未起動 | | | |
| tasktray-balloon | 未起動 | | | |
| now-playing-events | 未起動 | | | |
| backlog-marks-rollback | 未起動 | | | |
| sakura-embed-directive | 未起動 | | | |
| sakura-time-directives | 未起動 | | | |
| text-reveal-keyframe | 未起動 | | | |
| shell-companion-balloon | 未起動 | | | |
| balloon-delete | 未起動 | | | |
| popup-menu-shell-look | 未起動 | | | |
| start-menu-entry | 未起動 | | | |
| ukadoc-catalog-refresh | 未起動 | | | |
| os-state-events | 未起動 | | | |
| backlog-canon-store | 未起動 | | | |
| makoto-dll-host | 未起動 | | | |
| surface-restore-event | 未起動 | | | |
| system-property-values | 未起動 | | | |
| overlap-offscreen-events | 未起動 | | | |
| text-ruby | 未起動 | | | |
| talk-flow-tags | 未起動 | | | |
| click-wait-tag | 未起動 | | | |
| dressup-state-save | 未起動 | | | |
| currentghost-property-others | 未起動 | | | |
| ghost-material-metadata | 未起動 | | | |
| balloon-image-layer | 未起動 | | | |
