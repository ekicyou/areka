use std::ptr::null_mut;

use super::*;

fn param(name: &str, index: usize, uuid: u32) -> ParamInfo {
    ParamInfo {
        name: name.into(),
        key: ParamKey { index, uuid },
        axes: ParamAxes::One,
        min: [0.0; 2],
        max: [1.0; 2],
        default: [0.0; 2],
    }
}

fn part(name: &str, id: u32) -> PartInfo {
    PartInfo {
        id: PartId(id),
        name: name.into(),
    }
}

#[test]
fn repeated_names_point_to_the_first_and_keep_every_row() {
    let params = [
        param("Eye", 0, 70),
        param("Mouth", 1, 50),
        param("Eye", 2, 60),
        param("Eye", 3, 40),
    ];
    let parts = [part("Hair", 9), part("Hair", 3), part("Face", 5)];
    let mut puppet = Puppet::new(null_mut(), params.to_vec(), parts.to_vec());
    let puppet = PuppetMut(&mut puppet);
    let puppet = puppet.as_ref();

    assert_eq!(puppet.params(), params);
    assert_eq!(puppet.param_key("Eye").unwrap(), params[0].key);
    assert_eq!(puppet.param_key("Mouth").unwrap(), params[1].key);
    for name in ["eye", ""] {
        assert!(matches!(
            puppet.param_key(name),
            Err(Error::UnknownParameter { name: unknown }) if unknown == name
        ));
    }

    assert_eq!(puppet.parts(), parts);
    for part in &parts {
        assert_eq!(puppet.part_name(part.id), Some(part.name.as_str()));
    }
    assert_eq!(puppet.part_name(PartId(4)), None);
}

#[test]
fn last_scale_and_translation_are_kept() {
    let mut puppet = Puppet::new(null_mut(), vec![], vec![]);
    assert_eq!((puppet.scale, puppet.translation), (None, None));

    PuppetMut(&mut puppet).set_scale(9.0, 9.0).unwrap();
    PuppetMut(&mut puppet).set_scale(2.0, 3.0).unwrap();
    assert_eq!((puppet.scale, puppet.translation), (Some([2.0, 3.0]), None));
    PuppetMut(&mut puppet).set_translation(-4.0, 5.0).unwrap();

    PuppetMut(&mut puppet).set_scale(1.0, f32::NAN).unwrap_err();
    PuppetMut(&mut puppet)
        .set_translation(f32::INFINITY, 1.0)
        .unwrap_err();
    assert_eq!(puppet.scale, Some([2.0, 3.0]));
    assert_eq!(puppet.translation, Some([-4.0, 5.0]));
}

#[test]
fn updates_and_reads_are_refused_inside_a_call_and_when_poisoned() {
    fn results(puppet: &mut Puppet, key: ParamKey) -> [Result<()>; 7] {
        let mut borrowed = PuppetMut(puppet);
        [
            borrowed.as_ref().value(key).map(drop),
            borrowed.set(key, ParamValue::Scalar(1.0)),
            borrowed.set_x(key, 1.0),
            borrowed.set_y(key, 1.0),
            borrowed.set_by_name("Eye", ParamValue::Scalar(1.0)),
            borrowed.set_scale(2.0, 2.0),
            borrowed.set_translation(2.0, 2.0),
        ]
    }

    let row = param("Eye", 0, 70);
    let key = row.key;
    let mut puppet = Puppet::new(null_mut(), vec![row], vec![]);
    let call = enter("outer").unwrap();
    for result in results(&mut puppet, key) {
        assert!(matches!(result, Err(Error::Reentrant { .. })), "{result:?}");
    }
    drop(call);
    puppet.poisoned = true;
    for result in results(&mut puppet, key) {
        assert!(matches!(result, Err(Error::Poisoned)), "{result:?}");
    }
    assert_eq!((puppet.scale, puppet.translation), (None, None));
}
