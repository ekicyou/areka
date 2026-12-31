//! 読み込んだ Puppet の借用の読み口と、パラメータの表・パーツの表。

use std::collections::HashMap;

use nicxlive_sys::{
    NICX_AXIS_X, NICX_AXIS_Y, NicxParamInfo, NicxParamValue, NicxPuppet, nicx_puppet_param_count,
    nicx_puppet_param_get, nicx_puppet_param_info, nicx_puppet_param_set, nicx_puppet_part_count,
    nicx_puppet_part_info,
};

use crate::error::{Error, Result, check, read_text};
use crate::gate::{Call, enter};

/// パラメータの表の 1 行。
#[derive(Clone, PartialEq, Debug)]
pub struct ParamInfo {
    /// 名前。
    ///
    /// Several parameters of a model can have the same one. Bytes that are not UTF-8 are replaced with U+FFFD.
    pub name: String,
    /// 鍵。
    pub key: ParamKey,
    /// 軸の数。
    pub axes: ParamAxes,
    /// X と Y の最小値。1 軸のパラメータは X だけを使う。
    pub min: [f32; 2],
    /// X と Y の最大値。1 軸のパラメータは X だけを使う。
    pub max: [f32; 2],
    /// X と Y の既定値。1 軸のパラメータは X だけを使う。
    pub default: [f32; 2],
}

/// パラメータの鍵。読み込んだ Puppet のパラメータ 1 つを、名前の照合なしで指す。
///
/// It is the place in the table and the UUID that nicxlive has for the parameter. A puppet refuses a key when
/// its parameter at that place has another UUID. So a key also works for another load of the same file, where
/// it means the same parameter, and for any puppet that has the same UUID at the same place.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ParamKey {
    index: usize,
    uuid: u32,
}

/// パラメータの軸の数。
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum ParamAxes {
    /// 1 軸（X だけ）。
    One,
    /// 2 軸（X と Y）。
    Two,
}

/// パラメータへ渡す値。軸の数と合う方を使う。
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum ParamValue {
    /// 1 軸のパラメータの値。
    Scalar(f32),
    /// 2 軸のパラメータの X と Y の値。
    Vec2([f32; 2]),
}

/// nicxlive が持つ、パラメータの今の値。1 軸のパラメータは X だけを使う。
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct ParamState {
    /// 今の値。更新がすぐ書き換え、モデル自身が動かすパラメータでは Tick も書き換える。
    ///
    /// Three things in a model can drive a parameter: physics, another parameter, and an automation. An automation
    /// writes this value only when the merge mode of the parameter is Forced.
    pub value: [f32; 2],
    /// 最後の Tick が変形に使った値。Tick だけが書き換える。
    pub latest_internal: [f32; 2],
}

/// パーツの番号。nicxlive のノードの UUID である。
///
/// It stays the same until the puppet is unloaded. Loading the same file again gives the same number only when
/// the file has a UUID for every node: nicxlive gives a node without one a random number at each load.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct PartId(pub u32);

/// パーツの表の 1 行。
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PartInfo {
    /// 番号。
    pub id: PartId,
    /// 名前。
    ///
    /// Several parts of a model can have the same one. Bytes that are not UTF-8 are replaced with U+FFFD.
    pub name: String,
}

/// 読み込んだ Puppet の、読むだけの借用。
///
/// It stays on the thread of its renderer, while the tables can go to another one:
///
/// ```
/// # use nicxlive::PuppetRef;
/// fn share(puppet: PuppetRef<'_>) {
///     let parts = puppet.parts();
///     std::thread::scope(|scope| {
///         scope.spawn(move || _ = parts.len());
///     });
/// }
/// ```
///
/// ```compile_fail,E0277
/// # use nicxlive::PuppetRef;
/// fn share(puppet: PuppetRef<'_>) {
///     std::thread::scope(|scope| {
///         scope.spawn(move || _ = puppet.parts().len());
///     });
/// }
/// ```
///
/// ```compile_fail,E0277
/// # use nicxlive::PuppetRef;
/// fn share(puppet: PuppetRef<'_>) {
///     std::thread::scope(|scope| {
///         scope.spawn(|| _ = &puppet);
///     });
/// }
/// ```
#[derive(Clone, Copy)]
pub struct PuppetRef<'a>(pub(crate) &'a Puppet);

