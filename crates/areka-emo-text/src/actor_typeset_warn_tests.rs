//! # actor_typeset_warn_tests — 禁則とぶら下げの警告は登録口が書く（結線層・兄弟テスト）
//!
//! 読めない `line_break`・`hanging_punctuation` の警告の件数と文を、本体側・相方側の登録口と
//! 箱の表の受け取りで確かめる。有効な値の変化が登録し直しになることも見る。
//! 描画資源は触らない（`present_frame` を呼ばない）。

use areka_parsers::balloon::{BalloonModel, parse_str};
use bevy_ecs::entity::Entity;
use bevy_ecs::prelude::World;
use dola::cue::ActorKey;

use super::test_support::{box_layout, capture_checked, fake_resolver, spawn_reserved_slot};
use super::{TextLayerRuntime, TextSlotBinding};
use crate::state::TextLayerConfig;

const LINE_BREAK: &str = "未知の line_break 値のため anywhere として扱う（受理語彙: anywhere / loose / normal / strict）";
const HANGING: &str =
    "未知の hanging_punctuation 値のため none として扱う（受理語彙: none / allow-end）";

const IMAGE: (u32, u32) = (288, 203);
const HONTAI: &str = "0";
const AIKATA: &str = "1";

fn model(line_break: &str, hanging: &str) -> BalloonModel {
    parse_str(
        &format!("line_break,{line_break}\nhanging_punctuation,{hanging}\n"),
        None,
    )
}

/// 捕捉窓の中の全部の WARN の（文, 欄 `value`）。
fn warns<R>(f: impl FnOnce() -> R) -> (R, Vec<(String, String)>) {
    let (value, events) = capture_checked(f);
    let warns = events
        .iter()
        .filter(|e| e.level == tracing::Level::WARN)
        .map(|e| {
            let value = e.field_str("value").unwrap_or("（欄 value なし）");
            (e.message().to_owned(), value.to_owned())
        })
        .collect();
    (value, warns)
}

fn expected(notes: &[(&str, &str)]) -> Vec<(String, String)> {
    notes
        .iter()
        .map(|(message, value)| ((*message).to_owned(), (*value).to_owned()))
        .collect()
}

struct Fixture {
    world: World,
    rt: TextLayerRuntime,
    window: Entity,
    slot: Entity,
}

fn fixture() -> Fixture {
    let mut world = World::new();
    let (window, slot) = spawn_reserved_slot(&mut world);
    Fixture {
        world,
        rt: TextLayerRuntime::new(TextLayerConfig::default()),
        window,
        slot,
    }
}

impl Fixture {
    fn binding(&self, scale: f32) -> TextSlotBinding {
        let surface = (
            (IMAGE.0 as f32 * scale) as u32,
            (IMAGE.1 as f32 * scale) as u32,
        );
        TextSlotBinding::new(self.slot, self.window, scale, surface, IMAGE)
    }

    fn attach(&mut self, side: &str, model: &BalloonModel) -> Vec<(String, String)> {
        let binding = self.binding(1.0);
        warns(|| {
            self.rt
                .register_actor_binding(ActorKey::from(side), binding, model)
        })
        .1
    }

    /// 再追従の（登録し直したか, 警告）。
    fn refresh(
        &mut self,
        side: &str,
        scale: f32,
        model: &BalloonModel,
    ) -> (bool, Vec<(String, String)>) {
        let binding = self.binding(scale);
        warns(|| {
            self.rt
                .refresh_actor_binding(&ActorKey::from(side), binding, model)
        })
    }
}

#[test]
fn attaching_warns_once_per_unreadable_key_with_its_own_message() {
    for side in [HONTAI, AIKATA] {
        for (line_break, hanging, want) in [
            ("auto", "none", &[(LINE_BREAK, "auto")][..]),
            ("", "allow-end", &[(LINE_BREAK, "")]),
            ("strict", "first", &[(HANGING, "first")]),
            ("Normal", "", &[(LINE_BREAK, "Normal"), (HANGING, "")]),
            ("normal", "allow-end", &[]),
        ] {
            let notes = fixture().attach(side, &model(line_break, hanging));
            assert_eq!(
                notes,
                expected(want),
                "{side}: {line_break:?} / {hanging:?}"
            );
        }
        let notes = fixture().attach(side, &parse_str("", None));
        assert_eq!(notes, expected(&[]), "{side}: 書かれていない");
    }
}

/// 装着のし直し（バルーンの切り替え）は、同じ値でももう 1 件ずつ。
#[test]
fn re_attaching_the_same_unreadable_values_warns_again() {
    let mut f = fixture();
    let broken = model("auto", "first");
    let want = expected(&[(LINE_BREAK, "auto"), (HANGING, "first")]);
    assert_eq!(f.attach(HONTAI, &broken), want);
    assert_eq!(f.attach(HONTAI, &broken), want);
}

