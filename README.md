# ZeroLaunch 汇率换算插件（多币种 · 实时）

[![Release](https://img.shields.io/github/v/release/TanCan1998/ZeroLaunch-plugin-currency?style=flat-square&logo=github&label=release)](https://github.com/TanCan1998/ZeroLaunch-plugin-currency/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/TanCan1998/ZeroLaunch-plugin-currency/total?style=flat-square&logo=github&label=downloads&cacheSeconds=600)](https://github.com/TanCan1998/ZeroLaunch-plugin-currency/releases)
[![CI](https://img.shields.io/github/actions/workflow/status/TanCan1998/ZeroLaunch-plugin-currency/ci.yml?style=flat-square&logo=githubactions&logoColor=white&label=ci)](https://github.com/TanCan1998/ZeroLaunch-plugin-currency/actions/workflows/ci.yml)
[![License](https://img.shields.io/github/license/TanCan1998/ZeroLaunch-plugin-currency?style=flat-square&label=license)](./LICENSE-APACHE)
[![Stars](https://img.shields.io/github/stars/TanCan1998/ZeroLaunch-plugin-currency?style=flat-square&logo=github&label=stars)](https://github.com/TanCan1998/ZeroLaunch-plugin-currency/stargazers)
[![Last commit](https://img.shields.io/github/last-commit/TanCan1998/ZeroLaunch-plugin-currency?style=flat-square&logo=git&label=last%20commit)](https://github.com/TanCan1998/ZeroLaunch-plugin-currency/commits/main)
[![Platform](https://img.shields.io/badge/platform-Windows%20%7C%20macOS%20%7C%20Linux-10b981?style=flat-square)](#安装)
[![ZeroLaunch](https://img.shields.io/badge/ZeroLaunch-%E2%89%A51.5.11-4c8dff?style=flat-square)](https://github.com/ghost-him/ZeroLaunch-rs)

[ZeroLaunch](https://github.com/ghost-him/ZeroLaunch-rs)（Rust + Tauri 打造的 Windows 启动器）的第三方汇率插件：
搜索框输入 `汇率` / `hl` / `fx` 回车进入全页面面板，多币种同时换算，任一币种填金额其余自动跟随，
面板打开期间每分钟自动刷新。

![汇率面板](docs/panel-dark.png)

## 功能

- **多币种同时换算**：一行一个币种，在任意一行输入金额 → 该行成为基准，其余行按交叉汇率实时跟随。
- **自定义展示币种**：设置页多选（39 种货币，最多 12 项，第一项为默认基准）；面板内也能临时增删。
- **每分钟自动刷新**：面板打开后按设置周期（默认 60 秒）拉取最新汇率，`Ctrl+R` 或右上角 ↻ 立即刷新；
  刷新只更新汇率，不动你已输入的金额。
- **免费数据源 + 自动降级**（全部免 Key）：
  1. **Yahoo Finance chart**（`<CODE><BASE>=X`）：分钟级行情，面板上标「实时」；
  2. **open.er-api.com**：160+ 币种日更，补齐 Yahoo 没有的币种；
  3. **currency-api**（pages.dev / jsDelivr 镜像）：日更，再兜底。
- **失败不清空面板**：刷新失败时保留上一次汇率并在顶部以次要色提示，换算继续可用。
- **中文优先**：语言包中英双语，跟随宿主界面语言。

## 安装

### 方式一：插件市场（推荐）

ZeroLaunch → 设置 → 插件管理 → 插件市场 → 找到「汇率换算」→ 安装。
市场按 GitHub topic [`zerolaunch-plugin`](https://github.com/topics/zerolaunch-plugin) 发现本仓库，
并从最新 Release 的 `zerolaunch-plugin-currency-v<版本>.zip` 自动安装。

### 方式二：本地 zip

1. 到 [Releases](https://github.com/TanCan1998/ZeroLaunch-plugin-currency/releases/latest) 下载
   `zerolaunch-plugin-currency-v<版本>.zip`；
2. ZeroLaunch → 设置 → 插件管理 → 安装本地插件 → 选择该 zip。

### 方式三：手动解压

把 zip 解压到 `%USERPROFILE%\.ZeroLaunch-rs\plugins\com.tanca.currency\`（便携版则在应用目录的
`plugins\com.tanca.currency\`），重启 ZeroLaunch 或点「重新加载」。

> 官方 Release 产物是 **Windows x64** 可执行文件（由 CI 在 `windows-latest` 构建）。
> macOS / Linux 用户可按下方「从源码构建」自行编译，插件本身不含平台专属代码。

## 使用

1. 搜索框输入 `汇率`（或 `hl` / `fx` / `currency` / `exchange`）；
2. 候选里选中「汇率换算」，按 `Enter` 进入面板；
3. 在任意币种行输入金额，其余币种自动换算；行下方显示 `1 基准 = N 该币种`。

面板按键与操作：

| 操作 | 行为 |
| --- | --- |
| 在任一行输入金额 | 该行成为基准货币，其余行实时换算 |
| `Ctrl+R` / 右上角 ↻ | 立即刷新汇率 |
| 行右侧 ✕ | 本次会话移除该币种（不写配置） |
| 「添加币种」下拉 | 本次会话新增币种 |
| 「恢复设置币种」 | 回到设置页里配置的币种列表 |
| `Esc` | 退出面板，回到默认搜索 |

设置项：

| 设置 | 说明 |
| --- | --- |
| 展示币种 | 多选，39 种货币，最多 12 项，第一项为默认基准（默认 CNY/USD/EUR/JPY/HKD/GBP） |
| 自动刷新 | 面板打开期间按周期拉取最新汇率（默认开） |
| 刷新周期（秒） | 30–3600，默认 60 |

## 工作原理

```
搜索栏 "汇率" → 候选（targetType = Plugin）→ Enter → 宿主唤醒插件
  → plugin/query（raw_query = ""）→ 抓取汇率 → QueryResponse::CustomPanel（keep_search_bar = false）
  → ui/panel.mjs 在宿主 Shadow DOM 内渲染
  → 面板每 60s：host.query("__refresh__")（QueryChannel::Panel，不改写宿主会话）
  → 增删币种：host.executeAction("set_codes")
  → Esc：插件 bindings 声明 PanelKeyAction::GoBack，由宿主键盘状态机执行
```

- 汇率口径统一为「1 单位基准货币 = N 单位该货币」，面板用 `rate[目标]/rate[基准]` 做交叉换算。
- Yahoo 按货币对并发请求（`JoinSet`），缺失的币种由日更源补齐，因此每行都标注是否为「实时」。
- 插件侧有 50 秒缓存（略短于 60 秒刷新周期），避免重复抓取；刷新失败时用过期缓存降级显示。
- 面板在首次拿到数据后自动聚焦基准行输入框，进入即可直接敲金额。

## 从源码构建

```bash
cargo build --release          # 产物 target/release/zerolaunch-plugin-currency.exe
python package.py              # 构建 + 打包：dist/zerolaunch-plugin-currency-v<版本>.zip
python package.py --no-build   # 复用已有产物，仅打包
cargo test                     # 币种码归一化 / 别名 / 上限单测
```

打包产物同时包含市场卡片用的元数据附件（`dist/manifest.toml`、`dist/icon.svg`），
发布时必须与 zip 一起上传，否则市场卡片拿不到插件图标与清单信息。

### 项目结构

```
├── Cargo.toml              # 依赖 zerolaunch-plugin-sdk-rust / plugin-api
├── manifest.toml           # 插件清单（panel 形态、触发词、面板入口、图标）
├── package.py              # 构建 + 打包脚本（产物名与 zip 布局遵循宿主安装器约定）
├── src/
│   ├── main.rs             # 启动骨架：init() + plugin::app().run()
│   ├── plugin.rs           # Plugin / Configurable 实现：面板数据、设置、动作、缓存
│   ├── currencies.rs       # 货币目录（码/中英名/符号/别名）与列表归一化
│   └── rates.rs            # 三个免费汇率源的抓取、合并、降级
├── ui/panel.mjs            # 全页面面板（宿主 Shadow DOM 内执行）
├── i18n/{zh-Hans,en}.json  # 语言包（宿主按 plugin.<id>.<key> 合并）
├── icon.svg                # 插件图标（市场卡片与插件列表）
└── docs/panel-dark.png     # 面板截图
```

## 常见问题

**Q：某些币种没有汇率（显示「暂无该币种汇率」）？**
该币种不在 Yahoo 的货币对里，且日更兜底源也没覆盖（例如 EGP / NGN / BDT / UAH / KZT 偶尔缺）。
换一组币种或稍后刷新即可。

**Q：刷新失败怎么办？**
面板会保留上一次汇率并在顶部提示失败原因，换算照常可用；稍后点 ↻ 或等下一轮自动刷新。
详细原因写在 `plugin-logs\com.tanca.currency.log`。

**Q：数据是实时的吗？**
Yahoo 行情为分钟级（面板标「实时」）；其余兜底源为日更，面板顶部会显示数据源与更新时间。

**Q：面板显示「面板加载失败」？**
语言包文案里出现裸 `@` 会触发 vue-i18n 的链接消息语法错误。本仓库文案已规避，且面板对 `host.t`
做了兜底，单条文案出错不会再拖垮整块面板。

## 许可

[Apache-2.0](./LICENSE-APACHE)。汇率数据版权归各数据源（Yahoo Finance / exchangerate-api / currency-api）所有。
