//! パラメータの表・更新・読み出し。

use nicxlive::{
    Error, ParamAxes, ParamKey, ParamState, ParamValue, PuppetMut, PuppetRef, Renderer,
    RendererConfig, Result,
};

use crate::common::{CountingHost, model, runtime_lock};

/// 1 軸のパラメータと 2 軸のパラメータを持つモデル。
const ARCH_CHAN: &str = "Arch Chan Model.inp";
const SCALAR: &str = "Eye:: Left:: Open";
const VEC2: &str = "Mouth:: Open / Emotion";

fn loaded(name: &str) -> Renderer<CountingHost> {
    let config = RendererConfig {
        viewport_width: 320,
        viewport_height: 240,
    };
    let mut renderer = Renderer::new(config, CountingHost::default()).unwrap();
    renderer.load_bytes(&model(name)).unwrap();
    renderer
}

fn states(puppet: PuppetRef<'_>) -> Vec<ParamState> {
    let params = puppet.params().iter();
    params.map(|p| puppet.value(p.key).unwrap()).collect()
}

/// nicxlive を呼ぶ前に、引数の誤りで断られたこと。shim の誤りは shim の関数の名前を持つ。
#[track_caller]
fn assert_refused<T: std::fmt::Debug>(result: Result<T>) {
    assert!(
        matches!(&result, Err(Error::InvalidArgument { what }) if !what.starts_with("nicx_")),
        "{result:?}"
    );
}

/// 鍵で動かす全部の口が断ること。
#[track_caller]
fn assert_key_refused(puppet: &mut PuppetMut<'_>, key: ParamKey) {
    assert_refused(puppet.as_ref().value(key));
    assert_refused(puppet.set(key, ParamValue::Scalar(0.5)));
    assert_refused(puppet.set(key, ParamValue::Vec2([0.5; 2])));
    assert_refused(puppet.set_x(key, 0.5));
    assert_refused(puppet.set_y(key, 0.5));
}

#[test]
fn every_parameter_is_moved_by_its_own_key() {
    let _lock = runtime_lock();
    let mut renderer = loaded(ARCH_CHAN);
    let mut puppet = renderer.puppet_mut().unwrap();
    let params = puppet.as_ref().params();
    let params = params.to_vec();
    let mut expected = states(puppet.as_ref());
    for (param, state) in params.iter().zip(&expected) {
        assert_eq!(state.value, param.default, "{}", param.name);
    }

    // The values are different for each parameter and outside every range. Only a tick changes `latest_internal`.
    for (number, (param, state)) in (100_u8..).zip(params.iter().zip(&mut expected)) {
        let x = f32::from(number) + 0.25;
        let value = match param.axes {
            ParamAxes::One => {
                state.value[0] = x;
                ParamValue::Scalar(x)
            }
            ParamAxes::Two => {
                state.value = [x, -x];
                ParamValue::Vec2(state.value)
            }
        };
        assert!(x > param.max[0]);
        puppet.set(param.key, value).unwrap();
    }
    assert_eq!(states(puppet.as_ref()), expected);
}

#[test]
fn name_moves_the_parameter_that_has_it() {
    let _lock = runtime_lock();
    let mut renderer = loaded(ARCH_CHAN);
    let mut puppet = renderer.puppet_mut().unwrap();
    let mut expected = states(puppet.as_ref());
    expected[5].value[0] = 0.25;
    expected[18].value = [-0.5, 0.75];
    puppet
        .set_by_name(SCALAR, ParamValue::Scalar(0.25))
        .unwrap();
    puppet
        .set_by_name(VEC2, ParamValue::Vec2([-0.5, 0.75]))
        .unwrap();
    assert_eq!(states(puppet.as_ref()), expected);

    let unknown = puppet.set_by_name("no such name", ParamValue::Scalar(0.5));
    assert!(matches!(
        unknown,
        Err(Error::UnknownParameter { name }) if name == "no such name"
    ));
    assert_eq!(states(puppet.as_ref()), expected);
}

