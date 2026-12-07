# 設計の検証: sakura-raise-directive

- 日付: 2026-12-07
- 対象: `design.md`（入力: `requirements.md` と末尾の「要件討議で決めたこと」・`research.md` 10 節・steering の `product.md`／`tech.md`／`structure.md`／`logging.md`／`roadmap.md` の C36 の約束）
- 進め方: `kiro-validate-design`（分析 → 重大な指摘 → 強み → GO/NO-GO）。対話なしで判断した。

## 要約

設計は既存の `\![get,property]` の道に並ぶ形で、新しい状態や識別子を作らずに要件の全部を受けている。設計が根拠にしたコードの事実（トークの番号の出どころ・起動の挨拶の中の往復・返事の振り分け・受け箱の順・安全度の決め方）は、どれもコードで裏づけが取れた。重大な指摘は 1 件で、初回起動の挨拶が `\![raise]` の返事で置き換えられると、起動の記録が書かれなくなる。

## コードで確かめた主張

| 設計の主張 | 結果 | 根拠（コード） |
|---|---|---|
| 受け口が `begin_talk` で受ける `TalkId` と kanade の `current_talk_id` は同じ番号の空間 | ✓ | 番号を振るのは `schedule/mod.rs` の `take_talk_id` だけで、`StartTalk` を作るのは kanade の運行表だけ。dispatcher の `on_start` は `start.talk_id` をそのまま `begin_talk` へ渡す。`areka_sakura::contract::TalkId` は `areka_talk::TalkId` を再び出しているだけ |
| 起動の挨拶から届く `ScriptRaise` は必ず定常で判断される | ✓ | `boot.rs` の `to_baseware_version` は、挨拶の `StartTalk` と `basewareversion` の NOTIFY を同じ一括に積む（NOTIFY が最後）。`drive_translating` は最後の往復の返事を入れ直し、行動が尽きるまで回すので、受け箱の次の伝言を読む前に `BootVersion` → `Steady` へ移る。翻訳を挟んでも一括はまとめて控えられ、`TranslateDone` で同じ順に出る。cue が受け箱に入るのは早くてもよく、kanade が読むのが移った後である |
| 空の返事の腕を `route` に足せる | ✓ | `route` の `ShioriReply` の腕は `completes.awaiting` → `sstp_notify` → `on_shiori_reply` の順（`mod.rs` 234〜242 行）。`awaiting`・`sstp_notify`・`anchor`・`mouse_click`・選択の往復中は、どれも 1 回の往復の中でだけ立つ。`post_settle::settle` は、往復を含む一括に完了の GET を足さない。腕を `on_shiori_reply` より前に置くと `Unloading` の確認を通らないが、`ScriptRaise` を送るのは定常だけで、返事も同じ往復の中で届く |
| 受け箱の順（受け口の伝言とトークの完了） | ✓ | 受け口は台本のスレッドから kanade へ直に送り、その後に同じスレッドがトークの完了を dispatcher へ送る。dispatcher の `close_active_if_any` は古いトークのスレッドを join してから次を起こす。だから `ScriptRaise(A)` は、`TalkDone(A)` と、A を閉じた後に始まるどのトークの完了よりも前に並ぶ |
| 安全度は `is_external_treated()` で決める | ✓ | `script_restriction::permits` と同じ判断。`HOST_POST`＝`MCP_SEND`（Owned・`local`）と `MCP_NOTIFY`（Owned）は `Local`、外部扱いに下がった台本は `External` になる |
| 返ったトークの出どころは `internal,raise` で、安全度は上がらない | ✓ | 定常の腕は `ScriptOrigin::GHOST` で始めるが、`step_with` の `talk_origin::stamp` が `base_of(元のイベント).lowered_by(返事のレベル)` で上書きする。元のイベントは `note_last_round_trip` が GET の時に控える |
| ウェーブの約束 | ✓ | 触るファイルはどれも `windows` クレートを使わない（`consumer_ledger*.rs`・`check_script_judge_tests.rs` の当たりは `windowstate` の字だけ）。`Cargo.toml`・`Cargo.lock` は触らない（`log-capture-kit` は `areka-ghost`・`areka-kanade` の dev-dependencies に既に在る）。`areka-runtime` に新しいファイルは無い。kanade の `schedule/events.rs`・`steady.rs`・`anchor.rs`・`steady_choice_script.rs` は触らない |

## 重大な指摘

🔴 **重大な指摘 1: 初回起動の挨拶が `\![raise]` の返事で置き換えられると、起動の記録が書かれない**

