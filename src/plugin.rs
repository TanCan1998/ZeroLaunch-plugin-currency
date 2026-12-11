//! 汇率插件 —— 面板形态：搜索框输入 `汇率` / `hl` / `fx` 选中本插件后接管搜索窗。
//!
//! 数据流：
//! - 唤醒（无查询文本）→ `query()` 抓取汇率 → `CustomPanel`（`keep_search_bar=false`，
//!   即全页面面板）；
//! - 面板内每分钟 `host.query("__refresh__")` 拉一次最新汇率（插件侧另有 50 秒缓存，
//!   避免重复抓取），数据回来后面板只更新汇率，不动用户已输入的金额；
//! - 面板内加减币种走 `execute_action("set_codes")`（本会话临时列表，长期配置在设置页）；
//! - 按键契约：`Escape` 返回搜索（沉浸式面板的退出必须由插件声明，宿主不兜底）。

use std::sync::{Arc, Mutex};
use std::time::Instant;

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use zerolaunch_plugin_api::config::{
    ComponentCore, ComponentType, ConfigError, Configurable, FieldUiMetadata, SchemaKind,
    SchemaNode, SettingDefinition, WidgetHint,
};
use zerolaunch_plugin_api::{
    PanelInteraction, PanelKeyAction, PanelKeyBinding, Plugin, PluginContext, PluginError, Query,
    QueryResponse,
};
use zerolaunch_plugin_sdk_rust::{t_key, PluginApp};

use crate::currencies::{self, CURRENCIES};
use crate::rates::{RateService, RateTable};

/// 插件 id（与 `manifest.toml [plugin].id` 一致）。
const PLUGIN_ID: &str = "com.tanca.currency";

/// 面板类型标识。
const PANEL_TYPE: &str = "currency";

/// 面板刷新用的查询哨兵：面板内每分钟以此文本直调插件（走 `QueryChannel::Panel`，
/// 不改写宿主会话）。
const REFRESH_SENTINEL: &str = "__refresh__";

/// 汇率缓存有效期：略小于 60 秒的刷新周期，保证每分钟拿到的都是新抓取结果。
const CACHE_TTL_SECS: u64 = 50;

/// 单次抓取的整体超时（Yahoo 逐对并发，通常 1 秒内返回）。
const REQUEST_TIMEOUT_MS: u64 = 8000;

/// 持久化设置（键名与 `setting_schema()` 的 properties 一致）。
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Settings {
    /// 展示币种（顺序即面板行顺序，第一项为默认基准货币）。
    #[serde(default = "default_codes")]
    currencies: Vec<String>,
    /// 面板打开时是否自动刷新。
    #[serde(default = "default_refresh_enabled")]
    refresh_enabled: bool,
    /// 自动刷新周期（秒）。
    #[serde(default = "default_refresh_seconds")]
    refresh_seconds: u64,
}

fn default_codes() -> Vec<String> {
    currencies::DEFAULT_CODES
        .iter()
        .map(|code| code.to_string())
        .collect()
}

fn default_refresh_enabled() -> bool {
    true
}

fn default_refresh_seconds() -> u64 {
    60
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            currencies: default_codes(),
            refresh_enabled: default_refresh_enabled(),
            refresh_seconds: default_refresh_seconds(),
        }
    }
}

impl Settings {
    /// 归一化：未知币种过滤、去重、限量；刷新周期收敛到 30–3600 秒。
    fn normalize(mut self) -> Self {
        self.currencies = currencies::normalize_list(&self.currencies);
        self.refresh_seconds = self.refresh_seconds.clamp(30, 3600);
        self
    }
}

/// 一次抓取结果的缓存。
struct CachedTable {
    /// 缓存键（基准货币 + 币种列表）。
    key: String,
    /// 写入时刻。
    at: Instant,
    /// 汇率表。
    table: RateTable,
}

/// 插件内部可变状态（std Mutex，临界区内不做任何 await）。
struct Inner {
    /// 当前设置。
    settings: Settings,
    /// 本会话临时币种列表（面板内增删；重新打开面板时回到设置里的列表）。
    session_codes: Option<Vec<String>>,
    /// 汇率缓存。
    cache: Option<CachedTable>,
}

/// 汇率插件。
pub struct CurrencyPlugin {
    /// 组件级描述符。
    core: ComponentCore,
    /// 内部状态。
    inner: Mutex<Inner>,
    /// 汇率服务（懒加载）。
    service: Mutex<Option<Arc<RateService>>>,
}

impl CurrencyPlugin {
    /// 构造插件（组件文案经 `t_key` 本地化，需已 `init()` 预置插件 id）。
    fn new() -> Self {
        Self {
            core: ComponentCore::new(
                PLUGIN_ID.to_string(),
                t_key("name"),
                t_key("description"),
                ComponentType::Plugin,
                100,
            ),
            inner: Mutex::new(Inner {
                settings: Settings::default(),
                session_codes: None,
                cache: None,
            }),
            service: Mutex::new(None),
        }
    }