impl<'a> PuppetRef<'a> {
    /// パラメータの表を、nicxlive が返した順で返す。
    pub fn params(&self) -> &'a [ParamInfo] {
        &self.0.params
    }

    /// 名前からパラメータの鍵を引く。同じ名前が 2 つ以上在れば、表で先に在る方を返す。
    ///
    /// # Errors
    ///
    /// [`Error::UnknownParameter`] for a name that is not in the table.
    pub fn param_key(&self, name: &str) -> Result<ParamKey> {
        self.0
            .keys
            .get(name)
            .copied()
            .ok_or_else(|| Error::UnknownParameter { name: name.into() })
    }

    /// パラメータの今の値を、nicxlive から読む。
    ///
    /// # Errors
    ///
    /// [`Error::InvalidArgument`] for a key of another puppet (see [`ParamKey`]), and [`Error::Reentrant`] inside
    /// a host callback or a command window. [`Error::Poisoned`] after a failure that leaves the renderer unusable.
    /// [`Error::Native`] or [`Error::Exception`] when nicxlive fails.
    pub fn value(&self, key: ParamKey) -> Result<ParamState> {
        let _call = self.0.enter("PuppetRef::value")?;
        self.0.axes(key)?;
        let mut state = NicxParamValue {
            value: [0.0; 2],
            latest_internal: [0.0; 2],
        };
        // SAFETY: the puppet is alive on this thread, and `state` is writable.
        let result = unsafe { nicx_puppet_param_get(self.0.handle, key.index, &mut state) };
        check("nicx_puppet_param_get", result)?;
        Ok(ParamState {
            value: state.value,
            latest_internal: state.latest_internal,
        })
    }

    /// パーツの表を、木をたどる順で返す。
    pub fn parts(&self) -> &'a [PartInfo] {
        &self.0.parts
    }

    /// 番号からパーツの名前を引く。表に無い番号は `None`。
    pub fn part_name(&self, id: PartId) -> Option<&'a str> {
        self.parts()
            .iter()
            .find(|part| part.id == id)
            .map(|part| part.name.as_str())
    }
}

/// 読み込んだ Puppet の、書ける借用。
///
/// The next tick uses the last value of each parameter, and the last scale and translation. But for a parameter
/// that the model itself drives, the tick can write its own value over the last one (see [`ParamState::value`]).
///
/// A parameter value outside the range of the table is neither refused nor clamped: nicxlive keeps it and gives
/// it back as it is, and deforms the puppet as at the nearest end of the range.
///
/// Every update gives [`Error::InvalidArgument`] for NaN and infinity, and [`Error::Reentrant`] inside a host
/// callback or a command window. After a failure that leaves the renderer unusable, it gives [`Error::Poisoned`].
/// An update that gives an error changes nothing.
///
/// It stays on the thread of its renderer:
///
/// ```compile_fail,E0277
/// # use nicxlive::PuppetMut;
/// fn share(puppet: PuppetMut<'_>) {
///     std::thread::scope(|scope| {
///         scope.spawn(move || _ = puppet.as_ref().parts().len());
///     });
/// }
/// ```
///
/// ```compile_fail,E0277
/// # use nicxlive::PuppetMut;
/// fn share(puppet: PuppetMut<'_>) {
///     std::thread::scope(|scope| {
///         scope.spawn(|| _ = &puppet);
///     });
/// }
/// ```
pub struct PuppetMut<'a>(pub(crate) &'a mut Puppet);