- **問題**: 初回起動のとき、起動の記録（`areka.boot.count` の SET）は、挨拶の台本の末尾に添える cue（`first_boot_epilogue`・`areka-ghost/src/runtime.rs` の `apply_boot_record_gate`、`areka-sakura/src/compile.rs` の `append_epilogue`）として、挨拶を最後まで流した時にだけ書かれる。設計は返事が届いた時点で挨拶をすぐ置き換える（要件 2.3）ので、`OnFirstBoot` の返事が `\0…\![raise,OnFirstBoot2]\0続き\e` のように `\![raise]` の後ろにも中身を持ち、`OnFirstBoot2` が台本を返すと、末尾の cue が流れる前に挨拶が閉じられる。記録は書かれず、`config.first_boot` は真のまま残り、起動のたびに `OnFirstBoot` が繰り返される。`\![raise]` が台本の最後にあれば、末尾の cue も同じ刻みで流れるので起きない。
- **影響**: 利用者に見える壊れ方になる（初回の挨拶が毎回出る）。今は `\![raise]` が読み飛ばされて挨拶が最後まで流れるので、今動いているゴーストの振る舞いが本 spec で変わる。クリックや中断で挨拶が置き換わったときの同じ穴は前から在るが、本 spec は台本の書き方 1 つでこれを毎回起こす形にする。
- **提案**: 設計討議で次のどれかに決める。(a) 追っている起動の挨拶が `\![raise]` の返事で置き換えられたら「最後まで流した」と扱い、置き換えるトークへ末尾の cue を引き継ぐ。`talk_origin::stamp` と同じく `route` の後で一括に手を入れる形にすれば、`steady.rs` に触れずに済む。SET は何度書いても同じなので、二重に流れても害はない。(b) 記録を挨拶を最後まで流すことから切り離し、kanade が既に送っている `BootTalkEnded`（起動の挨拶が今のトークでなくなった時に、置き換えでも 1 回送られる）で書く。クリック・中断の穴も一緒に塞がるが、`areka-session` 側に手が入る。(c) 範囲外とし、`/kiro-discovery` で起票して §8 に行を残す。どれを選んでも、「初回起動の挨拶の途中の `\![raise]` が台本を返した後、次の起動が `OnBoot` になる」通しの試験を足す。
- **対応する要件**: 2.1・2.3・5.4・8.2
- **設計の箇所**: 「Key Decisions」の 5、「System Flows／着く・送る・返事で置き換える」、「Testing Strategy／Integration Tests」の 1 つ目（`\0A\![raise,OnX]B\e` を記録の無い状態で流すと、この形そのものになる）

## 補足（重大でない・タスクを作るときに拾う）

- **直すファイルの一覧に 1 本足りない**: `crates/areka-runtime/src/script_restriction_tests.rs` の `probe_for` が `CommandConsumer` を既定の腕なしで網羅しているので、`CommandConsumer::ScriptRaise` を足すとコンパイルが止まる。`panic!` の腕の組に `| CommandConsumer::ScriptRaise` を足す 1 行が要る（`areka-runtime` の既存のファイルで、`windows` は使わず、約束の内側）。
- **「Open Questions / Risks」の 1 つ目はコードで閉じられる**: 上の表の「受け箱の順」のとおり、伝言を読む時点で今のトークが別になるのは、先に並んだ置き換えの入力（クリック・選択・SSTP の SEND など）が A を置き換えた場合だけで、それは定義どおり「置き換えられた」に当たる。設計討議の議題にせず、根拠を本文に書き、運行表の試験に「`ScriptRaise(A)` の後に `TalkDone(A)` が来る順なら送る」を足せば足りる。
- **ukadoc の URL の形**: `CommandConsumer::ScriptRaise` の doc comment の `ukadoc:` の行は、ukadoc-survey が読む `https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html#_5c_21_5braise_2c…:1` の形（網羅台帳の鍵と同じ錨）で書く。要件が引く `ukatech.shillest.net/ukadoc-spec/…` の形ではない。

## 設計の強み

1. **新しい状態を作らずに、置き換えの決めを 1 つの照合で満たしている**: kanade が振ったトークの番号をそのまま伝言に載せ、dispatcher の join と受け箱の順という既存の構造に乗ることで、要件 1.8・1.9・2.3・2.4 を `current_talk_id` との 1 回の比較で満たしている。遅らせる解も、areka にモードを足す解も取っていない。
2. **境界の守り方が固い**: 空の返事の腕を定数の名札 1 つに絞って `steady.rs`・`events.rs` に触れず、ふつうのイベントの空の値の扱いを変えていない。`EventId` と `RequestOrigin` は既定の腕なしの網羅で広げ、安全度は下げる向きにしか動かない。並ぶ spec の持ち場とウェーブの約束をどちらも破らない。

## 最終判断

**GO**

- **理由**: 既存の構造と食い違う所は無く、設計が頼るコードの事実はどれも裏づけが取れた。重大な指摘 1 は設計討議で方針（引き継ぐ・記録の時点を移す・起票する）を決めれば直せる範囲で、骨組みの作り直しは要らない。
- **次の手順**: 設計討議（`kiro-design-discussion`）で重大な指摘 1 の方針を決め、補足の 3 点を設計に反映してから `/kiro-spec-tasks sakura-raise-directive` へ進む。
