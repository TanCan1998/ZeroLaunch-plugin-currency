//! 货币目录 —— 展示名 / 符号 / 旗帜，以及查询与校验用的统一货币码。
//!
//! 汇率接口（Yahoo Finance / exchangerate-api / currency-api）都用 ISO 4217 三位码，
//! 这里只维护 UI 需要的展示信息与常用码集合，避免面板侧硬编码。

/// 一门货币的展示信息。
#[derive(Debug, Clone, Copy)]
pub struct Currency {
    /// ISO 4217 三位码（大写）。
    pub code: &'static str,
    /// 简体中文名。
    pub zh: &'static str,
    /// 英文名。
    pub en: &'static str,
    /// 货币符号。
    pub symbol: &'static str,
    /// 旗帜 emoji（地区近似，仅作视觉标识）。
    pub flag: &'static str,
}

/// 支持的货币表（顺序即设置页下拉顺序：常用在前）。
pub const CURRENCIES: &[Currency] = &[
    Currency { code: "CNY", zh: "人民币", en: "Chinese Yuan", symbol: "¥", flag: "🇨🇳" },
    Currency { code: "USD", zh: "美元", en: "US Dollar", symbol: "$", flag: "🇺🇸" },
    Currency { code: "EUR", zh: "欧元", en: "Euro", symbol: "€", flag: "🇪🇺" },
    Currency { code: "JPY", zh: "日元", en: "Japanese Yen", symbol: "¥", flag: "🇯🇵" },
    Currency { code: "HKD", zh: "港币", en: "Hong Kong Dollar", symbol: "HK$", flag: "🇭🇰" },
    Currency { code: "GBP", zh: "英镑", en: "British Pound", symbol: "£", flag: "🇬🇧" },
    Currency { code: "AUD", zh: "澳元", en: "Australian Dollar", symbol: "A$", flag: "🇦🇺" },
    Currency { code: "CAD", zh: "加元", en: "Canadian Dollar", symbol: "C$", flag: "🇨🇦" },
    Currency { code: "CHF", zh: "瑞士法郎", en: "Swiss Franc", symbol: "CHF", flag: "🇨🇭" },
    Currency { code: "SGD", zh: "新加坡元", en: "Singapore Dollar", symbol: "S$", flag: "🇸🇬" },
    Currency { code: "KRW", zh: "韩元", en: "South Korean Won", symbol: "₩", flag: "🇰🇷" },
    Currency { code: "THB", zh: "泰铢", en: "Thai Baht", symbol: "฿", flag: "🇹🇭" },
    Currency { code: "TWD", zh: "新台币", en: "New Taiwan Dollar", symbol: "NT$", flag: "🇹🇼" },
    Currency { code: "INR", zh: "印度卢比", en: "Indian Rupee", symbol: "₹", flag: "🇮🇳" },
    Currency { code: "RUB", zh: "俄罗斯卢布", en: "Russian Ruble", symbol: "₽", flag: "🇷🇺" },
    Currency { code: "BRL", zh: "巴西雷亚尔", en: "Brazilian Real", symbol: "R$", flag: "🇧🇷" },
    Currency { code: "MXN", zh: "墨西哥比索", en: "Mexican Peso", symbol: "MX$", flag: "🇲🇽" },
    Currency { code: "NZD", zh: "新西兰元", en: "New Zealand Dollar", symbol: "NZ$", flag: "🇳🇿" },
    Currency { code: "SEK", zh: "瑞典克朗", en: "Swedish Krona", symbol: "kr", flag: "🇸🇪" },
    Currency { code: "NOK", zh: "挪威克朗", en: "Norwegian Krone", symbol: "kr", flag: "🇳🇴" },
    Currency { code: "DKK", zh: "丹麦克朗", en: "Danish Krone", symbol: "kr", flag: "🇩🇰" },
    Currency { code: "PLN", zh: "波兰兹罗提", en: "Polish Zloty", symbol: "zł", flag: "🇵🇱" },
    Currency { code: "TRY", zh: "土耳其里拉", en: "Turkish Lira", symbol: "₺", flag: "🇹🇷" },
    Currency { code: "ZAR", zh: "南非兰特", en: "South African Rand", symbol: "R", flag: "🇿🇦" },
    Currency { code: "AED", zh: "阿联酋迪拉姆", en: "UAE Dirham", symbol: "د.إ", flag: "🇦🇪" },
    Currency { code: "SAR", zh: "沙特里亚尔", en: "Saudi Riyal", symbol: "﷼", flag: "🇸🇦" },
    Currency { code: "MYR", zh: "马来西亚林吉特", en: "Malaysian Ringgit", symbol: "RM", flag: "🇲🇾" },
    Currency { code: "IDR", zh: "印尼盾", en: "Indonesian Rupiah", symbol: "Rp", flag: "🇮🇩" },
    Currency { code: "PHP", zh: "菲律宾比索", en: "Philippine Peso", symbol: "₱", flag: "🇵🇭" },
    Currency { code: "VND", zh: "越南盾", en: "Vietnamese Dong", symbol: "₫", flag: "🇻🇳" },
    Currency { code: "CZK", zh: "捷克克朗", en: "Czech Koruna", symbol: "Kč", flag: "🇨🇿" },
    Currency { code: "HUF", zh: "匈牙利福林", en: "Hungarian Forint", symbol: "Ft", flag: "🇭🇺" },
    Currency { code: "ILS", zh: "以色列谢克尔", en: "Israeli Shekel", symbol: "₪", flag: "🇮🇱" },
    Currency { code: "EGP", zh: "埃及镑", en: "Egyptian Pound", symbol: "E£", flag: "🇪🇬" },
    Currency { code: "NGN", zh: "尼日利亚奈拉", en: "Nigerian Naira", symbol: "₦", flag: "🇳🇬" },
    Currency { code: "PKR", zh: "巴基斯坦卢比", en: "Pakistani Rupee", symbol: "₨", flag: "🇵🇰" },
    Currency { code: "UAH", zh: "乌克兰格里夫纳", en: "Ukrainian Hryvnia", symbol: "₴", flag: "🇺🇦" },
    Currency { code: "KZT", zh: "哈萨克斯坦坚戈", en: "Kazakhstani Tenge", symbol: "₸", flag: "🇰🇿" },
    Currency { code: "BDT", zh: "孟加拉塔卡", en: "Bangladeshi Taka", symbol: "৳", flag: "🇧🇩" },
];

