# 設計の検証: panic-report-log-reentry

- 対象: `design.md`（要件 `requirements.md`・調べ `research.md`）
- 進め方: `kiro-validate-design`（分析 → 重大な指摘 → 強み → GO/NO-GO）。対話なしで判定した。
- 突き合わせたコード: `crates/areka/src/panic_report.rs`・`crates/areka/src/main.rs`・`crates/areka-session/src/log_history.rs`・`crates/areka-session/Cargo.toml`・`crates/areka/Cargo.toml`・`crates/log-capture-kit/tests/`（`capture_calibration_test.rs`・`with_default_guard_test.rs`・`temp_path_guard_test.rs`・`file_length_guard_test.rs`）・`tracing-core` 0.1.36・`tracing-subscriber` 0.3.23 のソース。

## 設計の検証のまとめ

設計は要件 1〜6 をすべて部品と流れに対応づけている。購読者全体を 1 つの包み（`Marked`）で覆い、スレッドごとの印で受け手が記録を省くという筋は、tracing の配り方の細部に頼らず（要件 4.3）、3 つの層のどれで panic しても同じに効く（要件 1.4）。外のクレートの作りについての主張は、確かめた範囲ですべてソースと合っていた。残る指摘は試験が本番の包み方を守れていない 1 点と、子のプロセスの環境を固める 1 点で、どちらも設計の文の手直しで済む。

### コードと照らして確かめたこと

| 設計の主張 | 確かめた結果 |
|---|---|
| `Subscriber` のメソッドは 16 個 | 合う。`subscriber.rs` の `on_register_dispatch`・`register_callsite`・`enabled`・`max_level_hint`・`new_span`・`record`・`record_follows_from`・`event_enabled`・`event`・`enter`・`exit`・`clone_span`・`drop_span`・`try_close`・`current_span`・`downcast_raw` |
| `drop_span` は `self.try_close(id)` へ（`Box<S>` と同じ形） | 合う。`Box<S>` の実装は `try_close` へ回す（既定の実装は空なので、転送するほうが内側の `Layered::drop_span` と同じ振る舞いになる） |
| 包みを積みの外側に置いても、層ごとのフィルタと `Registry` の探しは壊れない | 合う。`Registry` への型の問い（`Layered::try_close`・`Context::lookup_current_filtered`）はどれも内側の購読者 `self.inner`／文脈の購読者に向く。層ごとのフィルタの印（`MagicPlfDowncastMarker`）は `Layered::new` が内側に問うだけで、`Marked` を内に包む `Layered` は無いので問われない。`Marked` に `LookupSpan` は要らない |
| どのスレッドも一時の宛先を据えていなければ、全体の既定の受け手へ見張りなしで配る | 合う。`dispatcher.rs` の `get_default` は `SCOPED_COUNT == 0` なら `get_global()` へ直に渡す |
| `SubscriberInitExt::init()` のまま据えられ、`log` の橋渡しの水準は `max_level_hint` から取る | 合う。`try_init` は `set_global_default` の後に `LevelFilter::current()` で `LogTracer` を据える。`Marked` が `max_level_hint` を転送するので水準は今と同じ |
| 引き金を error にすれば 3 つのフィルタが全部通す | 合う。`HistoryFilter` は warn 以上を通し、`CaptureFilter` は warn 以上、`RUST_LOG` を外せば標準出力は info |
| 見張りの例外表に触らない | 合う。`init_with_layer` の `.init()` は `with_default_guard_test.rs` の走査語に当たらない。子の `TMP`／`TEMP` を差し替える形なら、試験の側は `temp_path_guard_test.rs` の走査語（一時フォルダの入口・プロセス番号）を書かずに済む。`log_history.rs` は 630 行から 750 行前後で 1,000 行に収まる |
| `test-support` は既に在り、本体の dev の依存が付けている | 合う。`hold()` と同じ `cfg` |
| 受け手を据える順は ログの出口より先 | 合う。`main.rs` の 117 行が `panic_report::install()`、120 行が `log_history::init()` |

## 重大な指摘

🔴 **重大な指摘 1**: 包み `Marked` を被せるのが `init()` と `init_with_layer()` の 2 か所に分かれ、本番の包み方を試験が守っていない
**懸念**: 設計では、共有するのは積みの組み立て `layers_on` だけで、`Marked(...)` は `init()` と `init_with_layer()` がそれぞれ自分で被せる。子のプロセスの試験は `init_with_layer` しか通らないので、後で `init()` の側の `Marked` が外れても（あるいは包まずに `layers_on(...).init()` と書き直されても）、試験は全部緑のままになる。
**影響**: 要件 5 の目的「固まる道と二重の panic の道が戻ってきたらテストが赤になる」が、本番の入口については成り立たない。直しの芯（印を立てる包み）が本番から落ちても気づけない。
**提案**: 包みも共有の組み立てに入れる。たとえば `fn marked_stack<B>(base: B) -> Marked<impl Subscriber + Send + Sync + 'static>`（中身は `Marked(layers_on(base))`）を 1 つ置き、`init()` は `marked_stack(registry()).init()`、`init_with_layer` は `marked_stack(registry().with(first)).init()` にする。戻り値の型に `Marked` が出るので、`init()` が包みを通ることが型で決まる。
**つながる要件**: 5.1・5.6（直しの前で赤になる試験が本番の入口も守ること）、4.3、6.4
**根拠**: design.md「積みの組み立て」の `init()`・`init_with_layer` の擬似コードと「本番の積みは型も順も今と同じ」の項、Boundary Commitments の「本番と同じ組み立て（`layers_on`）を共有する」