impl PuppetMut<'_> {
    /// 読むだけの借用を返す。
    pub fn as_ref(&self) -> PuppetRef<'_> {
        PuppetRef(self.0)
    }

    /// パラメータを鍵で動かす。
    ///
    /// # Errors
    ///
    /// [`Error::InvalidArgument`] for a key of another puppet (see [`ParamKey`]) and for a value that does not
    /// fit the number of axes. [`Error::Native`] or [`Error::Exception`] when nicxlive fails.
    pub fn set(&mut self, key: ParamKey, value: ParamValue) -> Result<()> {
        self.0.set("PuppetMut::set", key, value)
    }

    /// パラメータの X だけを鍵で動かす。1 軸のパラメータでは、値の全部である。
    ///
    /// Y stays as nicxlive has it now.
    ///
    /// # Errors
    ///
    /// The errors of [`set`](Self::set).
    pub fn set_x(&mut self, key: ParamKey, x: f32) -> Result<()> {
        let _call = self.0.enter("PuppetMut::set_x")?;
        self.0.axes(key)?;
        self.0.write(key, NICX_AXIS_X, [x, 0.0])
    }

    /// 2 軸のパラメータの Y だけを鍵で動かす。
    ///
    /// X stays as nicxlive has it now.
    ///
    /// # Errors
    ///
    /// The errors of [`set`](Self::set): a parameter with one axis does not fit.
    pub fn set_y(&mut self, key: ParamKey, y: f32) -> Result<()> {
        let _call = self.0.enter("PuppetMut::set_y")?;
        if self.0.axes(key)? != ParamAxes::Two {
            return Err(UNFIT_AXES);
        }
        self.0.write(key, NICX_AXIS_Y, [0.0, y])
    }

    /// パラメータを名前で動かす。同じ名前が 2 つ以上在れば、表で先に在る方を動かす。
    ///
    /// # Errors
    ///
    /// [`Error::UnknownParameter`] for a name that is not in the table. This check comes before all others, so also
    /// inside a host callback or a command window, and for NaN. Then the errors of [`set`](Self::set).
    pub fn set_by_name(&mut self, name: &str, value: ParamValue) -> Result<()> {
        let key = self.as_ref().param_key(name)?;
        self.0.set("PuppetMut::set_by_name", key, value)
    }

    /// パペット全体の拡大率を設定する。次の Tick から効く。
    ///
    /// A puppet that is loaded later does not take it over.
    ///
    /// # Errors
    ///
    /// Only those of every update (see [`PuppetMut`]).
    pub fn set_scale(&mut self, sx: f32, sy: f32) -> Result<()> {
        let _call = self.0.enter("PuppetMut::set_scale")?;
        self.0.scale = Some(finite([sx, sy])?);
        Ok(())
    }

    /// パペット全体の平行移動を設定する。次の Tick から効く。
    ///
    /// A puppet that is loaded later does not take it over.
    ///
    /// # Errors
    ///
    /// Only those of every update (see [`PuppetMut`]).
    pub fn set_translation(&mut self, tx: f32, ty: f32) -> Result<()> {
        let _call = self.0.enter("PuppetMut::set_translation")?;
        self.0.translation = Some(finite([tx, ty])?);
        Ok(())
    }
}

const UNFIT_AXES: Error = Error::InvalidArgument {
    what: "the value does not fit the number of axes of the parameter",
};

fn finite(value: [f32; 2]) -> Result<[f32; 2]> {
    if value.iter().all(|part| part.is_finite()) {
        Ok(value)
    } else {
        Err(Error::InvalidArgument {
            what: "the value must be finite",
        })
    }
}

/// Renderer が持つ Puppet の実体。shim のハンドルと、読み込みの直後に作って変えない表と、次の Tick へ預かる値。
///
/// Dropping it does not unload the puppet; the renderer does that.
pub(crate) struct Puppet {
    handle: *mut NicxPuppet,
    params: Vec<ParamInfo>,
    /// The first key of each name.
    keys: HashMap<String, ParamKey>,
    parts: Vec<PartInfo>,
    /// The scale for the next tick. nicxlive must get it right before that tick: between a tick and the emit,
    /// it would change only a part of the commands.
    pub(crate) scale: Option<[f32; 2]>,
    /// The translation for the next tick, kept for the same reason.
    pub(crate) translation: Option<[f32; 2]>,
    /// Set with the mark of the renderer: nicxlive must not get another call for this puppet but the clean-up.
    pub(crate) poisoned: bool,
}

impl Puppet {
    fn new(handle: *mut NicxPuppet, params: Vec<ParamInfo>, parts: Vec<PartInfo>) -> Self {
        let mut keys = HashMap::with_capacity(params.len());
        for param in &params {
            keys.entry(param.name.clone()).or_insert(param.key);
        }
        Self {
            handle,
            params,
            keys,
            parts,
            scale: None,
            translation: None,
            poisoned: false,
        }
    }

