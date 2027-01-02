pub(super) mod builder;
#[cfg(test)]
mod builder_opacity_tests;
#[cfg(test)]
mod builder_segment_tests;
#[cfg(test)]
mod builder_sheet_tests;
#[cfg(test)]
mod builder_tests;
mod clip_geometry;
pub mod command;
pub(crate) mod diff;
#[cfg(test)]
mod diff_tests;
mod emit;
#[cfg(test)]
mod emit_blend_tests;
mod emit_dissolve;
#[cfg(test)]
mod emit_dissolve_sheet_tests;
#[cfg(test)]
mod emit_dissolve_tests;
#[cfg(test)]
mod emit_group_outer_layer_tests;
#[cfg(test)]
mod emit_group_sampling_tests;
#[cfg(test)]
mod emit_group_tests;
#[cfg(test)]
mod emit_group_work_tests;
#[cfg(test)]
mod emit_layer_tests;
#[cfg(test)]
mod emit_placement_tests;
#[cfg(test)]
mod emit_precision_tests;
#[cfg(test)]
mod emit_promotion_tests;
mod emit_read;
#[cfg(test)]
mod emit_read_layer_tests;
#[cfg(test)]
mod emit_read_tests;
pub(crate) use emit::{GroupWork, emit, emit_within};
#[cfg(test)]
pub(crate) mod emit_test_support;
#[cfg(test)]
mod emit_tests;