🔴 **重大な指摘 2**: 子のプロセスの環境と試験だけの層の決めに、結果を揺らしうる穴が 2 つ残る
**懸念**: (a) 親が子へ渡す環境は「モード・`TMP`／`TEMP`・`RUST_LOG` を外す」だけで、`RUST_BACKTRACE` を決めていない。開発者の端末で `RUST_BACKTRACE=1`／`full` が立っていると、前の受け手（標準の受け手）が積み上げをもう一度解いて書く。受け手の `Backtrace::force_capture` の積み上げはファイルへ書くときに必ず記号を解くので、大きな本体の試験の実行ファイルでは記号の読み込みだけで数秒から十数秒かかりうる。全体のテストの重い走りの最中に 60 秒の区切りへ近づくと、固まっていないのに「固まった」で赤になる。(b) `lock-held` の試験だけの層は、引き金の後に静的な `Mutex` が毒された状態で残る。層が錠の取り方で `lock().unwrap()` を使うと、引き金の後に子のどこかで出来事が 1 件でも出れば層が panic し、直しの後でも赤になりうる。
**影響**: 要件 5.8（走る順・並べて回すほかのテスト・時間の揺れに依らず同じ結果）を、環境と実装の細部しだいで崩す。
**提案**: (a) 子の環境で `RUST_BACKTRACE` を外す（または `0` に固定する）ことを親の起こし方に足す。区切りは固まりが決定的に続く前提で、記号を解く時間を見込んで長めに取る（例: 120 秒）か、実装のときに子 1 回の所要を測って記録に残す。(b) `BrokenLayer` の錠は今のコードの流儀どおり `lock().unwrap_or_else(PoisonError::into_inner)` で取ると設計に書く。
**つながる要件**: 5.5・5.8
**根拠**: design.md Testing Strategy「親の起こし方」「親の確かめ」「試験だけの層 `BrokenLayer`」の `lock-held` の項

## 設計の強み

- **外のクレートの作りに深く入らない形を選んだこと**: 層ごとに包む案（`Layer` の 15 個のメソッドの転送と `on_layer`／層ごとのフィルタの番号の受け渡しを落とせない）を捨て、公開の `Subscriber` 1 つを積みの外側で包む案に決めた。確かめたとおり、層ごとのフィルタと `Registry` の探しは内側の購読者だけを見るので、外側の包みはそれらに触れない。後から層を足しても覆え、`tracing-core` の版上げで見直す所（`Subscriber` のメソッドの一覧）も Revalidation Triggers に明記してある。
- **危険を確かに再現する試験の組み立て**: 子のプロセスで一時の宛先なし（入り直しが届く速い道）に固定し、錠を持ったまま・錠の外の 2 形を作り、固まりは時間の区切りで、2 度目の panic はプロセスの成功の終わりで見分ける。前例（`capture_calibration_test.rs`）と同じ形で、直しの前に赤を 1 度示す手順（要件 5.6）も組み込まれている。引き金を error にして層ごとのフィルタの印の残りを避けるなど、tracing-subscriber の作りの罠も先回りしている。

## 最終の判定

**判定: GO**

**理由**: 要件 1〜6 がすべて部品と試験に対応づき、外のクレートについての主張はソースで確かめたとおり正しく、依存も触る範囲も要件どおりである。指摘 2 つは設計の骨組みを変えず、関数 1 つの置き場と試験の環境の決めを手直しすれば済む。

**次の手順**:
1. 設計の議論（`kiro-design-discussion`）で指摘 1（包みを共有の組み立てへ入れる）と指摘 2（子の `RUST_BACKTRACE`・区切りの長さ・毒された錠の扱い）を議題にし、design.md に反映する。
2. 反映の後、`/kiro-spec-tasks panic-report-log-reentry` でタスクを作る。

### 補足（重大ではない気づき）

- 試験の積みは一番内側にフィルタの無い層が 1 つ増えるので、積み全体の `max_level_hint` は `None`（全部の水準）になり、本番の積みと水準の見込みが違う。層の中の panic の判定には影響しないが、「本番と同じ積み」は「本番と同じ 3 段の組み立て」と読むのが正確。
- `Subscriber` に既定の実装つきのメソッドが増えたときに `Marked` が黙って既定の振る舞いになる危険は、機械の見張りでは捉えにくい。Revalidation Triggers の記載どおり `/update` での突き合わせに頼る形でよい。
