# 字を描いて片付ける走りを 4 回くり返したときの増え

測った日: 2027-01-01。コミット `6b1fd3854`（足場の直しが在る状態）。debug ビルド、実のハードウェア GPU、Windows 11、論理 CPU 22。窓は出していない。

## 条件

- 1 つのプロセスで、テスト 1 本だけを走らせた（`--test-threads=1`）。1 回は、新しいスレッドで足場を起こし、装着し、スコープ 0 の文字の面ができるまで回し、`shutdown_bounded` で片付ける。
- 値は、そのスレッドが終わった後に、子の PowerShell で `Threads.Count` と `PrivateMemorySize64` を読んだ。
- この作業場では、ほかのビルドもテストも走らせていない。同じ機械で、別の cargo のビルドとテストが動いていた。
- 走らせる前にビルドを済ませた。

コマンド（5 回、別々のプロセス）:

```text
cargo test -p areka-session --lib zz_repeat_four -- --nocapture --test-threads=1
```

## 直しが在る状態

D2D の参照の数は、全部の回で、片付けの前 29・後 1 だった。

| 走り | 1 回目 | 2 回目 | 3 回目 | 4 回目 | 1 回目から 4 回目への増え |
|---|---|---|---|---|---|
| 1 | 7 本・108.8 MB | 7 本・134.9 MB | 7 本・120.2 MB | 7 本・136.4 MB | 0 本・+27.6 MB |
| 2 | 7 本・108.3 MB | 7 本・136.5 MB | 7 本・136.6 MB | 7 本・127.5 MB | 0 本・+19.2 MB |
| 3 | 7 本・108.5 MB | 7 本・137.2 MB | 7 本・137.5 MB | 7 本・128.8 MB | 0 本・+20.3 MB |
| 4 | 7 本・109.2 MB | 7 本・136.4 MB | 7 本・137.0 MB | 7 本・128.3 MB | 0 本・+19.1 MB |
| 5 | 7 本・108.6 MB | 7 本・136.6 MB | 7 本・137.5 MB | 7 本・128.0 MB | 0 本・+19.4 MB |

判定: 合格。増えは最大で 0 本・27.6 MB で、許す幅（5 本・50 MB）の内に在る。2 回目から 4 回目のメモリは 120〜138 MB の間で上下し、回ごとに積み上がらない。

## 比べ: 直しを外した状態

`spine_harness_test_support.rs` の `finish_ui_task("emo-text", text_pump);` を `drop(text_pump);` に替えて 1 回走らせた。その後、行を元に戻した。

| 1 回目 | 2 回目 | 3 回目 | 4 回目 | 増え |
|---|---|---|---|---|
| 32 本・125.2 MB | 57 本・229.0 MB | 82 本・334.0 MB | 107 本・437.7 MB | +75 本・+312.5 MB |

D2D の参照の数は、全部の回で、片付けの後 9 だった。この測り方は、漏れが在れば増えとして出る。

## 使い捨てのコード

`crates/areka-session/src/spine_tests/gpu_release_tests.rs` の末尾に足して走らせ、その後で消した。

```rust
fn zz_sample() -> String {
    let script = format!(
        "$p=Get-Process -Id {}; \"$($p.Threads.Count) $([math]::Round($p.PrivateMemorySize64/1MB,1))\"",
        std::process::id()
    );
    let out = std::process::Command::new("powershell")
        .args(["-NoProfile", "-Command", &script])
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

#[test]
fn zz_repeat_four() {
    eprintln!("ZZ start threads_mb={}", zz_sample());
    for round in 1..=4 {
        std::thread::spawn(move || {
            let mut harness = SpineHarness::boot(r"\s[0]こんにちは\e");
            let refs = D2dRefs::of(&harness.world);
            harness.attach_all();
            let text_actor = ActorKey::from("0");
            let handle = harness.shiori_handle.clone();
            let calls = || handle.call_count();
            let mut now = 1;
            wait_until_paced("zz text", Progress::Count(&calls), || {
                harness.inject_dispatcher_tick(now);
                harness.pump_text();
                harness.present_text(dola::time::testing::at_ms(10_000));
                now += 10;
                harness.runtime.borrow().surface(&text_actor).is_some()
            })
            .unwrap_or_else(|failure| panic!("{failure}"));
            let before = refs.count();
            harness.shutdown_bounded();
            eprintln!("ZZ round {round} refs {before} -> {}", refs.count());
        })
        .join()
        .unwrap();
        eprintln!("ZZ round {round} threads_mb={}", zz_sample());
    }
}
```