/// 默认展示币种（首次安装 / 设置清空时使用）。
pub const DEFAULT_CODES: &[&str] = &["CNY", "USD", "EUR", "JPY", "HKD", "GBP"];

/// 面板最多同时展示的币种数量（多于此数会挤满窗口）。
pub const MAX_CODES: usize = 12;

/// 货币码别名（用户习惯写法）。
const ALIASES: &[(&str, &str)] = &[
    ("rmb", "CNY"),
    ("cny", "CNY"),
    ("yen", "JPY"),
    ("ntd", "TWD"),
    ("won", "KRW"),
    ("pound", "GBP"),
    ("hkd", "HKD"),
    ("usd", "USD"),
    ("eur", "EUR"),
];

/// 按三位码/别名查找货币（大小写不敏感）。
pub fn find(code: &str) -> Option<&'static Currency> {
    let needle = code.trim();
    if needle.is_empty() {
        return None;
    }
    if let Some(hit) = CURRENCIES
        .iter()
        .find(|currency| currency.code.eq_ignore_ascii_case(needle))
    {
        return Some(hit);
    }
    let lower = needle.to_lowercase();
    ALIASES
        .iter()
        .find(|(alias, _)| *alias == lower)
        .and_then(|(_, code)| CURRENCIES.iter().find(|c| c.code == *code))
}

/// 归一化货币码（未知码返回 None）。
pub fn normalize(code: &str) -> Option<String> {
    find(code).map(|c| c.code.to_string())
}

/// 归一化一组货币码：过滤未知码、去重、保留上限；为空时回落到默认集合。
pub fn normalize_list(codes: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for code in codes {
        if let Some(normalized) = normalize(code) {
            if !out.contains(&normalized) && out.len() < MAX_CODES {
                out.push(normalized);
            }
        }
    }
    if out.is_empty() {
        out = DEFAULT_CODES.iter().map(|c| c.to_string()).collect();
    }
    out
}

/// 货币展示名（按宿主界面语言选择中/英文名）。
pub fn display_name(currency: &Currency, locale: &str) -> String {
    if locale.to_lowercase().starts_with("zh") {
        currency.zh.to_string()
    } else {
        currency.en.to_string()
    }
}

/// 货币码对应的展示名（未知码原样返回）。
pub fn name_of(code: &str, locale: &str) -> String {
    find(code)
        .map(|c| display_name(c, locale))
        .unwrap_or_else(|| code.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_aliases_and_dedupes() {
        let codes = vec![
            "rmb".to_string(),
            "CNY".to_string(),
            "usd".to_string(),
            "???".to_string(),
        ];
        assert_eq!(normalize_list(&codes), vec!["CNY".to_string(), "USD".to_string()]);
    }

    #[test]
    fn falls_back_to_defaults_when_empty() {
        let codes = normalize_list(&[]);
        assert_eq!(codes.len(), DEFAULT_CODES.len());
        assert_eq!(codes[0], "CNY");
    }

    #[test]
    fn caps_list_length() {
        let codes: Vec<String> = CURRENCIES.iter().map(|c| c.code.to_string()).collect();
        assert_eq!(normalize_list(&codes).len(), MAX_CODES);
    }
}
