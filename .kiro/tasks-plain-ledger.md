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

sakura-embed-directive は第 2 陣で起動する。子への背景の文に「スキルを始める前に、`design.md` の「ほかの spec とのつなぎ方」の表の `talk-flow-tags` の行を、次の 4 行に置き換えてコミットする」と、次の 4 行を足す。

```
| `talk-flow-tags`（設計済み） | `\_s` の組・`\_n`・`\![set,autoscroll,disable]` は継ぎ目で引き継ぐ。`SeamState` に `speakers` を足す。形とテストは、あちらの `design.md` の「相手の文書へ足す文」のとおり。`\__w` の基準の時刻だけは、続きのトークの始まりで振り出しに戻る。§8 に正典と違う点として書く | 引き継ぎは後に実装する側。`\__w` の文書は本 spec |
| `backlog-canon-store`（設計済み） | 続きは、元の 1 本と同じ項目に貯め、`\__v` の区間も持ち越す。あちらの受け口が `talk_continues` で書きかけの状態を預け、続きの `meta.seam` の `of` で引き取る。`SeamState` に欄は足さない。形と例は、あちらの `design.md` の「ほかの spec との順」のとおり | 後に実装する側 |
| `balloon-image-layer`（設計済み） | 続きをすぐ始める道でも、`start_main` で画像の支度を頼む。`is_ready` が偽なら、起点を押さず `advance_to_last_tick` も呼ばずに、次の刻みへ回す。あちらの `design.md` の「ほかの設計との合わせ方」のとおり | 後に実装する側 |
| `sstp-receive`（設計とタスクは承認済み・未実装） | 続きの台詞へ、元の台詞の種類の語を `notranslate` を除いて写す。返事でレベルが下がっても、語は変えない。形は、あちらの `design.md` のこの spec へ足す文のとおり | 後に実装する側 |
```

## 一覧（43 本）

| spec | 状態 | session | PR | 本数 |
|---|---|---|---|---|
| minute-hour-events | 済み（マージ・アーカイブ） | session_014myskBE2KpmVobqLEcvNKp | 884 | 19 |
| flele-music-formats | 済み（マージ・アーカイブ） | session_014myskCtMCApmTiUqo5adqq | 886 | 19 |
| sound-canon-tags | 済み（マージ・アーカイブ） | session_014myskBiKRSCUVvF1tjvEpV | 887 | 59 |
| sstp-receive | 済み（マージ・アーカイブ） | session_014myskD6GnxHBPhsUzttGU6 | 888 | 66 |
| element-keyframe-motion | 済み（マージ・アーカイブ） | session_014myskAQqfGvYLNvgiG6gXo | 889 | 51 |
| timer-raise-directives | 作業中 | session_014myskEf4HvYksDctkD3WwE |  |  |
| install-package-type | 作業中 | session_014myskDDxQkffFkTqiULx6b |  |  |
| tasktray-ghost-icon | 作業中 | session_014myskA8hJrM9qw4MeKbypg |  |  |
| anim-script-control | 作業中 | session_014myskAg2Djk6HUkw9LwN4U |  |  |
| talk-fast-forward | 作業中 | session_014myskEZcNNdsjoWFiJfEHV |  |  |
| file-watch-directives | 作業中 | session_014myskDb1gvrKzSFZx6SV5w |  |  |
| double-boot-guard | 作業中 | session_014myskAtMtWkhEP1NCWgcbU |  |  |
| makoto-reload-directives | 作業中 | session_014myskD64dxdxto1HDree63 |  |  |
| balloon-markers | 作業中 | session_014myskEXDkXq4XvDwmKwXpN |  |  |
| balloon-font-file | 作業中 | session_014myskAMk8aPT9Z48xdUowk |  |  |
| text-align-shadow-canon | 作業中 | session_014myskDbwVUvz9m1wcgSsrB |  |  |
| text-combine-upright | 作業中 | session_014myskD4kGRhX8YLvifndWX |  |  |
| tasktray-minimize | 作業中 | session_014myskCQV8ieudkUwHsw93U |  |  |
| tasktray-icon-animation | 作業中 | session_014myskDvC6jULYpifvgysUV |  |  |
| tasktray-balloon | 作業中 | session_014myskAxwU4ayDw1JR5sPhL |  |  |
| now-playing-events | 作業中 | session_014myskE5bPma4fYZ9bZbaUG |  |  |
| backlog-marks-rollback | 作業中 | session_014myskEXQAW2up54rJTVm3N |  |  |
| sakura-embed-directive | 未起動 | | | |
| sakura-time-directives | 作業中 | session_014myskEEPixsyjgGtvcJGTM |  |  |
| text-reveal-keyframe | 作業中 | session_014myskB674xAWeRRZeDiSEZ |  |  |
| shell-companion-balloon | 作業中 | session_014myskB4cX5kdxzVheTnkEY |  |  |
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