    /// 読み込んだばかりの Puppet から表を作る。
    ///
    /// # Safety
    ///
    /// `handle` is a living puppet of this thread.
    pub(crate) unsafe fn read(handle: *mut NicxPuppet) -> Result<Self> {
        let mut count = 0;
        // SAFETY: the puppet is alive, and `count` is writable.
        let result = unsafe { nicx_puppet_param_count(handle, &mut count) };
        check("nicx_puppet_param_count", result)?;
        let params = (0..count)
            .map(|index| {
                let mut info = NicxParamInfo {
                    uuid: 0,
                    is_vec2: 0,
                    min: [0.0; 2],
                    max: [0.0; 2],
                    defaults: [0.0; 2],
                };
                let name = read_text(|buffer, capacity, length| {
                    // SAFETY: the puppet is alive, the outputs are writable, and `buffer` is NULL with
                    // capacity 0 or has `capacity` bytes.
                    let result = unsafe {
                        nicx_puppet_param_info(handle, index, &mut info, buffer, capacity, length)
                    };
                    check("nicx_puppet_param_info", result)
                })?;
                Ok(ParamInfo {
                    name,
                    key: ParamKey {
                        index,
                        uuid: info.uuid,
                    },
                    axes: if info.is_vec2 == 0 {
                        ParamAxes::One
                    } else {
                        ParamAxes::Two
                    },
                    min: info.min,
                    max: info.max,
                    default: info.defaults,
                })
            })
            .collect::<Result<_>>()?;

        // SAFETY: as above.
        let result = unsafe { nicx_puppet_part_count(handle, &mut count) };
        check("nicx_puppet_part_count", result)?;
        let parts = (0..count)
            .map(|index| {
                let mut id = 0;
                let name = read_text(|buffer, capacity, length| {
                    // SAFETY: as for the parameters.
                    let result = unsafe {
                        nicx_puppet_part_info(handle, index, &mut id, buffer, capacity, length)
                    };
                    check("nicx_puppet_part_info", result)
                })?;
                Ok(PartInfo {
                    id: PartId(id),
                    name,
                })
            })
            .collect::<Result<_>>()?;
        Ok(Self::new(handle, params, parts))
    }

    /// この Puppet の操作の入口。
    fn enter(&self, op: &'static str) -> Result<Call> {
        let call = enter(op)?;
        if self.poisoned {
            return Err(Error::Poisoned);
        }
        Ok(call)
    }

    /// 鍵が指すパラメータの軸の数。別の Puppet の鍵は断る。
    fn axes(&self, key: ParamKey) -> Result<ParamAxes> {
        match self.params.get(key.index) {
            Some(param) if param.key == key => Ok(param.axes),
            _ => Err(Error::InvalidArgument {
                what: "the key belongs to another puppet",
            }),
        }
    }

    fn set(&mut self, op: &'static str, key: ParamKey, value: ParamValue) -> Result<()> {
        let _call = self.enter(op)?;
        let (axes, value) = match (self.axes(key)?, value) {
            (ParamAxes::One, ParamValue::Scalar(x)) => (NICX_AXIS_X, [x, 0.0]),
            (ParamAxes::Two, ParamValue::Vec2(value)) => (NICX_AXIS_X | NICX_AXIS_Y, value),
            _ => return Err(UNFIT_AXES),
        };
        self.write(key, axes, value)
    }

    /// `axes` の軸だけを書く。ほかの軸の値は使わない。
    ///
    /// Call it inside a [`Call`], with a key and axes that were checked.
    fn write(&mut self, key: ParamKey, axes: u32, value: [f32; 2]) -> Result<()> {
        let [x, y] = finite(value)?;
        // SAFETY: the puppet is alive on this thread.
        let result = unsafe { nicx_puppet_param_set(self.handle, key.index, axes, x, y) };
        check("nicx_puppet_param_set", result)
    }

    pub(crate) fn handle(&self) -> *mut NicxPuppet {
        self.handle
    }
}

#[cfg(test)]
#[path = "puppet_tests.rs"]
mod tests;
