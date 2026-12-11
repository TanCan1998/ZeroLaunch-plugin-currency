// 汇率面板 — 宿主内嵌执行（Shadow DOM 容器，全信任模型）。
//
// 数据流：
// - 搜索框输入 `汇率` / `hl` / `fx` 选中本插件 → 宿主唤醒 → 插件 `query()`
//   → `panelData`（基准货币 + 各币种相对基准的汇率 + 刷新配置）；
// - 面板每分钟 `host.query('__refresh__')` 直调插件（QueryChannel::Panel，不改写
//   宿主会话），用返回的 `panelData` 更新汇率；用户已输入的金额保持不变；
// - 任一币种输入金额 → 该币种成为基准，其余行按汇率交叉换算（rate[code]/rate[base]）；
// - 增删币种走 `host.executeAction('set_codes' | 'reset_codes')`（本会话临时列表，
//   长期配置在插件设置页）；
// - `Escape` 由插件 bindings 声明（GoBack），宿主键盘状态机解释执行；
//   其余按键（Ctrl+R 刷新）在面板内自行监听。

export default function mount(rootEl, host) {
  rootEl.innerHTML = `
    <style>
      .cu {
        display: flex; flex-direction: column; height: 100%; min-height: 0;
        background: var(--bg-primary); color: var(--text-primary);
        font-family: system-ui, -apple-system, 'Segoe UI', sans-serif;
        user-select: none;
      }
      /* 作者样式里的 display 会盖掉 UA 的 [hidden]，显式声明一次 */
      [hidden] { display: none !important; }
      .cu-head {
        display: flex; align-items: center; gap: 10px; flex-shrink: 0;
        padding: 12px 16px; border-bottom: 1px solid var(--border-color);
      }
      .cu-title { font-size: 15px; font-weight: 600; display: flex; align-items: baseline; gap: 8px; }
      .cu-source { font-size: 11px; font-weight: 400; color: var(--text-secondary); }
      .cu-meta { margin-left: auto; display: flex; align-items: center; gap: 10px; font-size: 12px; color: var(--text-secondary); }
      .cu-meta.stale { color: var(--text-error); }
      .cu-refresh {
        background: var(--bg-secondary); border: 1px solid var(--border-color);
        border-radius: 6px; color: var(--text-primary); font-size: 13px;
        padding: 3px 9px; cursor: pointer;
      }
      .cu-refresh:hover { border-color: var(--accent-color); color: var(--accent-color); }
      .cu-refresh.spin { animation: cu-spin 0.9s linear infinite; }
      @keyframes cu-spin { to { transform: rotate(360deg); } }
      .cu-error {
        flex-shrink: 0; margin: 8px 16px 0; padding: 8px 12px;
        border: 1px solid var(--border-color); border-radius: var(--radius-sm, 6px);
        background: var(--bg-secondary); color: var(--text-error); font-size: 12px;
        display: flex; gap: 10px; align-items: center;
      }
      .cu-error-text { flex: 1; min-width: 0; user-select: text; }
      .cu-error.warn { color: var(--text-secondary); }
      .cu-retry {
        flex-shrink: 0; font-size: 12px; padding: 2px 10px; cursor: pointer;
        background: var(--accent-color); color: #fff; border: none; border-radius: 4px;
      }
      .cu-list { flex: 1; min-height: 0; overflow-y: auto; padding: 6px 8px 4px; }
      .cu-row {
        display: grid; grid-template-columns: 1fr minmax(96px, 168px) 22px;
        align-items: center; gap: 6px 10px;
        padding: 6px 8px 6px 10px; border-radius: var(--radius-sm, 6px);
        border-left: 3px solid transparent;
      }
      .cu-row:hover { background: var(--hover-color, var(--bg-secondary)); }
      .cu-row.base {
        background: var(--primary-color-alpha, var(--hover-color, var(--bg-secondary)));
        border-left-color: var(--accent-color);
      }
      .cu-id { display: flex; align-items: baseline; gap: 7px; min-width: 0; }
      .cu-code { font-size: 14px; font-weight: 600; letter-spacing: 0.4px; }
      .cu-name {
        font-size: 11px; color: var(--text-secondary);
        white-space: nowrap; overflow: hidden; text-overflow: ellipsis;
      }
      .cu-input-wrap { display: flex; align-items: baseline; gap: 3px; justify-content: flex-end; }
      .cu-symbol { font-size: 12px; color: var(--text-secondary); }
      .cu-input {
        width: 100%; background: transparent; border: none; outline: none;
        border-bottom: 1px solid transparent;
        color: var(--text-primary); font-size: 17px; text-align: right;
        font-variant-numeric: tabular-nums;
        font-family: ui-monospace, 'Cascadia Code', Consolas, monospace;
        padding: 1px 2px;
      }
      .cu-input:hover { border-bottom-color: var(--border-color); }
      .cu-input:focus { border-bottom-color: var(--accent-color); }
      .cu-input:disabled { color: var(--text-secondary); }
      .cu-rate {
        grid-column: 1 / 3; font-size: 11px; color: var(--text-secondary);
        padding-left: 10px; font-variant-numeric: tabular-nums;
      }
      .cu-live {
        font-size: 10px; color: var(--accent-color); border: 1px solid var(--border-color);
        border-radius: 8px; padding: 0 5px; margin-left: 6px;
      }
      .cu-norate { color: var(--text-error); }
      .cu-remove {
        background: transparent; border: none; cursor: pointer;
        color: var(--text-secondary); font-size: 13px; opacity: 0;
        padding: 2px; border-radius: 4px;
      }
      .cu-row:hover .cu-remove { opacity: 1; }
      .cu-remove:hover { color: var(--text-error); background: var(--bg-secondary); }
      .cu-add {
        flex-shrink: 0; display: flex; align-items: center; gap: 8px;
        padding: 8px 16px; border-top: 1px solid var(--border-color);
      }
      .cu-select {
        background: var(--bg-secondary); color: var(--text-primary);
        border: 1px solid var(--border-color); border-radius: 6px;
        font-size: 12px; padding: 3px 6px; max-width: 220px;
      }
      .cu-btn {
        background: var(--bg-secondary); color: var(--text-secondary);
        border: 1px solid var(--border-color); border-radius: 6px;
        font-size: 12px; padding: 3px 10px; cursor: pointer;
      }
      .cu-btn:hover { color: var(--accent-color); border-color: var(--accent-color); }
      .cu-foot {
        flex-shrink: 0; display: flex; justify-content: space-between; gap: 12px;
        padding: 8px 16px; border-top: 1px solid var(--border-color);
        font-size: 12px; color: var(--text-secondary);
      }
      .cu-foot kbd {
        background: var(--bg-secondary); border: 1px solid var(--border-color);
        border-radius: 3px; padding: 0 5px; font-size: 11px;
      }
      .cu-empty { padding: 30px 18px; text-align: center; color: var(--text-secondary); font-size: 13px; }
    </style>
    <div class="cu">
      <div class="cu-head">
        <div class="cu-title">
          <span id="cu-title"></span>
          <span class="cu-source" id="cu-source"></span>
        </div>
        <div class="cu-meta" id="cu-meta">
          <span id="cu-updated"></span>
          <button class="cu-refresh" id="cu-refresh" title="刷新">↻</button>
        </div>
      </div>
      <div class="cu-error" id="cu-error" hidden>
        <span class="cu-error-text" id="cu-error-text"></span>
        <button class="cu-retry" id="cu-retry"></button>
      </div>
      <div class="cu-list" id="cu-list"></div>
      <div class="cu-add">
        <select class="cu-select" id="cu-select"></select>
        <button class="cu-btn" id="cu-add-btn"></button>
        <button class="cu-btn" id="cu-reset" hidden></button>
      </div>
      <div class="cu-foot">
        <span id="cu-hint-main"></span>
        <span id="cu-hint-keys"></span>
      </div>
    </div>
  `

  const titleEl = rootEl.querySelector('#cu-title')
  const sourceEl = rootEl.querySelector('#cu-source')
  const metaEl = rootEl.querySelector('#cu-meta')
  const updatedEl = rootEl.querySelector('#cu-updated')
  const refreshBtn = rootEl.querySelector('#cu-refresh')
  const errorEl = rootEl.querySelector('#cu-error')
  const errorTextEl = rootEl.querySelector('#cu-error-text')
  const retryBtn = rootEl.querySelector('#cu-retry')
  const listEl = rootEl.querySelector('#cu-list')
  const selectEl = rootEl.querySelector('#cu-select')
  const addBtn = rootEl.querySelector('#cu-add-btn')
  const resetBtn = rootEl.querySelector('#cu-reset')
  const hintMainEl = rootEl.querySelector('#cu-hint-main')
  const hintKeysEl = rootEl.querySelector('#cu-hint-keys')

  // 静态文案（面板语言包，key 与 Rust 侧 t_key 同一套命名空间）
  // 文案 / 报错兜底：host.t 走 vue-i18n，语言包里出现 @ / | 等语法字符时编译会抛错，
  // 一条文案报错不能让整块面板“加载失败”——统一兜住并上报插件日志。
  function reportError(scope, error) {
    const message = error && error.stack ? error.stack : String(error)
    console.error('[currency]', scope, message)
    host
      .executeAction('debug_log', { message: `[currency][${scope}] ${message}` })
      .catch(() => {})
  }

  function t(key, params) {
    try {
      return host.t(key, params)
    } catch (error) {
      reportError(`i18n:${key}`, error)
      return key
    }
  }

  titleEl.textContent = t('panelTitle')
  retryBtn.textContent = t('panelRetry')
  addBtn.textContent = t('panelAdd')
  resetBtn.textContent = t('panelReset')
  hintMainEl.textContent = t('panelHintMain')
  refreshBtn.title = t('panelRefresh')
  hintKeysEl.innerHTML = `<kbd>Esc</kbd> ${t('panelHintExit')} · <kbd>Ctrl+R</kbd> ${t('panelRefresh')}`

  // ── 状态 ────────────────────────────────────────────────────
  const state = {
    /** 最新面板数据 */
    data: null,
    /** 当前基准货币码 */
    baseCode: null,
    /** 基准行里用户输入的原始文本 */
    baseValue: '',
    /** 各币种相对基准货币的汇率（1 base = N code） */
    rates: {},
    /** 币种元数据：code → { code, name, symbol, flag, live } */
    meta: {},
    /** 已渲染的币种顺序（用于判断是否需要重建行 DOM） */
    renderedCodes: [],
    /** 行元素引用：code → { row, input, rateText } */
    rows: new Map(),
    /** 是否正在刷新 */
    inflight: false,
    /** 自动刷新定时器 */
    timer: null,
    /** 是否已做过首次自动聚焦 */
    focused: false,
    /** 是否处于「临时币种列表」状态（用于显示恢复按钮） */
    sessionEdited: false,
    /** 面板侧产生的警告（刷新失败等），成功后清除 */
    localWarning: null,
    /** 是否已收到过面板数据（宿主挂载后会立即重放一次） */
    gotData: false,
  }

  /** 数字解析：容忍千分位、全角逗号与空格 */
  function parseAmount(text) {
    if (typeof text !== 'string') return null
    const cleaned = text.replace(/[,，\s]/g, '').replace(/。/g, '.')
    if (cleaned === '' || cleaned === '-' || cleaned === '.') return null
    const value = Number(cleaned)
    return Number.isFinite(value) ? value : null
  }

  /** 金额格式化：小数值多留几位，大数值只留两位 */
  function formatAmount(value) {
    if (!Number.isFinite(value)) return ''
    const abs = Math.abs(value)
    let digits
    if (abs === 0) digits = 2
    else if (abs < 0.0001) digits = 8
    else if (abs < 0.01) digits = 6
    else if (abs < 1) digits = 4
    else digits = 2
    return value.toLocaleString(undefined, {
      minimumFractionDigits: 0,
      maximumFractionDigits: digits,
    })
  }

  /** unix 秒 → 本地时间文本 */
  function formatTime(unixSec) {
    if (!unixSec) return ''
    const date = new Date(unixSec * 1000)
    const pad = (n) => String(n).padStart(2, '0')
    return `${pad(date.getHours())}:${pad(date.getMinutes())}:${pad(date.getSeconds())}`
  }

  // ── 渲染 ────────────────────────────────────────────────────

  /** 按最新数据重建行（仅当币种列表变化时重建，避免刷新时打断输入） */
  function renderRows() {
    const codes = Array.isArray(state.data?.currencies)
      ? state.data.currencies.map((c) => c.code)
      : []
    const same =
      codes.length === state.renderedCodes.length &&
      codes.every((code, index) => code === state.renderedCodes[index])
    if (same) {
      updateRowPresentation()
      return
    }

    state.rows.clear()
    listEl.replaceChildren()
    state.renderedCodes = codes

    if (codes.length === 0) {
      const empty = document.createElement('div')
      empty.className = 'cu-empty'
      empty.textContent = t('panelEmpty')
      listEl.appendChild(empty)
      return
    }

    for (const entry of state.data.currencies) {
      const row = document.createElement('div')
      row.className = 'cu-row'
      row.dataset.code = entry.code

      const id = document.createElement('div')
      id.className = 'cu-id'
      const code = document.createElement('span')
      code.className = 'cu-code'
      code.textContent = entry.code
      const name = document.createElement('span')
      name.className = 'cu-name'
      name.textContent = entry.name || ''
      id.append(code, name)

      const wrap = document.createElement('div')
      wrap.className = 'cu-input-wrap'
      const symbol = document.createElement('span')
      symbol.className = 'cu-symbol'
      symbol.textContent = entry.symbol || ''
      const input = document.createElement('input')
      input.className = 'cu-input'
      input.inputMode = 'decimal'
      input.spellcheck = false
      input.autocomplete = 'off'
      input.placeholder = t('panelPlaceholder')
      wrap.append(symbol, input)

      const remove = document.createElement('button')
      remove.className = 'cu-remove'
      remove.textContent = '✕'
      remove.title = t('panelRemove')
      remove.addEventListener('click', (event) => {
        event.stopPropagation()
        const next = state.renderedCodes.filter((c) => c !== entry.code)
        void applyCodes(next)
      })

      const rate = document.createElement('div')
      rate.className = 'cu-rate'

      input.addEventListener('input', () => {
        state.baseCode = entry.code
        state.baseValue = input.value
        state.sessionEdited = true
        markBaseRow()
        recompute()
      })
      input.addEventListener('focus', () => {
        state.baseCode = entry.code
        state.baseValue = input.value
        markBaseRow()
      })

      row.append(id, wrap, remove, rate)
      listEl.appendChild(row)
      state.rows.set(entry.code, { row, input, rate, entry })
    }

    updateRowPresentation()
  }

  /** 更新基准行高亮 */
  function markBaseRow() {
    for (const [code, ref] of state.rows) {
      ref.row.classList.toggle('base', code === state.baseCode)
    }
  }

  /** 更新每行的汇率说明与可用性（不触碰用户正在编辑的输入框） */
  function updateRowPresentation() {
    const baseCode = state.baseCode
    for (const [code, ref] of state.rows) {
      const rate = state.rates[code]
      const live = state.meta[code]?.live === true
      ref.rate.replaceChildren()

      if (!Number.isFinite(rate)) {
        const noRate = document.createElement('span')
        noRate.className = 'cu-norate'
        noRate.textContent = t('panelNoRate')
        ref.rate.appendChild(noRate)
        ref.input.disabled = true
        continue
      }
      ref.input.disabled = false

      if (code === baseCode) {
        ref.rate.textContent = t('panelBase')
        continue
      }
      const baseRate = state.rates[baseCode]
      if (!Number.isFinite(baseRate) || baseRate <= 0) {
        ref.rate.textContent = ''
        continue
      }
      const unit = rate / baseRate
      ref.rate.textContent = `1 ${baseCode} = ${formatAmount(unit)} ${code}`
      if (live) {
        const badge = document.createElement('span')
        badge.className = 'cu-live'
        badge.textContent = t('panelLive')
        ref.rate.appendChild(badge)
      }
    }
  }

  /** 按基准行的金额换算其他所有行 */
  function recompute() {
    const baseCode = state.baseCode
    if (!baseCode) return
    const baseRate = state.rates[baseCode]
    const amount = parseAmount(state.baseValue)

    for (const [code, ref] of state.rows) {
      if (code === baseCode) {
        if (ref.input.value !== state.baseValue) ref.input.value = state.baseValue
        continue
      }
      const rate = state.rates[code]
      if (!Number.isFinite(rate) || !Number.isFinite(baseRate) || baseRate <= 0 || amount === null) {
        ref.input.value = ''
        continue
      }
      ref.input.value = formatAmount((amount * rate) / baseRate)
    }
    updateRowPresentation()
  }

  /** 头部/底部/错误条/添加下拉 */
  function updateChrome() {
    const data = state.data
    const updated = formatTime(data?.updatedAt)
    updatedEl.textContent = updated ? t('panelUpdated', { time: updated }) : ''
    const stale = data?.updatedAt ? Date.now() / 1000 - data.updatedAt > 600 : false
    metaEl.classList.toggle('stale', stale)
    sourceEl.textContent = data?.source ?? ''

    // 错误（拿不到任何汇率）与警告（刷新失败但保留了上一份汇率）用不同配色
    const isError = data?.status === 'error'
    const banner = isError ? data?.message : (data?.warning ?? state.localWarning)
    if (banner) {
      errorTextEl.textContent = banner
      errorEl.classList.toggle('warn', !isError)
      errorEl.hidden = false
    } else {
      errorEl.hidden = true
    }

    const all = Array.isArray(data?.allCurrencies) ? data.allCurrencies : []
    const shown = new Set(state.renderedCodes)
    const options = all.filter((item) => !shown.has(item.code))
    selectEl.replaceChildren()
    for (const item of options) {
      const option = document.createElement('option')
      option.value = item.code
      option.textContent = `${item.code} · ${item.name || ''}`.trim()
      selectEl.appendChild(option)
    }
    const canAdd = options.length > 0 && state.renderedCodes.length < 12
    selectEl.disabled = !canAdd
    addBtn.disabled = !canAdd

    resetBtn.hidden = !state.sessionEdited
  }

  // ── 数据应用 ────────────────────────────────────────────────

  /**
   * 应用一份面板数据：任何渲染异常都只上报并保留旧面板，不让整个面板白屏。
   */
  function applyPanelData(data) {
    if (!data || typeof data !== 'object') return
    try {
      applyPanelDataInner(data)
    } catch (error) {
      reportError('applyPanelData', error)
      state.localWarning = t('panelRefreshFailed', { message: error?.message ?? String(error) })
      try {
        updateChrome()
      } catch (chromeError) {
        reportError('updateChrome', chromeError)
      }
    }
  }

  function applyPanelDataInner(data) {
    state.data = data
    state.gotData = true
    state.localWarning = null
    state.meta = {}
    state.rates = {}
    for (const entry of Array.isArray(data.currencies) ? data.currencies : []) {
      state.meta[entry.code] = entry
      if (Number.isFinite(entry.rate)) state.rates[entry.code] = entry.rate
    }

    const has = (code) => Array.isArray(data.currencies) && data.currencies.some((c) => c.code === code)
    if (!state.baseCode || !has(state.baseCode)) {
      // 优先选「有汇率的第一行」作为基准
      const firstWithRate = (data.currencies || []).find((c) => Number.isFinite(c.rate))
      state.baseCode = firstWithRate?.code ?? (data.currencies || [])[0]?.code ?? null
      state.baseValue = ''
    }

    renderRows()
    recompute()
    updateChrome()
    scheduleRefresh()

    // 首次拿到数据后把焦点交给基准行，用户可以立刻输入金额
    if (!state.focused && data.status === 'ok') {
      state.focused = true
      const target =
        state.rows.get(state.baseCode) ?? [...state.rows.values()].find((ref) => !ref.input.disabled)
      if (target && !target.input.disabled) {
        setTimeout(() => {
          try {
            target.input.focus()
            target.input.select()
          } catch (error) {
            console.warn('[currency] 自动聚焦失败:', error)
          }
        }, 0)
      }
    }
  }

  /** 查询刷新（QueryChannel::Panel，不改写宿主会话） */
  async function refresh() {
    if (state.inflight) return
    state.inflight = true
    refreshBtn.classList.add('spin')
    try {
      const response = await host.query('__refresh__')
      const panelData = response?.panelData ?? response?.customPanel?.data ?? null
      if (panelData) {
        applyPanelData(panelData)
      } else if (response?.mode === 'search') {
        // 插件未接管（理论上不会发生）：提示但仍保留旧汇率
        state.localWarning = t('panelEmpty')
        updateChrome()
      }
    } catch (error) {
      // 刷新失败不清空已有汇率：只提示，用户仍可继续换算
      reportError('refresh', error)
      state.localWarning = t('panelRefreshFailed', { message: error?.message ?? String(error) })
      updateChrome()
    } finally {
      state.inflight = false
      refreshBtn.classList.remove('spin')
      scheduleRefresh()
    }
  }

  /** 安排下一次自动刷新 */
  function scheduleRefresh() {
    if (state.timer !== null) {
      clearInterval(state.timer)
      state.timer = null
    }
    const seconds = Number(state.data?.refreshSeconds)
    if (state.data?.autoRefresh !== true || !Number.isFinite(seconds) || seconds < 10) return
    state.timer = setInterval(() => {
      void refresh()
    }, seconds * 1000)
  }

  /** 应用本会话的临时币种列表并刷新 */
  async function applyCodes(codes) {
    try {
      await host.executeAction('set_codes', { codes })
      state.sessionEdited = true
      await refresh()
    } catch (error) {
      reportError('set_codes', error)
      state.localWarning = t('panelRefreshFailed', { message: error?.message ?? String(error) })
      updateChrome()
    }
  }

  // ── 交互 ────────────────────────────────────────────────────

  refreshBtn.addEventListener('click', () => {
    void refresh()
  })
  retryBtn.addEventListener('click', () => {
    void refresh()
  })
  addBtn.addEventListener('click', () => {
    const code = selectEl.value
    if (!code) return
    void applyCodes([...state.renderedCodes, code])
  })
  resetBtn.addEventListener('click', async () => {
    try {
      await host.executeAction('reset_codes', {})
      state.sessionEdited = false
      await refresh()
    } catch (error) {
      console.error('[currency] 恢复币种失败:', error)
    }
  })

  /** Ctrl+R 刷新（其余按键放行给输入框） */
  function onKeyDown(event) {
    if (event.ctrlKey && (event.key === 'r' || event.key === 'R')) {
      event.preventDefault()
      void refresh()
    }
  }

  // 宿主下发面板数据（唤醒时的第一次重放，以及会话内的数据更新）
  host.onDataUpdate((data) => {
    applyPanelData(data)
  })
  window.addEventListener('keydown', onKeyDown)

  host.onDestroy(() => {
    window.removeEventListener('keydown', onKeyDown)
    if (state.timer !== null) {
      clearInterval(state.timer)
      state.timer = null
    }
    state.rows.clear()
  })

  // 首屏骨架（数据随 onDataUpdate 的即时重放到达；已重放过则不要再插加载提示）
  updateChrome()
  if (!state.gotData) {
    const loading = document.createElement('div')
    loading.className = 'cu-empty'
    loading.textContent = t('panelLoading')
    listEl.appendChild(loading)
  }
}