    /// 当前设置快照。
    fn settings_snapshot(&self) -> Settings {
        self.inner
            .lock()
            .map(|guard| guard.settings.clone())
            .unwrap_or_default()
    }

    /// 当前生效的币种列表（临时列表优先，否则用设置里的）。
    fn active_codes(&self) -> Vec<String> {
        match self.inner.lock() {
            Ok(guard) => guard
                .session_codes
                .clone()
                .unwrap_or_else(|| guard.settings.currencies.clone()),
            Err(_) => default_codes(),
        }
    }

    /// 汇率服务（首次使用时创建）。
    fn service(&self) -> Result<Arc<RateService>, String> {
        if let Ok(guard) = self.service.lock() {
            if let Some(service) = guard.as_ref() {
                return Ok(Arc::clone(service));
            }
        }
        let service = Arc::new(RateService::new(REQUEST_TIMEOUT_MS)?);
        if let Ok(mut guard) = self.service.lock() {
            *guard = Some(Arc::clone(&service));
        }
        Ok(service)
    }

    /// 读缓存（键不匹配或已过期返回 None）。
    fn cache_get(&self, key: &str) -> Option<RateTable> {
        let guard = self.inner.lock().ok()?;
        let cached = guard.cache.as_ref()?;
        if cached.key == key && cached.at.elapsed().as_secs() < CACHE_TTL_SECS {
            Some(cached.table.clone())
        } else {
            None
        }
    }

    /// 读任意时间点的缓存（键匹配即可，不看过期），用于刷新失败时「降级显示旧汇率」。
    fn cache_get_stale(&self, key: &str) -> Option<RateTable> {
        let guard = self.inner.lock().ok()?;
        let cached = guard.cache.as_ref()?;
        if cached.key == key {
            Some(cached.table.clone())
        } else {
            None
        }
    }

    /// 写缓存。
    fn cache_put(&self, key: String, table: &RateTable) {
        if let Ok(mut guard) = self.inner.lock() {
            guard.cache = Some(CachedTable {
                key,
                at: Instant::now(),
                table: table.clone(),
            });
        }
    }

    /// 设置本会话的临时币种列表。
    fn set_session_codes(&self, codes: Vec<String>) {
        if let Ok(mut guard) = self.inner.lock() {
            guard.session_codes = Some(currencies::normalize_list(&codes));
            guard.cache = None;
        }
    }

    /// 丢弃临时币种列表（回到设置里的列表）。
    fn reset_session_codes(&self) {
        if let Ok(mut guard) = self.inner.lock() {
            guard.session_codes = None;
            guard.cache = None;
        }
    }

    // ── 面板构造 ────────────────────────────────────────────────

    /// 统一的面板响应外壳（沉浸式：不保留搜索栏）。
    fn panel(data: Value) -> QueryResponse {
        QueryResponse::CustomPanel {
            panel_type: PANEL_TYPE.to_string(),
            data,
            actions: vec![],
            keep_search_bar: false,
        }
    }

    /// 面板数据里的「一门货币」条目。
    fn currency_json(
        code: &str,
        table: Option<&RateTable>,
        locale: &str,
    ) -> Value {
        let rate = table
            .and_then(|table| table.per_base.get(code).copied())
            .filter(|rate| *rate > 0.0);
        let live = table
            .map(|table| table.live.contains(code))
            .unwrap_or(false);
        json!({
            "code": code,
            "name": currencies::name_of(code, locale),
            "symbol": currencies::find(code).map(|c| c.symbol).unwrap_or(""),
            "flag": currencies::find(code).map(|c| c.flag).unwrap_or(""),
            "rate": rate,
            "live": live,
        })
    }

    /// 成功面板：汇率 + 币种元数据 + 刷新配置。
    fn ok_panel(
        table: &RateTable,
        codes: &[String],
        settings: &Settings,
        locale: &str,
        warning: Option<String>,
    ) -> QueryResponse {
        let source = if table.providers.is_empty() {
            t_key("sourceUnknown")
        } else {
            table.providers.join(" + ")
        };
        let data = json!({
            "status": "ok",
            "message": null,
            "warning": warning,
            "base": table.base,
            "updatedAt": table.updated_unix,
            "source": source,
            "autoRefresh": settings.refresh_enabled,
            "refreshSeconds": settings.refresh_seconds,
            "settingsCodes": settings.currencies,
            "currencies": codes
                .iter()
                .map(|code| Self::currency_json(code, Some(table), locale))
                .collect::<Vec<Value>>(),
            "allCurrencies": CURRENCIES
                .iter()
                .map(|currency| json!({
                    "code": currency.code,
                    "name": currencies::display_name(currency, locale),
                    "flag": currency.flag,
                }))
                .collect::<Vec<Value>>(),
        });
        Self::panel(data)
    }

