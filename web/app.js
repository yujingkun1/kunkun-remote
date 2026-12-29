const app = document.querySelector('#app');

const storageKey = 'kunkun.remote.settings';
const defaults = { host: '', code: '', nickname: '我的设备', relay: '', relaySession: '', relayToken: '' };
const stored = (() => {
  try { return { ...defaults, ...JSON.parse(localStorage.getItem(storageKey) || '{}') }; }
  catch { return { ...defaults }; }
})();

const state = {
  tab: 'home',
  screen: 'connect',
  host: stored.host,
  code: stored.code,
  nickname: stored.nickname,
  relay: stored.relay,
  relaySession: stored.relaySession,
  relayToken: stored.relayToken,
  socket: null,
  lastFrame: null,
  connectedAt: null,
  frameCount: 0,
  lastFrameAt: 0,
  latency: 0,
  quality: 'balanced',
  muted: false,
  showPair: false,
  toast: null,
};

const icons = {
  logo: '<span class="logo-mark"><span></span><span></span><span></span></span>',
  home: '<svg viewBox="0 0 24 24"><path d="m3 10 9-7 9 7v10a1 1 0 0 1-1 1h-5v-6H9v6H4a1 1 0 0 1-1-1V10Z"/></svg>',
  devices: '<svg viewBox="0 0 24 24"><rect x="3" y="4" width="13" height="10" rx="2"/><path d="M8 19h3M6 17h8M19 8v9M17 19h4"/></svg>',
  settings: '<svg viewBox="0 0 24 24"><path d="M12 3v3M12 18v3M3 12h3M18 12h3M5.6 5.6l2.1 2.1M16.3 16.3l2.1 2.1M18.4 5.6l-2.1 2.1M7.7 16.3l-2.1 2.1"/><circle cx="12" cy="12" r="4"/></svg>',
  plus: '<svg viewBox="0 0 24 24"><path d="M12 5v14M5 12h14"/></svg>',
  arrow: '<svg viewBox="0 0 24 24"><path d="m9 18 6-6-6-6"/></svg>',
  back: '<svg viewBox="0 0 24 24"><path d="m15 18-6-6 6-6"/></svg>',
  close: '<svg viewBox="0 0 24 24"><path d="m6 6 12 12M18 6 6 18"/></svg>',
  copy: '<svg viewBox="0 0 24 24"><rect x="8" y="8" width="11" height="11" rx="2"/><path d="M16 8V6a2 2 0 0 0-2-2H6a2 2 0 0 0-2 2v8a2 2 0 0 0 2 2h2"/></svg>',
  wifi: '<svg viewBox="0 0 24 24"><path d="M2 8.5a16 16 0 0 1 20 0M5 12a11 11 0 0 1 14 0M8.5 15.5a6 6 0 0 1 7 0M12 19h.01"/></svg>',
  bolt: '<svg viewBox="0 0 24 24"><path d="m13 2-9 12h7l-1 8 9-12h-7l1-8Z"/></svg>',
  shield: '<svg viewBox="0 0 24 24"><path d="M12 3 5 6v5c0 4.6 2.9 8.6 7 10 4.1-1.4 7-5.4 7-10V6l-7-3Z"/><path d="m9 12 2 2 4-4"/></svg>',
  monitor: '<svg viewBox="0 0 24 24"><rect x="3" y="4" width="18" height="13" rx="2"/><path d="M8 21h8M12 17v4"/></svg>',
  phone: '<svg viewBox="0 0 24 24"><rect x="6" y="2.5" width="12" height="19" rx="2"/><path d="M10 18.5h4"/></svg>',
  keyboard: '<svg viewBox="0 0 24 24"><rect x="3" y="6" width="18" height="12" rx="2"/><path d="M6 10h.01M9 10h.01M12 10h.01M15 10h.01M18 10h.01M7 14h10"/></svg>',
};

