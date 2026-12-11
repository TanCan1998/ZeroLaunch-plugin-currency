//! 启动骨架：进程入口 + SDK 启动。
//!
//! 插件实现全部在 `src/plugin.rs`，货币目录在 `src/currencies.rs`，
//! 汇率抓取在 `src/rates.rs`。

mod currencies;
mod plugin;
mod rates;

fn main() {
    // 预置插件 id（宿主 spawn 时注入 ZEROLAUNCH_PLUGIN_ID），使组件构造阶段的
    // t_key() 可用——组件元数据构造早于 run() 握手。
    zerolaunch_plugin_sdk_rust::init();
    plugin::app().run();
}