    /// 失败面板：保留币种行（无汇率）便于用户直接点刷新，同时给出错误原因。
    fn error_panel(message: String, codes: &[String], settings: &Settings, locale: &str) -> QueryResponse {
        let data = json!({
            "status": "error",
            "message": message,
            "base": codes.first().cloned().unwrap_or_default(),
            "updatedAt": 0,
            "source": "",
            "autoRefresh": settings.refresh_enabled,
            "refreshSeconds": settings.refresh_seconds,
            "settingsCodes": settings.currencies,
            "currencies": codes
                .iter()
                .map(|code| Self::currency_json(code, None, locale))
                .collect::<Vec<Value>>(),
            "allCurrencies": CURRENCIES
                .iter()
                .map(|currency| json!({
                    "code": currency.code,
                    "name": currencies::display_name(currency, locale),
                    "flag": currency.flag,
                }))
                .collect::<Vec<Value>>(),
        });
        Self::panel(data)
    }
}

#[async_trait]
impl Configurable for CurrencyPlugin {
    fn core(&self) -> &ComponentCore {
        &self.core
    }

    /// 设置项：展示币种（多选）、自动刷新开关与周期。
    fn setting_schema(&self) -> Vec<SettingDefinition> {
        let code_values: Vec<String> = CURRENCIES.iter().map(|c| c.code.to_string()).collect();
        let code_labels: Vec<String> = CURRENCIES
            .iter()
            .map(|c| format!("{} · {}", c.code, c.zh))
            .collect();

        vec![
            SettingDefinition {
                key: "currencies".to_string(),
                schema: SchemaNode {
                    kind: SchemaKind::Array {
                        items: Box::new(SchemaNode {
                            kind: SchemaKind::String {
                                enum_values: code_values,
                                enum_labels: code_labels,
                                min_length: None,
                                max_length: None,
                                pattern: None,
                            },
                            default: None,
                        }),
                        item_widget: None,
                        min_items: Some(1),
                        max_items: Some(currencies::MAX_CODES),
                    },
                    default: Some(json!(default_codes())),
                },
                ui: FieldUiMetadata {
                    pointer: "/currencies".to_string(),
                    label: t_key("fields.currencies.label"),
                    description: t_key("fields.currencies.desc"),
                    note: Some(t_key("fields.currencies.note")),
                    sensitive: false,
                    group: Some(t_key("groups.basic")),
                    order: 0,
                    visible: true,
                    read_only: false,
                    visible_when: None,
                    widget: Some(WidgetHint::MultiSelect),
                    action: None,
                    detail_action: None,
                    drop: None,
                    link: None,
                },
            },
            SettingDefinition {
                key: "refresh_enabled".to_string(),
                schema: SchemaNode {
                    kind: SchemaKind::Boolean,
                    default: Some(json!(default_refresh_enabled())),
                },
                ui: FieldUiMetadata {
                    pointer: "/refresh_enabled".to_string(),
                    label: t_key("fields.refresh.label"),
                    description: t_key("fields.refresh.desc"),
                    note: None,
                    sensitive: false,
                    group: Some(t_key("groups.refresh")),
                    order: 1,
                    visible: true,
                    read_only: false,
                    visible_when: None,
                    widget: Some(WidgetHint::Toggle),
                    action: None,
                    detail_action: None,
                    drop: None,
                    link: None,
                },
            },
            SettingDefinition {
                key: "refresh_seconds".to_string(),
                schema: SchemaNode {
                    kind: SchemaKind::Integer {
                        minimum: Some(30),
                        maximum: Some(3600),
                        multiple_of: None,
                    },
                    default: Some(json!(default_refresh_seconds())),
                },
                ui: FieldUiMetadata {
                    pointer: "/refresh_seconds".to_string(),
                    label: t_key("fields.interval.label"),
                    description: t_key("fields.interval.desc"),
                    note: Some(t_key("fields.interval.note")),
                    sensitive: false,
                    group: Some(t_key("groups.refresh")),
                    order: 2,
                    visible: true,
                    read_only: false,
                    visible_when: None,
                    widget: Some(WidgetHint::Number),
                    action: None,
                    detail_action: None,
                    drop: None,
                    link: None,
                },
            },
        ]
    }

    fn get_settings(&self) -> Value {
        serde_json::to_value(self.settings_snapshot()).unwrap_or_else(|_| json!({}))
    }

