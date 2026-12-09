use core::hash::*;
use windows_numerics::*;

pub(crate) trait CalcHash {
    fn calc_hash<H: Hasher>(&self, state: &mut H);
}

#[inline]
fn f32_norm_bits(f: f32) -> u32 {
    if f == 0.0 { 0 } else { f.to_bits() }
}

impl CalcHash for f32 {
    #[inline]
    fn calc_hash<H: Hasher>(&self, state: &mut H) {
        f32_norm_bits(*self).hash(state);
    }
}

impl CalcHash for Vector2 {
    #[inline]
    fn calc_hash<H: Hasher>(&self, state: &mut H) {
        self.x.calc_hash(state);
        self.y.calc_hash(state);
    }
}

impl CalcHash for Matrix3x2 {
    #[inline]
    fn calc_hash<H: Hasher>(&self, state: &mut H) {
        self.m11.calc_hash(state);
        self.m12.calc_hash(state);
        self.m21.calc_hash(state);
        self.m22.calc_hash(state);
        self.m31.calc_hash(state);
        self.m32.calc_hash(state);
    }
}
