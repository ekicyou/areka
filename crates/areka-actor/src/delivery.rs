//! 配送の知らせ: 受け手が汲みに来る線へ値を届けた後に呼ばれる呼ばれ口。
//!
//! 受け手の側（UI スレッドの刻み）は、何も届いていない間は汲みに来ないことがある。本クレートと
//! その利用者（kanade・sylphya・mcp）は受け手を起こす手段（wintf）に依存できないので、届けた
//! 事実だけをこの呼ばれ口で伝え、何をするかは両方を知る統合側（実行体 `areka`）が 1 か所で決める。

use std::sync::OnceLock;

/// 値を届けた後に呼ばれるフック（どの線へ届けたかは渡さない）。
pub type DeliveryHook = fn();

/// フックが既に導入済みだったことを表すエラー（最初の導入だけが効く）。
#[derive(Debug, thiserror::Error)]
#[error("delivery hook is already installed")]
pub struct DeliveryHookAlreadyInstalled;

static DELIVERY_HOOK: OnceLock<DeliveryHook> = OnceLock::new();

/// 配送フックを導入する（プロセスに 1 度きり・最初の導入が勝つ）。
///
/// 2 度目以降は導入されず [`DeliveryHookAlreadyInstalled`] を返し、`warn!` を 1 件残す。
pub fn install_delivery_hook(hook: DeliveryHook) -> Result<(), DeliveryHookAlreadyInstalled> {
    DELIVERY_HOOK.set(hook).map_err(|_| {
        tracing::warn!("[actor] delivery hook is already installed; keeping the first one");
        DeliveryHookAlreadyInstalled
    })
}

/// 値を届けたことを知らせる（未導入なら何もしない）。
pub fn delivered() {
    if let Some(hook) = DELIVERY_HOOK.get() {
        hook();
    }
}

#[cfg(test)]
#[path = "delivery_tests.rs"]
mod tests;
