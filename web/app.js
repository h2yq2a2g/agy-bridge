(() => {
  'use strict';

  const I18N = {
    en: {
      skip: 'Skip to content',
      'mode.remote': 'Remote',
      'mode.account': 'Account',
      'action.launch': 'Launch Antigravity',
      'action.refresh': 'Refresh',
      'action.clear': 'Clear',
      'action.cancel': 'Cancel',
      'action.copy': 'Copy',
      'action.save': 'Save',
      'action.edit': 'Edit',
      'action.done': 'Done',
      'action.test': 'Test',
      'action.remove': 'Remove',
      'tab.routing': 'Routing',
      'tab.providers': 'Providers & Models',
      'tab.activity': 'Activity & Logs',
      'tab.settings': 'Settings',
      'banner.auth': 'Session expired. Open the panel from the system tray icon to sign in again.',
      'setup.title': 'Quick Setup',
      'setup.desc': 'Complete these 3 steps once to route Antigravity through your external models.',
      'setup.s1.title': 'Connect a provider',
      'setup.s1.sub': 'Add your API URL and key',
      'setup.s1.btn': 'Set up',
      'setup.s2.title': 'Sync models',
      'setup.s2.sub': 'Pull available remote models',
      'setup.s2.btn': 'Sync now',
      'setup.s3.title': 'Open Antigravity',
      'setup.s3.sub': 'Start with bridge connected',
      'kpi.total': 'Total Requests',
      'kpi.remote': 'Using Remote',
      'kpi.account': 'Using Account',
      'kpi.failed': 'Errors',
      'routing.title': 'Model Routing',
      'routing.desc': 'Choose whether each Antigravity model uses your Account quota or a Remote model.',
      'cat.chat': 'Chat',
      'cat.agent': 'Orchestrator & Worker',
      'cat.bg': 'Background',
      'cat.all': 'All',
      'ph.searchModels': 'Search models...',
      'col.model': 'Model',
      'col.activeRoute': 'Current Route',
      'col.routeVia': 'Use',
      'col.remoteModel': 'Remote Model',
      'col.on': 'On',
      'col.rule': 'Rule',
      'col.match': 'Matches',
      'col.inMenu': 'In Menu',
      'col.agentRoles': 'Agent Roles',
      'col.fallback': 'Backup Model',
      'col.time': 'Time',
      'col.requested': 'Requested',
      'col.sentTo': 'Sent To',
      'col.status': 'Status',
      'col.speed': 'Speed',
      'adv.title': 'Advanced Routing & Menu Options',
      'opt.autoMap': 'Auto-match models with the same name to Remote',
      'opt.hideBg': 'Hide background utility models from picker',
      'opt.hideDups': 'Hide duplicate Remote items when auto-matched',
      'rules.title': 'Pattern & Web Search Rules',
      'rules.desc': 'Route groups of models (like *flash*) or Web Search requests with one rule.',
      'rules.add': 'Add Rule',
      'rules.f.name': 'Rule Name',
      'rules.f.type': 'Applies To',
      'rules.f.pattern': 'Pattern (comma-separated, * allowed)',
      'rules.kind.pattern': 'Model Name Pattern',
      'rules.kind.search': 'Web Search',
      'rules.save': 'Save Rule',
      'prov.title': 'Remote Providers',
      'prov.desc': 'Connect CLIProxyAPI or any Gemini-compatible server. Keys are stored encrypted on this device.',
      'prov.add': 'Add Provider',
      'prov.f.id': 'Short ID',
      'prov.f.name': 'Display Name',
      'prov.f.url': 'Server URL',
      'prov.f.auth': 'Auth Header',
      'prov.f.key': 'API Key',
      'prov.save': 'Save Provider',
      'prov.sync': 'Sync Models',
      'prov.empty': 'No provider connected yet. Click Add Provider above to get started.',
      'ext.title': 'Synced Models',
      'ext.desc': 'Enable models to use them in Routing, show them in Antigravity\'s menu, or assign them as Orchestrator / Worker.',
      'ext.groupThinking': 'Group thinking levels',
      'ext.advanced': 'Advanced columns',
      'ext.enableAll': 'Enable All Visible',
      'ext.disableAll': 'Disable All Visible',
      'ext.clearRoles': 'Clear All Roles',
      'ext.addManual': 'Add Model Manually',
      'ext.f.provider': 'Provider',
      'ext.f.modelId': 'Model ID',
      'ext.f.display': 'Display Name',
      'ext.f.fallback': 'Backup Model (optional)',
      'ext.addBtn': 'Add Model',
      'ext.show': 'Show',
      'ext.empty': 'No synced models yet. Click Sync Models on a provider above.',
      'ext.noMatch': 'No models match your search.',
      'act.title': 'Activity & Logs',
      'act.desc': 'Live list of model requests passing through the bridge. Message content is never stored.',
      'act.empty': 'No requests recorded yet. Launch Antigravity to see live routing here.',
      'logs.open': 'View Detailed Logs',
      'logs.hide': 'Hide Detailed Logs',
      'logs.title': 'Runtime Console Logs',
      'logs.clear': 'Clear Logs',
      'logs.empty': 'No console logs captured yet. Launch Antigravity or send a request to inspect live output.',
      'set.agyTitle': 'Antigravity App',
      'set.agyDesc': 'Launch Antigravity connected to this bridge without modifying its app files.',
      'set.export': 'Export Config',
      'set.status': 'Status',
      'set.version': 'Version',
      'set.exe': 'App Path',
      'set.route': 'Account Route',
      'set.bridgeUrl': 'Bridge Address',
      'set.detected': 'Detected',
      'set.notFound': 'Not found',
      'set.bridgeTitle': 'Bridge Settings',
      'set.port': 'Local Port (restart required)',
      'set.timeout': 'Request Timeout (seconds)',
      'set.agyFolder': 'Custom Antigravity Folder (optional)',
      'set.save': 'Save Settings',
      'update.title': 'Software Updates',
      'update.desc': 'Checks GitHub Releases and installs updates automatically while keeping your settings.',
      'update.check': 'Check for Updates',
      'update.checking': 'Checking...',
      'update.install': 'Update & Restart',
      'update.downloading': 'Downloading...',
      'update.installing': 'Installing...',
      'update.current': 'Current Version',
      'update.latest': 'Latest Release',
      'update.notes': 'Release Notes',
      'update.st.idle': 'Not checked yet',
      'update.st.checking': 'Checking GitHub Releases...',
      'update.st.up_to_date': 'Up to date',
      'update.st.available': 'Update available',
      'update.st.downloading': 'Downloading installer...',
      'update.st.installing': 'Installing & restarting...',
      'native.empty': 'Launch Antigravity once to detect available models automatically.',
      'native.noMatch': 'No models in this group match your search.',
      'rules.empty': 'No custom rules yet. Auto-match handles same-name models automatically.',
      'select.model': '— choose remote model —',
      'toast.saved': 'Saved',
      'toast.syncFirst': 'Sync remote models first in Providers & Models',
    },
    vi: {
      skip: 'Chuyển tới nội dung chính',
      'mode.remote': 'Remote',
      'mode.account': 'Tài khoản',
      'action.launch': 'Mở Antigravity',
      'action.refresh': 'Làm mới',
      'action.clear': 'Xóa',
      'action.cancel': 'Hủy',
      'action.copy': 'Sao chép',
      'action.save': 'Lưu',
      'action.edit': 'Sửa',
      'action.done': 'Xong',
      'action.test': 'Kiểm tra',
      'action.remove': 'Xóa',
      'tab.routing': 'Điều hướng',
      'tab.providers': 'Nguồn & Model',
      'tab.activity': 'Hoạt động & Log',
      'tab.settings': 'Cài đặt',
      'banner.auth': 'Phiên đăng nhập đã hết hạn. Hãy mở lại từ biểu tượng khay hệ thống.',
      'setup.title': 'Thiết lập nhanh',
      'setup.desc': 'Làm 3 bước này 1 lần để Antigravity dùng model từ nguồn ngoài.',
      'setup.s1.title': 'Kết nối nguồn API',
      'setup.s1.sub': 'Nhập địa chỉ server và API key',
      'setup.s1.btn': 'Thiết lập',
      'setup.s2.title': 'Đồng bộ model',
      'setup.s2.sub': 'Lấy danh sách model từ nguồn ngoài',
      'setup.s2.btn': 'Đồng bộ ngay',
      'setup.s3.title': 'Mở Antigravity',
      'setup.s3.sub': 'Khởi chạy qua cầu nối',
      'kpi.total': 'Tổng request',
      'kpi.remote': 'Qua Remote',
      'kpi.account': 'Quota tài khoản',
      'kpi.failed': 'Lỗi',
      'routing.title': 'Điều hướng Model',
      'routing.desc': 'Chọn từng model của Antigravity sẽ chạy bằng quota Tài khoản hay model Remote.',
      'cat.chat': 'Chat',
      'cat.agent': 'Orchestrator & Worker',
      'cat.bg': 'Chạy nền',
      'cat.all': 'Tất cả',
      'ph.searchModels': 'Tìm model...',
      'col.model': 'Model',
      'col.activeRoute': 'Đang chạy qua',
      'col.routeVia': 'Nguồn chạy',
      'col.remoteModel': 'Model Remote thay thế',
      'col.on': 'Bật',
      'col.rule': 'Quy tắc',
      'col.match': 'Áp dụng cho',
      'col.inMenu': 'Hiện menu',
      'col.agentRoles': 'Vai trò Agent',
      'col.fallback': 'Model dự phòng',
      'col.time': 'Giờ',
      'col.requested': 'Model gọi',
      'col.sentTo': 'Chuyển tới',
      'col.status': 'Mã',
      'col.speed': 'Tốc độ',
      'adv.title': 'Tùy chọn nâng cao & Quy tắc',
      'opt.autoMap': 'Tự động khớp model trùng tên sang Remote',
      'opt.hideBg': 'Ẩn model chạy nền khỏi menu chọn',
      'opt.hideDups': 'Ẩn mục Remote bị trùng khi đã tự khớp',
      'rules.title': 'Quy tắc theo tên & Tìm kiếm web',
      'rules.desc': 'Điều hướng nhanh nhóm model (ví dụ *flash*) hoặc yêu cầu Tìm kiếm web.',
      'rules.add': 'Thêm quy tắc',
      'rules.f.name': 'Tên quy tắc',
      'rules.f.type': 'Loại áp dụng',
      'rules.f.pattern': 'Mẫu tên (cách bằng dấu phẩy, hỗ trợ *)',
      'rules.kind.pattern': 'Theo mẫu tên model',
      'rules.kind.search': 'Tìm kiếm Web',
      'rules.save': 'Lưu quy tắc',
      'prov.title': 'Nguồn API Remote',
      'prov.desc': 'Kết nối CLIProxyAPI hoặc server tương thích Gemini. API key được mã hóa ngay trên máy.',
      'prov.add': 'Thêm nguồn',
      'prov.f.id': 'Mã ngắn',
      'prov.f.name': 'Tên hiển thị',
      'prov.f.url': 'Địa chỉ server',
      'prov.f.auth': 'Kiểu xác thực',
      'prov.f.key': 'API Key',
      'prov.save': 'Lưu nguồn',
      'prov.sync': 'Đồng bộ Model',
      'prov.empty': 'Chưa kết nối nguồn nào. Bấm Thêm nguồn ở trên để bắt đầu.',
      'ext.title': 'Model đã đồng bộ',
      'ext.desc': 'Bật model để dùng ở tab Điều hướng, hiện trong menu Antigravity hoặc gán làm Orchestrator / Worker.',
      'ext.groupThinking': 'Gộp các mức thinking',
      'ext.advanced': 'Hiện cột nâng cao',
      'ext.enableAll': 'Bật hết đang hiện',
      'ext.disableAll': 'Tắt hết đang hiện',
      'ext.clearRoles': 'Bỏ hết vai trò',
      'ext.addManual': 'Thêm model thủ công',
      'ext.f.provider': 'Nguồn',
      'ext.f.modelId': 'Mã model',
      'ext.f.display': 'Tên hiển thị',
      'ext.f.fallback': 'Model dự phòng (tùy chọn)',
      'ext.addBtn': 'Thêm model',
      'ext.show': 'Hiện',
      'ext.empty': 'Chưa có model nào. Bấm Đồng bộ Model ở nguồn phía trên.',
      'ext.noMatch': 'Không tìm thấy model phù hợp.',
      'act.title': 'Hoạt động & Log',
      'act.desc': 'Theo dõi trực tiếp các yêu cầu đi qua cầu nối. Không lưu nội dung hội thoại.',
      'act.empty': 'Chưa có hoạt động nào. Mở Antigravity để theo dõi trực tiếp tại đây.',
      'logs.open': 'Xem log chi tiết',
      'logs.hide': 'Ẩn log chi tiết',
      'logs.title': 'Log console trực tiếp',
      'logs.clear': 'Xóa log',
      'logs.empty': 'Chưa có log nào. Mở Antigravity hoặc gửi yêu cầu để xem log chi tiết.',
      'set.agyTitle': 'Ứng dụng Antigravity',
      'set.agyDesc': 'Mở Antigravity kết nối sẵn qua cầu nối mà không chỉnh sửa file cài đặt.',
      'set.export': 'Xuất cấu hình',
      'set.status': 'Trạng thái',
      'set.version': 'Phiên bản',
      'set.exe': 'Đường dẫn app',
      'set.route': 'Tuyến tài khoản',
      'set.bridgeUrl': 'Địa chỉ cầu nối',
      'set.detected': 'Đã tìm thấy',
      'set.notFound': 'Chưa tìm thấy',
      'set.bridgeTitle': 'Cài đặt cầu nối',
      'set.port': 'Cổng nội bộ (cần mở lại app)',
      'set.timeout': 'Thời gian chờ tối đa (giây)',
      'set.agyFolder': 'Thư mục Antigravity tùy chỉnh (tùy chọn)',
      'set.save': 'Lưu cài đặt',
      'update.title': 'Cập nhật phần mềm',
      'update.desc': 'Tự kiểm tra GitHub Releases và cập nhật bản mới mà vẫn giữ nguyên cấu hình.',
      'update.check': 'Kiểm tra cập nhật',
      'update.checking': 'Đang kiểm tra...',
      'update.install': 'Cập nhật & Khởi động lại',
      'update.downloading': 'Đang tải...',
      'update.installing': 'Đang cài đặt...',
      'update.current': 'Bản hiện tại',
      'update.latest': 'Bản mới nhất',
      'update.notes': 'Ghi chú bản phát hành',
      'update.st.idle': 'Chưa kiểm tra',
      'update.st.checking': 'Đang kiểm tra GitHub...',
      'update.st.up_to_date': 'Đang ở bản mới nhất',
      'update.st.available': 'Có bản cập nhật mới',
      'update.st.downloading': 'Đang tải bộ cài...',
      'update.st.installing': 'Đang cài đặt & khởi động lại...',
      'native.empty': 'Mở Antigravity một lần để tự nhận diện danh sách model.',
      'native.noMatch': 'Không có model nào trong nhóm này khớp tìm kiếm.',
      'rules.empty': 'Chưa có quy tắc tùy chỉnh. Tính năng tự khớp đang xử lý các model trùng tên.',
      'select.model': '— chọn model remote —',
      'toast.saved': 'Đã lưu',
      'toast.syncFirst': 'Hãy đồng bộ model trước trong tab Nguồn & Model',
    },
  };

  let lang = localStorage.getItem('agy_bridge_lang') === 'vi' ? 'vi' : 'en';
  let config = null;
  let nativeModelsCache = [];
  let activeTab = 'routing';
  let nativeCategory = 'chat';
  let logsOpen = false;
  let logSourceFilter = 'all';
  let latestLogEntries = [];
  let latestUpdateStatus = null;
  let showExtAdvanced = false;
  let setupDismissed = localStorage.getItem('agy_bridge_setup_dismissed') === '1';
  const expandedRemoteEdits = new Set();
  let toastTimer = null;

  const $ = (id) => document.getElementById(id);
  const t = (key) => I18N[lang]?.[key] || I18N.en[key] || key;

  function applyStaticI18n() {
    document.documentElement.lang = lang;
    document.querySelectorAll('[data-i18n]').forEach((el) => {
      el.textContent = t(el.dataset.i18n);
    });
    document.querySelectorAll('[data-i18n-placeholder]').forEach((el) => {
      el.placeholder = t(el.dataset.i18nPlaceholder);
    });
    document.querySelectorAll('.lang-btn').forEach((btn) => {
      btn.classList.toggle('is-remote', btn.dataset.lang === lang);
    });
    const logBtn = $('btn-toggle-logs');
    if (logBtn) logBtn.textContent = logsOpen ? t('logs.hide') : t('logs.open');
    requestAnimationFrame(syncTabIndicator);
  }

  function showToast(msg) {
    const el = $('toast');
    el.textContent = msg;
    el.classList.remove('hidden');
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => el.classList.add('hidden'), 2800);
  }

  async function api(path, options = {}) {
    const res = await fetch(path, {
      credentials: 'same-origin',
      headers: { 'Content-Type': 'application/json', ...(options.headers || {}) },
      ...options,
    });
    if (res.status === 401) {
      $('auth-banner').classList.remove('hidden');
      throw new Error('Unauthorized');
    }
    const data = await res.json().catch(() => ({}));
    if (!res.ok) throw new Error(data.error || `HTTP ${res.status}`);
    $('auth-banner').classList.add('hidden');
    return data;
  }

  function esc(str) {
    return String(str ?? '').replace(/[&<>"']/g, (c) => ({
      '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;',
    })[c]);
  }

  function fmtTime(ms) {
    if (!ms) return '—';
    return new Date(ms).toLocaleTimeString([], { hour12: false });
  }

  function isBgModel(id) {
    const s = String(id || '').toLowerCase();
    return s.includes('flash-lite') || s.startsWith('tab_') || s.endsWith('-sonar') || s.includes('embedding') || s === 'gemini-2.5-flash' || s === 'gemini-2.5-flash-thinking' || s === 'gemini-3-flash';
  }

  function isAgentNative(m) {
    const hay = `${m.id || ''} ${m.displayName || ''}`.toLowerCase();
    return hay.includes('orchestrator') || hay.includes('worker');
  }

  async function loadAll() {
    config = await api('/api/config');
    renderAll();
    await Promise.all([refreshTraffic(), refreshAntigravity(), refreshNativeModels(true), refreshUpdateStatus()]);
  }

  function renderAll() {
    renderHeader();
    renderSetupGuide();
    renderRules();
    renderRemotes();
    renderExternalModels();
    renderNativeTable();
    renderSettings();
    if (latestUpdateStatus) renderUpdateStatus(latestUpdateStatus);
  }

  async function saveConfig(next, notice = t('toast.saved')) {
    config = await api('/api/config', { method: 'PUT', body: JSON.stringify(next) });
    renderAll();
    await refreshNativeModels(true);
    showToast(notice);
  }

  function renderHeader() {
    if (!config) return;
    $('proxy-addr').textContent = `${config.server.host}:${config.server.port}`;
    const isRemote = config.masterMode === 'remote';
    $('mode-remote').className = `seg-btn ${isRemote ? 'is-remote' : ''}`;
    $('mode-account').className = `seg-btn ${!isRemote ? 'is-account' : ''}`;
  }

  function renderSetupGuide() {
    const guide = $('setup-guide');
    if (!guide || !config) return;
    const hasProvider = (config.remotes || []).some((r) => r.baseUrl && r.baseUrl.trim());
    const hasModels = (config.models || []).some((m) => m.enabled);
    const hasNative = nativeModelsCache.length > 0;
    const allDone = hasProvider && hasModels && hasNative;

    guide.classList.toggle('hidden', setupDismissed || allDone);
    if (setupDismissed || allDone) return;

    const s1 = $('step-provider');
    const s2 = $('step-models');
    const s3 = $('step-launch');
    s1.classList.toggle('is-done', hasProvider);
    s2.classList.toggle('is-done', hasModels);
    s3.classList.toggle('is-done', hasNative);

    s1.querySelector('.step-num').textContent = hasProvider ? '✓' : '1';
    s2.querySelector('.step-num').textContent = hasModels ? '✓' : '2';
    s3.querySelector('.step-num').textContent = hasNative ? '✓' : '3';
    $('btn-step-provider').classList.toggle('hidden', hasProvider);
    $('btn-step-models').classList.toggle('hidden', !hasProvider || hasModels);
    $('btn-step-launch').classList.toggle('hidden', hasNative);
  }

  function modelOptionsHtml(selectedId) {
    const models = (config?.models || []).filter((m) => m.enabled);
    const opts = [`<option value="">${esc(t('select.model'))}</option>`];
    for (const m of models) {
      const sel = m.id === selectedId ? ' selected' : '';
      opts.push(`<option value="${esc(m.id)}"${sel}>${esc(m.displayName)}</option>`);
    }
    return opts.join('');
  }

  async function upsertNativeRule(nativeId, target, chosenModelId) {
    const next = structuredClone(config);
    const exact = next.rules.find(
      (r) => r.kind === 'model_pattern' && r.pattern.trim().toLowerCase() === nativeId.toLowerCase(),
    );
    const fallbackModel = next.models.find(
      (m) => m.enabled && m.upstreamModel.toLowerCase() === nativeId.toLowerCase(),
    ) || next.models.find((m) => m.enabled);
    const resolvedId = target === 'remote' ? (chosenModelId || exact?.targetModelId || fallbackModel?.id || null) : null;
    if (target === 'remote' && !resolvedId) {
      showToast(t('toast.syncFirst'));
      return;
    }
    if (exact) {
      exact.enabled = true;
      exact.target = target;
      exact.targetModelId = resolvedId;
    } else {
      next.rules.unshift({
        id: `rule-native-${Date.now()}`,
        label: `Native: ${nativeId}`,
        enabled: true,
        kind: 'model_pattern',
        pattern: nativeId,
        target,
        targetModelId: resolvedId,
      });
    }
    await saveConfig(next, target === 'remote' ? `${nativeId} → ${resolvedId}` : `${nativeId} → ${t('mode.account')}`);
  }

  function renderNativeTable() {
    const tbody = $('native-models-tbody');
    if (!tbody) return;
    const q = ($('native-filter')?.value || '').trim().toLowerCase();

    const rows = nativeModelsCache.filter((m) => {
      const agent = isAgentNative(m);
      if (nativeCategory === 'chat' && (m.isBackground || agent)) return false;
      if (nativeCategory === 'agent' && !agent) return false;
      if (nativeCategory === 'background' && !m.isBackground) return false;
      if (!q) return true;
      return m.id.toLowerCase().includes(q) || (m.displayName || '').toLowerCase().includes(q);
    });

    if (!nativeModelsCache.length) {
      tbody.innerHTML = `<tr><td colspan="4" class="empty-row">${esc(t('native.empty'))}</td></tr>`;
      return;
    }
    if (!rows.length) {
      tbody.innerHTML = `<tr><td colspan="4" class="empty-row">${esc(t('native.noMatch'))}</td></tr>`;
      return;
    }

    tbody.innerHTML = rows.map((m) => {
      const isRemote = m.resolvedTarget === 'remote';
      const routeBadge = isRemote
        ? `<span class="badge badge-remote mono">${esc(m.resolvedModel)}</span>`
        : `<span class="badge badge-account">${esc(t('mode.account'))}</span>`;
      const primaryTitle = m.displayName && m.displayName !== m.id ? m.displayName : m.id;
      const metaParts = [];
      if (primaryTitle !== m.id) metaParts.push(`<span class="mono">${esc(m.id)}</span>`);
      if (m.hits > 0) metaParts.push(`<span class="mono">${m.hits} req</span>`);
      if (m.matchedRule) metaParts.push(`<span>${esc(m.matchedRule)}</span>`);

      return `
        <tr data-native-id="${esc(m.id)}">
          <td>
            <div><strong>${esc(primaryTitle)}</strong></div>
            ${metaParts.length ? `<div class="model-sub">${metaParts.join(' · ')}</div>` : ''}
          </td>
          <td>${routeBadge}</td>
          <td>
            <div class="segmented" role="group" aria-label="Route for ${esc(m.id)}">
              <button type="button" class="seg-btn nm-ovr ${!isRemote ? 'is-account' : ''}" data-src="account">${esc(t('mode.account'))}</button>
              <button type="button" class="seg-btn nm-ovr ${isRemote ? 'is-remote' : ''}" data-src="remote">${esc(t('mode.remote'))}</button>
            </div>
          </td>
          <td>
            <select class="nm-model ${isRemote ? 'select-remote-active' : ''}" ${!isRemote ? 'disabled' : ''} aria-label="Remote model for ${esc(m.id)}">
              ${modelOptionsHtml(isRemote ? (m.resolvedModelId || '') : '')}
            </select>
          </td>
        </tr>`;
    }).join('');

    tbody.querySelectorAll('tr[data-native-id]').forEach((row) => {
      const nativeId = row.dataset.nativeId;
      const selectEl = row.querySelector('.nm-model');

      row.querySelectorAll('.nm-ovr').forEach((btn) => {
        btn.addEventListener('click', async () => {
          try {
            await upsertNativeRule(nativeId, btn.dataset.src, selectEl.value || null);
          } catch (err) {
            showToast(err.message);
          }
        });
      });

      selectEl.addEventListener('change', async (e) => {
        const chosen = e.target.value;
        if (!chosen) return;
        try {
          await upsertNativeRule(nativeId, 'remote', chosen);
        } catch (err) {
          showToast(err.message);
          refreshNativeModels(true);
        }
      });
    });
  }

  async function refreshNativeModels(force = false) {
    try {
      const tbody = $('native-models-tbody');
      if (!force && document.activeElement && tbody && tbody.contains(document.activeElement)) {
        return;
      }
      const data = await api('/api/native-models');
      nativeModelsCache = data.models || [];
      renderSetupGuide();
      renderNativeTable();
    } catch { /* ignore */ }
  }

  function renderRules() {
    if ($('chk-auto-map')) $('chk-auto-map').checked = config?.autoMapNative !== false;
    if ($('chk-hide-bg')) $('chk-hide-bg').checked = config?.hideBackgroundInPicker !== false;
    if ($('chk-hide-dups')) $('chk-hide-dups').checked = config?.hideMappedDuplicatesInPicker !== false;

    const rules = config?.rules || [];
    const enabledCount = rules.filter((r) => r.enabled).length;
    const autoState = config?.autoMapNative !== false ? 'Auto-match ON' : 'Auto-match OFF';
    const badge = $('adv-summary-badge');
    if (badge) badge.textContent = `${enabledCount} rule${enabledCount === 1 ? '' : 's'} · ${autoState}`;

    const tbody = $('rules-tbody');
    if (!rules.length) {
      tbody.innerHTML = `<tr><td colspan="6" class="empty-row">${esc(t('rules.empty'))}</td></tr>`;
      $('nr-model').innerHTML = modelOptionsHtml('');
      return;
    }

    tbody.innerHTML = rules.map((r) => {
      const isRemote = r.target === 'remote';
      const matchBadge = r.kind === 'web_search'
        ? `<span class="badge badge-neutral">${esc(t('rules.kind.search'))}</span>`
        : `<span class="mono">${esc(r.pattern || '*')}</span>`;
      return `
        <tr data-rule-id="${esc(r.id)}">
          <td><input type="checkbox" class="rule-enabled" ${r.enabled ? 'checked' : ''} aria-label="Enable ${esc(r.label)}" /></td>
          <td><strong>${esc(r.label)}</strong></td>
          <td>${matchBadge}</td>
          <td>
            <div class="segmented" role="group" aria-label="Source for ${esc(r.label)}">
              <button type="button" class="seg-btn rule-src ${!isRemote ? 'is-account' : ''}" data-src="account">${esc(t('mode.account'))}</button>
              <button type="button" class="seg-btn rule-src ${isRemote ? 'is-remote' : ''}" data-src="remote">${esc(t('mode.remote'))}</button>
            </div>
          </td>
          <td>
            <select class="rule-model ${isRemote ? 'select-remote-active' : ''}" ${!isRemote ? 'disabled' : ''} aria-label="Target model for ${esc(r.label)}">
              ${modelOptionsHtml(r.targetModelId || '')}
            </select>
          </td>
          <td><button type="button" class="btn-icon rule-del" title="${esc(t('action.remove'))}">&times;</button></td>
        </tr>`;
    }).join('');

    tbody.querySelectorAll('tr[data-rule-id]').forEach((row) => {
      const id = row.dataset.ruleId;
      const rule = () => config.rules.find((r) => r.id === id);

      row.querySelector('.rule-enabled').addEventListener('change', async (e) => {
        const next = structuredClone(config);
        const target = next.rules.find((r) => r.id === id);
        target.enabled = e.target.checked;
        try { await saveConfig(next); }
        catch (err) { showToast(err.message); renderRules(); }
      });

      row.querySelectorAll('.rule-src').forEach((btn) => {
        btn.addEventListener('click', async () => {
          const src = btn.dataset.src;
          const r = rule();
          let targetModelId = r.targetModelId || null;
          if (src === 'remote' && !targetModelId) {
            const first = config.models.find((m) => m.enabled);
            if (!first) {
              showToast(t('toast.syncFirst'));
              return;
            }
            targetModelId = first.id;
          }
          try {
            config = await api(`/api/rules/${encodeURIComponent(id)}/target`, {
              method: 'POST',
              body: JSON.stringify({ target: src, targetModelId }),
            });
            renderRules();
            await refreshNativeModels(true);
            showToast(`${r.label} → ${src === 'remote' ? t('mode.remote') : t('mode.account')}`);
          } catch (err) {
            showToast(err.message);
          }
        });
      });

      row.querySelector('.rule-model').addEventListener('change', async (e) => {
        const val = e.target.value;
        try {
          config = await api(`/api/rules/${encodeURIComponent(id)}/target`, {
            method: 'POST',
            body: JSON.stringify({ target: 'remote', targetModelId: val }),
          });
          renderRules();
          await refreshNativeModels(true);
          showToast(t('toast.saved'));
        } catch (err) {
          showToast(err.message);
          renderRules();
        }
      });

      row.querySelector('.rule-del').addEventListener('click', async () => {
        const next = structuredClone(config);
        next.rules = next.rules.filter((r) => r.id !== id);
        try { await saveConfig(next); } catch (err) { showToast(err.message); }
      });
    });

    $('nr-model').innerHTML = modelOptionsHtml('');
  }

  async function syncRemoteById(id) {
    const res = await api(`/api/remotes/${encodeURIComponent(id)}/sync`, { method: 'POST' });
    config = res.config;
    renderAll();
    await refreshNativeModels(true);
    showToast(`Synced ${res.total} model(s) (+${res.added})`);
  }

  function renderRemotes() {
    const list = $('remotes-list');
    const remotes = config?.remotes || [];
    if (!remotes.length) {
      list.innerHTML = `<div class="card empty-row">${esc(t('prov.empty'))}</div>`;
      $('nm-remote').innerHTML = '';
      return;
    }

    list.innerHTML = remotes.map((rem) => {
      const count = (config.models || []).filter((m) => m.remoteId === rem.id && m.enabled).length;
      const isEditing = expandedRemoteEdits.has(rem.id);
      return `
        <div class="card remote-card" data-remote-id="${esc(rem.id)}">
          <div class="remote-card-top">
            <div class="remote-meta">
              <div>
                <strong>${esc(rem.name)}</strong>
                <span class="mono badge badge-neutral">${count} models</span>
              </div>
              <div class="remote-url mono">${esc(rem.baseUrl)}</div>
            </div>
            <div class="inline-actions">
              <button type="button" class="btn btn-primary btn-sm rem-sync">${esc(t('prov.sync'))}</button>
              <button type="button" class="btn btn-secondary btn-sm rem-test">${esc(t('action.test'))}</button>
              <button type="button" class="btn btn-ghost btn-sm rem-toggle-edit">${esc(isEditing ? t('action.done') : t('action.edit'))}</button>
            </div>
          </div>
          <div class="remote-edit-drawer ${isEditing ? '' : 'hidden'}">
            <input type="url" class="rem-edit-url mono" value="${esc(rem.baseUrl)}" placeholder="http://127.0.0.1:8317/v1beta" aria-label="Server URL" />
            <input type="password" class="rem-edit-key mono" value="${esc(rem.apiKey)}" placeholder="API key" aria-label="API Key" />
            <div class="inline-actions">
              <button type="button" class="btn btn-primary btn-sm rem-save">${esc(t('action.save'))}</button>
              <button type="button" class="btn btn-ghost btn-sm rem-del">${esc(t('action.remove'))}</button>
            </div>
          </div>
        </div>`;
    }).join('');

    list.querySelectorAll('.remote-card').forEach((card) => {
      const id = card.dataset.remoteId;
      card.querySelector('.rem-toggle-edit').addEventListener('click', () => {
        if (expandedRemoteEdits.has(id)) expandedRemoteEdits.delete(id);
        else expandedRemoteEdits.add(id);
        renderRemotes();
      });

      card.querySelector('.rem-save').addEventListener('click', async () => {
        const next = structuredClone(config);
        const rem = next.remotes.find((r) => r.id === id);
        rem.baseUrl = card.querySelector('.rem-edit-url').value.trim();
        rem.apiKey = card.querySelector('.rem-edit-key').value.trim();
        const hadModels = next.models.some((m) => m.remoteId === id);
        expandedRemoteEdits.delete(id);
        try {
          await saveConfig(next, `${t('toast.saved')} ${rem.name}`);
          if (!hadModels && rem.baseUrl) await syncRemoteById(id);
        } catch (err) { showToast(err.message); }
      });

      card.querySelector('.rem-test').addEventListener('click', async () => {
        try {
          const res = await api(`/api/remotes/${encodeURIComponent(id)}/test`, { method: 'POST' });
          showToast(res.ok ? `Connected (${res.modelCount} models)` : `Failed: ${res.error}`);
        } catch (err) { showToast(err.message); }
      });

      card.querySelector('.rem-sync').addEventListener('click', async () => {
        try { await syncRemoteById(id); } catch (err) { showToast(err.message); }
      });

      card.querySelector('.rem-del').addEventListener('click', async () => {
        const next = structuredClone(config);
        next.remotes = next.remotes.filter((r) => r.id !== id);
        next.models = next.models.filter((m) => m.remoteId !== id);
        expandedRemoteEdits.delete(id);
        try { await saveConfig(next); } catch (err) { showToast(err.message); }
      });
    });

    $('nm-remote').innerHTML = remotes.map((r) => `<option value="${esc(r.id)}">${esc(r.name)}</option>`).join('');
  }

  function visibleExternalModels() {
    const q = ($('models-filter')?.value || '').trim().toLowerCase();
    return (config?.models || []).filter(
      (m) => !q || m.displayName.toLowerCase().includes(q) || m.upstreamModel.toLowerCase().includes(q) || m.id.toLowerCase().includes(q),
    );
  }

  function renderExternalModels() {
    $('chk-group-thinking').checked = !!config?.groupThinkingLevels;
    $('chk-ext-advanced').checked = showExtAdvanced;
    $('ext-advanced-bar').classList.toggle('hidden', !showExtAdvanced);
    document.querySelectorAll('#models-table .col-adv').forEach((el) => el.classList.toggle('hidden', !showExtAdvanced));

    const tbody = $('models-tbody');
    const allModels = config?.models || [];
    const models = visibleExternalModels();
    const toggleAll = $('chk-toggle-all-models');
    if (toggleAll) {
      toggleAll.checked = models.length > 0 && models.every((m) => m.enabled);
      toggleAll.indeterminate = models.some((m) => m.enabled) && !toggleAll.checked;
    }

    const colSpan = showExtAdvanced ? 6 : 4;
    if (!allModels.length) {
      tbody.innerHTML = `<tr><td colspan="${colSpan}" class="empty-row">${esc(t('ext.empty'))}</td></tr>`;
      $('nm-fallback').innerHTML = modelOptionsHtml('');
      return;
    }
    if (!models.length) {
      tbody.innerHTML = `<tr><td colspan="${colSpan}" class="empty-row">${esc(t('ext.noMatch'))}</td></tr>`;
      return;
    }

    tbody.innerHTML = models.map((m) => {
      const fb = (m.fallbackModels || [])[0] || '';
      const roles = m.nativeRoles || [];
      const hasOrch = roles.includes('orchestrator');
      const hasExec = roles.includes('executor');
      return `
        <tr data-model-id="${esc(m.id)}">
          <td><input type="checkbox" class="m-enabled" ${m.enabled ? 'checked' : ''} aria-label="Enable ${esc(m.displayName)}" /></td>
          <td>
            <div>
              <strong>${esc(m.displayName)}</strong>
              ${isBgModel(m.upstreamModel) ? '<span class="badge badge-neutral" style="margin-left:6px">bg</span>' : ''}
            </div>
            <div class="model-sub mono">${esc(m.remoteId)} / ${esc(m.upstreamModel)}</div>
          </td>
          <td>
            <label class="check-inline">
              <input type="checkbox" class="m-picker" ${m.showInPicker ? 'checked' : ''} />
              <span>${esc(t('ext.show'))}</span>
            </label>
          </td>
          <td>
            <button type="button" class="role-pill m-role ${hasOrch ? 'is-on' : ''}" data-role="orchestrator">Orchestrator</button>
            <button type="button" class="role-pill m-role ${hasExec ? 'is-on' : ''}" data-role="executor">Worker</button>
          </td>
          <td class="col-adv ${showExtAdvanced ? '' : 'hidden'}">
            <select class="m-fb" aria-label="Backup for ${esc(m.displayName)}">${modelOptionsHtml(fb)}</select>
          </td>
          <td class="col-adv ${showExtAdvanced ? '' : 'hidden'}">
            <button type="button" class="btn-icon m-del" title="${esc(t('action.remove'))}">&times;</button>
          </td>
        </tr>`;
    }).join('');

    tbody.querySelectorAll('tr[data-model-id]').forEach((row) => {
      const id = row.dataset.modelId;
      row.querySelector('.m-enabled').addEventListener('change', async (e) => {
        const next = structuredClone(config);
        next.models.find((m) => m.id === id).enabled = e.target.checked;
        try { await saveConfig(next); } catch (err) { showToast(err.message); }
      });

      row.querySelector('.m-picker').addEventListener('change', async (e) => {
        const next = structuredClone(config);
        next.models.find((m) => m.id === id).showInPicker = e.target.checked;
        try { await saveConfig(next); } catch (err) { showToast(err.message); }
      });

      row.querySelectorAll('.m-role').forEach((btn) => {
        btn.addEventListener('click', async () => {
          const role = btn.dataset.role;
          const next = structuredClone(config);
          const model = next.models.find((m) => m.id === id);
          model.nativeRoles = model.nativeRoles || [];
          if (model.nativeRoles.includes(role)) {
            model.nativeRoles = model.nativeRoles.filter((r) => r !== role);
          } else {
            model.nativeRoles.push(role);
          }
          try { await saveConfig(next); } catch (err) { showToast(err.message); }
        });
      });

      row.querySelector('.m-fb').addEventListener('change', async (e) => {
        const next = structuredClone(config);
        const model = next.models.find((m) => m.id === id);
        model.fallbackModels = e.target.value ? [e.target.value] : [];
        try { await saveConfig(next); } catch (err) { showToast(err.message); }
      });

      row.querySelector('.m-del').addEventListener('click', async () => {
        const next = structuredClone(config);
        next.models = next.models.filter((m) => m.id !== id);
        for (const r of next.rules) {
          if (r.targetModelId === id) {
            r.target = 'account';
            r.targetModelId = null;
          }
        }
        try { await saveConfig(next); } catch (err) { showToast(err.message); }
      });
    });

    $('nm-fallback').innerHTML = modelOptionsHtml('');
  }

  async function refreshTraffic() {
    try {
      const data = await api('/api/traffic');
      const s = data.stats || {};
      $('kpi-total').textContent = s.totalRequests ?? 0;
      $('kpi-remote').textContent = s.remoteRequests ?? 0;
      $('kpi-account').textContent = s.accountRequests ?? 0;
      $('kpi-failed').textContent = s.failedRequests ?? 0;
      if (s.detectedRoute) {
        const rb = $('route-badge');
        rb.textContent = s.detectedRoute;
        rb.classList.remove('hidden');
      }

      const tbody = $('traffic-tbody');
      const events = data.events || [];
      if (!events.length) {
        tbody.innerHTML = `<tr><td colspan="7" class="empty-row">${esc(t('act.empty'))}</td></tr>`;
        return;
      }
      tbody.innerHTML = events.map((ev) => {
        const srcCls = ev.targetKind === 'remote' ? 'badge-remote' : ev.targetKind === 'account' ? 'badge-account' : 'badge-neutral';
        const stCls = ev.status >= 400 ? 'badge-danger' : 'badge-neutral';
        return `
          <tr>
            <td class="mono muted">${fmtTime(ev.timestampMs)}</td>
            <td class="mono">${esc(ev.requestedModel)}</td>
            <td><span class="badge ${srcCls}">${esc(ev.targetKind)}</span></td>
            <td class="mono">${esc(ev.routedTo)}</td>
            <td>${ev.matchedRule ? esc(ev.matchedRule) : '<span class="muted">—</span>'}</td>
            <td><span class="badge mono ${stCls}">${ev.status}</span></td>
            <td class="mono">${ev.latencyMs}ms</td>
          </tr>`;
      }).join('');
    } catch { /* ignore transient poll failures */ }
  }

  async function refreshAntigravity() {
    try {
      const st = await api('/api/antigravity');
      $('st-found').textContent = st.found ? t('set.detected') : t('set.notFound');
      $('st-version').textContent = st.version || '—';
      $('st-exe').textContent = st.executable || '—';
      $('st-route').textContent = st.detectedLogRoute || '—';
      $('st-proxy').textContent = st.proxyUrl || '—';
      if (st.detectedLogRoute && $('route-badge').classList.contains('hidden')) {
        $('route-badge').textContent = st.detectedLogRoute;
        $('route-badge').classList.remove('hidden');
      }
    } catch { /* ignore */ }
  }

  async function refreshLogs() {
    if (!logsOpen) return;
    try {
      const data = await api(`/api/logs?source=${encodeURIComponent(logSourceFilter)}`);
      latestLogEntries = data.entries || [];
      const el = $('logs-output');
      const stickBottom = el.scrollHeight - el.scrollTop - el.clientHeight < 36;
      if (!latestLogEntries.length) {
        el.innerHTML = `<div class="log-empty">${esc(t('logs.empty'))}</div>`;
        return;
      }
      el.innerHTML = latestLogEntries.map((entry) => {
        const tag = entry.source === 'antigravity' ? 'AGY' : entry.level;
        const lvlCls = entry.level === 'ERROR'
          ? 'log-tag-error'
          : entry.level === 'WARN'
            ? 'log-tag-warn'
            : '';
        return `<div class="log-line"><span class="log-ts">${fmtTime(entry.timestampMs)}</span><span class="log-tag ${lvlCls}">${esc(tag)}</span><span class="log-msg">${esc(entry.message)}</span></div>`;
      }).join('');
      if (stickBottom) el.scrollTop = el.scrollHeight;
    } catch { /* ignore */ }
  }

  function setLogsOpen(open) {
    logsOpen = open;
    $('detailed-logs-panel').classList.toggle('hidden', !open);
    const btn = $('btn-toggle-logs');
    btn.setAttribute('aria-expanded', String(open));
    btn.textContent = open ? t('logs.hide') : t('logs.open');
    if (open) refreshLogs();
  }

  function renderUpdateStatus(st) {
    if (!st) return;
    latestUpdateStatus = st;
    $('upd-current').textContent = `v${st.currentVersion}`;
    $('upd-latest').textContent = st.latestVersion ? `v${st.latestVersion}` : '—';

    const stateText = st.state === 'error'
      ? (st.error || 'Error')
      : (t(`update.st.${st.state}`) || st.state);
    $('upd-state').textContent = stateText;

    const installBtn = $('btn-install-update');
    const busy = st.state === 'downloading' || st.state === 'installing';
    installBtn.classList.toggle('hidden', !st.updateAvailable);
    installBtn.disabled = busy;
    installBtn.textContent = busy
      ? (st.state === 'downloading' ? t('update.downloading') : t('update.installing'))
      : t('update.install');

    const notesRow = $('upd-notes-row');
    if (st.releaseNotes) {
      notesRow.classList.remove('hidden');
      $('upd-notes').textContent = st.releaseNotes.slice(0, 600);
    } else {
      notesRow.classList.add('hidden');
    }

    const banner = $('update-banner');
    if (st.updateAvailable && st.latestVersion) {
      banner.classList.remove('hidden');
      $('update-banner-text').textContent = lang === 'vi'
        ? `Đã có agy-bridge v${st.latestVersion} (hiện tại: v${st.currentVersion}).`
        : `agy-bridge v${st.latestVersion} is available (current: v${st.currentVersion}).`;
      $('update-banner-link').href = st.releaseUrl || 'https://github.com/h2yq2a2g/agy-bridge/releases';
      const bannerBtn = $('btn-banner-update');
      bannerBtn.disabled = busy;
      bannerBtn.textContent = busy ? t('update.downloading') : t('update.install');
    } else {
      banner.classList.add('hidden');
    }
  }

  async function refreshUpdateStatus() {
    try {
      const st = await api('/api/update');
      renderUpdateStatus(st);
    } catch { /* ignore */ }
  }

  async function triggerUpdateCheck() {
    const btn = $('btn-check-update');
    btn.disabled = true;
    btn.textContent = t('update.checking');
    try {
      const st = await api('/api/update/check', { method: 'POST' });
      renderUpdateStatus(st);
      showToast(st.updateAvailable ? `v${st.latestVersion}` : (st.error || t('update.st.up_to_date')));
    } catch (err) {
      showToast(err.message);
    } finally {
      btn.disabled = false;
      btn.textContent = t('update.check');
    }
  }

  async function triggerUpdateInstall() {
    try {
      showToast(t('update.st.downloading'));
      const res = await api('/api/update/install', { method: 'POST' });
      if (res.status) renderUpdateStatus(res.status);
      showToast(t('update.st.installing'));
    } catch (err) {
      showToast(err.message);
      refreshUpdateStatus();
    }
  }

  function renderSettings() {
    if (!config) return;
    $('cfg-port').value = config.server.port;
    $('cfg-timeout').value = config.server.upstreamTimeoutSec;
    $('cfg-agy-path').value = config.antigravityResources || '';
  }

  // Tabs & Sliding Indicator
  function syncTabIndicator() {
    const ind = $('tab-indicator');
    const active = document.querySelector('.tab.is-active');
    if (!ind || !active) return;
    ind.style.transform = `translateX(${active.offsetLeft}px) scaleX(${active.offsetWidth})`;
    ind.classList.add('is-ready');
  }

  function switchTab(tabName) {
    const aliases = { native: 'routing', external: 'providers', orchestrator: 'providers', traffic: 'activity', antigravity: 'settings' };
    const resolved = aliases[tabName] || tabName;
    const tab = document.querySelector(`.tab[data-tab="${resolved}"]`);
    if (!tab) return;
    activeTab = resolved;
    document.querySelectorAll('.tab').forEach((el) => {
      const on = el === tab;
      el.classList.toggle('is-active', on);
      el.setAttribute('aria-selected', String(on));
    });
    syncTabIndicator();
    document.querySelectorAll('.panel').forEach((p) => p.classList.toggle('hidden', p.id !== `tab-${activeTab}`));
    if (activeTab === 'routing') refreshNativeModels(true);
    if (activeTab === 'activity') {
      refreshTraffic();
      if (logsOpen) refreshLogs();
    }
    if (activeTab === 'settings') {
      refreshAntigravity();
      refreshUpdateStatus();
    }
  }

  // Event Wiring
  document.querySelectorAll('.lang-btn').forEach((btn) => {
    btn.addEventListener('click', () => {
      lang = btn.dataset.lang;
      localStorage.setItem('agy_bridge_lang', lang);
      applyStaticI18n();
      renderAll();
      refreshAntigravity();
      if (logsOpen) refreshLogs();
    });
  });

  document.querySelectorAll('.tab').forEach((tab) => {
    tab.addEventListener('click', () => switchTab(tab.dataset.tab));
  });
  window.addEventListener('resize', syncTabIndicator);

  ['mode-remote', 'mode-account'].forEach((id) => {
    $(id).addEventListener('click', async () => {
      const mode = $(id).dataset.mode;
      try {
        await api('/api/mode', { method: 'POST', body: JSON.stringify({ masterMode: mode }) });
        config.masterMode = mode;
        renderHeader();
        await refreshNativeModels(true);
        showToast(`${mode === 'remote' ? t('mode.remote') : t('mode.account')}`);
      } catch (err) { showToast(err.message); }
    });
  });

  async function triggerLaunch() {
    try {
      const res = await api('/api/antigravity/launch', { method: 'POST' });
      showToast(`Launched ${res.executable}`);
    } catch (err) { showToast(err.message); }
  }
  $('btn-launch').addEventListener('click', triggerLaunch);
  $('btn-launch-2').addEventListener('click', triggerLaunch);
  $('btn-step-launch').addEventListener('click', triggerLaunch);

  $('btn-dismiss-setup').addEventListener('click', () => {
    setupDismissed = true;
    localStorage.setItem('agy_bridge_setup_dismissed', '1');
    renderSetupGuide();
  });
  $('btn-step-provider').addEventListener('click', () => {
    switchTab('providers');
    $('new-remote-form').classList.remove('hidden');
  });
  $('btn-step-models').addEventListener('click', async () => {
    const first = (config?.remotes || []).find((r) => r.baseUrl && r.baseUrl.trim());
    if (!first) {
      switchTab('providers');
      return;
    }
    try { await syncRemoteById(first.id); } catch (err) { showToast(err.message); }
  });

  document.querySelectorAll('.native-cat-btn').forEach((btn) => {
    btn.addEventListener('click', () => {
      nativeCategory = btn.dataset.cat;
      document.querySelectorAll('.native-cat-btn').forEach((b) => b.classList.toggle('is-remote', b === btn));
      renderNativeTable();
    });
  });

  $('native-filter').addEventListener('input', renderNativeTable);
  $('btn-refresh-native').addEventListener('click', () => refreshNativeModels(true));

  $('chk-auto-map').addEventListener('change', async (e) => {
    const next = structuredClone(config);
    next.autoMapNative = e.target.checked;
    try { await saveConfig(next); } catch (err) { showToast(err.message); }
  });
  $('chk-hide-bg').addEventListener('change', async (e) => {
    const next = structuredClone(config);
    next.hideBackgroundInPicker = e.target.checked;
    try { await saveConfig(next); } catch (err) { showToast(err.message); }
  });
  $('chk-hide-dups').addEventListener('change', async (e) => {
    const next = structuredClone(config);
    next.hideMappedDuplicatesInPicker = e.target.checked;
    try { await saveConfig(next); } catch (err) { showToast(err.message); }
  });

  $('btn-add-rule').addEventListener('click', () => $('new-rule-form').classList.toggle('hidden'));
  $('btn-cancel-rule').addEventListener('click', () => $('new-rule-form').classList.add('hidden'));
  $('nr-kind').addEventListener('change', (e) => {
    $('nr-pattern-wrap').classList.toggle('hidden', e.target.value === 'web_search');
  });
  $('new-rule-form').addEventListener('submit', async (e) => {
    e.preventDefault();
    const next = structuredClone(config);
    const kind = $('nr-kind').value;
    const target = $('nr-target').value;
    const targetModelId = $('nr-model').value || null;
    next.rules.unshift({
      id: `rule-${Date.now()}`,
      label: $('nr-label').value.trim(),
      enabled: true,
      kind,
      pattern: kind === 'web_search' ? '' : $('nr-pattern').value.trim(),
      target,
      targetModelId: target === 'remote' ? targetModelId : null,
    });
    try {
      await saveConfig(next);
      $('new-rule-form').reset();
      $('new-rule-form').classList.add('hidden');
    } catch (err) { showToast(err.message); }
  });

  $('btn-add-remote').addEventListener('click', () => $('new-remote-form').classList.toggle('hidden'));
  $('btn-cancel-remote').addEventListener('click', () => $('new-remote-form').classList.add('hidden'));
  $('new-remote-form').addEventListener('submit', async (e) => {
    e.preventDefault();
    const next = structuredClone(config);
    const newRemoteId = $('rem-id').value.trim();
    next.remotes.push({
      id: newRemoteId,
      name: $('rem-name').value.trim(),
      enabled: true,
      baseUrl: $('rem-url').value.trim(),
      authStyle: $('rem-auth').value,
      apiKey: $('rem-key').value.trim(),
      customHeaders: {},
    });
    try {
      await saveConfig(next);
      $('new-remote-form').reset();
      $('new-remote-form').classList.add('hidden');
      try { await syncRemoteById(newRemoteId); } catch { /* may need key/url check first */ }
    } catch (err) { showToast(err.message); }
  });

  async function setVisibleModelsEnabled(enabled) {
    const ids = new Set(visibleExternalModels().map((m) => m.id));
    if (!ids.size) return;
    const next = structuredClone(config);
    for (const m of next.models) {
      if (ids.has(m.id)) m.enabled = enabled;
    }
    try { await saveConfig(next); } catch (err) { showToast(err.message); }
  }

  $('models-filter').addEventListener('input', renderExternalModels);
  $('chk-group-thinking').addEventListener('change', async (e) => {
    const next = structuredClone(config);
    next.groupThinkingLevels = e.target.checked;
    try { await saveConfig(next); } catch (err) { showToast(err.message); }
  });
  $('chk-ext-advanced').addEventListener('change', (e) => {
    showExtAdvanced = e.target.checked;
    renderExternalModels();
  });
  $('btn-enable-all').addEventListener('click', () => setVisibleModelsEnabled(true));
  $('btn-disable-all').addEventListener('click', () => setVisibleModelsEnabled(false));
  $('chk-toggle-all-models').addEventListener('change', (e) => setVisibleModelsEnabled(e.target.checked));
  $('btn-clear-roles').addEventListener('click', async () => {
    const next = structuredClone(config);
    for (const m of next.models) m.nativeRoles = [];
    try { await saveConfig(next); } catch (err) { showToast(err.message); }
  });

  $('btn-add-model').addEventListener('click', () => $('new-model-form').classList.toggle('hidden'));
  $('btn-cancel-model').addEventListener('click', () => $('new-model-form').classList.add('hidden'));
  $('new-model-form').addEventListener('submit', async (e) => {
    e.preventDefault();
    const next = structuredClone(config);
    const remoteId = $('nm-remote').value;
    const upstream = $('nm-upstream').value.trim();
    const fb = $('nm-fallback').value;
    next.models.push({
      id: `${remoteId}/${upstream}`,
      remoteId,
      upstreamModel: upstream,
      displayName: $('nm-display').value.trim(),
      enabled: true,
      showInPicker: true,
      nativeRoles: [],
      fallbackModels: fb ? [fb] : [],
      contextWindow: 200000,
      maxOutputTokens: 65536,
      supportsImages: true,
      supportsThinking: true,
    });
    try {
      await saveConfig(next);
      $('new-model-form').reset();
      $('new-model-form').classList.add('hidden');
    } catch (err) { showToast(err.message); }
  });

  $('btn-refresh-traffic').addEventListener('click', () => {
    refreshTraffic();
    if (logsOpen) refreshLogs();
  });
  $('btn-clear-traffic').addEventListener('click', async () => {
    await api('/api/traffic', { method: 'DELETE' });
    refreshTraffic();
    showToast(t('action.clear'));
  });

  $('btn-toggle-logs').addEventListener('click', () => setLogsOpen(!logsOpen));
  $('btn-close-logs').addEventListener('click', () => setLogsOpen(false));
  $('btn-clear-logs').addEventListener('click', async () => {
    await api('/api/logs', { method: 'DELETE' });
    refreshLogs();
    showToast(t('logs.clear'));
  });
  $('btn-copy-logs').addEventListener('click', async () => {
    const text = latestLogEntries
      .map((e) => `${fmtTime(e.timestampMs)} [${e.source === 'antigravity' ? 'AGY' : e.level}] ${e.message}`)
      .join('\n');
    try {
      await navigator.clipboard.writeText(text);
      showToast(`${t('action.copy')} (${latestLogEntries.length})`);
    } catch {
      showToast('Clipboard denied');
    }
  });
  document.querySelectorAll('.log-src-btn').forEach((btn) => {
    btn.addEventListener('click', () => {
      logSourceFilter = btn.dataset.logSrc;
      document.querySelectorAll('.log-src-btn').forEach((b) => b.classList.toggle('is-remote', b === btn));
      refreshLogs();
    });
  });

  $('btn-check-update').addEventListener('click', triggerUpdateCheck);
  $('btn-install-update').addEventListener('click', triggerUpdateInstall);
  $('btn-banner-update').addEventListener('click', triggerUpdateInstall);

  $('btn-export-config').addEventListener('click', async () => {
    try {
      const data = await api('/api/export');
      const blob = new Blob([JSON.stringify(data, null, 2)], { type: 'application/json' });
      const url = URL.createObjectURL(blob);
      const a = document.createElement('a');
      a.href = url;
      a.download = 'agy-bridge-config-safe.json';
      a.click();
      URL.revokeObjectURL(url);
    } catch (err) { showToast(err.message); }
  });

  $('settings-form').addEventListener('submit', async (e) => {
    e.preventDefault();
    const next = structuredClone(config);
    next.server.port = Number($('cfg-port').value) || 24190;
    next.server.upstreamTimeoutSec = Number($('cfg-timeout').value) || 180;
    next.antigravityResources = $('cfg-agy-path').value.trim() || null;
    try { await saveConfig(next); } catch (err) { showToast(err.message); }
  });

  // Boot
  applyStaticI18n();
  if (location.hash) switchTab(location.hash.slice(1));
  else requestAnimationFrame(syncTabIndicator);

  loadAll().catch((err) => showToast(err.message));
  setInterval(() => {
    if (document.visibilityState === 'visible') {
      refreshTraffic();
      if (activeTab === 'routing') refreshNativeModels();
      if (activeTab === 'activity' && logsOpen) refreshLogs();
    }
  }, 2000);
})();