    async fn apply_settings(&self, settings: Value) -> Result<(), ConfigError> {
        let parsed: Settings = serde_json::from_value(settings)
            .map_err(|e| ConfigError::ValidationFailed(format!("汇率设置格式错误：{e}")))?;
        let normalized = parsed.normalize();
        if let Ok(mut guard) = self.inner.lock() {
            guard.settings = normalized;
            // 设置变化后临时列表失效，缓存也一并丢弃
            guard.session_codes = None;
            guard.cache = None;
        }
        Ok(())
    }
}

#[async_trait]
impl Plugin for CurrencyPlugin {
    async fn init(
        &self,
        _ctx: &PluginContext,
        _handle: Option<Arc<zerolaunch_plugin_api::host::PluginHandle>>,
    ) -> Result<(), PluginError> {
        if let Err(error) = self.service() {
            tracing::warn!(error = %error, "汇率插件 HTTP 客户端初始化失败");
        }
        Ok(())
    }

    async fn query(&self, ctx: &PluginContext, query: &Query) -> Result<QueryResponse, PluginError> {
        let locale = ctx.locale.as_str();
        let raw = query.raw_query.trim().to_string();
        // 唤醒（无输入文本）即新一轮会话：清掉上次的临时币种列表
        if raw.is_empty() {
            self.reset_session_codes();
        }
        let is_refresh = raw == REFRESH_SENTINEL;

        let settings = self.settings_snapshot();
        let codes = self.active_codes();
        let base = codes.first().cloned().unwrap_or_else(|| "CNY".to_string());
        let cache_key = format!("{}|{}", base, codes.join(","));

        let cached = if is_refresh {
            None
        } else {
            self.cache_get(&cache_key)
        };
        if let Some(table) = cached {
            return Ok(Self::ok_panel(&table, &codes, &settings, locale, None));
        }

        let service = match self.service() {
            Ok(service) => service,
            Err(message) => return Ok(Self::error_panel(message, &codes, &settings, locale)),
        };
        match service.fetch(&base, &codes).await {
            Ok(table) => {
                tracing::info!(
                    base = %table.base,
                    codes = %codes.join(","),
                    providers = %table.providers.join(" + "),
                    "汇率已更新"
                );
                self.cache_put(cache_key, &table);
                Ok(Self::ok_panel(&table, &codes, &settings, locale, None))
            }
            Err(message) => {
                tracing::warn!(error = %message, "汇率抓取失败");
                // 刷新失败时不清空面板：能拿到上一次同币种组合的汇率就用它，
                // 只把失败原因放进 warning，用户仍可继续换算。
                match self.cache_get_stale(&cache_key) {
                    Some(stale) => Ok(Self::ok_panel(
                        &stale,
                        &codes,
                        &settings,
                        locale,
                        Some(format!("刷新失败，显示的是上次结果：{message}")),
                    )),                    None => Ok(Self::error_panel(message, &codes, &settings, locale)),
                }
            }
        }
    }

    /// 面板按键契约：只声明 `Escape`（返回搜索）；其余按键放行给面板内的输入框。
    fn interaction_policy(&self) -> PanelInteraction {
        PanelInteraction {
            bindings: vec![PanelKeyBinding {
                key: "Escape".to_string(),
                action: PanelKeyAction::GoBack,
            }],
            ..Default::default()
        }
    }

    async fn execute_action(
        &self,
        _ctx: &PluginContext,
        action_id: &str,
        payload: Value,
    ) -> Result<(), PluginError> {
        match action_id {
            // 面板刷新：清缓存即可，面板随后用 __refresh__ 直调 query 拿新数据
            "refresh" => {
                if let Ok(mut guard) = self.inner.lock() {
                    guard.cache = None;
                }
                Ok(())
            }
            // 本会话增删币种（临时）：codes 为完整的新列表
            "set_codes" => {
                let codes = payload
                    .get("codes")
                    .and_then(Value::as_array)
                    .ok_or_else(|| PluginError::ActionFailed("载荷缺少 codes".to_string()))?
                    .iter()
                    .filter_map(|code| code.as_str())
                    .map(str::to_string)
                    .collect::<Vec<String>>();
                self.set_session_codes(codes);
                Ok(())
            }
            // 回到设置里的币种列表
            "reset_codes" => {
                self.reset_session_codes();
                Ok(())
            }
            // 面板侧异常上报（面板渲染/刷新报错写进插件日志，便于定位）
            "debug_log" => {
                let message = payload
                    .get("message")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                tracing::error!("面板报错: {message}");
                Ok(())
            }
            other => Err(PluginError::ActionFailed(format!("未知动作：{other}"))),
        }
    }
}

/// 装配插件应用（骨架 `main()` 调用 `.run()`）。
pub fn app() -> PluginApp {
    PluginApp::new(CurrencyPlugin::new())
}
