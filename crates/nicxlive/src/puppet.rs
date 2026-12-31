//! 読み込んだ Puppet の借用の読み口と、パラメータの表・パーツの表。

use std::collections::HashMap;

use nicxlive_sys::{
    NicxParamInfo, NicxPuppet, nicx_puppet_param_count, nicx_puppet_param_info,
    nicx_puppet_part_count, nicx_puppet_part_info,
};

use crate::error::{Error, Result, check, read_text};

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
}

/// Renderer が持つ Puppet の実体。shim のハンドルと、読み込みの直後に作って変えない表。
///
/// Dropping it does not unload the puppet; the renderer does that.
pub(crate) struct Puppet {
    handle: *mut NicxPuppet,
    params: Vec<ParamInfo>,
    /// The first key of each name.
    keys: HashMap<String, ParamKey>,
    parts: Vec<PartInfo>,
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

    pub(crate) fn handle(&self) -> *mut NicxPuppet {
        self.handle
    }
}

#[cfg(test)]
#[path = "puppet_tests.rs"]
mod tests;