#[test]
fn one_axis_leaves_the_other_as_it_is() {
    let _lock = runtime_lock();
    let mut renderer = loaded(ARCH_CHAN);
    let mut puppet = renderer.puppet_mut().unwrap();
    let vec2 = puppet.as_ref().param_key(VEC2).unwrap();
    let scalar = puppet.as_ref().param_key(SCALAR).unwrap();
    let value = |puppet: &PuppetMut<'_>, key: ParamKey| puppet.as_ref().value(key).unwrap().value;

    puppet.set(vec2, ParamValue::Vec2([-0.5, 0.75])).unwrap();
    puppet.set_x(vec2, 0.25).unwrap();
    assert_eq!(value(&puppet, vec2), [0.25, 0.75]);
    puppet.set_y(vec2, 0.5).unwrap();
    assert_eq!(value(&puppet, vec2), [0.25, 0.5]);

    let y = value(&puppet, scalar)[1];
    puppet.set_x(scalar, 0.75).unwrap();
    assert_eq!(value(&puppet, scalar), [0.75, y]);
}

#[test]
fn unfit_values_do_not_reach_nicxlive() {
    let _lock = runtime_lock();
    let mut renderer = loaded(ARCH_CHAN);
    let mut puppet = renderer.puppet_mut().unwrap();
    let vec2 = puppet.as_ref().param_key(VEC2).unwrap();
    let scalar = puppet.as_ref().param_key(SCALAR).unwrap();
    let before = states(puppet.as_ref());

    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert_refused(puppet.set(scalar, ParamValue::Scalar(bad)));
        assert_refused(puppet.set(vec2, ParamValue::Vec2([bad, 0.5])));
        assert_refused(puppet.set(vec2, ParamValue::Vec2([0.5, bad])));
        assert_refused(puppet.set_x(scalar, bad));
        assert_refused(puppet.set_x(vec2, bad));
        assert_refused(puppet.set_y(vec2, bad));
        assert_refused(puppet.set_by_name(SCALAR, ParamValue::Scalar(bad)));
        assert_refused(puppet.set_scale(bad, 1.0));
        assert_refused(puppet.set_scale(1.0, bad));
        assert_refused(puppet.set_translation(bad, 0.0));
        assert_refused(puppet.set_translation(0.0, bad));
    }
    assert_refused(puppet.set(scalar, ParamValue::Vec2([0.5; 2])));
    assert_refused(puppet.set_y(scalar, 0.5));
    assert_refused(puppet.set(vec2, ParamValue::Scalar(0.5)));
    assert_refused(puppet.set_by_name(VEC2, ParamValue::Scalar(0.5)));
    assert_eq!(states(puppet.as_ref()), before);
}

#[test]
fn key_of_another_puppet_is_refused() {
    let _lock = runtime_lock();
    let mut arch_chan = loaded(ARCH_CHAN);
    let aka = loaded("Aka.inx");
    let mut puppet = arch_chan.puppet_mut().unwrap();
    let before = states(puppet.as_ref());
    let foreign = aka.puppet().unwrap().params();
    // The last keys have an index that is out of range too.
    assert!(foreign.len() > before.len());
    for param in foreign {
        assert_key_refused(&mut puppet, param.key);
    }
    assert_eq!(states(puppet.as_ref()), before);
}

#[test]
fn key_fits_every_load_of_the_same_file() {
    let _lock = runtime_lock();
    let first = loaded(ARCH_CHAN);
    let mut second = loaded(ARCH_CHAN);
    let before = states(first.puppet().unwrap());
    let key = first.puppet().unwrap().param_key(VEC2).unwrap();

    let mut puppet = second.puppet_mut().unwrap();
    puppet.set_x(key, 0.5).unwrap();
    assert_eq!(puppet.as_ref().value(key).unwrap().value[0], 0.5);
    assert_eq!(states(first.puppet().unwrap()), before);

    second.unload().unwrap();
    let reloaded = second.load_bytes(&model(ARCH_CHAN)).unwrap();
    assert_eq!(states(reloaded.as_ref()), before);
}
