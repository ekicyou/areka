//! 描いている対象の道筋から引く、キーフレームの参照・動きの見分け・変形の中心。

use std::sync::Arc;

use super::issue::{Slot, TargetKind};
use crate::keyframe::{ElementKey, Length, LengthUnit, ShellKeyframes, TargetKeyframes};
use crate::origin::{PathStep, PicturePath};

/// 見分け。スコープの中で同じ終わらない動きかを比べる。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Place(Vec<PlaceStep>);

/// 見分けの 1 段。
#[derive(Clone, Debug, PartialEq, Eq)]
enum PlaceStep {
    /// element の固有名か、アニメーションの名前。
    Named(Arc<str>),
    Element(ElementKey),
    Animation(u32),
    /// 置かれたサーフェス。
    Part,
}

/// 描いている対象に当てた参照。
#[derive(Debug)]
pub(crate) struct Applied<'a> {
    /// 参照が書かれたサーフェスの番号。
    pub surface: u32,
    pub slot: Slot,
    pub kind: TargetKind,
    pub place: Place,
    pub keyframes: &'a TargetKeyframes,
}

/// 道筋の指す相手に当てた参照。無ければ `None`。
pub(crate) fn applied_at<'a>(shell: &'a ShellKeyframes, path: &PicturePath) -> Option<Applied<'a>> {
    let mut surface = path.root;
    let (mut slot, mut kind) = (Slot::Own, TargetKind::ShownSurface);
    let mut place = Vec::new();
    for step in &path.steps {
        let written = shell.surface(surface);
        let (unnamed, name) = match *step {
            PathStep::Element { number, nth } => {
                let key = ElementKey { number, nth };
                (slot, kind) = (Slot::Element(key), TargetKind::Element);
                let element = written.and_then(|written| written.elements.get(&key));
                (
                    PlaceStep::Element(key),
                    element.and_then(|one| one.name.as_ref()),
                )
            }
            PathStep::Animation(id) => {
                (slot, kind) = (Slot::Animation(id), TargetKind::Animation);
                let animation = written.and_then(|written| written.animations.get(&id));
                (
                    PlaceStep::Animation(id),
                    animation.and_then(|one| one.name.as_ref()),
                )
            }
            PathStep::Surface { id, .. } => {
                surface = id;
                (slot, kind) = (Slot::Own, TargetKind::PlacedSurface);
                (PlaceStep::Part, None)
            }
        };
        if name.is_some() {
            place.clear();
        }
        place.push(name.map_or(unnamed, |name| PlaceStep::Named(name.clone())));
    }

    let written = shell.surface(surface)?;
    let keyframes = match slot {
        Slot::Own => written.own.as_ref()?,
        Slot::Element(key) => &written.elements.get(&key)?.target,
        Slot::Animation(id) => &written.animations.get(&id)?.target,
    };
    (!keyframes.applied.is_empty()).then_some(Applied {
        surface,
        slot,
        kind,
        place: Place(place),
        keyframes,
    })
}

/// 範囲の左上から数えた変形の中心。
pub(crate) fn center_of(
    kind: TargetKind,
    origin: Option<&[Length; 2]>,
    (width, height): (u32, u32),
) -> (f64, f64) {
    let (width, height) = (f64::from(width), f64::from(height));
    let pixels = |length: Length, whole| match length.unit {
        LengthUnit::Px => length.value,
        LengthUnit::Ratio => length.value * whole,
        LengthUnit::Em => unreachable!("変形の中心は em を受けない"),
    };
    match (origin, kind) {
        (Some(&[x, y]), _) => (pixels(x, width), pixels(y, height)),
        (None, TargetKind::Element | TargetKind::Animation) => (width / 2.0, height / 2.0),
        (None, TargetKind::PlacedSurface | TargetKind::ShownSurface) => (width / 2.0, height),
    }
}

#[cfg(test)]
#[path = "place_tests.rs"]
mod tests;
