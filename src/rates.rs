//! 汇率抓取 —— 三个免费、免 Key 数据源，按「实时优先、覆盖兜底」合并：
//!
//! 1. `Yahoo Finance chart`：按货币对逐个取 `regularMarketPrice`，分钟级更新（真实时）；
//! 2. `open.er-api.com`：一次拿全 160+ 币种，日更（覆盖面兜底）；
//! 3. `currency-api`（pages.dev / jsDelivr）：同样日更，作为第二兜底。
//!
//! 统一口径：`per_base[code] = 1 单位基准货币可兑换的 code 数量`。

use std::collections::{HashMap, HashSet};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::Value;

/// 伪装成常规桌面浏览器（Yahoo 对空 UA 会直接 403）。
const BROWSER_UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 \
     (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36 Edg/131.0.0.0";

/// 一次抓取得到的汇率表。
#[derive(Debug, Clone)]
pub struct RateTable {
    /// 基准货币码（大写）。
    pub base: String,
    /// 1 单位基准货币 = N 单位该货币。
    pub per_base: HashMap<String, f64>,
    /// 来自实时源（Yahoo）的货币码集合。
    pub live: HashSet<String>,
    /// 本次用到的数据源展示名（去重、按优先级）。
    pub providers: Vec<String>,
    /// 行情时间（unix 秒，取各源最大值）。
    pub updated_unix: i64,
}

/// 汇率抓取服务（复用一个 HTTP 客户端）。
pub struct RateService {
    client: reqwest::Client,
}

impl RateService {
    /// 创建服务；`timeout_ms` 为单次请求超时。
    pub fn new(timeout_ms: u64) -> Result<Self, String> {
        let client = reqwest::Client::builder()
            .user_agent(BROWSER_UA)
            .timeout(Duration::from_millis(timeout_ms.clamp(1000, 60_000)))
            .build()
            .map_err(|e| format!("HTTP 客户端初始化失败：{e}"))?;
        Ok(Self { client })
    }

    /// 抓取 `base` 相对 `codes` 的汇率表（`codes` 不含 `base` 时也无妨）。
    ///
    /// 返回：合并后的汇率表；全部数据源都失败时返回错误（错误里带各源失败原因）。
    pub async fn fetch(&self, base: &str, codes: &[String]) -> Result<RateTable, String> {
        let base = base.trim().to_uppercase();
        let wanted: Vec<String> = codes
            .iter()
            .map(|code| code.trim().to_uppercase())
            .filter(|code| !code.is_empty() && *code != base)
            .collect();

        let mut per_base: HashMap<String, f64> = HashMap::new();
        per_base.insert(base.clone(), 1.0);
        let mut live: HashSet<String> = HashSet::new();
        let mut providers: Vec<String> = Vec::new();
        let mut updated_unix: i64 = 0;
        let mut errors: Vec<String> = Vec::new();

        if !wanted.is_empty() {
            // 1) Yahoo 实时
            let (rates, market_time, yahoo_errors) = self.yahoo_pairs(&base, &wanted).await;
            if !rates.is_empty() {
                providers.push("Yahoo 实时".to_string());
                updated_unix = market_time;
                for (code, rate) in rates {
                    live.insert(code.clone());
                    per_base.insert(code, rate);
                }
            }
            errors.extend(yahoo_errors);
        }

        // 2) exchangerate-api 日更（补 Yahoo 缺失的币种）
        let mut missing: Vec<String> = wanted
            .iter()
            .filter(|code| !per_base.contains_key(*code))
            .cloned()
            .collect();
        if !missing.is_empty() {
            match self.erapi(&base).await {
                Ok((rates, time)) => {
                    let mut used = false;
                    for code in &missing {
                        if let Some(rate) = rates.get(code) {
                            if *rate > 0.0 {
                                per_base.insert(code.clone(), *rate);
                                used = true;
                            }
                        }
                    }
                    if used {
                        providers.push("exchangerate-api 日更".to_string());
                        if updated_unix == 0 {
                            updated_unix = time;
                        }
                    }
                    missing.retain(|code| !per_base.contains_key(code));
                }
                Err(error) => errors.push(format!("exchangerate-api：{error}")),
            }
        }

        // 3) currency-api 日更（第二兜底）
        if !missing.is_empty() {
            match self.currency_api(&base).await {
                Ok(rates) => {
                    let mut used = false;
                    for code in &missing {
                        if let Some(rate) = rates.get(code) {
                            if *rate > 0.0 {
                                per_base.insert(code.clone(), *rate);
                                used = true;
                            }
                        }
                    }
                    if used {
                        providers.push("currency-api 日更".to_string());
                    }
                }
                Err(error) => errors.push(format!("currency-api：{error}")),
            }
        }

        if per_base.len() <= 1 && !wanted.is_empty() {
            return Err(if errors.is_empty() {
                "汇率接口没有返回可用数据".to_string()
            } else {
                format!("汇率获取失败：{}", errors.join("；"))
            });
        }
        if updated_unix == 0 {
            updated_unix = now_unix();
        }

        Ok(RateTable {
            base,
            per_base,
            live,
            providers,
            updated_unix,
        })
    }

    /// Yahoo 按货币对逐个取实时报价，返回 `(code → 1 base = N code, 行情时间, 失败原因)`。
    async fn yahoo_pairs(
        &self,
        base: &str,
        codes: &[String],
    ) -> (HashMap<String, f64>, i64, Vec<String>) {
        let mut rates: HashMap<String, f64> = HashMap::new();
        let mut errors: Vec<String> = Vec::new();
        let mut market_time: i64 = 0;
        let mut tasks: tokio::task::JoinSet<Result<(String, f64, i64), String>> =
            tokio::task::JoinSet::new();

        for code in codes {
            let client = self.client.clone();
            let base = base.to_string();
            let code = code.clone();
            tasks.spawn(async move {
                // Yahoo 货币对符号：<外币><基准>=X，报价含义是「1 外币 = N 基准」
                let pair = format!("{code}{base}=X");
                let url = format!(
                    "https://query1.finance.yahoo.com/v8/finance/chart/{pair}?interval=1d&range=1d"
                );
                let response = client
                    .get(&url)
                    .header(reqwest::header::ACCEPT, "application/json")
                    .send()
                    .await
                    .map_err(|e| format!("{code}: {e}"))?;
                if !response.status().is_success() {
                    return Err(format!("{code}: HTTP {}", response.status().as_u16()));
                }
                let body = response
                    .text()
                    .await
                    .map_err(|e| format!("{code}: 读取响应失败：{e}"))?;
                let value: Value = serde_json::from_str(&body)
                    .map_err(|_| format!("{code}: 响应解析失败"))?;
                let meta = value
                    .get("chart")
                    .and_then(|chart| chart.get("result"))
                    .and_then(Value::as_array)
                    .and_then(|results| results.first())
                    .and_then(|result| result.get("meta"));
                let price = meta
                    .and_then(|meta| meta.get("regularMarketPrice"))
                    .and_then(Value::as_f64)
                    .filter(|price| *price > 0.0)
                    .ok_or_else(|| format!("{code}: 无报价"))?;
                let time = meta
                    .and_then(|meta| meta.get("regularMarketTime"))
                    .and_then(Value::as_i64)
                    .unwrap_or(0);
                Ok((code, 1.0 / price, time))
            });
        }

        while let Some(joined) = tasks.join_next().await {
            match joined {
                Ok(Ok((code, rate, time))) => {
                    rates.insert(code, rate);
                    market_time = market_time.max(time);
                }
                Ok(Err(error)) => errors.push(error),
                Err(error) => errors.push(format!("任务失败：{error}")),
            }
        }

        (rates, market_time, errors)
    }

    /// exchangerate-api 免费版：一次取全币种日更汇率。
    async fn erapi(&self, base: &str) -> Result<(HashMap<String, f64>, i64), String> {
        let url = format!("https://open.er-api.com/v6/latest/{base}");
        let response = self
            .client
            .get(&url)
            .send()
            .await
            .map_err(|e| e.to_string())?;
        if !response.status().is_success() {
            return Err(format!("HTTP {}", response.status().as_u16()));
        }
        let value: Value = response.json().await.map_err(|e| e.to_string())?;
        if value.get("result").and_then(Value::as_str) != Some("success") {
            return Err("接口返回非 success".to_string());
        }
        let mut rates = HashMap::new();
        if let Some(map) = value.get("rates").and_then(Value::as_object) {
            for (code, rate) in map {
                if let Some(rate) = rate.as_f64() {
                    rates.insert(code.to_uppercase(), rate);
                }
            }
        }
        let updated = value
            .get("time_last_update_unix")
            .and_then(Value::as_i64)
            .unwrap_or(0);
        Ok((rates, updated))
    }

    /// currency-api（fawazahmed0）日更汇率：pages.dev 主源 + jsDelivr 镜像。
    async fn currency_api(&self, base: &str) -> Result<HashMap<String, f64>, String> {
        let lower = base.to_lowercase();
        let urls = [
            format!("https://latest.currency-api.pages.dev/v1/currencies/{lower}.json"),
            format!(
                "https://cdn.jsdelivr.net/npm/@fawazahmed0/currency-api@latest/v1/currencies/{lower}.json"
            ),
        ];
        let mut last_error = String::new();
        for url in urls {
            match self.client.get(&url).send().await {
                Ok(response) if response.status().is_success() => {
                    let value: Value = match response.json().await {
                        Ok(value) => value,
                        Err(error) => {
                            last_error = error.to_string();
                            continue;
                        }
                    };
                    let mut rates = HashMap::new();
                    if let Some(map) = value.get(&lower).and_then(Value::as_object) {
                        for (code, rate) in map {
                            if let Some(rate) = rate.as_f64() {
                                rates.insert(code.to_uppercase(), rate);
                            }
                        }
                    }
                    if rates.is_empty() {
                        last_error = "响应缺少汇率数据".to_string();
                        continue;
                    }
                    return Ok(rates);
                }
                Ok(response) => last_error = format!("HTTP {}", response.status().as_u16()),
                Err(error) => last_error = error.to_string(),
            }
        }
        Err(if last_error.is_empty() {
            "所有镜像均不可用".to_string()
        } else {
            last_error
        })
    }
}

/// 当前 unix 秒（系统时间异常时回退 0）。
fn now_unix() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or(0)
}
