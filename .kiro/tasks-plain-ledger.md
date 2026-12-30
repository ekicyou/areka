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
| timer-raise-directives | 済み（マージ・アーカイブ） | session_014myskEf4HvYksDctkD3WwE | #892 | 22 |
| install-package-type | 済み（マージ・アーカイブ） | session_014myskDDxQkffFkTqiULx6b | #893 | 27 |
| tasktray-ghost-icon | 済み（マージ・アーカイブ） | session_014myskA8hJrM9qw4MeKbypg | #890 | 19 |
| anim-script-control | 済み（マージ・アーカイブ） | session_014myskAg2Djk6HUkw9LwN4U | #903 | 52 |
| talk-fast-forward | 済み（マージ・アーカイブ。旧い #905 は閉じた） | session_014myskEcJ76Z8yEqQLktNWr | #929 | 45 |
| file-watch-directives | 済み（マージ・アーカイブ） | session_014myskDb1gvrKzSFZx6SV5w | #901 | 40 |
| double-boot-guard | 済み（マージ・アーカイブ） | session_014myskAtMtWkhEP1NCWgcbU | #904 | 35 |
| makoto-reload-directives | 済み（マージ・アーカイブ。旧い #899 は閉じた） | session_014myskALFbX34LCxQC6qzFJ | #928 | 22 |
| balloon-markers | 済み（マージ・アーカイブ） | session_014myskEXDkXq4XvDwmKwXpN | #906 | 39 |
| balloon-font-file | 済み（マージ・アーカイブ） | session_014myskAMk8aPT9Z48xdUowk | #894 | 21 |
| text-align-shadow-canon | 済み（マージ・アーカイブ） | session_014myskDbwVUvz9m1wcgSsrB | #897 | 41 |
| text-combine-upright | 済み（マージ・アーカイブ） | session_014myskD4kGRhX8YLvifndWX | #908 | 43 |
| tasktray-minimize | 済み（マージ・アーカイブ） | session_014myskCQV8ieudkUwHsw93U | #909 | 40 |
| tasktray-icon-animation | 済み（マージ・アーカイブ） | session_014myskDvC6jULYpifvgysUV | #895 | 23 |
| tasktray-balloon | 済み（マージ・アーカイブ） | session_014myskAxwU4ayDw1JR5sPhL | #907 | 33 |
| now-playing-events | 済み（マージ・アーカイブ） | session_014myskE5bPma4fYZ9bZbaUG | #900 | 35 |
| backlog-marks-rollback | 済み（マージ・アーカイブ） | session_014myskEXQAW2up54rJTVm3N | #891 | 19 |
| sakura-embed-directive | 済み（マージ・アーカイブ。旧い #914 は閉じた） | session_014myskDLFBJjo2Tw4Uni74J | #930 | 46 |
| sakura-time-directives | 済み（マージ・アーカイブ） | session_014myskEEPixsyjgGtvcJGTM | #896 | 14 |
| text-reveal-keyframe | 済み（マージ・アーカイブ） | session_014myskB674xAWeRRZeDiSEZ | #898 | 31 |
| shell-companion-balloon | 済み（マージ・アーカイブ） | session_014myskB4cX5kdxzVheTnkEY | #902 | 37 |
| balloon-delete | 済み（マージ・アーカイブ） | session_014myskBEcnnsJ5wXTkQ5iRd | #912 | 34 |
| popup-menu-shell-look | 済み（マージ・アーカイブ） | session_014myskBvmGL4zGwvcU4HnGc | #911 | 26 |
| start-menu-entry | 済み（マージ・アーカイブ） | session_014myskCeWFj2kqbAyovDczL | #910 | 12 |
| ukadoc-catalog-refresh | 済み（マージ・アーカイブ） | session_014myskAn5c3jr7StZeZS38e | #915 | 32 |
| os-state-events | 済み（マージ・アーカイブ） | session_014myskE1CUyRKuMyu1tafzP | #913 | 38 |
| backlog-canon-store | 済み（マージ・アーカイブ） | session_014myskDA2GXGivbjQ3r8qHP | #916 | 22 |
| makoto-dll-host | 済み（マージ・アーカイブ） | session_014myskCfuadFZRBCfxP8kbo | #917 | 27 |
| surface-restore-event | 済み（マージ・アーカイブ） | session_014myskA4qeQCfFVJDH2bwi4 | #918 | 37 |
| system-property-values | 済み（マージ・アーカイブ） | session_014myskAvWNVKH1zT1ywWhn6 | #924 | 57 |
| overlap-offscreen-events | 済み（マージ・アーカイブ） | session_014myskCmDpsW1S2Kwj8wE7q | #919 | 33 |
| text-ruby | 済み（マージ・アーカイブ） | session_014myskEb9Q5BE1vVGZj73j9 | #921 | 53 |
| talk-flow-tags | 済み（マージ・アーカイブ） | session_014myskAbGj2wxbwp28xkMDr | #927 | 42 |
| click-wait-tag | 済み（マージ・アーカイブ） | session_014myskCCHRP6S52Get72Lg4 | #920 | 48 |
| dressup-state-save | 済み（マージ・アーカイブ） | session_014myskBkA3HmDG4AbCGoFjP | #926 | 36 |
| currentghost-property-others | 済み（マージ・アーカイブ） | session_014myskBucKp6bhsbqNPxJiN | #922 | 38 |
| ghost-material-metadata | 済み（マージ・アーカイブ） | session_014myskA5ByKMM1YCbxCRPw6 | #923 | 47 |
| balloon-image-layer | 済み（マージ・アーカイブ） | session_014myskC8aRS1ag797N8iybA | #925 | 36 |