function saveSettings() {
  localStorage.setItem(storageKey, JSON.stringify({ host: state.host, code: state.code, nickname: state.nickname, relay: state.relay, relaySession: state.relaySession, relayToken: state.relayToken }));
}
function showToast(message, tone = 'info') {
  state.toast = { message, tone };
  render();
  window.clearTimeout(showToast.timer);
  showToast.timer = window.setTimeout(() => { state.toast = null; render(); }, 3000);
}
function normalizeHost(value) {
  let host = value.trim();
  if (!host) return '';
  if (!/^https?:\/\//i.test(host)) host = `http://${host}`;
  return host.replace(/\/$/, '');
}
function wsUrl() {
  const host = normalizeHost(state.host);
  if (!host) return '';
  const parsed = new URL(host);
  parsed.protocol = parsed.protocol === 'https:' ? 'wss:' : 'ws:';
  if (!parsed.pathname || parsed.pathname === '/') parsed.pathname = '/ws';
  parsed.searchParams.set('code', state.code.trim());
  if (parsed.pathname.startsWith('/relay/') && state.relayToken.trim()) {
    parsed.searchParams.set('token', state.relayToken.trim());
  }
  return parsed.toString();
}
function displayHost() {
  const host = normalizeHost(state.host);
  if (!host) return '输入主机地址';
  try { return new URL(host).host; } catch { return host; }
}
function setTab(tab) { state.tab = tab; state.screen = 'connect'; render(); }
function statusClass() { return state.socket?.readyState === WebSocket.OPEN ? 'online' : 'offline'; }

function render() {
  if (state.screen === 'session') renderSession();
  else renderShell();
  if (state.toast) {
    const toast = document.createElement('div');
    toast.className = `toast ${state.toast.tone}`;
    toast.textContent = state.toast.message;
    document.body.appendChild(toast);
    requestAnimationFrame(() => toast.classList.add('show'));
    setTimeout(() => toast.remove(), 2800);
  }
}

function renderShell() {
  app.innerHTML = `
    <div class="app-shell">
      <aside class="sidebar">
        <div class="brand">${icons.logo}<div><strong>坤坤远程</strong><small>KunKun Remote</small></div></div>
        <nav class="nav-list">
          ${navItem('home', icons.home, '工作台')}
          ${navItem('devices', icons.devices, '我的设备')}
          ${navItem('settings', icons.settings, '设置')}
        </nav>
        <div class="sidebar-bottom"><div class="free-pill"><span class="pulse-dot"></span><span>自托管 · 免费使用</span></div><p>局域网优先<br/>低延迟连接</p></div>
      </aside>
      <main class="main-content">
        <header class="topbar"><div class="breadcrumb"><span>坤坤远程</span><b>/</b><strong>${state.tab === 'home' ? '工作台' : state.tab === 'devices' ? '我的设备' : '设置'}</strong></div><div class="top-actions"><span class="connection-chip"><i class="${statusClass()}"></i>${state.socket ? '连接中' : '未连接'}</span><button class="avatar" aria-label="当前设备">${(state.nickname || '我').slice(0, 1).toUpperCase()}</button></div></header>
        <section class="content-scroll">${state.tab === 'home' ? homeView() : state.tab === 'devices' ? devicesView() : settingsView()}</section>
      </main>
    </div>`;
  bindShellEvents();
}

function navItem(tab, icon, label) {
  return `<button class="nav-item ${state.tab === tab ? 'active' : ''}" data-tab="${tab}">${icon}<span>${label}</span>${tab === 'devices' ? '<em>1</em>' : ''}</button>`;
}

function homeView() {
  return `
    <div class="hero-row"><div><p class="eyebrow">PERSONAL REMOTE DESKTOP</p><h1>把桌面带在身边</h1><p class="hero-copy">清晰画面，顺滑控制。只连接你拥有的设备。</p><button class="host-start-button" data-action="start-host">${icons.bolt}<span>启动本机主机</span></button></div><div class="hero-orb"><div class="orb-grid"></div><span>${icons.bolt}</span></div></div>
    <div class="metrics"><div class="metric-card"><span class="metric-icon cyan">${icons.wifi}</span><div><strong>局域网直连</strong><small>不经过第三方服务器</small></div></div><div class="metric-card"><span class="metric-icon orange">${icons.bolt}</span><div><strong>20 FPS</strong><small>自适应帧率与画质</small></div></div><div class="metric-card"><span class="metric-icon green">${icons.shield}</span><div><strong>配对码保护</strong><small>每次启动随机生成</small></div></div></div>
    <div class="section-heading"><div><h2>连接到设备</h2><p>输入主机地址与配对码，开始远程操作</p></div><button class="text-button" data-action="clear">清除记录</button></div>
    <div class="connect-card"><div class="field-group"><label>主机地址</label><div class="input-wrap"><span class="field-icon">${icons.monitor}</span><input id="host-input" value="${escapeHtml(state.host)}" placeholder="例如 192.168.1.20:24800" inputmode="url" autocomplete="off"/></div><div class="hint">在主机上运行 kunkun-remote-host 后查看地址</div></div><div class="field-group code-field"><label>配对码</label><div class="code-inputs" id="code-inputs">${[0,1,2,3,4,5].map(i => `<input maxlength="1" inputmode="numeric" data-code-index="${i}" value="${state.code[i] || ''}"/>`).join('')}</div><div class="hint">6 位数字，仅用于本次连接</div></div><button class="primary-button" id="connect-button">连接设备 ${icons.arrow}</button></div>
    <div class="recent-row"><div class="section-heading compact"><div><h2>最近连接</h2></div></div><div class="recent-card ${state.host ? '' : 'empty'}">${state.host ? `<div class="device-avatar">${icons.monitor}</div><div class="device-info"><strong>${escapeHtml(displayHost())}</strong><span>上次使用 · ${state.nickname || '我的设备'}</span></div><span class="recent-status"><i class="offline"></i>待连接</span><button class="icon-button" data-action="recent-connect">${icons.arrow}</button>` : `<div class="empty-icon">${icons.devices}</div><div><strong>还没有连接记录</strong><span>输入主机地址开始第一次连接</span></div>`}</div></div>`;
}

function devicesView() {
  return `<div class="page-title"><p class="eyebrow">MY DEVICES</p><h1>我的设备</h1><p>保存常用主机，随时开始远程操作。</p></div><div class="device-grid"><div class="saved-device"><div class="device-card-head"><div class="device-avatar large">${icons.monitor}</div><span class="device-state"><i class="offline"></i>离线</span></div><h3>${state.host ? escapeHtml(displayHost()) : '尚未添加设备'}</h3><p>${state.host ? '局域网主机 · ' + escapeHtml(state.nickname) : '添加你的第一台主机'}</p><button class="outline-button" data-action="use-device">${state.host ? '连接' : '添加设备'} ${icons.arrow}</button></div><button class="add-device" data-action="add-device">${icons.plus}<strong>添加设备</strong><span>使用地址和配对码连接</span></button></div>`;
}

function settingsView() {
  return `<div class="page-title"><p class="eyebrow">PREFERENCES</p><h1>设置</h1><p>调整设备名称与连接体验。</p></div><div class="settings-panel"><div class="settings-row"><div class="settings-leading">${icons.phone}<div><strong>设备名称</strong><span>连接时显示给对方</span></div></div><input class="settings-input" id="nickname-input" value="${escapeHtml(state.nickname)}" maxlength="24"/></div><div class="settings-row"><div class="settings-leading">${icons.bolt}<div><strong>画质偏好</strong><span>影响流畅度与带宽占用</span></div></div><select class="settings-select" id="quality-select"><option value="speed" ${state.quality === 'speed' ? 'selected' : ''}>流畅优先</option><option value="balanced" ${state.quality === 'balanced' ? 'selected' : ''}>均衡</option><option value="quality" ${state.quality === 'quality' ? 'selected' : ''}>画质优先</option></select></div><div class="settings-row"><div class="settings-leading">${icons.shield}<div><strong>隐私提示</strong><span>连接建立前显示确认条</span></div></div><label class="switch"><input type="checkbox" checked id="privacy-toggle"/><span></span></label></div><div class="settings-row relay-settings"><div class="settings-leading">${icons.wifi}<div><strong>公网中继</strong><span>桌面端启动时主动连接你的 VPS</span></div></div><div class="settings-fields"><input class="settings-input" id="relay-input" value="${escapeHtml(state.relay)}" placeholder="http://你的VPS:24801"/><input class="settings-input" id="relay-session-input" value="${escapeHtml(state.relaySession)}" placeholder="会话名，例如 home-mac"/><input class="settings-input" id="relay-token-input" value="${escapeHtml(state.relayToken)}" placeholder="中继令牌（可选）" type="password"/></div></div></div><div class="about-card"><div class="about-logo">${icons.logo}</div><div><strong>坤坤远程 0.1</strong><span>自托管 · 开源 · 无订阅</span></div><a href="https://github.com/yujingkun1/kunkun-remote" target="_blank" rel="noreferrer">项目说明 ${icons.arrow}</a></div>`;
}

function bindShellEvents() {
  document.querySelectorAll('[data-tab]').forEach(button => button.addEventListener('click', () => setTab(button.dataset.tab)));
  document.querySelector('#connect-button')?.addEventListener('click', connectFromForm);
  document.querySelector('[data-action="recent-connect"]')?.addEventListener('click', () => { state.tab = 'home'; connect(); });
  document.querySelector('[data-action="use-device"]')?.addEventListener('click', () => { state.tab = 'home'; render(); });
  document.querySelector('[data-action="add-device"]')?.addEventListener('click', () => { state.tab = 'home'; render(); document.querySelector('#host-input')?.focus(); });
  document.querySelector('[data-action="clear"]')?.addEventListener('click', () => { state.host = ''; state.code = ''; saveSettings(); render(); showToast('已清除连接记录'); });
  document.querySelector('[data-action="start-host"]')?.addEventListener('click', startLocalHost);
  const hostInput = document.querySelector('#host-input');
  hostInput?.addEventListener('input', e => { state.host = e.target.value; saveSettings(); });
  document.querySelectorAll('[data-code-index]').forEach(input => input.addEventListener('input', e => {
    e.target.value = e.target.value.replace(/\D/g, '').slice(0, 1);
    const index = Number(e.target.dataset.codeIndex);
    state.code = [...state.code.padEnd(6, ' ')].map((v, i) => i === index ? e.target.value : v).join('').replace(/ /g, '');
    saveSettings();
    if (e.target.value && index < 5) document.querySelector(`[data-code-index="${index + 1}"]`)?.focus();
  }));
  document.querySelectorAll('[data-code-index]').forEach(input => input.addEventListener('keydown', e => { if (e.key === 'Backspace' && !e.target.value && Number(e.target.dataset.codeIndex) > 0) document.querySelector(`[data-code-index="${Number(e.target.dataset.codeIndex) - 1}"]`)?.focus(); }));
  const nickname = document.querySelector('#nickname-input');
  nickname?.addEventListener('input', e => { state.nickname = e.target.value; saveSettings(); });
  const relay = document.querySelector('#relay-input');
  relay?.addEventListener('input', e => { state.relay = e.target.value; saveSettings(); });
  const relaySession = document.querySelector('#relay-session-input');
  relaySession?.addEventListener('input', e => { state.relaySession = e.target.value; saveSettings(); });
  const relayToken = document.querySelector('#relay-token-input');
  relayToken?.addEventListener('input', e => { state.relayToken = e.target.value; saveSettings(); });
  document.querySelector('#quality-select')?.addEventListener('change', e => { state.quality = e.target.value; showToast('画质偏好已保存'); });
}

async function startLocalHost() {
  const invoke = window.__TAURI__?.core?.invoke;
  if (!invoke) {
    showToast('请在桌面应用中使用，或在终端运行 host-agent', 'warning');
    return;
  }
  try {
    const result = await invoke('start_host', {
      relay_url: state.relay || null,
      relay_session: state.relaySession || null,
      relay_token: state.relayToken || null,
    });
    if (result?.address) state.host = result.address;
    if (result?.code) state.code = result.code;
    if (result?.address || result?.code) {
      saveSettings();
      render();
    }
    showToast(result?.message || '本机主机已启动', 'success');
  } catch (error) {
    showToast(String(error || '无法启动本机主机'), 'warning');
  }
}

function connectFromForm() {
  state.host = document.querySelector('#host-input')?.value.trim() || '';
  state.code = [...document.querySelectorAll('[data-code-index]')].map(input => input.value).join('');
  saveSettings();
  connect();
}
function connect() {
  const url = wsUrl();
  if (!url || state.code.length !== 6) { showToast('请填写主机地址和 6 位配对码', 'warning'); return; }
  if (state.socket) state.socket.close();
  let socket;
  try { socket = new WebSocket(url); } catch { showToast('主机地址格式不正确', 'warning'); return; }
  socket.binaryType = 'blob';
  state.socket = socket;
  state.screen = 'connecting';
  render();
  socket.onopen = () => { state.connectedAt = Date.now(); state.screen = 'session'; render(); showToast('已连接到主机', 'success'); };
  socket.onmessage = event => {
    if (typeof event.data === 'string') {
      try { const message = JSON.parse(event.data); if (message.kind === 'hello') state.hostName = message.name; } catch {}
      return;
    }
    state.frameCount += 1;
    state.lastFrameAt = performance.now();
    if (state.lastFrame) URL.revokeObjectURL(state.lastFrame);
    state.lastFrame = URL.createObjectURL(event.data);
    const image = document.querySelector('#remote-frame');
    if (image) image.src = state.lastFrame;
    const counter = document.querySelector('#frame-counter');
    if (counter) counter.textContent = `${state.frameCount} 帧`;
  };
  socket.onclose = () => { state.socket = null; if (state.screen === 'session') { state.screen = 'connect'; render(); showToast('连接已断开', 'warning'); } };
  socket.onerror = () => showToast('无法连接主机，请检查地址和配对码', 'warning');
}
function sendInput(payload) {
  if (state.socket?.readyState === WebSocket.OPEN) state.socket.send(JSON.stringify(payload));
}

function renderSession() {
  app.innerHTML = `<div class="session-shell"><header class="session-topbar"><button class="back-button" id="session-back">${icons.back}<span>返回设备列表</span></button><div class="session-device"><span class="device-avatar small">${icons.monitor}</span><div><strong>${escapeHtml(state.hostName || displayHost())}</strong><small><i class="online"></i> 已连接 · ${state.connectedAt ? formatElapsed(Date.now() - state.connectedAt) : '刚刚'}</small></div></div><div class="session-tools"><span class="latency-badge"><i class="online"></i> LAN</span><button class="session-icon" id="session-quality">${icons.bolt}</button><button class="danger-button" id="session-disconnect">结束连接</button></div></header><main class="session-main"><div class="remote-stage" id="remote-stage"><div class="frame-placeholder"><div class="loading-ring"></div><strong>正在等待画面</strong><span>主机正在发送桌面画面</span></div><img id="remote-frame" alt="远程桌面画面"/><div class="stage-hud"><span id="frame-counter">0 帧</span><span>输入控制已开启</span></div></div><div class="session-bar"><div class="session-bar-left"><button class="tool-button active" id="mouse-tool">${icons.monitor}<span>鼠标</span></button><button class="tool-button" id="keyboard-tool">${icons.keyboard}<span>键盘</span></button></div><div class="session-tip">点击画面进行操作 · 双指滚动页面</div><button class="tool-button" id="send-text">发送文字</button></div></main></div>`;
  bindSessionEvents();
}
function bindSessionEvents() {
  document.querySelector('#session-back')?.addEventListener('click', disconnect);
  document.querySelector('#session-disconnect')?.addEventListener('click', disconnect);
  document.querySelector('#session-quality')?.addEventListener('click', () => showToast('当前为均衡画质模式'));
  document.querySelector('#send-text')?.addEventListener('click', () => { const text = window.prompt('输入要发送到主机的文字'); if (text) sendInput({ kind: 'text', text }); });
  const stage = document.querySelector('#remote-stage');
  stage?.addEventListener('pointermove', e => { const rect = stage.getBoundingClientRect(); sendInput({ kind: 'move', x: (e.clientX - rect.left) / rect.width, y: (e.clientY - rect.top) / rect.height }); });
  stage?.addEventListener('pointerdown', e => { e.preventDefault(); stage.setPointerCapture?.(e.pointerId); sendInput({ kind: 'button', button: e.button === 2 ? 'right' : e.button === 1 ? 'middle' : 'left', pressed: true }); });
  stage?.addEventListener('pointerup', e => { e.preventDefault(); sendInput({ kind: 'button', button: e.button === 2 ? 'right' : e.button === 1 ? 'middle' : 'left', pressed: false }); });
  stage?.addEventListener('contextmenu', e => e.preventDefault());
  stage?.addEventListener('wheel', e => { e.preventDefault(); sendInput({ kind: 'scroll', dx: e.deltaX / 40, dy: e.deltaY / 40 }); }, { passive: false });
  window.onkeydown = e => { if (state.screen !== 'session' || e.target?.tagName === 'INPUT') return; e.preventDefault(); sendInput({ kind: 'key', key: e.key, pressed: true }); };
  window.onkeyup = e => { if (state.screen !== 'session' || e.target?.tagName === 'INPUT') return; e.preventDefault(); sendInput({ kind: 'key', key: e.key, pressed: false }); };
}
function disconnect() {
  state.socket?.close(); state.socket = null; state.screen = 'connect'; render();
}
function formatElapsed(ms) { const seconds = Math.max(0, Math.floor(ms / 1000)); return seconds < 60 ? `${seconds}秒` : `${Math.floor(seconds / 60)}分`; }
function escapeHtml(value) { return String(value ?? '').replace(/[&<>'"]/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', "'": '&#39;', '"': '&quot;' }[c])); }

render();
if ('serviceWorker' in navigator) navigator.serviceWorker.register('/sw.js').catch(() => {});