#[test]
fn refreshing_with_the_same_unreadable_values_adds_nothing() {
    let mut f = fixture();
    let broken = model("auto", "first");
    f.attach(HONTAI, &broken);

    assert_eq!(f.refresh(HONTAI, 1.0, &broken), (false, vec![]), "同じ入力");
    let moved = parse_str(
        "line_break,auto\nhanging_punctuation,first\nwindowposition.x,10\n",
        None,
    );
    assert_ne!(moved, broken, "前提: 入力が違う");
    assert_eq!(
        f.refresh(HONTAI, 1.0, &moved),
        (false, vec![]),
        "文字の層が読まないキーだけの変化"
    );
    assert_eq!(f.refresh(HONTAI, 2.0, &moved), (true, vec![]), "拡大率");
}

/// 別の読めない値は、変わったキーだけ 1 件。有効な値は既定のままなので登録し直さない。
#[test]
fn refreshing_with_another_unreadable_value_warns_for_the_changed_key_only() {
    let mut f = fixture();
    f.attach(HONTAI, &model("auto", "first"));
    for (line_break, hanging, want) in [
        ("STRICT", "first", (LINE_BREAK, "STRICT")),
        ("STRICT", "last", (HANGING, "last")),
    ] {
        let next = model(line_break, hanging);
        assert_eq!(
            f.refresh(HONTAI, 1.0, &next),
            (false, expected(&[want])),
            "{line_break} / {hanging}"
        );
        assert_eq!(f.refresh(HONTAI, 1.0, &next), (false, vec![]), "繰り返し");
    }
    // 拡大率と値が同時に変わる作り直しでも、変わったキーの 1 件だけ。
    assert_eq!(
        f.refresh(HONTAI, 2.0, &model("auto", "last")),
        (true, expected(&[(LINE_BREAK, "auto")]))
    );
}

/// 有効な値が変わると登録し直す。綴りだけの変化（書かない → 既定の値）では登録し直さない。
#[test]
fn a_changed_effective_value_registers_again() {
    let mut f = fixture();
    f.attach(HONTAI, &parse_str("", None));
    for (line_break, hanging, again) in [
        ("anywhere", "none", false),
        ("normal", "none", true),
        ("strict", "none", true),
        ("strict", "allow-end", true),
        ("strict", "allow-end", false),
        ("anywhere", "none", true),
    ] {
        assert_eq!(
            f.refresh(HONTAI, 1.0, &model(line_break, hanging)),
            (again, vec![]),
            "{line_break} / {hanging}"
        );
    }
}

#[test]
fn both_sides_warn_and_remember_independently() {
    let mut f = fixture();
    let broken = model("auto", "none");
    let want = expected(&[(LINE_BREAK, "auto")]);
    assert_eq!(f.attach(HONTAI, &broken), want);
    assert_eq!(f.attach(AIKATA, &broken), want, "相方側も自分の 1 件");

    let changed = model("first", "none");
    let want = expected(&[(LINE_BREAK, "first")]);
    assert_eq!(f.refresh(HONTAI, 1.0, &changed), (false, want.clone()));
    assert_eq!(
        f.refresh(AIKATA, 1.0, &broken),
        (false, vec![]),
        "相方側の値は変わっていない"
    );
    assert_eq!(f.refresh(AIKATA, 1.0, &changed), (false, want));
}

/// 箱の警告は受け取り 1 回につき名前ごとに 1 件（同じ名前が 2 つの絵に在っても増えない）。
#[test]
fn receiving_the_box_table_warns_once_per_box_name() {
    let layout = box_layout(concat!(
        "balloon.a\n{\nsize,100,50\nline_break,auto\nhanging_punctuation,first\n}\n",
        "balloon.b\n{\nsize,60,40\nline_break,Loose\n}\n",
        "balloon.c\n{\nsize,60,40\nline_break,normal\nhanging_punctuation,allow-end\n}\n",
        "surface0\n{\nelement1,balloon,a,0,0\nelement2,balloon,b,0,100\nelement3,balloon,c,0,150\n}\n",
        "surface1\n{\nelement1,balloon,a,30,40\n}\n",
    ));
    let mut f = fixture();
    for round in ["1 回目", "2 回目"] {
        let ((), notes) = warns(|| {
            f.rt.set_box_layout(&mut f.world, layout.clone(), fake_resolver(), vec![]);
        });
        assert_eq!(
            notes,
            expected(&[
                (LINE_BREAK, "auto"),
                (HANGING, "first"),
                (LINE_BREAK, "Loose")
            ]),
            "{round}"
        );
    }
}
