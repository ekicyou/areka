//! strict の再生が残す記録が、`check_script` の診断と同じ物差しの写しであること。

use areka_parsers::sakura::parse_noted;
use areka_runtime::strict_judges::ArekaStrictJudges;
use areka_session::log_history::FieldText;
use areka_session::strict_replay_test_support::{Rec, facts, replay};

use super::diagnose;

/// 台本を strict で再生し、残った strict の記録を順に返す（記録の捕捉だけをここで包む）。
fn play(script: &str) -> Vec<Rec> {
    let ((), events) = log_capture_kit::capture(|| replay(script));
    events
        .iter()
        .filter_map(|ev| {
            let fields = ev.fields.iter().map(|(name, v)| FieldText {
                name,
                debug: &v.debug,
                raw: v.str_raw.as_deref(),
            });
            Rec::read(script, ev.level, &ev.target, fields)
        })
        .collect()
}

/// 誤りを複数含む台本で、記録の種類・位置・綴り・文面・順が `check_script` の診断と同じ。
#[test]
fn records_match_check_script_diagnostics() {
    let script = r"\s[99999]あ\x\![nosuch]\b[99]\f[sub,1]\_w[abc]い\_u[0]\s[-2]\_a[x]う\_a[y]え\_a\![set,choicetimeout,abc]\f[colour,red]\_a";
    let want: Vec<(String, usize, usize, String, String)> = diagnose(
        script,
        &parse_noted(script),
        &ArekaStrictJudges::canonical(),
        Some(&facts()),
    )
    .into_iter()
    .map(|d| {
        (
            d.kind.as_str().into(),
            d.start,
            d.end,
            d.text,
            d.message.into(),
        )
    })
    .collect();
    assert!(want.len() >= 8, "誤りを複数含む: {want:?}");
    let got: Vec<(String, usize, usize, String, String)> = play(script)
        .into_iter()
        .map(|r| (r.kind, r.start, r.end, r.text, r.message))
        .collect();
    assert_eq!(got, want);
}
