(() => {
  'use strict';

  const I18N = {
    en: {
      skip: 'Skip to content',
      'mode.auto': 'Auto',
      'mode.remote': 'Remote',
      'mode.account': 'Account',
      'action.launch': 'Launch Antigravity',
      'action.relaunch': 'Relaunch Antigravity',
      'action.hookNow': 'Hook Antigravity',
      'action.enableWslMirrored': 'Enable Mirrored Mode',
      'action.enablingWslMirrored': 'Enabling…',
      'action.switchRemote': 'Switch to Remote',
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
      'banner.masterAccount': 'Master mode is set to Account — all per-model Remote rules below are paused.',
      'banner.proxyBypass': 'Antigravity appears to be calling Google directly and bypassing agy-bridge (e.g. after an auto-update).',
      'banner.wslMirrored': 'Antigravity WSL2 requires networkingMode=mirrored in .wslconfig so WSL can reach agy-bridge on 127.0.0.1.',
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
      'routing.webSearch': 'Web Search',
      'routing.bgFlash': 'Background Fallback',
      'routing.override': 'Override',
      'routing.resetAuto': 'Reset to auto',
      'routing.resetPreset': 'Default Preset',
      'routing.autoAllRemote': '100% Remote (Auto)',
      'routing.batch': 'Visible:',
      'routing.allRemote': 'All Remote',
      'routing.allAccount': 'All Account',
      'cov.allRemote': '100% Remote',
      'cov.mixed': 'Mixed routing',
      'cov.account': 'Account only',
      'cov.hiddenGoogle': '{n} Google-only hidden',
      'mismatch.desc': 'Antigravity calls or lists these models, but your remote server lacks an exact match. Choose a replacement below.',
      'mismatch.showBg': 'Show unused background ({n})',
      'mismatch.fallbackState': 'Not on server · fallback →',
      'mismatch.accountState': 'Not on server · using Account quota',
      'mismatch.titleOne': '1 model not found on remote server',
      'mismatch.titleMany': '{n} models not found on remote server',
      'chip.exact': 'Exact 1:1',
      'chip.fallback': 'Fallback (missing on server)',
      'chip.hiddenRemote': 'Hidden (not on server)',
      'chip.missingAccount': 'Not on server',
      'roles.cardTitle': 'Extra Models in Agent Pickers',
      'roles.cardDesc': 'Models routed above auto-appear in Antigravity. Add extra synced models here if needed.',
      'roles.none': 'Auto from routing rules above',
      'roles.add': '+ Add model...',
      'cat.chat': 'Chat',
      'cat.agent': 'Orchestrator & Worker',
      'cat.bg': 'Background',
      'cat.mismatch': 'Missing on Server',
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
      'adv.title': 'Custom Rules & Overrides',
      'opt.autoHook': 'Auto-hook Antigravity when launched directly',
      'opt.autoHookSub': 'Automatically restart and attach bridge + visual hooks if Antigravity starts without agy-bridge.',
      'opt.autoMap': 'Auto-match models with the same name to Remote',
      'opt.autoMapSub': 'Route native Antigravity models automatically when your remote server has the exact same ID.',
      'opt.groupThinkingSub': 'Collapse Low / Medium / High variants into one submenu entry in Antigravity.',
      'opt.hideBg': 'Hide background utility models from picker',
      'opt.hideBgSub': 'Exclude tab autocomplete, sonar, tiered, and flash-lite helpers from the main chat menu.',
      'opt.hideDups': 'Hide duplicate Remote items when auto-matched',
      'opt.hideDupsSub': 'Keep only the native item in Antigravity when a remote model shares the same ID.',
      'opt.mirrorRemote': 'Prioritize Remote catalog (hide Google-only models)',
      'opt.mirrorRemoteSub': 'When using Remote mode, hide Google chat models missing from your Remote server (keeps 1:1 matches, manual overrides, and Account routes).',
      'confirm.resetPreset': 'Reset all routing rules to the default preset? Custom per-model rules will be removed.',
      'confirm.wslMirrored': 'Write networkingMode=mirrored to %USERPROFILE%\\.wslconfig and run "wsl --shutdown" to apply? Running WSL distros/terminals will restart.',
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
      'prov.connected': 'Connected',
      'prov.offline': 'Offline',
      'prov.checking': 'Checking...',
      'prov.empty': 'No provider connected yet. Click Add Provider above to get started.',
      'ext.title': 'Synced Models',
      'ext.desc': 'Enable models to use them in Routing or show them in Antigravity\'s menu.',
      'ext.groupThinking': 'Group thinking levels',
      'ext.advanced': 'Advanced columns',
      'ext.filterAll': 'All',
      'ext.filterEnabled': 'Enabled',
      'ext.allProviders': 'All providers',
      'ext.hiddenMenu': 'hidden from menu',
      'ext.enableAll': 'Enable Visible',
      'ext.disableAll': 'Disable Visible',
      'ext.clearRoles': 'Clear All Roles',
      'ext.addManual': 'Add Model',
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
      'act.webSearch': 'Web Search',
      'logs.open': 'View Detailed Logs',
      'logs.hide': 'Hide Detailed Logs',
      'logs.title': 'Runtime Console Logs',
      'logs.clear': 'Clear Logs',
      'logs.empty': 'No console logs captured yet. Launch Antigravity or send a request to inspect live output.',
      'set.statusTitle': 'Status & Updates',
      'set.statusDesc': 'App connection health and bridge software updates.',
      'set.menuTitle': 'Antigravity Menu & Auto-Match',
      'set.menuDesc': 'Routing applies immediately. Reload Antigravity if you change menu options.',
      'set.advTitle': 'Advanced & Bridge Settings',
      'wp.title': 'Antigravity Background',
      'wp.desc': 'Display a custom image (PNG/APNG/JPG/WebP), animated GIF, or looping video (MP4/WebM) behind Antigravity without modifying its app files.',
      'wp.noImage': 'No media',
      'wp.choose': 'Choose Image / Video',
      'wp.remove': 'Remove',
      'wp.enable': 'Enable background',
      'wp.opacity': 'Visibility',
      'wp.blur': 'Blur',
      'wp.relaunchHint': 'Click "Launch Antigravity" above once after enabling so agy-bridge can inject the background.',
      'wp.savedHint': 'Background saved — click "Launch Antigravity" above to apply it.',
      'fx.title': 'Chat Mascot & Effects',
      'fx.desc': 'Pin an animated mascot (APNG, GIF, WebP, PNG, WebM/MP4) onto Antigravity\'s chat box and customize or replace the falling snow effect.',
      'fx.noMascot': 'No mascot',
      'fx.chooseMascot': 'Choose Mascot',
      'fx.mascotEnable': 'Show mascot',
      'fx.flipX': 'Flip horizontally',
      'fx.reactTyping': 'Hop while typing',
      'fx.size': 'Size',
      'fx.posX': 'Horizontal Pos',
      'fx.offsetY': 'Vertical Offset',
      'fx.particles': 'Chat Top Particles',
      'fx.p.native': 'Antigravity Default (Snow)',
      'fx.p.off': 'Hidden (Off)',
      'fx.p.sakura': 'Sakura Petals',
      'fx.p.fireflies': 'Fireflies',
      'fx.p.stars': 'Twinkling Stars',
      'fx.p.snow': 'Custom Snow',
      'fx.color': 'Particle Color',
      'fx.colorAuto': 'Auto',
      'fx.density': 'Density',
      'fx.speed': 'Speed',
      'fx.relaunchHint': 'Click "Launch Antigravity" above once after enabling so agy-bridge can inject chat effects.',
      'fx.savedHint': 'Chat effects saved — click "Launch Antigravity" above to apply them.',
      'set.agyTitle': 'Antigravity App',
      'set.agyDesc': 'Launch Antigravity connected to this bridge without modifying its app files.',
      'set.export': 'Export Config',
      'set.status': 'Status',
      'set.hookStatus': 'Hook Status',
      'set.running': 'Running',
      'set.stopped': 'Stopped',
      'set.version': 'Version',
      'set.exe': 'App Path',
      'set.route': 'Account Route',
      'set.proxyConn': 'Bridge Connection',
      'set.connOk': 'Connected via bridge',
      'set.connBypass': 'Bypassing bridge (unhooked)',
      'set.wslMirrored': 'WSL2 (Mirrored Mode)',
      'set.wslReady': 'Mirrored mode enabled',
      'set.wslNeedsMirrored': 'NAT — Mirrored mode required for WSL',
      'hook.off': 'Antigravity: OFF',
      'hook.hooked': 'ON · Hooked',
      'hook.proxy_only': 'ON · Proxy only',
      'hook.unhooked': 'ON · Unhooked',
      'hook.hooking': 'Hooking...',
      'hook.detail.off': 'Antigravity is not running',
      'hook.detail.hooked': 'Proxy + Visual/CDP attached',
      'hook.detail.proxy_only': 'Proxy attached (no CDP debugger port)',
      'hook.detail.unhooked': 'Bypassing bridge (relaunch to hook)',
      'hook.detail.hooking': 'Attaching bridge & CDP...',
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
      'select.autoMount': 'Auto (1:1)',
      'toast.saved': 'Saved',
      'toast.syncFirst': 'Sync remote models first in Providers & Models',
      'toast.noEnabledRemote': 'Add or enable a provider in Providers & Models first',
      'toast.batchRemote': 'Visible models routed to Remote',
      'toast.batchAccount': 'Visible models set to Account',
      'toast.presetRestored': 'Restored default routing preset',
      'toast.allRemoteClean': '100% Remote routing enabled',
      'toast.allRemoteMismatches': '100% Remote active ({n} mismatched model(s) ready to pick below)',
      'toast.wslMirroredOk': 'WSL2 mirrored mode enabled. Relaunch Antigravity if WSL was active.',
      'toast.wslMirroredAlready': 'WSL2 mirrored mode is already enabled.',
    },
    vi: {
      skip: 'Chuyển tới nội dung chính',
      'mode.auto': 'Tự động',
      'mode.remote': 'Remote',
      'mode.account': 'Tài khoản',
      'action.launch': 'Mở Antigravity',
      'action.relaunch': 'Mở lại qua Bridge',
      'action.hookNow': 'Hook Antigravity',
      'action.enableWslMirrored': 'Bật chế độ Mirrored',
      'action.enablingWslMirrored': 'Đang bật…',
      'action.switchRemote': 'Bật lại Remote',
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
      'banner.masterAccount': 'Chế độ tổng đang ở Tài khoản — toàn bộ quy tắc Remote bên dưới đang tạm bỏ qua.',
      'banner.proxyBypass': 'Antigravity đang gọi thẳng Google và bỏ qua agy-bridge (thường xảy ra sau khi app tự cập nhật).',
      'banner.wslMirrored': 'Antigravity WSL2 cần bật networkingMode=mirrored trong .wslconfig để WSL kết nối vào agy-bridge (127.0.0.1).',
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
      'routing.webSearch': 'Tìm kiếm Web',
      'routing.bgFlash': 'Fallback nền',
      'routing.override': 'Ghi đè',
      'routing.resetAuto': 'Về tự động',
      'routing.resetPreset': 'Preset mặc định',
      'routing.autoAllRemote': '100% Remote (Tự động)',
      'routing.batch': 'Đang hiện:',
      'routing.allRemote': 'Remote hết',
      'routing.allAccount': 'Tài khoản hết',
      'cov.allRemote': '100% Remote',
      'cov.mixed': 'Hỗn hợp',
      'cov.account': 'Chỉ dùng Tài khoản',
      'cov.hiddenGoogle': 'Đã ẩn {n} model chỉ có ở Google',
      'mismatch.desc': 'Antigravity đòi các model này nhưng server Remote chưa có đúng tên. Chọn model thay thế bên dưới.',
      'mismatch.showBg': 'Hiện model nền chưa gọi ({n})',
      'mismatch.fallbackState': 'Server chưa có · đang fallback →',
      'mismatch.accountState': 'Server chưa có · đang dùng quota Tài khoản',
      'mismatch.titleOne': '1 model lệch tên / server chưa có',
      'mismatch.titleMany': '{n} model lệch tên / server chưa có',
      'chip.exact': 'Khớp 1:1',
      'chip.fallback': 'Lệch tên · Fallback',
      'chip.hiddenRemote': 'Đã ẩn (Remote không có)',
      'chip.missingAccount': 'Server chưa có',
      'roles.cardTitle': 'Model thêm vào menu Agent',
      'roles.cardDesc': 'Model điều hướng ở trên tự hiện trong Antigravity; thêm model ngoài ở đây nếu cần.',
      'roles.none': 'Tự động theo điều hướng ở trên',
      'roles.add': '+ Thêm model...',
      'cat.chat': 'Chat',
      'cat.agent': 'Orchestrator & Worker',
      'cat.bg': 'Chạy nền',
      'cat.mismatch': 'Lệch tên',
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
      'adv.title': 'Quy tắc tùy chỉnh',
      'opt.autoHook': 'Tự động hook khi Antigravity tự mở bên ngoài',
      'opt.autoHookSub': 'Tự khởi động lại và gắn bridge + hiệu ứng nền/mascot nếu Antigravity đang chạy mà chưa đi qua agy-bridge.',
      'opt.autoMap': 'Tự động khớp model trùng tên sang Remote',
      'opt.autoMapSub': 'Tự động điều hướng sang Remote khi server ngoài có đúng mã model mà Antigravity gọi.',
      'opt.groupThinkingSub': 'Gom các bản Low / Medium / High thành một mục chọn mức thinking trong menu Antigravity.',
      'opt.hideBg': 'Ẩn model chạy nền khỏi menu chọn',
      'opt.hideBgSub': 'Ẩn tab autocomplete, sonar, tiered và flash-lite khỏi menu chat chính.',
      'opt.hideDups': 'Ẩn mục Remote bị trùng khi đã tự khớp',
      'opt.hideDupsSub': 'Chỉ giữ lại mục gốc của Antigravity nếu đã có model Remote trùng tên.',
      'opt.mirrorRemote': 'Ưu tiên danh sách Remote (ẩn model chỉ có ở Google)',
      'opt.mirrorRemoteSub': 'Khi chạy Remote, ẩn các model chat của Google mà server Remote không có (vẫn giữ model khớp 1:1, ghi đè tay và model chạy Tài khoản).',
      'confirm.resetPreset': 'Khôi phục toàn bộ quy tắc về preset mặc định? Các quy tắc riêng hiện tại sẽ bị xóa.',
      'confirm.wslMirrored': 'Ghi networkingMode=mirrored vào %USERPROFILE%\\.wslconfig và chạy "wsl --shutdown" để áp dụng ngay? Các distro/terminal WSL đang chạy sẽ khởi động lại.',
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
      'prov.connected': 'Đã kết nối',
      'prov.offline': 'Không kết nối',
      'prov.checking': 'Đang kiểm tra...',
      'prov.empty': 'Chưa kết nối nguồn nào. Bấm Thêm nguồn ở trên để bắt đầu.',
      'ext.title': 'Model đã đồng bộ',
      'ext.desc': 'Bật model để dùng ở tab Điều hướng hoặc hiện trong menu chọn của Antigravity.',
      'ext.groupThinking': 'Gộp các mức thinking',
      'ext.advanced': 'Hiện cột nâng cao',
      'ext.filterAll': 'Tất cả',
      'ext.filterEnabled': 'Đang bật',
      'ext.allProviders': 'Mọi nguồn',
      'ext.hiddenMenu': 'ẩn khỏi menu',
      'ext.enableAll': 'Bật đang hiện',
      'ext.disableAll': 'Tắt đang hiện',
      'ext.clearRoles': 'Bỏ hết vai trò',
      'ext.addManual': 'Thêm model',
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
      'act.webSearch': 'Tìm web',
      'logs.open': 'Xem log chi tiết',
      'logs.hide': 'Ẩn log chi tiết',
      'logs.title': 'Log console trực tiếp',
      'logs.clear': 'Xóa log',
      'logs.empty': 'Chưa có log nào. Mở Antigravity hoặc gửi yêu cầu để xem log chi tiết.',
      'set.statusTitle': 'Trạng thái & Cập nhật',
      'set.statusDesc': 'Tình trạng kết nối Antigravity và bản cập nhật agy-bridge.',
      'set.menuTitle': 'Menu Antigravity & Tự động khớp',
      'set.menuDesc': 'Điều hướng có hiệu lực ngay; cần Reload Antigravity nếu đổi tùy chọn hiển thị menu.',
      'set.advTitle': 'Cài đặt nâng cao',
      'wp.title': 'Ảnh nền Antigravity',
      'wp.desc': 'Hiển thị ảnh tĩnh/APNG, GIF động hoặc video lặp (MP4/WebM) làm nền Antigravity mà không chỉnh sửa file gốc của app.',
      'wp.noImage': 'Chưa có ảnh/video',
      'wp.choose': 'Chọn ảnh / video',
      'wp.remove': 'Xóa nền',
      'wp.enable': 'Bật ảnh nền',
      'wp.opacity': 'Độ hiện ảnh',
      'wp.blur': 'Làm mờ (Blur)',
      'wp.relaunchHint': 'Sau khi bật ảnh nền, bấm "Mở Antigravity" ở góc trên 1 lần để cầu nối áp ảnh vào app.',
      'wp.savedHint': 'Đã lưu ảnh nền — bấm "Mở Antigravity" ở góc trên để áp vào app.',
      'fx.title': 'Mascot & Hiệu ứng khung chat',
      'fx.desc': 'Gắn nhân vật (APNG, GIF, WebP, PNG, WebM/MP4) lên viền khung chat Antigravity và thay hoặc tắt hiệu ứng tuyết rơi.',
      'fx.noMascot': 'Chưa có mascot',
      'fx.chooseMascot': 'Chọn Mascot',
      'fx.mascotEnable': 'Hiện mascot',
      'fx.flipX': 'Lật ngang',
      'fx.reactTyping': 'Nảy nhẹ khi gõ',
      'fx.size': 'Kích thước',
      'fx.posX': 'Vị trí ngang',
      'fx.offsetY': 'Lệch dọc viền',
      'fx.particles': 'Hiệu ứng trên khung chat',
      'fx.p.native': 'Mặc định Antigravity (Tuyết rơi)',
      'fx.p.off': 'Tắt hiệu ứng (Ẩn tuyết)',
      'fx.p.sakura': 'Hoa anh đào (Sakura)',
      'fx.p.fireflies': 'Đom đóm (Fireflies)',
      'fx.p.stars': 'Sao lấp lánh (Stars)',
      'fx.p.snow': 'Tuyết tùy chỉnh (Custom Snow)',
      'fx.color': 'Màu hạt',
      'fx.colorAuto': 'Mặc định',
      'fx.density': 'Mật độ',
      'fx.speed': 'Tốc độ',
      'fx.relaunchHint': 'Sau khi bật mascot hoặc đổi hiệu ứng, bấm "Mở Antigravity" ở góc trên 1 lần để áp vào app.',
      'fx.savedHint': 'Đã lưu hiệu ứng chat — bấm "Mở Antigravity" ở góc trên để áp vào app.',
      'set.agyTitle': 'Ứng dụng Antigravity',
      'set.agyDesc': 'Mở Antigravity kết nối sẵn qua cầu nối mà không chỉnh sửa file cài đặt.',
      'set.export': 'Xuất cấu hình',
      'set.status': 'Trạng thái',
      'set.hookStatus': 'Trạng thái Hook',
      'set.running': 'Đang chạy',
      'set.stopped': 'Đã tắt (OFF)',
      'set.version': 'Phiên bản',
      'set.exe': 'Đường dẫn app',
      'set.route': 'Tuyến tài khoản',
      'set.proxyConn': 'Kết nối Bridge',
      'set.connOk': 'Đang đi qua Bridge',
      'set.connBypass': 'Đang đi thẳng Google (chưa hook)',
      'set.wslMirrored': 'WSL2 (Chế độ Mirrored)',
      'set.wslReady': 'Đã bật chế độ Mirrored',
      'set.wslNeedsMirrored': 'NAT — Cần bật Mirrored để dùng WSL',
      'hook.off': 'Antigravity: Tắt',
      'hook.hooked': 'ON · Đã hook',
      'hook.proxy_only': 'ON · Chỉ Proxy (thiếu CDP)',
      'hook.unhooked': 'ON · Chưa hook',
      'hook.hooking': 'Đang hook...',
      'hook.detail.off': 'Antigravity đang tắt',
      'hook.detail.hooked': 'Đã nối Proxy + CDP nền/mascot',
      'hook.detail.proxy_only': 'Đã nối Proxy (chưa có cổng CDP)',
      'hook.detail.unhooked': 'Chưa đi qua Bridge (bấm Hook hoặc bật tự động)',
      'hook.detail.hooking': 'Đang gắn Proxy & CDP...',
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
      'select.autoMount': 'Tự động (1:1)',
      'toast.saved': 'Đã lưu',
      'toast.syncFirst': 'Hãy đồng bộ model trước trong tab Nguồn & Model',
      'toast.noEnabledRemote': 'Hãy thêm hoặc bật một nguồn Remote trong tab Nguồn & Model trước',
      'toast.batchRemote': 'Đã chuyển các model đang hiện sang Remote',
      'toast.batchAccount': 'Đã chuyển các model đang hiện về Tài khoản',
      'toast.presetRestored': 'Đã khôi phục preset mặc định',
      'toast.allRemoteClean': 'Đã bật điều hướng 100% Remote',
      'toast.allRemoteMismatches': 'Đã bật 100% Remote (còn {n} model lệch tên cần chọn thay thế bên dưới)',
      'toast.wslMirroredOk': 'Đã bật WSL2 mirrored mode. Mở lại Antigravity nếu đang chạy WSL.',
      'toast.wslMirroredAlready': 'WSL2 mirrored mode đã được bật sẵn.',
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
  let extStateFilter = 'all';
  let extProviderFilter = 'all';
  let showUnusedBgMismatches = false;
  let antigravityPollTick = 0;
  let cdpActive = false;
  let agyRunning = false;
  let latestAntigravity = null;
  let wallpaperImageRev = 1;
  let mascotImageRev = 1;
  let setupDismissed = localStorage.getItem('agy_bridge_setup_dismissed') === '1';
  const expandedRemoteEdits = new Set();
  const remoteStatusMap = {};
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
    return s.includes('flash-lite')
      || s.includes('-tiered')
      || s.startsWith('tab_')
      || s.endsWith('-sonar')
      || s.includes('embedding')
      || s === 'gemini-2.5-flash'
      || s === 'gemini-2.5-flash-thinking'
      || s === 'gemini-3-flash';
  }

  function isAgentNative(m) {
    const hay = `${m.id || ''} ${m.displayName || ''}`.toLowerCase();
    return hay.includes('orchestrator') || hay.includes('worker');
  }

  function captureFocusState() {
    const el = document.activeElement;
    if (!el || el === document.body) return null;
    if (el.id) return { byId: el.id };
    const modelRow = el.closest('tr[data-model-id]');
    if (modelRow) {
      const cls = ['m-enabled', 'm-picker', 'm-fb'].find((c) => el.classList.contains(c));
      if (cls) return { selector: `#models-tbody tr[data-model-id="${CSS.escape(modelRow.dataset.modelId)}"] .${cls}` };
    }
    const nativeRow = el.closest('tr[data-native-id]');
    if (nativeRow) {
      if (el.classList.contains('nm-model')) {
        return { selector: `#native-models-tbody tr[data-native-id="${CSS.escape(nativeRow.dataset.nativeId)}"] .nm-model` };
      }
      if (el.classList.contains('nm-ovr')) {
        return { selector: `#native-models-tbody tr[data-native-id="${CSS.escape(nativeRow.dataset.nativeId)}"] .nm-ovr[data-src="${CSS.escape(el.dataset.src)}"]` };
      }
    }
    const mmRow = el.closest('.mismatch-row[data-native-id]');
    if (mmRow && el.classList.contains('mm-pick')) {
      return { selector: `#mismatch-list .mismatch-row[data-native-id="${CSS.escape(mmRow.dataset.nativeId)}"] .mm-pick` };
    }
    return null;
  }

  function restoreFocusState(snap, scrollY) {
    window.scrollTo(0, scrollY);
    if (!snap) return;
    const target = snap.byId ? $(snap.byId) : document.querySelector(snap.selector);
    if (target && typeof target.focus === 'function') {
      target.focus({ preventScroll: true });
    }
  }

  async function probeSingleRemote(id) {
    remoteStatusMap[id] = { state: 'checking' };
    renderRemotes();
    try {
      const res = await api(`/api/remotes/${encodeURIComponent(id)}/test`, { method: 'POST' });
      remoteStatusMap[id] = res.ok
        ? { state: 'ok', modelCount: res.modelCount }
        : { state: 'offline', error: res.error };
    } catch (err) {
      remoteStatusMap[id] = { state: 'offline', error: err.message };
    }
    renderRemotes();
    renderSetupGuide();
  }

  async function probeRemotes() {
    const remotes = (config?.remotes || []).filter((r) => r.enabled && r.baseUrl && r.baseUrl.trim());
    await Promise.all(remotes.map((r) => probeSingleRemote(r.id)));
  }

  async function loadAll() {
    config = await api('/api/config');
    renderAll();
    probeRemotes();
    await Promise.all([refreshTraffic(), refreshAntigravity(), refreshNativeModels(true), refreshUpdateStatus()]);
  }

  function renderAll() {
    renderHeader();
    renderSetupGuide();
    renderCoverageBadge();
    renderMismatchCard();
    renderRules();
    renderRemotes();
    renderExternalModels();
    renderNativeTable();
    renderAgentRolesCard();
    renderSettings();
    if (latestUpdateStatus) renderUpdateStatus(latestUpdateStatus);
  }

  async function saveConfig(next, notice = t('toast.saved')) {
    const scrollY = window.scrollY;
    const focusSnap = captureFocusState();
    config = await api('/api/config', { method: 'PUT', body: JSON.stringify(next) });
    renderAll();
    if (activeTab === 'routing') {
      await refreshNativeModels(true);
    }
    restoreFocusState(focusSnap, scrollY);
    if (notice) showToast(notice);
  }

  function renderHeader() {
    if (!config) return;
    $('proxy-addr').textContent = `${config.server.host}:${config.server.port}`;
    const isRemote = config.masterMode === 'remote';
    $('mode-remote').className = `seg-btn ${isRemote ? 'is-remote' : ''}`;
    $('mode-account').className = `seg-btn ${!isRemote ? 'is-account' : ''}`;
    $('master-account-banner')?.classList.toggle('hidden', isRemote);
  }

  function renderSetupGuide() {
    const guide = $('setup-guide');
    if (!guide || !config) return;
    const hasModels = (config.models || []).some((m) => m.enabled);
    const hasProvider = hasModels || Object.values(remoteStatusMap).some((s) => s?.state === 'ok');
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

  function modelOptionsHtml(selectedId, emptyLabel = t('select.model'), excludeId = null) {
    const models = (config?.models || []).filter((m) => m.enabled);
    const opts = [`<option value="">${esc(emptyLabel)}</option>`];
    for (const m of models) {
      if (excludeId && m.id === excludeId) continue;
      const sel = m.id === selectedId ? ' selected' : '';
      opts.push(`<option value="${esc(m.id)}"${sel}>${esc(m.displayName)}</option>`);
    }
    return opts.join('');
  }

  function isNonTextRemoteModel(idOrUpstream) {
    const s = String(idOrUpstream || '').toLowerCase();
    return ['image', 'imagen', 'tts', 'audio', 'embedding', 'veo'].some((kw) => s.includes(kw));
  }

  function suggestedRemoteModels(nativeId) {
    const models = (config?.models || []).filter((m) => m.enabled);
    const needle = String(nativeId || '').trim().replace(/^models\//i, '').toLowerCase();
    const wantsNonText = isNonTextRemoteModel(needle);
    const wantsLite = needle.includes('lite') || needle.startsWith('tab_');
    const wantsFlash = needle.includes('flash');
    const wantsOrch = needle.includes('orchestrator');
    const wantsWorker = needle.includes('worker');
    const families = ['opus', 'sonnet', 'haiku', 'claude', 'orchestrator', 'carbon', 'neon', 'argon', 'hydrogen', 'pro', 'flash', 'lite', 'thinking'];
    const tokens = needle.split(/[^a-z0-9]+/).filter((x) => x.length >= 2 && !['gemini', 'model', 'preview', 'agy'].includes(x));

    return models
      .map((m) => {
        const u = m.upstreamModel.trim().replace(/^models\//i, '').toLowerCase();
        let score = 0;
        if (u === needle) score += 1000;
        if (!wantsNonText && isNonTextRemoteModel(u)) score -= 500;
        if (u.startsWith('tab_') && !needle.startsWith('tab_')) score -= 100;
        if (wantsLite && (u.includes('flash-lite') || u.includes('flash_lite'))) score += 220;
        if (!wantsFlash && !wantsLite && u.includes('flash') && (needle.includes('opus') || needle.includes('sonnet') || needle.includes('claude') || needle.includes('pro') || wantsOrch)) score -= 40;
        for (const fam of families) {
          if (needle.includes(fam) && u.includes(fam)) score += fam === 'claude' ? 60 : 120;
        }
        if (wantsOrch && (u.includes('orchestrator') || u.includes('neon') || u.includes('argon') || u.includes('carbon'))) score += 110;
        if (wantsWorker && (u.includes('flash') || u.includes('hydrogen'))) score += 80;
        for (const tok of tokens) {
          if (u.includes(tok)) score += 25;
        }
        return { m, score };
      })
      .sort((a, b) => b.score - a.score || a.m.displayName.localeCompare(b.m.displayName))
      .map((x) => x.m);
  }

  function modelOptionsForNativeHtml(nativeId, selectedId, emptyLabel = t('select.model')) {
    const models = suggestedRemoteModels(nativeId);
    const opts = [`<option value="">${esc(emptyLabel)}</option>`];
    for (const m of models) {
      const sel = m.id === selectedId ? ' selected' : '';
      opts.push(`<option value="${esc(m.id)}"${sel}>${esc(m.displayName)}</option>`);
    }
    return opts.join('');
  }

  function wildcardMatch(text, pattern) {
    const p = pattern.toLowerCase();
    const t = text.toLowerCase();
    let pi = 0;
    let ti = 0;
    let starIdx = -1;
    let matchIdx = 0;
    while (ti < t.length) {
      if (pi < p.length && p[pi] === t[ti]) {
        pi += 1;
        ti += 1;
      } else if (pi < p.length && p[pi] === '*') {
        starIdx = pi;
        matchIdx = ti;
        pi += 1;
      } else if (starIdx !== -1) {
        pi = starIdx + 1;
        matchIdx += 1;
        ti = matchIdx;
      } else {
        return false;
      }
    }
    while (pi < p.length && p[pi] === '*') pi += 1;
    return pi === p.length;
  }

  function findExactRemoteModel(cfg, nativeId) {
    const needle = nativeId.trim().toLowerCase();
    return (cfg?.models || []).find(
      (m) => m.enabled && m.upstreamModel.trim().replace(/^models\//i, '').toLowerCase() === needle,
    ) || null;
  }

  function findExactNativeRule(cfg, nativeId) {
    const needle = nativeId.trim().toLowerCase();
    return (cfg?.rules || []).find(
      (r) => r.kind === 'model_pattern' && r.pattern.trim().toLowerCase() === needle,
    ) || null;
  }

  function removeExactNativeRules(cfg, nativeId) {
    const needle = nativeId.trim().toLowerCase();
    cfg.rules = cfg.rules.filter(
      (r) => !(r.kind === 'model_pattern' && r.pattern.trim().toLowerCase() === needle),
    );
  }

  function hasBlockingAccountWildcard(cfg, nativeId) {
    const needle = nativeId.trim().toLowerCase();
    return (cfg?.rules || []).some((r) => {
      if (!r.enabled || r.kind !== 'model_pattern' || r.target !== 'account') return false;
      return r.pattern.split(',').some((raw) => {
        const pat = raw.trim().replace(/^models\//i, '').toLowerCase();
        return pat.includes('*') && pat !== '*' && wildcardMatch(needle, pat);
      });
    });
  }

  async function upsertNativeRule(nativeId, target, chosenModelId) {
    const next = structuredClone(config);
    const exactRemote = findExactRemoteModel(next, nativeId);
    const exact = findExactNativeRule(next, nativeId);
    const fallbackModel = exactRemote || next.models.find((m) => m.enabled);
    const resolvedId = target === 'remote' ? (chosenModelId || exact?.targetModelId || fallbackModel?.id || null) : null;
    if (target === 'remote' && !resolvedId) {
      showToast(t('toast.syncFirst'));
      return;
    }
    if (
      target === 'remote'
      && next.autoMapNative !== false
      && exactRemote
      && resolvedId === exactRemote.id
      && !hasBlockingAccountWildcard(next, nativeId)
    ) {
      removeExactNativeRules(next, nativeId);
      await saveConfig(next, `${nativeId} → auto-map`);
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

  function getMismatchedModels() {
    return nativeModelsCache
      .filter((m) => !m.hasExactRemote && !m.hiddenInPicker && m.matchStatus !== 'manual' && !(m.matchStatus === 'account' && m.hasExactRule))
      .sort((a, b) => {
        const aHit = a.hits > 0 ? 1 : 0;
        const bHit = b.hits > 0 ? 1 : 0;
        if (aHit !== bHit) return bHit - aHit;
        const aBg = a.isBackground ? 1 : 0;
        const bBg = b.isBackground ? 1 : 0;
        if (aBg !== bBg) return aBg - bBg;
        return (b.hits - a.hits) || a.id.localeCompare(b.id);
      });
  }

  function visibleNativeModels() {
    const q = ($('native-filter')?.value || '').trim().toLowerCase();
    const mismatchedIds = nativeCategory === 'mismatch'
      ? new Set(getMismatchedModels().map((x) => x.id))
      : null;
    return nativeModelsCache.filter((m) => {
      const agent = isAgentNative(m);
      if (nativeCategory === 'chat' && (m.isBackground || agent || (!q && m.hiddenInPicker))) return false;
      if (nativeCategory === 'agent' && !agent) return false;
      if (nativeCategory === 'background' && !m.isBackground) return false;
      if (mismatchedIds && !mismatchedIds.has(m.id)) return false;
      if (!q) return true;
      return m.id.toLowerCase().includes(q) || (m.displayName || '').toLowerCase().includes(q);
    });
  }

  function renderCoverageBadge() {
    const badge = $('routing-coverage-badge');
    const hiddenBadge = $('routing-hidden-badge');
    const mmBtn = $('cat-btn-mismatch');
    const mm = getMismatchedModels();
    if (mmBtn) {
      mmBtn.classList.toggle('hidden', mm.length === 0 && nativeCategory !== 'mismatch');
      mmBtn.textContent = mm.length ? `${t('cat.mismatch')} (${mm.length})` : t('cat.mismatch');
    }
    if (hiddenBadge) {
      const hiddenCount = nativeModelsCache.filter((m) => m.hiddenInPicker).length;
      hiddenBadge.classList.toggle('hidden', hiddenCount === 0);
      if (hiddenCount > 0) {
        hiddenBadge.textContent = t('cov.hiddenGoogle').replace('{n}', String(hiddenCount));
      }
    }
    if (!badge || !config) return;
    const hasModels = (config.models || []).some((m) => m.enabled);
    if (!hasModels && config.masterMode === 'remote') {
      badge.classList.add('hidden');
      return;
    }
    badge.classList.remove('hidden');
    if (config.masterMode === 'account') {
      badge.className = 'badge badge-warn';
      badge.textContent = t('cov.account');
      return;
    }
    const rules = config.rules || [];
    const hasCatchAllRemote = rules.some((r) => r.enabled && r.kind === 'model_pattern' && r.pattern.trim() === '*' && r.target === 'remote');
    const hasWebSearchRemote = rules.some((r) => r.enabled && r.kind === 'web_search' && r.target === 'remote');
    const hasAccountOverride = rules.some((r) => r.enabled && r.kind === 'model_pattern' && r.target === 'account')
      || nativeModelsCache.some((m) => m.resolvedTarget === 'account');
    if (config.autoMapNative !== false && hasCatchAllRemote && hasWebSearchRemote && !hasAccountOverride) {
      badge.className = 'badge badge-ok';
      badge.textContent = t('cov.allRemote');
    } else {
      badge.className = 'badge badge-warn';
      badge.textContent = t('cov.mixed');
    }
  }

  function renderMismatchCard() {
    const card = $('mismatch-card');
    const list = $('mismatch-list');
    if (!card || !list || !config) return;
    const hasRemoteModels = (config.models || []).some((m) => m.enabled);
    if (config.masterMode === 'account' || !hasRemoteModels) {
      card.classList.add('hidden');
      return;
    }
    const allMismatches = getMismatchedModels();
    const priority = allMismatches.filter((m) => !m.isBackground || m.hits > 0);
    const unusedBg = allMismatches.filter((m) => m.isBackground && m.hits === 0);
    if (!priority.length) {
      card.classList.add('hidden');
      return;
    }

    const shown = showUnusedBgMismatches ? [...priority, ...unusedBg] : priority;
    card.classList.remove('hidden');
    $('mismatch-title').textContent = priority.length === 1
      ? t('mismatch.titleOne')
      : t('mismatch.titleMany').replace('{n}', String(priority.length));

    const bgWrap = $('mismatch-bg-wrap');
    if (bgWrap) {
      bgWrap.classList.toggle('hidden', unusedBg.length === 0);
      if (unusedBg.length > 0) {
        $('chk-mismatch-bg').checked = showUnusedBgMismatches;
        $('mismatch-bg-label').textContent = t('mismatch.showBg').replace('{n}', String(unusedBg.length));
      }
    }

    list.innerHTML = shown.map((m) => {
      const primaryTitle = m.displayName && m.displayName !== m.id ? m.displayName : m.id;
      const metaTags = [];
      if (primaryTitle !== m.id) metaTags.push(`<code class="mono">${esc(m.id)}</code>`);
      if (isAgentNative(m)) metaTags.push('<span class="rule-chip">Agent</span>');
      if (m.hits > 0) metaTags.push(`<span class="badge badge-neutral mono">${m.hits} req</span>`);
      const statusHtml = m.resolvedTarget === 'remote'
        ? `${esc(t('mismatch.fallbackState'))} <span class="mono">${esc(m.resolvedModel)}</span>`
        : esc(t('mismatch.accountState'));
      return `
        <div class="mismatch-row" data-native-id="${esc(m.id)}">
          <div class="mismatch-info">
            <div class="mismatch-title-row">
              <strong>${esc(primaryTitle)}</strong>
              ${metaTags.join('')}
            </div>
            <div class="mismatch-status">${statusHtml}</div>
          </div>
          <select class="mm-pick mismatch-select" aria-label="Replacement for ${esc(m.id)}">
            ${modelOptionsForNativeHtml(m.id, '', t('select.model'))}
          </select>
        </div>`;
    }).join('');

    list.querySelectorAll('.mismatch-row').forEach((row) => {
      const nativeId = row.dataset.nativeId;
      row.querySelector('.mm-pick')?.addEventListener('change', async (e) => {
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

  async function enableAllRemoteAuto() {
    if (!config) return;
    const btn = $('btn-auto-all-remote');
    if (btn) btn.disabled = true;
    try {
      let working = structuredClone(config);
      if (!(working.models || []).some((m) => m.enabled)) {
        const syncTargets = (working.remotes || []).filter((r) => r.enabled && r.baseUrl && r.baseUrl.trim());
        if (!syncTargets.length) {
          showToast(t('toast.noEnabledRemote'));
          switchTab('providers');
          return;
        }
        for (const rem of syncTargets) {
          try {
            const res = await api(`/api/remotes/${encodeURIComponent(rem.id)}/sync`, { method: 'POST' });
            remoteStatusMap[rem.id] = { state: 'ok', modelCount: res.total };
            if (res.config) working = structuredClone(res.config);
          } catch { /* try remaining remotes */ }
        }
        if (!(working.models || []).some((m) => m.enabled)) {
          showToast(t('toast.syncFirst'));
          return;
        }
      }

      const enabledIds = new Set(working.models.filter((m) => m.enabled).map((m) => m.id));
      working.masterMode = 'remote';
      working.autoMapNative = true;
      working.hideBackgroundInPicker = true;
      working.hideMappedDuplicatesInPicker = true;
      working.mirrorRemoteCatalog = true;

      const keptRules = [];
      for (const r of (working.rules || [])) {
        if (r.kind === 'model_pattern') {
          const pat = r.pattern.trim();
          if (pat !== '*' && !pat.includes('*') && r.target === 'account') {
            continue;
          }
          if (pat !== '*' && !pat.includes('*') && r.target === 'remote' && r.targetModelId && !enabledIds.has(r.targetModelId)) {
            continue;
          }
          if (r.target === 'remote' && r.targetModelId && !enabledIds.has(r.targetModelId)) {
            r.targetModelId = null;
          }
          if (pat !== '*' && r.target === 'account') {
            r.enabled = false;
          }
        }
        keptRules.push(r);
      }
      working.rules = keptRules;

      const ensureRemoteRule = (matcher, template) => {
        const existing = working.rules.find(matcher);
        if (existing) {
          existing.enabled = true;
          existing.target = 'remote';
          if (existing.targetModelId && !enabledIds.has(existing.targetModelId)) {
            existing.targetModelId = null;
          }
        } else {
          working.rules.push(template);
        }
      };

      ensureRemoteRule(
        (r) => r.id === 'rule-background-flash' || (r.kind === 'model_pattern' && r.pattern.toLowerCase().includes('*flash*')),
        {
          id: 'rule-background-flash',
          label: 'Background fallback (*flash*, tab_*)',
          enabled: true,
          kind: 'model_pattern',
          pattern: '*flash*, tab_*',
          target: 'remote',
          targetModelId: null,
        },
      );
      ensureRemoteRule(
        (r) => r.kind === 'web_search',
        {
          id: 'rule-web-search',
          label: 'Web Search (Grounding)',
          enabled: true,
          kind: 'web_search',
          pattern: '',
          target: 'remote',
          targetModelId: null,
        },
      );
      ensureRemoteRule(
        (r) => r.id === 'rule-catch-all' || (r.kind === 'model_pattern' && r.pattern.trim() === '*'),
        {
          id: 'rule-catch-all',
          label: 'All other native models (*)',
          enabled: true,
          kind: 'model_pattern',
          pattern: '*',
          target: 'remote',
          targetModelId: null,
        },
      );

      await saveConfig(working, '');
      const mmCount = getMismatchedModels().filter((m) => !m.isBackground || m.hits > 0).length;
      showToast(
        mmCount > 0
          ? t('toast.allRemoteMismatches').replace('{n}', String(mmCount))
          : t('toast.allRemoteClean'),
      );
    } catch (err) {
      showToast(err.message);
    } finally {
      if (btn) btn.disabled = false;
    }
  }

  async function resetRoutingPreset() {
    if (!config || !window.confirm(t('confirm.resetPreset'))) return;
    const next = structuredClone(config);
    const hasRemoteModels = (next.models || []).some((m) => m.enabled);
    next.masterMode = 'remote';
    next.autoMapNative = true;
    next.hideBackgroundInPicker = true;
    next.hideMappedDuplicatesInPicker = true;
    next.rules = [
      {
        id: 'rule-background-flash',
        label: 'Background fallback (*flash*, tab_*)',
        enabled: hasRemoteModels,
        kind: 'model_pattern',
        pattern: '*flash*, tab_*',
        target: hasRemoteModels ? 'remote' : 'account',
        targetModelId: null,
      },
      {
        id: 'rule-web-search',
        label: 'Web Search (Grounding)',
        enabled: false,
        kind: 'web_search',
        pattern: '',
        target: 'account',
        targetModelId: null,
      },
      {
        id: 'rule-catch-all',
        label: 'All other native models (*)',
        enabled: false,
        kind: 'model_pattern',
        pattern: '*',
        target: 'account',
        targetModelId: null,
      },
    ];
    await saveConfig(next, t('toast.presetRestored'));
  }

  function renderNativeTable() {
    const tbody = $('native-models-tbody');
    if (!tbody) return;
    const rows = visibleNativeModels();

    if (!nativeModelsCache.length) {
      tbody.innerHTML = `<tr><td colspan="3" class="empty-row">${esc(t('native.empty'))}</td></tr>`;
      return;
    }
    if (!rows.length) {
      tbody.innerHTML = `<tr><td colspan="3" class="empty-row">${esc(t('native.noMatch'))}</td></tr>`;
      return;
    }

    tbody.innerHTML = rows.map((m) => {
      const isRemote = m.resolvedTarget === 'remote';
      const primaryTitle = m.displayName && m.displayName !== m.id ? m.displayName : m.id;
      const metaParts = [];
      if (primaryTitle !== m.id) metaParts.push(`<span class="mono">${esc(m.id)}</span>`);
      if (m.hits > 0) metaParts.push(`<span class="mono">${m.hits} req</span>`);
      const exactOverride = findExactNativeRule(config, m.id);
      if (m.hiddenInPicker) {
        const resetBtn = exactOverride?.enabled
          ? `<button type="button" class="chip-reset" data-reset-native="${esc(m.id)}" title="${esc(t('routing.resetAuto'))}">&times;</button>`
          : '';
        metaParts.push(`<span class="rule-chip">${esc(t('chip.hiddenRemote'))}${resetBtn}</span>`);
      } else if (exactOverride?.enabled) {
        metaParts.push(`<span class="rule-chip rule-chip-override">${esc(t('routing.override'))}<button type="button" class="chip-reset" data-reset-native="${esc(m.id)}" title="${esc(t('routing.resetAuto'))}">&times;</button></span>`);
      } else if (m.matchStatus === 'exact') {
        metaParts.push(`<span class="rule-chip rule-chip-exact">${esc(t('chip.exact'))}</span>`);
      } else if (m.matchStatus === 'fallback') {
        metaParts.push(`<span class="rule-chip rule-chip-warn">${esc(t('chip.fallback'))}</span>`);
      } else if (m.matchStatus === 'account' && !m.hasExactRemote) {
        metaParts.push(`<span class="rule-chip rule-chip-warn">${esc(t('chip.missingAccount'))}</span>`);
      } else if (m.matchedRule) {
        metaParts.push(`<span class="rule-chip">${esc(m.matchedRule)}</span>`);
      }

      return `
        <tr data-native-id="${esc(m.id)}">
          <td>
            <div><strong>${esc(primaryTitle)}</strong></div>
            ${metaParts.length ? `<div class="model-sub">${metaParts.join('')}</div>` : ''}
          </td>
          <td>
            <div class="segmented" role="group" aria-label="Route for ${esc(m.id)}">
              <button type="button" class="seg-btn nm-ovr ${!isRemote ? 'is-account' : ''}" data-src="account">${esc(t('mode.account'))}</button>
              <button type="button" class="seg-btn nm-ovr ${isRemote ? 'is-remote' : ''}" data-src="remote">${esc(t('mode.remote'))}</button>
            </div>
          </td>
          <td>
            <select class="nm-model ${isRemote ? 'select-remote-active' : ''}" ${!isRemote ? 'disabled' : ''} aria-label="Remote model for ${esc(m.id)}">
              ${modelOptionsForNativeHtml(m.id, isRemote ? (m.resolvedModelId || '') : '')}
            </select>
          </td>
        </tr>`;
    }).join('');

    tbody.querySelectorAll('tr[data-native-id]').forEach((row) => {
      const nativeId = row.dataset.nativeId;
      const selectEl = row.querySelector('.nm-model');

      row.querySelector('.chip-reset')?.addEventListener('click', async () => {
        const next = structuredClone(config);
        removeExactNativeRules(next, nativeId);
        try {
          await saveConfig(next, `${nativeId} → auto`);
        } catch (err) {
          showToast(err.message);
        }
      });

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

  function renderAgentRolesCard() {
    const card = $('agent-roles-card');
    if (!card || !config) return;
    card.classList.toggle('hidden', nativeCategory !== 'agent');
    if (nativeCategory !== 'agent') return;

    const allModels = config.models || [];
    const hasAnyRole = allModels.some((m) => (m.nativeRoles || []).length > 0);
    $('btn-clear-roles')?.classList.toggle('hidden', !hasAnyRole);

    const configs = [
      { role: 'orchestrator', chipsId: 'orch-role-chips', addId: 'add-orch-role' },
      { role: 'executor', chipsId: 'exec-role-chips', addId: 'add-exec-role' },
    ];

    for (const c of configs) {
      const assigned = allModels.filter((m) => (m.nativeRoles || []).includes(c.role));
      const chipsEl = $(c.chipsId);
      chipsEl.innerHTML = assigned.length
        ? assigned.map((m) => `
            <span class="agent-chip">
              <span>${esc(m.displayName)}</span>
              <button type="button" class="agent-chip-del" data-model-id="${esc(m.id)}" data-role="${c.role}" aria-label="Remove ${esc(m.displayName)}">&times;</button>
            </span>`).join('')
        : `<span class="muted">${esc(t('roles.none'))}</span>`;

      chipsEl.querySelectorAll('.agent-chip-del').forEach((btn) => {
        btn.addEventListener('click', async () => {
          const next = structuredClone(config);
          const model = next.models.find((m) => m.id === btn.dataset.modelId);
          if (model) {
            model.nativeRoles = (model.nativeRoles || []).filter((r) => r !== btn.dataset.role);
          }
          try { await saveConfig(next); } catch (err) { showToast(err.message); }
        });
      });

      const available = allModels.filter((m) => m.enabled && !(m.nativeRoles || []).includes(c.role));
      const selEl = $(c.addId);
      selEl.disabled = available.length === 0;
      selEl.innerHTML = [
        `<option value="">${esc(t('roles.add'))}</option>`,
        ...available.map((m) => `<option value="${esc(m.id)}">${esc(m.displayName)}</option>`),
      ].join('');
    }
  }

  async function refreshNativeModels(force = false) {
    const tbody = $('native-models-tbody');
    const mmCard = $('mismatch-card');
    const focused = document.activeElement;
    if (!force && focused && ((tbody && tbody.contains(focused)) || (mmCard && mmCard.contains(focused)))) {
      return;
    }
    let data;
    try {
      data = await api('/api/native-models');
    } catch {
      return;
    }
    nativeModelsCache = data.models || [];
    renderSetupGuide();
    renderCoverageBadge();
    renderMismatchCard();
    renderNativeTable();
  }

  function renderRules() {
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
              ${modelOptionsHtml(r.targetModelId || '', t('select.autoMount'))}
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
          if (src === 'remote' && !config.models.some((m) => m.enabled)) {
            showToast(t('toast.syncFirst'));
            return;
          }
          const targetModelId = src === 'remote' ? (r.targetModelId || '') : null;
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

    $('nr-model').innerHTML = modelOptionsHtml('', t('select.autoMount'));
  }

  function slugifyRemoteId(name, existingRemotes) {
    const base = String(name || 'remote').toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '') || 'remote';
    const used = new Set((existingRemotes || []).map((r) => r.id));
    if (!used.has(base)) return base;
    let i = 2;
    while (used.has(`${base}-${i}`)) i += 1;
    return `${base}-${i}`;
  }

  async function syncRemoteById(id) {
    const res = await api(`/api/remotes/${encodeURIComponent(id)}/sync`, { method: 'POST' });
    remoteStatusMap[id] = { state: 'ok', modelCount: res.total };
    config = res.config;
    renderAll();
    await refreshNativeModels(true);
    const updatedPart = res.updated ? `, ~${res.updated}` : '';
    const disabledPart = res.disabled ? `, -${res.disabled}` : '';
    showToast(`Synced ${res.total} model(s) (+${res.added}${updatedPart}${disabledPart})`);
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
      const st = remoteStatusMap[rem.id];
      const statusBadge = st?.state === 'ok'
        ? `<span class="badge badge-ok">${esc(t('prov.connected'))}</span>`
        : st?.state === 'offline'
          ? `<span class="badge badge-offline" title="${esc(st.error || '')}">${esc(t('prov.offline'))}</span>`
          : st?.state === 'checking'
            ? `<span class="badge badge-neutral">${esc(t('prov.checking'))}</span>`
            : '';
      return `
        <div class="card remote-card" data-remote-id="${esc(rem.id)}">
          <div class="remote-card-top">
            <div class="remote-meta">
              <div>
                <strong>${esc(rem.name)}</strong>
                <span class="mono badge badge-neutral">${count} models</span>
                ${statusBadge}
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
            <input type="text" class="rem-edit-name" value="${esc(rem.name)}" placeholder="Display Name" aria-label="Display Name" />
            <input type="url" class="rem-edit-url mono" value="${esc(rem.baseUrl)}" placeholder="http://127.0.0.1:8317/v1beta" aria-label="Server URL" />
            <select class="rem-edit-auth" aria-label="Auth Header">
              <option value="goog_api_key"${rem.authStyle !== 'bearer' ? ' selected' : ''}>x-goog-api-key</option>
              <option value="bearer"${rem.authStyle === 'bearer' ? ' selected' : ''}>Authorization: Bearer</option>
            </select>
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
        rem.name = card.querySelector('.rem-edit-name').value.trim() || rem.name;
        rem.baseUrl = card.querySelector('.rem-edit-url').value.trim();
        rem.authStyle = card.querySelector('.rem-edit-auth').value;
        rem.apiKey = card.querySelector('.rem-edit-key').value.trim();
        const hadModels = next.models.some((m) => m.remoteId === id);
        expandedRemoteEdits.delete(id);
        try {
          await saveConfig(next, `${t('toast.saved')} ${rem.name}`);
          if (!hadModels && rem.baseUrl) await syncRemoteById(id);
          else if (rem.baseUrl) probeSingleRemote(id);
        } catch (err) { showToast(err.message); }
      });

      card.querySelector('.rem-test').addEventListener('click', async () => {
        remoteStatusMap[id] = { state: 'checking' };
        renderRemotes();
        try {
          const res = await api(`/api/remotes/${encodeURIComponent(id)}/test`, { method: 'POST' });
          remoteStatusMap[id] = res.ok
            ? { state: 'ok', modelCount: res.modelCount }
            : { state: 'offline', error: res.error };
          renderRemotes();
          renderSetupGuide();
          showToast(res.ok ? `Connected (${res.modelCount} models)` : `Failed: ${res.error}`);
        } catch (err) {
          remoteStatusMap[id] = { state: 'offline', error: err.message };
          renderRemotes();
          showToast(err.message);
        }
      });

      card.querySelector('.rem-sync').addEventListener('click', async () => {
        try { await syncRemoteById(id); } catch (err) { showToast(err.message); }
      });

      card.querySelector('.rem-del').addEventListener('click', async () => {
        const next = structuredClone(config);
        const removedIds = new Set(next.models.filter((m) => m.remoteId === id).map((m) => m.id));
        next.remotes = next.remotes.filter((r) => r.id !== id);
        next.models = next.models.filter((m) => m.remoteId !== id);
        const hasAnyEnabled = next.models.some((m) => m.enabled);
        for (const m of next.models) {
          if (Array.isArray(m.fallbackModels) && m.fallbackModels.length) {
            m.fallbackModels = m.fallbackModels.filter((fid) => !removedIds.has(fid));
          }
        }
        for (const r of next.rules) {
          if (r.targetModelId && removedIds.has(r.targetModelId)) {
            r.targetModelId = null;
            if (!hasAnyEnabled) r.target = 'account';
          }
        }
        delete remoteStatusMap[id];
        expandedRemoteEdits.delete(id);
        try { await saveConfig(next); } catch (err) { showToast(err.message); }
      });
    });

    $('nm-remote').innerHTML = remotes.map((r) => `<option value="${esc(r.id)}">${esc(r.name)}</option>`).join('');
  }

  function visibleExternalModels() {
    const q = ($('models-filter')?.value || '').trim().toLowerCase();
    return (config?.models || []).filter((m) => {
      if (extStateFilter === 'enabled' && !m.enabled) return false;
      if (extProviderFilter !== 'all' && m.remoteId !== extProviderFilter) return false;
      if (!q) return true;
      return m.displayName.toLowerCase().includes(q)
        || m.upstreamModel.toLowerCase().includes(q)
        || m.id.toLowerCase().includes(q);
    });
  }

  function renderExternalModels() {
    const remotes = config?.remotes || [];
    const provSel = $('ext-provider-filter');
    if (provSel) {
      if (remotes.length > 1) {
        if (extProviderFilter !== 'all' && !remotes.some((r) => r.id === extProviderFilter)) {
          extProviderFilter = 'all';
        }
        provSel.innerHTML = [
          `<option value="all">${esc(t('ext.allProviders'))}</option>`,
          ...remotes.map((r) => `<option value="${esc(r.id)}"${extProviderFilter === r.id ? ' selected' : ''}>${esc(r.name)}</option>`),
        ].join('');
        provSel.classList.remove('hidden');
      } else {
        extProviderFilter = 'all';
        provSel.classList.add('hidden');
      }
    }

    const tbody = $('models-tbody');
    const allModels = config?.models || [];
    const models = visibleExternalModels();
    const toggleAll = $('chk-toggle-all-models');
    if (toggleAll) {
      toggleAll.checked = models.length > 0 && models.every((m) => m.enabled);
      toggleAll.indeterminate = models.some((m) => m.enabled) && !toggleAll.checked;
    }

    const colSpan = 5;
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
      const validFb = fb && fb !== m.id ? fb : '';
      const roles = m.nativeRoles || [];
      const roleChips = [
        roles.includes('orchestrator') ? '<span class="rule-chip">Orchestrator</span>' : '',
        roles.includes('executor') ? '<span class="rule-chip">Worker</span>' : '',
      ].filter(Boolean).join('');
      return `
        <tr data-model-id="${esc(m.id)}">
          <td><input type="checkbox" class="m-enabled" ${m.enabled ? 'checked' : ''} aria-label="Enable ${esc(m.displayName)}" /></td>
          <td>
            <div>
              <strong>${esc(m.displayName)}</strong>
              ${isBgModel(m.upstreamModel) ? '<span class="badge badge-neutral" style="margin-left:6px">bg</span>' : ''}
            </div>
            <div class="model-sub mono"><span>${esc(m.remoteId)} / ${esc(m.upstreamModel)}</span>${roleChips}</div>
          </td>
          <td>
            <label class="check-inline">
              <input type="checkbox" class="m-picker" ${m.showInPicker ? 'checked' : ''} />
              <span>${esc(t('ext.show'))}</span>
            </label>
          </td>
          <td>
            <select class="m-fb" aria-label="Backup for ${esc(m.displayName)}">${modelOptionsHtml(validFb, t('select.model'), m.id)}</select>
          </td>
          <td>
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

      row.querySelector('.m-fb').addEventListener('change', async (e) => {
        if (e.target.value === id) return;
        const next = structuredClone(config);
        const model = next.models.find((m) => m.id === id);
        model.fallbackModels = e.target.value ? [e.target.value] : [];
        try { await saveConfig(next); } catch (err) { showToast(err.message); }
      });

      row.querySelector('.m-del').addEventListener('click', async () => {
        const next = structuredClone(config);
        next.models = next.models.filter((m) => m.id !== id);
        const hasAnyEnabled = next.models.some((m) => m.enabled);
        for (const m of next.models) {
          if (Array.isArray(m.fallbackModels) && m.fallbackModels.length) {
            m.fallbackModels = m.fallbackModels.filter((fid) => fid !== id);
          }
        }
        for (const r of next.rules) {
          if (r.targetModelId === id) {
            r.targetModelId = null;
            if (!hasAnyEnabled) r.target = 'account';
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
        const wsBadge = ev.isWebSearch ? `<span class="rule-chip rule-chip-search">${esc(t('act.webSearch'))}</span>` : '';
        const errLine = ev.error
          ? `<div class="traffic-err mono" title="${esc(ev.error)}">${esc(ev.error)}</div>`
          : '';
        return `
          <tr>
            <td class="mono muted">${fmtTime(ev.timestampMs)}</td>
            <td class="mono">${esc(ev.requestedModel)}${wsBadge}</td>
            <td><span class="badge ${srcCls}">${esc(ev.targetKind)}</span></td>
            <td><div class="mono">${esc(ev.routedTo)}</div>${errLine}</td>
            <td>${ev.matchedRule ? esc(ev.matchedRule) : '<span class="muted">—</span>'}</td>
            <td><span class="badge mono ${stCls}">${ev.status}</span></td>
            <td class="mono">${ev.latencyMs}ms</td>
          </tr>`;
      }).join('');
    } catch { /* ignore transient poll failures */ }
  }

  function renderAntigravityLive(st) {
    if (!st) return;
    latestAntigravity = st;
    agyRunning = !!st.running;
    cdpActive = !!st.cdpActive;

    const hs = st.hookState || (st.running ? (st.proxyConnected === false ? 'unhooked' : (st.cdpActive ? 'hooked' : 'proxy_only')) : 'off');
    const badge = $('agy-live-badge');
    const liveText = $('agy-live-text');
    if (badge && liveText) {
      badge.className = 'badge';
      if (hs === 'hooked') badge.classList.add('badge-ok');
      else if (hs === 'unhooked') badge.classList.add('badge-offline');
      else if (hs === 'proxy_only' || hs === 'hooking') badge.classList.add('badge-warn');
      else badge.classList.add('badge-neutral');
      if (hs === 'hooking') badge.classList.add('is-hooking');

      liveText.textContent = t(`hook.${hs}`);
      const parts = [t(`hook.detail.${hs}`)];
      if (st.pid) parts.push(`PID ${st.pid}`);
      if (st.cdpPort) parts.push(`CDP :${st.cdpPort}`);
      if (st.cdpActive) {
        parts.push(st.cdpTargets > 0 ? `${st.cdpTargets} window(s)` : 'tray');
      }
      badge.title = parts.join(' · ');
    }

    const launchBtn = $('btn-launch');
    if (launchBtn) {
      launchBtn.textContent = hs === 'unhooked' || hs === 'proxy_only'
        ? t('action.hookNow')
        : hs === 'hooked' || hs === 'hooking'
          ? t('action.relaunch')
          : t('action.launch');
    }

    const agySummary = $('st-agy-summary');
    if (agySummary) {
      const stateLabel = st.running ? `${t('set.running')} (PID ${st.pid ?? '?'})` : t('set.stopped');
      const verLabel = st.found
        ? (st.version ? `v${st.version}` : t('set.detected'))
        : t('set.notFound');
      agySummary.textContent = `${stateLabel} · ${verLabel}`;
    }

    const hookEl = $('st-hook-status');
    if (hookEl) {
      const targetInfo = st.cdpTargets > 0 ? st.cdpTargets : 'tray';
      const cdpPart = st.cdpActive
        ? ` · CDP :${st.cdpPort || '?'} (${targetInfo})`
        : '';
      hookEl.textContent = `${t(`hook.detail.${hs}`)}${cdpPart}`;
    }

    if ($('st-exe')) $('st-exe').textContent = st.executable || '—';
    const connEl = $('st-proxy-conn');
    if (connEl) {
      connEl.textContent = !st.running
        ? '—'
        : st.proxyConnected === true
          ? t('set.connOk')
          : st.proxyConnected === false
            ? t('set.connBypass')
            : t('hook.hooking');
    }

    $('proxy-bypass-banner')?.classList.toggle('hidden', !(st.running && (hs === 'unhooked' || st.proxyConnected === false)));
    const wsl = st.wsl;
    const wslRow = $('wsl-status-row');
    if (wslRow) {
      const showWsl = Boolean(wsl?.available);
      wslRow.classList.toggle('hidden', !showWsl);
      if (showWsl) {
        const wslEl = $('st-wsl-status');
        if (wslEl) {
          const base = wsl.mirroredEnabled ? t('set.wslReady') : t('set.wslNeedsMirrored');
          wslEl.textContent = wsl.activeDistro ? `${base} · ${wsl.activeDistro}` : base;
        }
        $('btn-enable-wsl-mirrored')?.classList.toggle('hidden', Boolean(wsl.mirroredEnabled));
      }
    }
    const showWslBanner = Boolean(wsl?.available && wsl.activeDistro && !wsl.mirroredEnabled);
    $('wsl-mirrored-banner')?.classList.toggle('hidden', !showWslBanner);
    const wslBannerText = $('wsl-mirrored-banner-text');
    if (wslBannerText && showWslBanner) {
      wslBannerText.textContent = `${t('banner.wslMirrored')} (${wsl.activeDistro})`;
    }
    if (st.detectedLogRoute && $('route-badge').classList.contains('hidden')) {
      $('route-badge').textContent = st.detectedLogRoute;
      $('route-badge').classList.remove('hidden');
    }

    renderWallpaper();
    renderChatEffects();
  }

  async function refreshAntigravity() {
    try {
      const st = await api('/api/antigravity');
      renderAntigravityLive(st);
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

    const stateText = st.state === 'error'
      ? (st.error || 'Error')
      : (t(`update.st.${st.state}`) || st.state);
    const updSummary = $('upd-summary');
    if (updSummary) {
      updSummary.textContent = st.updateAvailable && st.latestVersion
        ? `v${st.currentVersion} → v${st.latestVersion} (${stateText})`
        : `v${st.currentVersion} · ${stateText}`;
    }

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

  function isVideoFilename(name) {
    return /\.(mp4|webm)$/i.test(String(name || '').trim());
  }

  function isStaticImageFilename(name) {
    return /\.(png|jpe?g|webp)$/i.test(String(name || '').trim());
  }

  let blurRenderSeq = 0;

  async function renderAndUploadBlurredImage(blurPx) {
    const px = Number(blurPx) || 0;
    if (px <= 0 || !isStaticImageFilename(config?.wallpaper?.filename)) return;
    const seq = ++blurRenderSeq;
    const src = `/api/wallpaper/image?v=${wallpaperImageRev}`;
    const img = await new Promise((resolve) => {
      const el = new Image();
      el.onload = () => resolve(el);
      el.onerror = () => resolve(null);
      el.src = src;
    });
    if (!img || seq !== blurRenderSeq || !img.naturalWidth || !img.naturalHeight) return;

    const maxDim = Math.max(img.naturalWidth, img.naturalHeight);
    const scale = Math.min(1, 1920 / maxDim);
    const w = Math.max(1, Math.round(img.naturalWidth * scale));
    const h = Math.max(1, Math.round(img.naturalHeight * scale));
    const canvas = document.createElement('canvas');
    canvas.width = w;
    canvas.height = h;
    const ctx = canvas.getContext('2d');
    if (!ctx) return;

    const pad = Math.round(px * 2);
    const padded = document.createElement('canvas');
    padded.width = w + pad * 2;
    padded.height = h + pad * 2;
    const pctx = padded.getContext('2d');
    if (pctx) {
      pctx.drawImage(img, 0, 0, padded.width, padded.height);
      pctx.drawImage(img, pad, pad, w, h);
      ctx.filter = `blur(${px}px)`;
      ctx.drawImage(padded, -pad, -pad);
    } else {
      ctx.filter = `blur(${px}px)`;
      ctx.drawImage(img, 0, 0, w, h);
    }

    const toBlob = (mime, quality) => new Promise((resolve) => {
      canvas.toBlob((b) => resolve(b), mime, quality);
    });
    let blob = await toBlob('image/webp', 0.9);
    if (!blob || blob.type !== 'image/webp') {
      blob = await toBlob('image/png');
    }
    if (!blob || seq !== blurRenderSeq) return;

    const res = await fetch(`/api/wallpaper/blur?px=${encodeURIComponent(px)}`, {
      method: 'POST',
      credentials: 'same-origin',
      headers: { 'Content-Type': blob.type || 'image/webp' },
      body: blob,
    });
    if (res.status === 401) {
      $('auth-banner')?.classList.remove('hidden');
      throw new Error('Unauthorized');
    }
    if (!res.ok) {
      const data = await res.json().catch(() => ({}));
      throw new Error(data.error || `HTTP ${res.status}`);
    }
  }

  function guessMediaMime(file) {
    const n = String(file?.name || '').toLowerCase();
    if (n.endsWith('.apng')) return 'image/apng';
    if (file?.type) return file.type;
    if (n.endsWith('.mp4')) return 'video/mp4';
    if (n.endsWith('.webm')) return 'video/webm';
    if (n.endsWith('.gif')) return 'image/gif';
    if (n.endsWith('.webp')) return 'image/webp';
    if (n.endsWith('.jpg') || n.endsWith('.jpeg')) return 'image/jpeg';
    if (n.endsWith('.png')) return 'image/png';
    return 'application/octet-stream';
  }

  function defaultChatEffects() {
    return {
      particlePreset: 'native',
      particleDensity: 55,
      particleSpeed: 100,
      particleColor: '',
      mascotEnabled: false,
      mascotFilename: null,
      mascotSizePx: 96,
      mascotPosX: 88,
      mascotOffsetY: -6,
      mascotFlipX: false,
      mascotReactTyping: true,
    };
  }

  function renderMediaPreview({ hasMedia, isVideo, rev, mediaPath, imgId, vidId, emptyId }) {
    const imgEl = $(imgId);
    const vidEl = $(vidId);
    const emptyEl = $(emptyId);
    if (!imgEl || !vidEl || !emptyEl) return;
    if (!hasMedia) {
      imgEl.removeAttribute('src');
      imgEl.dataset.rev = '';
      imgEl.classList.add('hidden');
      try { vidEl.pause(); } catch { /* ignore */ }
      vidEl.removeAttribute('src');
      vidEl.dataset.rev = '';
      vidEl.classList.add('hidden');
      emptyEl.classList.remove('hidden');
    } else if (isVideo) {
      imgEl.removeAttribute('src');
      imgEl.dataset.rev = '';
      imgEl.classList.add('hidden');
      if (vidEl.dataset.rev !== String(rev)) {
        vidEl.dataset.rev = String(rev);
        vidEl.src = mediaPath;
      }
      vidEl.classList.remove('hidden');
      vidEl.play?.().catch(() => {});
      emptyEl.classList.add('hidden');
    } else {
      try { vidEl.pause(); } catch { /* ignore */ }
      vidEl.removeAttribute('src');
      vidEl.dataset.rev = '';
      vidEl.classList.add('hidden');
      if (imgEl.dataset.rev !== String(rev)) {
        imgEl.dataset.rev = String(rev);
        imgEl.src = mediaPath;
      }
      imgEl.classList.remove('hidden');
      emptyEl.classList.add('hidden');
    }
  }

  function renderWallpaper() {
    if (!config) return;
    const wp = config.wallpaper || { enabled: false, filename: null, opacity: 22, blurPx: 0 };
    const hasImg = !!wp.filename;
    renderMediaPreview({
      hasMedia: hasImg,
      isVideo: hasImg && isVideoFilename(wp.filename),
      rev: wallpaperImageRev,
      mediaPath: `/api/wallpaper/image?v=${wallpaperImageRev}`,
      imgId: 'wp-preview-img',
      vidId: 'wp-preview-video',
      emptyId: 'wp-preview-empty',
    });
    if ($('btn-wp-remove')) $('btn-wp-remove').classList.toggle('hidden', !hasImg);
    if ($('chk-wp-enabled')) {
      $('chk-wp-enabled').checked = !!wp.enabled;
      $('chk-wp-enabled').disabled = !hasImg;
    }
    const opacity = wp.opacity ?? 22;
    const blur = wp.blurPx ?? 0;
    if ($('wp-opacity')) $('wp-opacity').value = opacity;
    if ($('wp-opacity-val')) $('wp-opacity-val').textContent = `${opacity}%`;
    if ($('wp-blur')) $('wp-blur').value = blur;
    if ($('wp-blur-val')) $('wp-blur-val').textContent = `${blur}px`;
    if ($('wp-relaunch-hint')) {
      $('wp-relaunch-hint').classList.toggle('hidden', !(wp.enabled && hasImg && agyRunning && !cdpActive));
    }
  }

  function renderChatEffects() {
    if (!config) return;
    const fx = { ...defaultChatEffects(), ...(config.chatEffects || {}) };
    const hasMascot = !!fx.mascotFilename;
    renderMediaPreview({
      hasMedia: hasMascot,
      isVideo: hasMascot && isVideoFilename(fx.mascotFilename),
      rev: mascotImageRev,
      mediaPath: `/api/mascot/image?v=${mascotImageRev}`,
      imgId: 'mascot-preview-img',
      vidId: 'mascot-preview-video',
      emptyId: 'mascot-preview-empty',
    });
    if ($('btn-mascot-remove')) $('btn-mascot-remove').classList.toggle('hidden', !hasMascot);
    if ($('chk-mascot-enabled')) {
      $('chk-mascot-enabled').checked = !!fx.mascotEnabled;
      $('chk-mascot-enabled').disabled = !hasMascot;
    }
    if ($('chk-mascot-flip')) $('chk-mascot-flip').checked = !!fx.mascotFlipX;
    if ($('chk-mascot-bounce')) $('chk-mascot-bounce').checked = fx.mascotReactTyping !== false;

    const size = fx.mascotSizePx ?? 96;
    const posX = fx.mascotPosX ?? 88;
    const offsetY = fx.mascotOffsetY ?? -6;
    if ($('mascot-size')) $('mascot-size').value = size;
    if ($('mascot-size-val')) $('mascot-size-val').textContent = `${size}px`;
    if ($('mascot-pos-x')) $('mascot-pos-x').value = posX;
    if ($('mascot-pos-x-val')) $('mascot-pos-x-val').textContent = `${posX}%`;
    if ($('mascot-offset-y')) $('mascot-offset-y').value = offsetY;
    if ($('mascot-offset-y-val')) $('mascot-offset-y-val').textContent = `${offsetY}px`;

    const preset = fx.particlePreset || 'native';
    const isCustom = !['native', 'off'].includes(preset);
    if ($('fx-preset')) $('fx-preset').value = preset;
    if ($('fx-custom-wrap')) $('fx-custom-wrap').classList.toggle('hidden', !isCustom);
    const defaultHex = { sakura: '#ffb7c5', fireflies: '#ffe066', stars: '#e2e8ff', snow: '#eaf4ff' };
    if ($('fx-color')) $('fx-color').value = fx.particleColor || defaultHex[preset] || '#ffb7c5';
    const density = fx.particleDensity ?? 55;
    const speed = fx.particleSpeed ?? 100;
    if ($('fx-density')) $('fx-density').value = density;
    if ($('fx-density-val')) $('fx-density-val').textContent = `${density}%`;
    if ($('fx-speed')) $('fx-speed').value = speed;
    if ($('fx-speed-val')) $('fx-speed-val').textContent = `${speed}%`;

    const activeNeedsCdp = (fx.mascotEnabled && hasMascot) || preset !== 'native';
    if ($('fx-relaunch-hint')) {
      $('fx-relaunch-hint').classList.toggle('hidden', !(activeNeedsCdp && agyRunning && !cdpActive));
    }
  }

  function renderSettings() {
    if (!config) return;
    if ($('chk-auto-hook')) $('chk-auto-hook').checked = config.autoHookAntigravity !== false;
    if ($('chk-auto-map')) $('chk-auto-map').checked = config.autoMapNative !== false;
    if ($('chk-group-thinking')) $('chk-group-thinking').checked = !!config.groupThinkingLevels;
    if ($('chk-hide-dups')) $('chk-hide-dups').checked = config.hideMappedDuplicatesInPicker !== false;
    if ($('chk-mirror-remote')) $('chk-mirror-remote').checked = config.mirrorRemoteCatalog !== false;
    if ($('chk-hide-bg')) $('chk-hide-bg').checked = config.hideBackgroundInPicker !== false;
    renderWallpaper();
    renderChatEffects();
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
      if (latestAntigravity) renderAntigravityLive(latestAntigravity);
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
      if (config?.masterMode === mode) return;
      try {
        await api('/api/mode', { method: 'POST', body: JSON.stringify({ masterMode: mode }) });
        config.masterMode = mode;
        renderHeader();
        renderCoverageBadge();
        renderMismatchCard();
        await refreshNativeModels(true);
        showToast(`${mode === 'remote' ? t('mode.remote') : t('mode.account')}`);
      } catch (err) { showToast(err.message); }
    });
  });

  $('btn-switch-remote')?.addEventListener('click', () => $('mode-remote').click());

  async function triggerLaunch() {
    try {
      const res = await api('/api/antigravity/launch', { method: 'POST' });
      cdpActive = !!res.cdpActive;
      agyRunning = true;
      renderWallpaper();
      renderChatEffects();
      showToast(`Launched ${res.executable}`);
      setTimeout(refreshAntigravity, 1200);
      setTimeout(refreshAntigravity, 3500);
    } catch (err) { showToast(err.message); }
  }
  $('btn-launch').addEventListener('click', triggerLaunch);
  $('btn-step-launch').addEventListener('click', triggerLaunch);
  $('btn-relaunch-bypass')?.addEventListener('click', triggerLaunch);

  async function triggerEnableWslMirrored() {
    if (!window.confirm(t('confirm.wslMirrored'))) return;
    const btns = [$('btn-enable-wsl-mirrored'), $('btn-enable-wsl-mirrored-banner')].filter(Boolean);
    btns.forEach((b) => {
      b.disabled = true;
      b.textContent = t('action.enablingWslMirrored');
    });
    try {
      const res = await api('/api/antigravity/wsl/mirrored', { method: 'POST' });
      showToast(res.alreadyEnabled ? t('toast.wslMirroredAlready') : t('toast.wslMirroredOk'));
      await refreshAntigravity();
    } catch (err) {
      showToast(err.message);
    } finally {
      btns.forEach((b) => {
        b.disabled = false;
        b.textContent = t('action.enableWslMirrored');
      });
    }
  }
  $('btn-enable-wsl-mirrored')?.addEventListener('click', triggerEnableWslMirrored);
  $('btn-enable-wsl-mirrored-banner')?.addEventListener('click', triggerEnableWslMirrored);

  $('btn-dismiss-setup').addEventListener('click', () => {
    setupDismissed = true;
    localStorage.setItem('agy_bridge_setup_dismissed', '1');
    renderSetupGuide();
  });
  $('btn-step-provider').addEventListener('click', () => {
    switchTab('providers');
    const first = (config?.remotes || [])[0];
    if (first) {
      expandedRemoteEdits.add(first.id);
      renderRemotes();
    } else {
      $('new-remote-form').classList.remove('hidden');
    }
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
      renderAgentRolesCard();
    });
  });

  [
    { id: 'add-orch-role', role: 'orchestrator' },
    { id: 'add-exec-role', role: 'executor' },
  ].forEach(({ id, role }) => {
    $(id)?.addEventListener('change', async (e) => {
      const modelId = e.target.value;
      if (!modelId) return;
      const next = structuredClone(config);
      const model = next.models.find((m) => m.id === modelId);
      if (model) {
        model.nativeRoles = model.nativeRoles || [];
        if (!model.nativeRoles.includes(role)) model.nativeRoles.push(role);
      }
      try { await saveConfig(next); } catch (err) { showToast(err.message); }
    });
  });

  $('native-filter').addEventListener('input', renderNativeTable);

  $('btn-reset-routing')?.addEventListener('click', () => resetRoutingPreset().catch((e) => showToast(e.message)));
  $('btn-auto-all-remote')?.addEventListener('click', () => enableAllRemoteAuto());
  $('routing-hidden-badge')?.addEventListener('click', () => {
    const allBtn = document.querySelector('.native-cat-btn[data-cat="all"]');
    if (allBtn) allBtn.click();
  });
  $('chk-mismatch-bg')?.addEventListener('change', (e) => {
    showUnusedBgMismatches = e.target.checked;
    renderMismatchCard();
  });

  $('chk-auto-hook')?.addEventListener('change', async (e) => {
    const next = structuredClone(config);
    next.autoHookAntigravity = e.target.checked;
    try {
      await saveConfig(next);
      setTimeout(refreshAntigravity, 600);
    } catch (err) { showToast(err.message); }
  });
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
  $('chk-mirror-remote')?.addEventListener('change', async (e) => {
    const next = structuredClone(config);
    next.mirrorRemoteCatalog = e.target.checked;
    try {
      await saveConfig(next);
      await refreshNativeModels(true);
    } catch (err) { showToast(err.message); }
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
    const name = $('rem-name').value.trim();
    const newRemoteId = slugifyRemoteId(name, next.remotes);
    next.remotes.push({
      id: newRemoteId,
      name,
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
      try { await syncRemoteById(newRemoteId); } catch { probeSingleRemote(newRemoteId); }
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

  document.querySelectorAll('.ext-state-btn').forEach((btn) => {
    btn.addEventListener('click', () => {
      extStateFilter = btn.dataset.state;
      document.querySelectorAll('.ext-state-btn').forEach((b) => b.classList.toggle('is-remote', b === btn));
      renderExternalModels();
    });
  });
  $('ext-provider-filter')?.addEventListener('change', (e) => {
    extProviderFilter = e.target.value;
    renderExternalModels();
  });

  $('models-filter').addEventListener('input', renderExternalModels);
  $('chk-group-thinking').addEventListener('change', async (e) => {
    const next = structuredClone(config);
    next.groupThinkingLevels = e.target.checked;
    try { await saveConfig(next); } catch (err) { showToast(err.message); }
  });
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

  async function uploadMediaTo(endpoint, file, btnId) {
    const btn = $(btnId);
    if (btn) btn.disabled = true;
    try {
      const res = await fetch(endpoint, {
        method: 'POST',
        credentials: 'same-origin',
        headers: { 'Content-Type': guessMediaMime(file) },
        body: file,
      });
      if (res.status === 401) {
        $('auth-banner').classList.remove('hidden');
        throw new Error('Unauthorized');
      }
      const data = await res.json().catch(() => ({}));
      if (!res.ok) throw new Error(data.error || `HTTP ${res.status}`);
      return data;
    } finally {
      if (btn) btn.disabled = false;
    }
  }

  $('btn-wp-choose')?.addEventListener('click', () => $('wp-file')?.click());

  $('wp-file')?.addEventListener('change', async (e) => {
    const file = e.target.files?.[0];
    e.target.value = '';
    if (!file) return;
    try {
      const data = await uploadMediaTo('/api/wallpaper', file, 'btn-wp-choose');
      wallpaperImageRev += 1;
      blurRenderSeq += 1;
      config = data;
      renderSettings();
      if ((config.wallpaper?.blurPx || 0) > 0 && isStaticImageFilename(config.wallpaper?.filename)) {
        await renderAndUploadBlurredImage(config.wallpaper.blurPx).catch(() => {});
      }
      showToast(cdpActive || !agyRunning ? t('toast.saved') : t('wp.savedHint'));
    } catch (err) {
      showToast(err.message);
    }
  });

  $('btn-wp-remove')?.addEventListener('click', async () => {
    try {
      blurRenderSeq += 1;
      config = await api('/api/wallpaper', { method: 'DELETE' });
      wallpaperImageRev += 1;
      renderSettings();
      showToast(t('toast.saved'));
    } catch (err) {
      showToast(err.message);
    }
  });

  $('chk-wp-enabled')?.addEventListener('change', async (e) => {
    const next = structuredClone(config);
    next.wallpaper = next.wallpaper || { enabled: false, filename: null, opacity: 22, blurPx: 0 };
    next.wallpaper.enabled = e.target.checked;
    try {
      await saveConfig(next, e.target.checked && agyRunning && !cdpActive ? t('wp.savedHint') : t('toast.saved'));
    } catch (err) {
      showToast(err.message);
    }
  });

  $('wp-opacity')?.addEventListener('input', (e) => {
    if ($('wp-opacity-val')) $('wp-opacity-val').textContent = `${e.target.value}%`;
  });
  $('wp-opacity')?.addEventListener('change', async (e) => {
    const next = structuredClone(config);
    next.wallpaper = next.wallpaper || { enabled: false, filename: null, opacity: 22, blurPx: 0 };
    next.wallpaper.opacity = Number(e.target.value) || 22;
    try { await saveConfig(next); } catch (err) { showToast(err.message); }
  });

  $('wp-blur')?.addEventListener('input', (e) => {
    if ($('wp-blur-val')) $('wp-blur-val').textContent = `${e.target.value}px`;
  });
  $('wp-blur')?.addEventListener('change', async (e) => {
    const blur = Number(e.target.value) || 0;
    const next = structuredClone(config);
    next.wallpaper = next.wallpaper || { enabled: false, filename: null, opacity: 22, blurPx: 0 };
    next.wallpaper.blurPx = blur;
    if (blur > 0 && isStaticImageFilename(next.wallpaper.filename)) {
      await renderAndUploadBlurredImage(blur).catch(() => {});
    } else {
      blurRenderSeq += 1;
    }
    try { await saveConfig(next); } catch (err) { showToast(err.message); }
  });

  async function saveChatEffectsUpdate(mutateFn, toastMsg) {
    const next = structuredClone(config);
    next.chatEffects = { ...defaultChatEffects(), ...(next.chatEffects || {}) };
    mutateFn(next.chatEffects);
    try { await saveConfig(next, toastMsg); } catch (err) { showToast(err.message); }
  }

  $('btn-mascot-choose')?.addEventListener('click', () => $('mascot-file')?.click());
  $('mascot-file')?.addEventListener('change', async (e) => {
    const file = e.target.files?.[0];
    e.target.value = '';
    if (!file) return;
    try {
      const data = await uploadMediaTo('/api/mascot', file, 'btn-mascot-choose');
      mascotImageRev += 1;
      config = data;
      renderSettings();
      showToast(cdpActive || !agyRunning ? t('toast.saved') : t('fx.savedHint'));
    } catch (err) {
      showToast(err.message);
    }
  });
  $('btn-mascot-remove')?.addEventListener('click', async () => {
    try {
      config = await api('/api/mascot', { method: 'DELETE' });
      mascotImageRev += 1;
      renderSettings();
      showToast(t('toast.saved'));
    } catch (err) {
      showToast(err.message);
    }
  });

  [
    { id: 'chk-mascot-enabled', field: 'mascotEnabled', hintOnEnable: true },
    { id: 'chk-mascot-flip', field: 'mascotFlipX', hintOnEnable: false },
    { id: 'chk-mascot-bounce', field: 'mascotReactTyping', hintOnEnable: false },
  ].forEach(({ id, field, hintOnEnable }) => {
    $(id)?.addEventListener('change', (e) => {
      const checked = e.target.checked;
      const msg = hintOnEnable && checked && agyRunning && !cdpActive ? t('fx.savedHint') : t('toast.saved');
      saveChatEffectsUpdate((fx) => { fx[field] = checked; }, msg);
    });
  });

  [
    { id: 'mascot-size', valId: 'mascot-size-val', field: 'mascotSizePx', unit: 'px' },
    { id: 'mascot-pos-x', valId: 'mascot-pos-x-val', field: 'mascotPosX', unit: '%' },
    { id: 'mascot-offset-y', valId: 'mascot-offset-y-val', field: 'mascotOffsetY', unit: 'px' },
    { id: 'fx-density', valId: 'fx-density-val', field: 'particleDensity', unit: '%' },
    { id: 'fx-speed', valId: 'fx-speed-val', field: 'particleSpeed', unit: '%' },
  ].forEach(({ id, valId, field, unit }) => {
    $(id)?.addEventListener('input', (e) => {
      if ($(valId)) $(valId).textContent = `${e.target.value}${unit}`;
    });
    $(id)?.addEventListener('change', (e) => {
      const num = Number(e.target.value);
      saveChatEffectsUpdate((fx) => { fx[field] = Number.isFinite(num) ? num : fx[field]; });
    });
  });

  $('fx-preset')?.addEventListener('change', (e) => {
    const val = e.target.value;
    const msg = val !== 'native' && agyRunning && !cdpActive ? t('fx.savedHint') : t('toast.saved');
    saveChatEffectsUpdate((fx) => { fx.particlePreset = val; }, msg);
  });
  $('fx-color')?.addEventListener('change', (e) => {
    saveChatEffectsUpdate((fx) => { fx.particleColor = e.target.value; });
  });
  $('btn-fx-color-reset')?.addEventListener('click', () => {
    saveChatEffectsUpdate((fx) => { fx.particleColor = ''; });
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
      if (activeTab === 'routing' || activeTab === 'activity') refreshTraffic();
      if (activeTab === 'routing') refreshNativeModels();
      if (activeTab === 'activity' && logsOpen) refreshLogs();
      antigravityPollTick = (antigravityPollTick + 1) % 2;
      if (antigravityPollTick === 0) refreshAntigravity();
    }
  }, 2000);
})();
