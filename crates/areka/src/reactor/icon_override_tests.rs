//! `reactor::icon_override` の決定論テスト。

use super::*;

const KEPT: Effect = Effect::Kept;
const REPLACED: Effect = Effect::Replaced;
const RESTORED: Effect = Effect::Restored;

fn script(picture: Option<&str>, text: Option<&str>) -> ScriptIcon {
    ScriptIcon {
        picture: picture.map(PathBuf::from),
        text: text.map(str::to_owned),
    }
}

fn set(picture: PictureChange, text: Option<&str>) -> IconChange {
    IconChange::Set {
        picture,
        text: text.map(str::to_owned),
    }
}

fn replace(path: &str) -> PictureChange {
    PictureChange::Replace(PathBuf::from(path))
}

fn own(tip: &str, image: Option<&str>) -> OwnIcon {
    OwnIcon {
        label: "sakura".to_owned(),
        dir: PathBuf::from("ghost"),
        tip: tip.to_owned(),
        image: image.map(PathBuf::from),
    }
}

fn restored(had: bool) -> Effect {
    if had { RESTORED } else { KEPT }
}

#[test]
fn apply_covers_every_combination() {
    for had_picture in [false, true] {
        for had_text in [false, true] {
            let old_picture = had_picture.then_some("old.png");
            let old_text = had_text.then_some("old");
            let cases = [
                (
                    set(PictureChange::Restore, None),
                    (None, old_text),
                    (restored(had_picture), KEPT),
                ),
                (
                    set(PictureChange::Restore, Some("new")),
                    (None, Some("new")),
                    (restored(had_picture), REPLACED),
                ),
                (
                    set(replace("new.png"), None),
                    (Some("new.png"), old_text),
                    (REPLACED, KEPT),
                ),
                (
                    set(replace("new.png"), Some("new")),
                    (Some("new.png"), Some("new")),
                    (REPLACED, REPLACED),
                ),
                (
                    IconChange::Reset,
                    (None, None),
                    (restored(had_picture), restored(had_text)),
                ),
            ];
            for (change, (picture, text), (picture_effect, text_effect)) in cases {
                let mut icon = script(old_picture, old_text);
                let applied = icon.apply(change.clone());
                let context = format!("{had_picture} {had_text} {change:?}");
                assert_eq!(icon, script(picture, text), "{context}");
                assert_eq!(
                    applied,
                    Applied {
                        picture: picture_effect,
                        text: text_effect
                    },
                    "{context}"
                );
                assert_eq!(
                    applied.changed(),
                    picture_effect != KEPT || text_effect != KEPT,
                    "{context}"
                );
                assert_eq!(
                    icon.is_empty(),
                    picture.is_none() && text.is_none(),
                    "{context}"
                );
            }
        }
    }
}

#[test]
fn replacing_with_the_same_path_counts_as_replaced() {
    let mut icon = script(Some("a.png"), None);
    let applied = icon.apply(set(replace("a.png"), None));
    assert_eq!(applied.picture, REPLACED);
    assert!(applied.changed());
}

#[test]
fn compose_picks_picture_and_text_separately() {
    let own = own("areka/sakura", Some("own.ico"));
    let cases = [
        (None, None, "areka/sakura", "own.ico"),
        (Some("new.png"), None, "areka/sakura", "new.png"),
        (None, Some("hello"), "hello", "own.ico"),
        (Some("new.png"), Some("hello"), "hello", "new.png"),
    ];
    for (picture, text, tip, image) in cases {
        let seat = SeatIcon {
            own: own.clone(),
            script: script(picture, text),
        };
        assert_eq!(
            compose(&seat.own, &seat.script),
            TrayIcon {
                label: "sakura".to_owned(),
                tip: tip.to_owned(),
                image: Some(PathBuf::from(image)),
            }
        );
    }
}

#[test]
fn override_stays_over_a_swapped_own_value_and_reset_reveals_it() {
    let minimized = own("minimized", Some("minimize.ico"));
    let mut icon = script(Some("new.png"), Some("hello"));
    let shown = compose(&minimized, &icon);
    assert_eq!(
        (shown.tip.as_str(), shown.image),
        ("hello", Some(PathBuf::from("new.png")))
    );

    icon.apply(IconChange::Reset);
    let shown = compose(&minimized, &icon);
    assert_eq!((shown.tip, shown.image), (minimized.tip, minimized.image));
}
