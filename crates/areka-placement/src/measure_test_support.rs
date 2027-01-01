//! `areka-runtime` のテスト（`assets_measure_bake_*`）が呼ぶ私有の 2 つの関数へそのまま渡す口。
//! `test-support` のときだけ立ち、本番の可視性は変えない。

use std::path::Path;

use areka_emo_atlas::ElementDecoder;
use areka_emo_present::shell_locator::ShellSource;

use crate::descript_window_keys::DefaultSurfaces;
use crate::error::PlacementError;
use crate::resolver::ScopeInput;

/// [`super::measure_with_reader`] へ、相手を探さない対象で渡す。
pub fn measure_with_reader(
    reader: &impl ElementDecoder,
    shell_dir: &Path,
    balloon_root: &Path,
    scope_ids: &[usize],
    default_surfaces: &DefaultSurfaces,
) -> Result<Vec<ScopeInput>, PlacementError> {
    let shell = ShellSource::without_lenders(shell_dir);
    super::measure_with_reader(reader, &shell, balloon_root, scope_ids, default_surfaces)
}

/// [`super::measure_baked`] へ、相手を探さない対象で渡す。
pub fn measure_baked(
    decoder: &impl ElementDecoder,
    shell_dir: &Path,
    balloon_root: &Path,
    scope_ids: &[usize],
    default_surfaces: &DefaultSurfaces,
) -> Result<Vec<ScopeInput>, PlacementError> {
    super::measure_baked(
        decoder,
        &ShellSource::without_lenders(shell_dir),
        balloon_root,
        scope_ids,
        default_surfaces,
    )
}
