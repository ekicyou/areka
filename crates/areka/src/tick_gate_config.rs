//! tick の門を起動時に入れる口と、それを上書きする読み口（`AREKA_TICK_GATE`）。
//!
//! # 何のためか
//!
//! tick の門（wintf の `EcsWorld::decide_tick`）は「見た目が 1 画素も変わらない画面更新
//! では 13 本のスケジュールを回さない」仕組みで、wintf の既定は無効である。areka は
//! 組み立てで有効にする（[`TICK_GATE_DEFAULT`]）。環境変数は、ON と OFF を交互に走らせて
//! 比べる切り替え口であり、「有効にしたら様子がおかしい」ときに元へ戻せる安全弁でもある。
//!
//! # 読み方
//!
//! - `AREKA_TICK_GATE=1` / `true` / `on` → 門を**有効**にする
//! - `AREKA_TICK_GATE=0` / `false` / `off` → 門を**無効**にする
//! - 未設定・空 → areka の既定（有効）
//! - 表に無い綴り → areka の既定（有効）＋ `warn!` を 1 行残す
//!
//! 大文字小文字は区別せず、前後の空白は落とす。黙って倒す経路は 1 本も無い——
//! 読み解けたかどうかに関わらず、効いた値を `info!` で 1 行残す。

use tracing::{info, warn};
use wintf::ecs::world::{EcsWorld, TickWaker};

/// 門の既定を上書きする環境変数の名前（`AREKA_` 冠）。
pub const TICK_GATE_ENV: &str = "AREKA_TICK_GATE";

/// 環境変数の指定が無いときに areka が入れる門の値。
pub const TICK_GATE_DEFAULT: bool = true;

/// 環境変数の値を読み解いた結果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TickGateSetting {
    /// 未設定・空・空白のみ——指定なし（既定を動かさない）。
    Unset,
    /// 表に無い綴り——指定として扱わない（既定を動かさず、呼び出し側が `warn!` を残す）。
    Unknown,
    /// 明示の指定。
    Set(bool),
}

/// 環境変数の値を読み解く純関数（環境そのものには触らない）。
pub fn parse_tick_gate(value: Option<&str>) -> TickGateSetting {
    let Some(raw) = value else {
        return TickGateSetting::Unset;
    };
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return TickGateSetting::Unset;
    }
    match trimmed.to_ascii_lowercase().as_str() {
        "1" | "true" | "on" => TickGateSetting::Set(true),
        "0" | "false" | "off" => TickGateSetting::Set(false),
        _ => TickGateSetting::Unknown,
    }
}

/// 背景のエンジン（kanade・sylphya・mcp）が線へ届けた後に次の刻みを起こすフックを導入する。
///
/// それらは wintf に依存できないので、`areka-actor` の配送の呼ばれ口へ wintf の起こし口を結ぶ。
/// 導入できたら `true`、既に導入済みなら `false`（`areka-actor` 側が `warn!` を残す）。
pub fn install_delivery_wake() -> bool {
    areka_actor::install_delivery_hook(wake_next_tick).is_ok()
}

fn wake_next_tick() {
    TickWaker::new().wake();
}

/// 読み解いた指定から、効かせる門の値を決める純関数（指定が無ければ [`TICK_GATE_DEFAULT`]）。
pub fn gate_for(setting: TickGateSetting) -> bool {
    match setting {
        TickGateSetting::Set(enabled) => enabled,
        TickGateSetting::Unset | TickGateSetting::Unknown => TICK_GATE_DEFAULT,
    }
}

/// 環境変数を 1 度読み、門を入れるかを決めて World に据える（起動時に 1 回）。
///
/// 効いた値を必ず 1 行残す——「設定したのに効いていない」をログだけで切り分けられるように
/// するためである。
pub fn apply(world: &mut EcsWorld) {
    let raw = std::env::var_os(TICK_GATE_ENV);
    // 不正な UTF-16 を含む値は読み解けないので、表に無い綴りと同じ扱いにする。
    let raw_str = raw.as_ref().and_then(|v| v.to_str());
    let setting = match raw.as_ref() {
        Some(_) if raw_str.is_none() => TickGateSetting::Unknown,
        _ => parse_tick_gate(raw_str),
    };

    if let TickGateSetting::Unknown = setting {
        warn!(
            "[tick_gate_config] {TICK_GATE_ENV} の値 `{}` は読み解けません（1|true|on / 0|false|off）。既定のまま続行します",
            raw_str.unwrap_or("<非 UTF-8>")
        );
    }
    world.set_tick_gate(gate_for(setting));

    info!(
        "[tick_gate_config] {TICK_GATE_ENV}={} -> gate={}",
        raw_str.unwrap_or("unset"),
        world.tick_gate_enabled()
    );
}

#[cfg(test)]
#[path = "tick_gate_config_tests.rs"]
mod tests;

// 旗を立てる側（areka の生産者）が現に在るかの字面検査。wintf 側の同種の検査は別クレートの
// ファイルを読めないため、areka の分はこちらが受け持つ。
#[cfg(test)]
#[path = "tick_gate_config_producers_tests.rs"]
mod producers_tests;