## 保留の扱い

- 保留の 3 本は、数合わせの頃に作った隣の細かい `tasks.md` を、下書きの前に読んでいた。要件/本が 2.4〜3.2 で、ほかの 27 本（3.3〜7.8）より細かい。
- 当て直しの順: `makoto-dll-host` の着地 → `makoto-reload-directives`。`click-wait-tag` の着地 → `talk-fast-forward` → （`talk-flow-tags` も着地してから）`sakura-embed-directive`。
- 当て直しは新しい子で行い、ブランチは `claude/kiro-tasks-plain-<名>-2` とする。新しい PR がマージできたら、旧い PR（#899・#905・#914）を閉じる。
- これから届く PR も、要件/本がほかより細かいときは、隣の旧版を読んだかを子の記録で確かめてからマージする。

## 全部終わった後の文書直しに足す物

- `dressup-state-save/design.md`: 重ねないと指定されたスコープに「初期状態のスコープ」と同じ印を残す決め（タスク 4.1・4.2・7.2）が無い。無いと、`\![reload,ghost]` を 2 度続けたとき、台本が脱がせた物が記録から戻る。

（上の文書直しは PR #931 で済み）

## 次の棚卸（`/kiro-next`）へ渡すこと

起票するか決める物:
- 描画の装置を作り直した後、2 体目からの絵が古いまま残る疑い（`crates/areka-emo-present/src/presenter/refresh.rs` の `SeenGraphicsCore`。未再現）
- 1,000 字にルビを付けた折り返しが最大 47ms（`text-ruby` の測り）
- 末尾に ID3v1 の付いた FLAC が今の flele で失敗するという報告（未再現）
- 引き受ける spec の無い物: `\![execute,install,url,…]`、設定の窓の「通知を受け取る」、着せ替えのサムネイル、おすすめのサイト
- `network-update-canon-order` の設計の穴: MSIX 版や写しの失敗で、2 回目の更新が入れ先のまま走りうる
- `crate-tangle-src-folders` の承認済みの文書と `crate-tangle-interface` の brief に、「30 を超えたら諮る」の類いの文が残る（今回の対象外）

実装の順の要点（細部は各 `design.md`）:
- `minute-hour-events` は `events.rs` の行数の都合で、`os-state-events`・`surface-restore-event`・`ghost-communicate` より先
- `click-wait-tag` → `talk-fast-forward` → `sakura-embed-directive`。台本の組み立てを触る spec とはウェーブを分ける
- `makoto-dll-host` → `makoto-reload-directives`
- `system-property-values` → `os-state-events` → `desktop-change-events`
- `keyframe-definition` → `text-reveal-keyframe`・`element-keyframe-motion`（この 2 本も別のウェーブ）
- `backlog-canon-store` → `backlog-marks-rollback`
- `shell-companion-balloon`・`surface-restore-event` → `balloon-delete`
- 通知領域の 4 本（`tasktray-ghost-icon`・`tasktray-balloon`・`tasktray-minimize`・`tasktray-icon-animation`）は同時に実装しない
- `sstp-receive` は `crate-tangle-interface`・`sakura-embed-directive` と同じウェーブに置かない
