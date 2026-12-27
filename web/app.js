(() => {
  'use strict';

  const I18N = {
    en: {
      skip: 'Skip to content',
      'mode.remote': 'Remote',
      'mode.account': 'Account',
      'action.launch': 'Launch Antigravity',
      'action.relaunch': 'Relaunch Antigravity',
      'action.hookNow': 'Hook Antigravity',
      'action.enableWslMirrored': 'Enable for WSL2',
      'action.enableWslOpt': 'Enable',
      'action.enablingWslMirrored': 'Enabling…',
      'action.copyShutdown': 'Copy wsl --shutdown',
      'action.switchRemote': 'Switch to Remote',
      'action.refresh': 'Refresh',
      'action.clear': 'Clear',
      'action.cancel': 'Cancel',
      'action.copy': 'Copy',
      'action.confirm': 'Confirm',
      'action.launching': 'Launching…',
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
      'banner.wslMirrored': 'Antigravity is using WSL2 ({distro}) — turn on shared networking so it can reach agy-bridge.',
      'banner.wslRelaunch': 'WSL2 shared networking is ready — relaunch Antigravity so WSL connects to agy-bridge.',
      'banner.wslManualShutdown': 'Saved WSL2 shared networking. Run "wsl --shutdown" once to apply.',
      'setup.title': 'Quick Setup',
      'setup.show': 'Show setup guide',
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
      'routing.override': 'Override',
      'routing.resetAuto': 'Reset to auto',
      'routing.resetPreset': 'Default Preset',
      'routing.autoAllRemote': '100% Remote (Auto)',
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
      'chip.exact': 'Exact match',
      'chip.fallback': 'Using backup',
      'chip.hiddenRemote': 'Hidden (not on server)',
      'chip.missingAccount': 'Not on server',
      'chip.agent': 'Agent',
      'chip.bg': 'Background',
      'aria.language': 'Language',
      'aria.masterMode': 'Default routing mode',
      'aria.mainNav': 'Main sections',
      'aria.dismiss': 'Dismiss',
      'aria.dismissSetup': 'Dismiss setup guide',
      'aria.close': 'Close',
      'aria.closeLogs': 'Close logs',
      'aria.filterModelGroup': 'Filter model group',
      'aria.filterModelStatus': 'Filter model status',
      'aria.filterByProvider': 'Filter by provider',
      'aria.filterLogSource': 'Filter log source',
      'aria.toggleAllModels': 'Toggle all visible models',
      'aria.addOrchRole': 'Add model to Orchestrator picker',
      'aria.addWorkerRole': 'Add model to Worker picker',
      'aria.globalCtxInput': 'Global max context window tokens',
      'aria.globalCtxSlider': 'Global max context window slider',
      'aria.globalCtxPresets': 'Context window presets',
      'aria.globalCtxMode': 'Global context limit behavior',
      'aria.removeItem': 'Remove {name}',
      'aria.resetAutoFor': 'Reset {name} to automatic routing',
      'aria.routeFor': 'Route for {name}',
      'aria.remoteModelFor': 'Remote model for {name}',
      'aria.replacementFor': 'Replacement for {name}',
      'aria.enableItem': 'Enable {name}',
      'aria.sourceFor': 'Source for {name}',
      'aria.targetModelFor': 'Target model for {name}',
      'aria.ctxFor': 'Context window for {name}',
      'aria.outFor': 'Max output tokens for {name}',
      'aria.backupFor': 'Backup model for {name}',
      'aria.moreActions': 'More actions for {name}',
      'tip.masterMode': 'Switch default routing between external servers (Remote) and your Google quota (Account)',
      'tip.modeRemote': 'Use models from your connected Remote servers',
      'tip.modeAccount': 'Use your Google Antigravity account quota',
      'ph.ruleName': 'Route Flash models',
      'ph.rulePattern': '*flash*, tab_*',
      'ph.agyFolder': 'C:\\Users\\...\\Programs\\Antigravity',
      'ph.apiKey': 'API key',
      'common.reqCount': '{n} req',
      'common.undo': 'Undo',
      'adv.ruleOne': '1 rule',
      'adv.ruleMany': '{n} rules',
      'adv.autoOn': 'Auto-match ON',
      'adv.autoOff': 'Auto-match OFF',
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
      'col.routeVia': 'Use',
      'col.remoteModel': 'Remote Model',
      'col.on': 'On',
      'col.rule': 'Rule',
      'col.match': 'Matches',
      'col.inMenu': 'In Menu',
      'col.tokens': 'Context / Output',
      'col.fallback': 'Backup Model',
      'col.time': 'Time',
      'col.requested': 'Requested',
      'col.sentTo': 'Sent To',
      'col.status': 'Status',
      'col.speed': 'Speed',
      'adv.title': 'Custom Rules & Overrides',
      'opt.autoUpdate': 'Auto-update agy-bridge silently in the background',
      'opt.autoUpdateSub': 'Download, verify, wait until chats are idle, and silently upgrade installed Windows builds without clicking.',
      'opt.autoHook': 'Auto-connect Antigravity when launched directly',
      'opt.autoHookSub': 'Automatically restart and connect bridge + visual effects if Antigravity starts without agy-bridge.',
      'opt.hookAicode': 'Route Voice Dictation endpoint through bridge',
      'opt.hookAicodeSub': 'Leave OFF (default) so Voice Dictation connects directly with your signed-in Google account and avoids TLS errors. Turn ON only for legacy override setups (AICODE_ENDPOINT_URL / USE_AICODE=1).',
      'opt.hookBaicodePred': 'Route Business account custom model chat through bridge',
      'opt.hookBaicodePredSub': 'Keep ON (default) for custom models on Business or pay-as-you-go accounts. Turn OFF if Business Voice Dictation hits a TLS error (BAICODE_PREDICTION_ENDPOINT_URL).',
      'opt.autoMap': 'Auto-match models with the same name to Remote',
      'opt.autoMapSub': 'Route native Antigravity models automatically when your remote server has the exact same ID.',
      'opt.groupThinkingSub': 'Collapse Low / Medium / High variants into one submenu entry in Antigravity.',
      'opt.hideBg': 'Hide background helper models from picker',
      'opt.hideBgSub': 'Keep autocomplete and lightweight internal helper models out of the main chat menu.',
      'opt.hideDups': 'Hide duplicate Remote items when auto-matched',
      'opt.hideDupsSub': 'Keep only the native item in Antigravity when a remote model shares the same ID.',
      'opt.mirrorRemote': 'Prioritize Remote catalog (hide Google-only models)',
      'opt.mirrorRemoteSub': 'When using Remote mode, hide Google chat models missing from your Remote server (keeps exact matches, manual overrides, and Account routes).',
      'confirm.title': 'Confirm action',
      'confirm.resetPreset': 'Reset all routing rules to the default preset? Custom per-model rules will be removed.',
      'confirm.wslMirrored': 'Turn on WSL2 shared networking and restart WSL now? Any open WSL terminals will reconnect.',
      'confirm.deleteAllModels': 'Delete all {n} synced model(s)? You can re-import them anytime with Sync Models.',
      'confirm.deleteRemoteTitle': 'Remove provider?',
      'confirm.deleteRemoteBody': 'Remove "{name}" and its {n} synced model(s)? Any rules or backups referencing those models will be cleared.',
      'confirm.clearRolesTitle': 'Clear all agent roles?',
      'confirm.clearRolesBody': 'Remove all manually assigned Orchestrator and Worker models?',
      'confirm.clearTrafficTitle': 'Clear activity history?',
      'confirm.clearTrafficBody': 'Delete the recorded request list from this session?',
      'confirm.clearLogsTitle': 'Clear console logs?',
      'confirm.clearLogsBody': 'Delete all captured runtime console logs?',
      'confirm.resetPresetTitle': 'Reset routing preset?',
      'confirm.wslTitle': 'Enable WSL2 shared networking?',
      'confirm.deleteAllTitle': 'Delete all synced models?',
      'confirm.uninstallSshTitle': 'Uninstall from SSH server?',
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
      'prov.desc': 'Connect an external model server (like CLIProxyAPI or any Gemini-compatible API). Keys are encrypted on this device.',
      'prov.add': 'Add Provider',
      'prov.f.name': 'Display Name',
      'prov.f.url': 'Server URL',
      'prov.f.auth': 'Auth Header',
      'prov.f.key': 'API Key',
      'prov.save': 'Save Provider',
      'prov.sync': 'Sync Models',
      'prov.syncing': 'Syncing…',
      'prov.modelCountOne': '1 model',
      'prov.modelCountMany': '{n} models',
      'prov.connected': 'Connected',
      'prov.offline': 'Offline',
      'prov.checking': 'Checking…',
      'prov.empty': 'No provider connected yet. Click Add Provider above to get started.',
      'ext.title': 'Synced Models',
      'ext.desc': 'Enable models to use them in Routing or show them in Antigravity\'s menu.',
      'ext.groupThinking': 'Group thinking levels',
      'ext.filterAll': 'All',
      'ext.filterEnabled': 'Enabled',
      'ext.allProviders': 'All providers',
      'ext.clearRoles': 'Clear All Roles',
      'ext.deleteAll': 'Delete All',
      'ext.addManual': 'Add Model',
      'ext.f.provider': 'Provider',
      'ext.f.modelId': 'Model ID',
      'ext.f.display': 'Display Name',
      'ext.f.fallback': 'Backup Model (optional)',
      'ext.f.contextWindow': 'Context Window (tokens)',
      'ext.f.maxOutput': 'Max Output (tokens)',
      'ext.addBtn': 'Add Model',
      'ext.show': 'Show',
      'ext.ctxTip': 'Total model context window (4,096 – 10,000,000 tokens)',
      'ext.outTip': 'Max output tokens per reply (256 – 1,000,000 tokens)',
      'ext.usable': '~{n} usable',
      'ext.custom': 'custom',
      'ext.presetsTip': 'Antigravity context-window dropdown presets',
      'ext.thinkingLevelsTip': 'Thinking levels from remote metadata (shown as Antigravity effort submenu)',
      'ext.tokenResetTip': 'Unlock so Sync Models can auto-update token limits',
      'globalCtx.title': 'Global Context Window Limit',
      'globalCtx.desc': 'Limit every model\'s context window without increasing smaller models. Reload Antigravity after changing.',
      'globalCtx.phAuto': 'Auto',
      'globalCtx.unlimited': 'Unlimited',
      'globalCtx.autoShort': 'Auto',
      'globalCtx.modeHard': 'Max limit',
      'globalCtx.modeSoft': 'Starting limit',
      'globalCtx.badgeHard': '{cap} · Max limit',
      'globalCtx.badgeSoft': '{cap} · Starting limit',
      'globalCtx.hintUnlimited': 'Each model uses its own configured context window.',
      'globalCtx.hintHard': 'Maximum limit ({cap}): sets the ceiling for both new chats and Antigravity dropdown options on every model.',
      'globalCtx.hintSoft': 'Starting limit ({cap}): new chats start at {cap} for faster replies, while larger options (e.g. 1M) stay selectable in Antigravity.',
      'globalCtx.cappedChip': 'max {n}',
      'globalCtx.defaultChip': 'start {n}',
      'globalCtx.invalid': 'Global context limit must be between 4,096 and 10,000,000 tokens (or blank for Unlimited).',
      'ext.empty': 'No synced models yet. Click Sync Models on a provider above.',
      'ext.noMatch': 'No models match your search.',
      'ext.autoDisabled': 'offline on remote',
      'ext.autoDisabledTip': 'Auto-disabled because the remote stopped listing it; will re-enable automatically when it returns.',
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
      'set.statusDesc': 'App connection health and bridge updates.',
      'set.menuTitle': 'Antigravity Menu & Auto-Match',
      'set.menuDesc': 'Routing changes apply immediately. Reload Antigravity if you change menu options.',
      'set.advancedTitle': 'Advanced Settings',
      'set.advancedDesc': 'Low-level endpoint overrides for troubleshooting. Leave these at default unless you hit a specific routing or Voice Dictation issue.',
      'set.advancedDefault': 'Default',
      'set.advancedCustom': 'Custom ({n})',
      'set.advTitle': 'Bridge & Connection Settings',
      'set.bridgeAddr': 'Local Bridge Address',
      'wp.title': 'Antigravity Background',
      'wp.desc': 'Display a custom image (PNG/APNG/JPG/WebP), animated GIF, or looping video (MP4/WebM) behind Antigravity without modifying its app files.',
      'wp.noImage': 'No media',
      'wp.statusOn': 'On',
      'wp.statusOff': 'Off',
      'wp.choose': 'Choose Image / Video',
      'wp.remove': 'Remove',
      'wp.enable': 'Enable background',
      'wp.opacity': 'Visibility',
      'wp.blur': 'Blur',
      'wp.relaunchHint': 'Click "{btn}" above once after enabling so agy-bridge can apply the background.',
      'wp.savedHint': 'Background saved — click "{btn}" above to apply it.',
      'fx.title': 'Chat Mascot & Effects',
      'fx.desc': 'Pin an animated mascot (APNG, GIF, WebP, PNG, WebM/MP4) onto Antigravity\'s chat box and customize or replace the falling snow effect.',
      'fx.noMascot': 'No mascot',
      'fx.mascotBadge': 'Mascot',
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
      'fx.relaunchHint': 'Click "{btn}" above once after enabling so agy-bridge can apply chat effects.',
      'fx.savedHint': 'Chat effects saved — click "{btn}" above to apply them.',
      'set.export': 'Export Config',
      'set.hookStatus': 'Connection Mode',
      'set.running': 'Running',
      'set.stopped': 'Stopped',
      'set.exe': 'App Path',
      'set.proxyConn': 'Bridge Connection',
      'set.connOk': 'Connected via bridge',
      'set.connBypass': 'Bypassing bridge (unhooked)',
      'env.title': 'Remote Environments (WSL2 & SSH)',
      'env.desc': 'Use agy-bridge in WSL2 or keep it running 24/7 on Linux SSH servers.',
      'env.localOnly': 'Local only',
      'env.addSsh': '+ Add SSH',
      'env.editProviders': 'Edit Providers',
      'env.wslName': 'WSL2',
      'env.wslReady': 'Ready · Shared networking enabled',
      'env.wslReadyDistro': 'Ready · {distro} can reach agy-bridge',
      'env.wslNeedsDistro': 'Shared networking needed so {distro} can reach agy-bridge',
      'env.wslOptional': 'Optional · Turn on shared networking to use WSL2',
      'env.wslManualShutdown': 'Saved · Run "wsl --shutdown" to apply',
      'env.wslRelaunch': 'Ready · Relaunch Antigravity to reconnect WSL',
      'env.loopbackWarn': 'Local providers ({names}) use localhost and cannot be reached directly from a remote SSH server.',
      'env.syncAll': 'Sync All ({n})',
      'env.summaryWslNeeds': 'WSL2 needs setup',
      'env.summarySshNeedsOne': '1 SSH needs attention',
      'env.summarySshNeeds': '{n} SSH need attention',
      'ssh.phHost': 'user@host or ~/.ssh/config name (e.g. ubuntu@1.2.3.4)',
      'ssh.empty': 'No SSH servers found yet. Click "+ Add SSH" to connect a Linux server (SSH key login).',
      'ssh.noClient': 'OpenSSH (ssh) was not found on this PC.',
      'ssh.srcRecent': 'Antigravity',
      'ssh.srcConfig': 'ssh config',
      'ssh.srcCustom': 'added',
      'ssh.check': 'Check',
      'ssh.checkAgain': 'Check again',
      'ssh.checking': 'Checking…',
      'ssh.retry': 'Retry',
      'ssh.copyFix': 'Copy command',
      'ssh.setup': 'Set up',
      'ssh.setupNow': 'Set up now',
      'ssh.settingUp': 'Setting up…',
      'ssh.start': 'Start',
      'ssh.repair': 'Repair',
      'ssh.updateTo': 'Update v{ver}',
      'ssh.sync': 'Sync',
      'ssh.syncOnly': 'Sync without restart',
      'ssh.syncRestart': 'Apply & Restart',
      'ssh.syncing': 'Syncing…',
      'ssh.reinstall': 'Update / Reinstall',
      'ssh.uninstall': 'Uninstall from server',
      'ssh.uninstalling': 'Removing…',
      'ssh.removeList': 'Remove from list',
      'ssh.outOfSync': 'Out of sync',
      'ssh.notChecked': 'Not checked yet',
      'ssh.errAuth': 'SSH key login required — add your key to this server',
      'ssh.errHostKey': 'Host not trusted yet — connect once in a terminal first',
      'ssh.errDns': 'Host address not found — check hostname or ~/.ssh/config',
      'ssh.errRefused': 'SSH port closed or unreachable',
      'ssh.errTimeout': 'Connection timed out — host may be offline',
      'ssh.unreachable': "Can't connect — check SSH key or server status",
      'ssh.unreachableWithErr': "Can't connect · {err}",
      'ssh.unsupported': 'Unsupported ({os}/{arch}) · Needs 64-bit Linux',
      'ssh.notInstalled': 'Ready to set up · Linux {arch}',
      'ssh.stopped': 'Paused · Installed {ver}',
      'ssh.needsRepair': 'Running {ver} · Auto-connect needs repair',
      'ssh.needsRestart': 'Running {ver} · Restart old Antigravity session to connect',
      'ssh.activeConnected': 'Active 24/7 · {ver} · Antigravity connected',
      'ssh.activeReady': 'Active 24/7 · {ver} · Ready for remote sessions',
      'ssh.confirmUninstall': 'Stop and remove agy-bridge from "{host}"?',
      'ssh.toastInstalled': 'agy-bridge is now running on {host}',
      'ssh.toastSynced': 'Synced settings to {host}',
      'ssh.toastSyncedRestarted': 'Synced settings & restarted old Antigravity session on {host}',
      'ssh.toastUninstalled': 'Removed agy-bridge from {host}',
      'toast.copied': 'Copied: {cmd}',
      'hook.checking': 'Antigravity: Checking…',
      'hook.off': 'Antigravity: OFF',
      'hook.hooked': 'ON · Connected',
      'hook.proxy_only': 'ON · Proxy only',
      'hook.unhooked': 'ON · Not connected',
      'hook.hooking': 'Connecting…',
      'hook.windows': '{n} window(s)',
      'hook.tray': 'tray',
      'hook.detail.off': 'Antigravity is not running',
      'hook.detail.hooked': 'Proxy + background & mascot effects connected',
      'hook.detail.proxy_only': 'Proxy connected (effects unavailable — relaunch to enable)',
      'hook.detail.unhooked': 'Bypassing bridge (relaunch to connect)',
      'hook.detail.hooking': 'Connecting bridge and visual effects…',
      'set.detected': 'Detected',
      'set.notFound': 'Not found',
      'set.port': 'Local Port (restart required)',
      'set.timeout': 'Request Timeout (seconds)',
      'set.agyFolder': 'Custom Antigravity Folder (optional)',
      'set.save': 'Save Settings',
      'update.check': 'Check for Updates',
      'update.checking': 'Checking...',
      'update.install': 'Update & Restart',
      'update.installNow': 'Install Now',
      'update.downloading': 'Downloading...',
      'update.installing': 'Installing...',
      'update.autoIneligible': 'Only available on installed Windows builds (portable/dev builds update manually).',
      'update.notes': 'Release Notes',
      'update.st.idle': 'Not checked yet',
      'update.st.checking': 'Checking GitHub Releases...',
      'update.st.up_to_date': 'Up to date',
      'update.st.available': 'Update available',
      'update.st.downloading': 'Downloading & verifying...',
      'update.st.waiting_idle': 'Ready — waiting for active chats to finish...',
      'update.st.installing': 'Installing & restarting...',
      'update.st.error': 'Error',
      'update.banner.waiting_idle': 'Downloaded agy-bridge v{ver} — will install automatically once chats finish.',
      'update.banner.downloading': 'Downloading & verifying agy-bridge v{ver}…',
      'update.banner.installing': 'Installing agy-bridge v{ver} & restarting…',
      'update.banner.error': 'Update to v{ver} failed: {err}',
      'update.banner.available': 'agy-bridge v{ver} is available (current: v{cur}).',
      'native.empty': 'Launch Antigravity once to detect available models automatically.',
      'native.noMatch': 'No models in this group match your search.',
      'rules.empty': 'No custom rules yet. Auto-match handles same-name models automatically.',
      'select.model': '— choose remote model —',
      'select.autoMount': 'Auto (exact match)',
      'toast.saved': 'Saved',
      'toast.notLoaded': 'Configuration is not loaded yet',
      'toast.relaunchHint': 'Saved. Click "{btn}" to apply.',
      'toast.modelsCleared': 'Deleted all synced models',
      'toast.trafficCleared': 'Cleared activity history',
      'toast.logsCleared': 'Cleared console logs',
      'toast.rolesCleared': 'Cleared all agent roles',
      'toast.logsCopied': 'Copied {n} log line(s)',
      'toast.clipboardDenied': 'Clipboard access denied',
      'toast.launched': 'Launched {exe}',
      'toast.syncedModels': 'Synced {total} model(s) ({diff})',
      'toast.remoteConnected': 'Connected ({n} models)',
      'toast.remoteFailed': 'Connection failed: {err}',
      'toast.ruleDeleted': 'Removed rule "{name}"',
      'toast.modelDeleted': 'Removed model "{name}"',
      'toast.restored': 'Restored',
      'toast.autoMapRoute': '{id} → automatic match',
      'toast.blurUploadFailed': 'Could not generate blurred preview: {err}',
      'toast.syncFirst': 'Sync remote models first in Providers & Models',
      'toast.noEnabledRemote': 'Add or enable a provider in Providers & Models first',
      'toast.presetRestored': 'Restored default routing preset',
      'toast.allRemoteClean': '100% Remote routing enabled',
      'toast.allRemoteMismatches': '100% Remote active ({n} mismatched model(s) ready to pick below)',
      'toast.wslMirroredOk': 'WSL2 shared networking enabled. Relaunch Antigravity if WSL was open.',
      'toast.wslMirroredManual': 'Saved WSL2 setting. Run "wsl --shutdown" in terminal to apply.',
      'toast.wslMirroredAlready': 'WSL2 shared networking is already enabled.',
      'toast.tokensSaved': 'Saved token limits — reload Antigravity to apply',
      'toast.tokensInvalid': 'Context must be 4,096–10,000,000 and Max Output 256–1,000,000',
      'toast.tokensReset': 'Unlocked token limits for auto-sync',
    },
    vi: {
      skip: 'Chuyển tới nội dung chính',
      'mode.remote': 'Remote',
      'mode.account': 'Tài khoản',
      'action.launch': 'Mở Antigravity',
      'action.relaunch': 'Mở lại qua Bridge',
      'action.hookNow': 'Hook Antigravity',
      'action.enableWslMirrored': 'Bật cho WSL2',
      'action.enableWslOpt': 'Bật hỗ trợ',
      'action.enablingWslMirrored': 'Đang bật…',
      'action.copyShutdown': 'Chép wsl --shutdown',
      'action.switchRemote': 'Bật lại Remote',
      'action.refresh': 'Làm mới',
      'action.clear': 'Xóa',
      'action.cancel': 'Hủy',
      'action.copy': 'Sao chép',
      'action.confirm': 'Xác nhận',
      'action.launching': 'Đang mở…',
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
      'banner.wslMirrored': 'Antigravity đang dùng WSL2 ({distro}) — bật chia sẻ mạng để kết nối qua agy-bridge.',
      'banner.wslRelaunch': 'Đã bật chia sẻ mạng WSL2 — mở lại Antigravity để WSL đi qua agy-bridge.',
      'banner.wslManualShutdown': 'Đã lưu cài đặt WSL2. Hãy chạy "wsl --shutdown" một lần để áp dụng.',
      'setup.title': 'Thiết lập nhanh',
      'setup.show': 'Hiện hướng dẫn thiết lập',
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
      'routing.override': 'Ghi đè',
      'routing.resetAuto': 'Về tự động',
      'routing.resetPreset': 'Preset mặc định',
      'routing.autoAllRemote': '100% Remote (Tự động)',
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
      'chip.exact': 'Khớp chính xác',
      'chip.fallback': 'Dùng dự phòng',
      'chip.hiddenRemote': 'Đã ẩn (Remote không có)',
      'chip.missingAccount': 'Server chưa có',
      'chip.agent': 'Agent',
      'chip.bg': 'Chạy nền',
      'aria.language': 'Ngôn ngữ',
      'aria.masterMode': 'Chế độ điều hướng mặc định',
      'aria.mainNav': 'Các mục chính',
      'aria.dismiss': 'Đóng',
      'aria.dismissSetup': 'Ẩn hướng dẫn thiết lập',
      'aria.close': 'Đóng',
      'aria.closeLogs': 'Đóng khung log',
      'aria.filterModelGroup': 'Lọc nhóm model',
      'aria.filterModelStatus': 'Lọc trạng thái model',
      'aria.filterByProvider': 'Lọc theo nguồn API',
      'aria.filterLogSource': 'Lọc nguồn log',
      'aria.toggleAllModels': 'Bật/tắt mọi model đang hiển thị',
      'aria.addOrchRole': 'Thêm model vào menu Orchestrator',
      'aria.addWorkerRole': 'Thêm model vào menu Worker',
      'aria.globalCtxInput': 'Giới hạn context window tổng (token)',
      'aria.globalCtxSlider': 'Thanh trượt giới hạn context window tổng',
      'aria.globalCtxPresets': 'Mức context window chọn nhanh',
      'aria.globalCtxMode': 'Cách áp dụng giới hạn context tổng',
      'aria.removeItem': 'Xóa {name}',
      'aria.resetAutoFor': 'Đặt lại {name} về tự động',
      'aria.routeFor': 'Nguồn chạy cho {name}',
      'aria.remoteModelFor': 'Model remote cho {name}',
      'aria.replacementFor': 'Model thay thế cho {name}',
      'aria.enableItem': 'Bật {name}',
      'aria.sourceFor': 'Nguồn cho {name}',
      'aria.targetModelFor': 'Model đích cho {name}',
      'aria.ctxFor': 'Context window cho {name}',
      'aria.outFor': 'Max output token cho {name}',
      'aria.backupFor': 'Model dự phòng cho {name}',
      'aria.moreActions': 'Thao tác khác cho {name}',
      'tip.masterMode': 'Chuyển nhanh điều hướng giữa server ngoài (Remote) và quota tài khoản Google (Tài khoản)',
      'tip.modeRemote': 'Dùng model từ các server Remote đã kết nối',
      'tip.modeAccount': 'Dùng quota tài khoản Google Antigravity',
      'ph.ruleName': 'Điều hướng model Flash',
      'ph.rulePattern': '*flash*, tab_*',
      'ph.agyFolder': 'C:\\Users\\...\\Programs\\Antigravity',
      'ph.apiKey': 'API key',
      'common.reqCount': '{n} lượt',
      'common.undo': 'Hoàn tác',
      'adv.ruleOne': '1 quy tắc',
      'adv.ruleMany': '{n} quy tắc',
      'adv.autoOn': 'Tự khớp BẬT',
      'adv.autoOff': 'Tự khớp TẮT',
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
      'col.routeVia': 'Nguồn chạy',
      'col.remoteModel': 'Model Remote thay thế',
      'col.on': 'Bật',
      'col.rule': 'Quy tắc',
      'col.match': 'Áp dụng cho',
      'col.inMenu': 'Hiện menu',
      'col.tokens': 'Context / Output',
      'col.fallback': 'Model dự phòng',
      'col.time': 'Giờ',
      'col.requested': 'Model gọi',
      'col.sentTo': 'Chuyển tới',
      'col.status': 'Mã',
      'col.speed': 'Tốc độ',
      'adv.title': 'Quy tắc tùy chỉnh',
      'opt.autoUpdate': 'Tự động cập nhật ngầm agy-bridge trong nền',
      'opt.autoUpdateSub': 'Tự tải, kiểm tra, đợi hết lượt chat đang chạy rồi tự cài lại bản Windows đã cài đặt mà không cần bấm.',
      'opt.autoHook': 'Tự kết nối khi Antigravity tự mở bên ngoài',
      'opt.autoHookSub': 'Tự khởi động lại và gắn bridge + hiệu ứng nền/mascot nếu Antigravity đang chạy mà chưa đi qua agy-bridge.',
      'opt.hookAicode': 'Định tuyến Voice Dictation qua cầu nối',
      'opt.hookAicodeSub': 'Giữ TẮT (mặc định) để Voice Dictation đi thẳng tài khoản Google đang đăng nhập và không lỗi TLS. Chỉ bật khi cần ghi đè cũ (AICODE_ENDPOINT_URL / USE_AICODE=1).',
      'opt.hookBaicodePred': 'Định tuyến chat model ngoài cho tài khoản Business',
      'opt.hookBaicodePredSub': 'Giữ BẬT (mặc định) để dùng model ngoài trên tài khoản Business/PAYG. Tắt nếu Voice Dictation của Business bị lỗi TLS (BAICODE_PREDICTION_ENDPOINT_URL).',
      'opt.autoMap': 'Tự động khớp model trùng tên sang Remote',
      'opt.autoMapSub': 'Tự động điều hướng sang Remote khi server ngoài có đúng mã model mà Antigravity gọi.',
      'opt.groupThinkingSub': 'Gom các bản Low / Medium / High thành một mục chọn mức thinking trong menu Antigravity.',
      'opt.hideBg': 'Ẩn model phụ chạy nền khỏi menu chọn',
      'opt.hideBgSub': 'Ẩn model gợi ý tự động và các model phụ nội bộ khỏi menu chat chính.',
      'opt.hideDups': 'Ẩn mục Remote bị trùng khi đã tự khớp',
      'opt.hideDupsSub': 'Chỉ giữ lại mục gốc của Antigravity nếu đã có model Remote trùng tên.',
      'opt.mirrorRemote': 'Ưu tiên danh sách Remote (ẩn model chỉ có ở Google)',
      'opt.mirrorRemoteSub': 'Khi chạy Remote, ẩn các model chat của Google mà server Remote không có (vẫn giữ model khớp chính xác, ghi đè tay và model chạy Tài khoản).',
      'confirm.title': 'Xác nhận thao tác',
      'confirm.resetPreset': 'Khôi phục toàn bộ quy tắc về preset mặc định? Các quy tắc riêng hiện tại sẽ bị xóa.',
      'confirm.wslMirrored': 'Bật chia sẻ mạng cho WSL2 và khởi động lại WSL ngay? Các cửa sổ terminal WSL đang mở sẽ tự kết nối lại.',
      'confirm.deleteAllModels': 'Xóa toàn bộ {n} model đã đồng bộ? Bạn có thể bấm Đồng bộ Model để tải lại bất cứ lúc nào.',
      'confirm.deleteRemoteTitle': 'Xóa nguồn API?',
      'confirm.deleteRemoteBody': 'Xóa "{name}" cùng {n} model đã đồng bộ? Các quy tắc và model dự phòng đang trỏ tới sẽ bị gỡ.',
      'confirm.clearRolesTitle': 'Bỏ toàn bộ vai trò Agent?',
      'confirm.clearRolesBody': 'Gỡ mọi model đã gán thủ công vào Orchestrator và Worker?',
      'confirm.clearTrafficTitle': 'Xóa lịch sử hoạt động?',
      'confirm.clearTrafficBody': 'Xóa toàn bộ danh sách request đã ghi nhận trong phiên này?',
      'confirm.clearLogsTitle': 'Xóa log console?',
      'confirm.clearLogsBody': 'Xóa toàn bộ dòng log runtime đang lưu?',
      'confirm.resetPresetTitle': 'Khôi phục preset mặc định?',
      'confirm.wslTitle': 'Bật chia sẻ mạng WSL2?',
      'confirm.deleteAllTitle': 'Xóa toàn bộ model đã đồng bộ?',
      'confirm.uninstallSshTitle': 'Gỡ khỏi máy chủ SSH?',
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
      'prov.desc': 'Kết nối server model ngoài (như CLIProxyAPI hoặc API tương thích Gemini). API key được mã hóa ngay trên máy.',
      'prov.add': 'Thêm nguồn',
      'prov.f.name': 'Tên hiển thị',
      'prov.f.url': 'Địa chỉ server',
      'prov.f.auth': 'Kiểu xác thực',
      'prov.f.key': 'API Key',
      'prov.save': 'Lưu nguồn',
      'prov.sync': 'Đồng bộ Model',
      'prov.syncing': 'Đang đồng bộ…',
      'prov.modelCountOne': '1 model',
      'prov.modelCountMany': '{n} model',
      'prov.connected': 'Đã kết nối',
      'prov.offline': 'Không kết nối',
      'prov.checking': 'Đang kiểm tra…',
      'prov.empty': 'Chưa kết nối nguồn nào. Bấm Thêm nguồn ở trên để bắt đầu.',
      'ext.title': 'Model đã đồng bộ',
      'ext.desc': 'Bật model để dùng ở tab Điều hướng hoặc hiện trong menu chọn của Antigravity.',
      'ext.groupThinking': 'Gộp các mức thinking',
      'ext.filterAll': 'Tất cả',
      'ext.filterEnabled': 'Đang bật',
      'ext.allProviders': 'Mọi nguồn',
      'ext.clearRoles': 'Bỏ hết vai trò',
      'ext.deleteAll': 'Xóa hết',
      'ext.addManual': 'Thêm model',
      'ext.f.provider': 'Nguồn',
      'ext.f.modelId': 'Mã model',
      'ext.f.display': 'Tên hiển thị',
      'ext.f.fallback': 'Model dự phòng (tùy chọn)',
      'ext.f.contextWindow': 'Context Window (token)',
      'ext.f.maxOutput': 'Max Output (token)',
      'ext.addBtn': 'Thêm model',
      'ext.show': 'Hiện',
      'ext.ctxTip': 'Tổng context window của model (4.096 – 10.000.000 token)',
      'ext.outTip': 'Số token output tối đa mỗi lượt (256 – 1.000.000 token)',
      'ext.usable': '~{n} khả dụng',
      'ext.custom': 'tùy chỉnh',
      'ext.presetsTip': 'Các mức Context Window sẽ hiện sẵn trong dropdown của Antigravity',
      'ext.thinkingLevelsTip': 'Các mức Thinking lấy từ metadata của remote (tự hiện submenu chọn mức trong Antigravity)',
      'ext.tokenResetTip': 'Mở khóa để Đồng bộ Model tự cập nhật lại giới hạn token',
      'globalCtx.title': 'Giới hạn Context Window tổng',
      'globalCtx.desc': 'Giới hạn context cho mọi model (không tăng thêm cho model nhỏ hơn). Reload Antigravity sau khi đổi.',
      'globalCtx.phAuto': 'Tự động',
      'globalCtx.unlimited': 'Không giới hạn',
      'globalCtx.autoShort': 'Auto',
      'globalCtx.modeHard': 'Giới hạn tối đa',
      'globalCtx.modeSoft': 'Mức bắt đầu',
      'globalCtx.badgeHard': '{cap} · Giới hạn tối đa',
      'globalCtx.badgeSoft': '{cap} · Mức bắt đầu',
      'globalCtx.hintUnlimited': 'Mỗi model dùng đúng mức context riêng của nó.',
      'globalCtx.hintHard': 'Giới hạn tối đa ({cap}): áp trần cho cả chat mới lẫn mọi mức chọn trong menu Antigravity.',
      'globalCtx.hintSoft': 'Mức bắt đầu ({cap}): chat mới bắt đầu ở {cap} để phản hồi nhanh và gọn, nhưng vẫn giữ sẵn lựa chọn lớn (VD 1M) khi cần.',
      'globalCtx.cappedChip': 'tối đa {n}',
      'globalCtx.defaultChip': 'bắt đầu {n}',
      'globalCtx.invalid': 'Giới hạn context tổng phải từ 4.096 đến 10.000.000 token (hoặc để trống để không giới hạn).',
      'ext.empty': 'Chưa có model nào. Bấm Đồng bộ Model ở nguồn phía trên.',
      'ext.noMatch': 'Không tìm thấy model phù hợp.',
      'ext.autoDisabled': 'tạm vắng trên nguồn',
      'ext.autoDisabledTip': 'Tự tắt vì nguồn tạm không trả về; sẽ tự bật lại khi nguồn có lại.',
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
      'set.advancedTitle': 'Cài đặt nâng cao',
      'set.advancedDesc': 'Ghi đè endpoint mức thấp để xử lý sự cố. Nên giữ mặc định trừ khi gặp lỗi định tuyến hoặc Voice Dictation cụ thể.',
      'set.advancedDefault': 'Mặc định',
      'set.advancedCustom': 'Tùy chỉnh ({n})',
      'set.advTitle': 'Cài đặt Bridge & Kết nối',
      'set.bridgeAddr': 'Địa chỉ Bridge nội bộ',
      'wp.title': 'Ảnh nền Antigravity',
      'wp.desc': 'Hiển thị ảnh tĩnh/APNG, GIF động hoặc video lặp (MP4/WebM) làm nền Antigravity mà không chỉnh sửa file gốc của app.',
      'wp.noImage': 'Chưa có ảnh/video',
      'wp.statusOn': 'Đang bật',
      'wp.statusOff': 'Đang tắt',
      'wp.choose': 'Chọn ảnh / video',
      'wp.remove': 'Xóa nền',
      'wp.enable': 'Bật ảnh nền',
      'wp.opacity': 'Độ hiện ảnh',
      'wp.blur': 'Làm mờ (Blur)',
      'wp.relaunchHint': 'Sau khi bật ảnh nền, bấm "{btn}" ở góc trên 1 lần để cầu nối áp ảnh vào app.',
      'wp.savedHint': 'Đã lưu ảnh nền — bấm "{btn}" ở góc trên để áp vào app.',
      'fx.title': 'Mascot & Hiệu ứng khung chat',
      'fx.desc': 'Gắn nhân vật (APNG, GIF, WebP, PNG, WebM/MP4) lên viền khung chat Antigravity và thay hoặc tắt hiệu ứng tuyết rơi.',
      'fx.noMascot': 'Chưa có mascot',
      'fx.mascotBadge': 'Mascot',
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
      'fx.relaunchHint': 'Sau khi bật mascot hoặc đổi hiệu ứng, bấm "{btn}" ở góc trên 1 lần để áp vào app.',
      'fx.savedHint': 'Đã lưu hiệu ứng chat — bấm "{btn}" ở góc trên để áp vào app.',
      'set.export': 'Xuất cấu hình',
      'set.hookStatus': 'Kiểu kết nối',
      'set.running': 'Đang chạy',
      'set.stopped': 'Đã tắt (OFF)',
      'set.exe': 'Đường dẫn app',
      'set.proxyConn': 'Kết nối Bridge',
      'set.connOk': 'Đang đi qua Bridge',
      'set.connBypass': 'Đang đi thẳng Google (chưa hook)',
      'env.title': 'Môi trường mở rộng (WSL2 & SSH)',
      'env.desc': 'Dùng agy-bridge trong WSL2 hoặc cài chạy nền 24/7 trên máy chủ Linux qua SSH.',
      'env.localOnly': 'Chỉ máy này',
      'env.addSsh': '+ Thêm SSH',
      'env.editProviders': 'Sửa nguồn API',
      'env.wslName': 'WSL2',
      'env.wslReady': 'Sẵn sàng · Đã bật chia sẻ mạng',
      'env.wslReadyDistro': 'Sẵn sàng · {distro} đã nối qua cầu nối',
      'env.wslNeedsDistro': 'Cần bật chia sẻ mạng để {distro} đi qua cầu nối',
      'env.wslOptional': 'Tùy chọn · Bật chia sẻ mạng nếu dùng Antigravity trong WSL2',
      'env.wslManualShutdown': 'Đã lưu · Chạy "wsl --shutdown" để áp dụng',
      'env.wslRelaunch': 'Sẵn sàng · Mở lại Antigravity để nối lại WSL',
      'env.loopbackWarn': 'Nguồn cục bộ ({names}) dùng địa chỉ localhost nên máy chủ SSH từ xa sẽ không gọi trực tiếp được.',
      'env.syncAll': 'Đồng bộ tất cả ({n})',
      'env.summaryWslNeeds': 'WSL2 cần bật',
      'env.summarySshNeedsOne': '1 SSH cần xử lý',
      'env.summarySshNeeds': '{n} SSH cần xử lý',
      'ssh.phHost': 'user@host hoặc tên trong ~/.ssh/config (VD ubuntu@1.2.3.4)',
      'ssh.empty': 'Chưa tìm thấy máy chủ SSH nào. Bấm "+ Thêm SSH" để nối máy Linux (dùng SSH key).',
      'ssh.noClient': 'Không tìm thấy OpenSSH (ssh) trên máy này.',
      'ssh.srcRecent': 'Antigravity',
      'ssh.srcConfig': 'ssh config',
      'ssh.srcCustom': 'đã thêm',
      'ssh.check': 'Kiểm tra',
      'ssh.checkAgain': 'Kiểm tra lại',
      'ssh.checking': 'Đang kiểm tra…',
      'ssh.retry': 'Thử lại',
      'ssh.copyFix': 'Chép lệnh',
      'ssh.setup': 'Cài cầu nối',
      'ssh.setupNow': 'Cài ngay',
      'ssh.settingUp': 'Đang cài…',
      'ssh.start': 'Khởi động',
      'ssh.repair': 'Sửa kết nối',
      'ssh.updateTo': 'Cập nhật v{ver}',
      'ssh.sync': 'Đồng bộ',
      'ssh.syncOnly': 'Chỉ đồng bộ (không mở lại)',
      'ssh.syncRestart': 'Áp dụng & Mở lại',
      'ssh.syncing': 'Đang đồng bộ…',
      'ssh.reinstall': 'Cập nhật / Cài lại',
      'ssh.uninstall': 'Gỡ khỏi máy chủ',
      'ssh.uninstalling': 'Đang gỡ…',
      'ssh.removeList': 'Xóa khỏi danh sách',
      'ssh.outOfSync': 'Lệch cấu hình',
      'ssh.notChecked': 'Chưa kiểm tra',
      'ssh.errAuth': 'Cần đăng nhập SSH key — hãy thêm key vào máy chủ',
      'ssh.errHostKey': 'Chưa tin cậy máy chủ — hãy SSH 1 lần trong terminal trước',
      'ssh.errDns': 'Không tìm thấy địa chỉ máy chủ — kiểm tra lại tên hoặc ~/.ssh/config',
      'ssh.errRefused': 'Cổng SSH đang đóng hoặc không thể kết nối',
      'ssh.errTimeout': 'Hết thời gian kết nối — máy chủ có thể đang tắt',
      'ssh.unreachable': 'Không kết nối được — kiểm tra SSH key hoặc máy chủ',
      'ssh.unreachableWithErr': 'Không kết nối được · {err}',
      'ssh.unsupported': 'Chưa hỗ trợ ({os}/{arch}) · Cần máy Linux 64-bit',
      'ssh.notInstalled': 'Sẵn sàng cài · Linux {arch}',
      'ssh.stopped': 'Đang tạm dừng · Đã cài {ver}',
      'ssh.needsRepair': 'Đang chạy {ver} · Cần sửa tự động kết nối',
      'ssh.needsRestart': 'Đang chạy {ver} · Mở lại phiên Antigravity cũ để kết nối',
      'ssh.activeConnected': 'Đang chạy 24/7 · {ver} · Antigravity đã nối',
      'ssh.activeReady': 'Đang chạy 24/7 · {ver} · Sẵn sàng chạy nền',
      'ssh.confirmUninstall': 'Dừng và gỡ agy-bridge khỏi "{host}"?',
      'ssh.toastInstalled': 'Đã cài và chạy agy-bridge trên {host}',
      'ssh.toastSynced': 'Đã đồng bộ cài đặt lên {host}',
      'ssh.toastSyncedRestarted': 'Đã đồng bộ & mở lại phiên Antigravity cũ trên {host}',
      'ssh.toastUninstalled': 'Đã gỡ agy-bridge khỏi {host}',
      'toast.copied': 'Đã chép: {cmd}',
      'hook.checking': 'Antigravity: Đang kiểm tra…',
      'hook.off': 'Antigravity: Tắt',
      'hook.hooked': 'ON · Đã kết nối',
      'hook.proxy_only': 'ON · Chỉ Proxy',
      'hook.unhooked': 'ON · Chưa kết nối',
      'hook.hooking': 'Đang kết nối…',
      'hook.windows': '{n} cửa sổ',
      'hook.tray': 'khay hệ thống',
      'hook.detail.off': 'Antigravity đang tắt',
      'hook.detail.hooked': 'Đã nối Proxy + hiệu ứng nền & mascot',
      'hook.detail.proxy_only': 'Đã nối Proxy (chưa có hiệu ứng — mở lại để bật)',
      'hook.detail.unhooked': 'Đang đi thẳng Google (mở lại để kết nối)',
      'hook.detail.hooking': 'Đang gắn Proxy & hiệu ứng…',
      'set.detected': 'Đã tìm thấy',
      'set.notFound': 'Chưa tìm thấy',
      'set.port': 'Cổng nội bộ (cần mở lại app)',
      'set.timeout': 'Thời gian chờ tối đa (giây)',
      'set.agyFolder': 'Thư mục Antigravity tùy chỉnh (tùy chọn)',
      'set.save': 'Lưu cài đặt',
      'update.check': 'Kiểm tra cập nhật',
      'update.checking': 'Đang kiểm tra...',
      'update.install': 'Cập nhật & Khởi động lại',
      'update.installNow': 'Cài ngay',
      'update.downloading': 'Đang tải...',
      'update.installing': 'Đang cài đặt...',
      'update.autoIneligible': 'Chỉ hỗ trợ trên bản Windows đã cài đặt (bản portable/dev cập nhật thủ công).',
      'update.notes': 'Ghi chú bản phát hành',
      'update.st.idle': 'Chưa kiểm tra',
      'update.st.checking': 'Đang kiểm tra GitHub...',
      'update.st.up_to_date': 'Đang ở bản mới nhất',
      'update.st.available': 'Có bản cập nhật mới',
      'update.st.downloading': 'Đang tải & kiểm tra SHA-256...',
      'update.st.waiting_idle': 'Đã tải xong — đợi hết lượt chat để tự cập nhật...',
      'update.st.installing': 'Đang cài đặt & khởi động lại...',
      'update.st.error': 'Lỗi',
      'update.banner.waiting_idle': 'Đã tải xong agy-bridge v{ver} — sẽ tự cài ngay khi hết lượt chat.',
      'update.banner.downloading': 'Đang tải & kiểm tra SHA-256 cho agy-bridge v{ver}…',
      'update.banner.installing': 'Đang cài đặt agy-bridge v{ver} & khởi động lại…',
      'update.banner.error': 'Cập nhật v{ver} gặp lỗi: {err}',
      'update.banner.available': 'Đã có agy-bridge v{ver} (hiện tại: v{cur}).',
      'native.empty': 'Mở Antigravity một lần để tự nhận diện danh sách model.',
      'native.noMatch': 'Không có model nào trong nhóm này khớp tìm kiếm.',
      'rules.empty': 'Chưa có quy tắc tùy chỉnh. Tính năng tự khớp đang xử lý các model trùng tên.',
      'select.model': '— chọn model remote —',
      'select.autoMount': 'Tự động (khớp chính xác)',
      'toast.saved': 'Đã lưu',
      'toast.notLoaded': 'Chưa tải xong cấu hình',
      'toast.relaunchHint': 'Đã lưu. Bấm "{btn}" để áp dụng.',
      'toast.modelsCleared': 'Đã xóa toàn bộ model đã đồng bộ',
      'toast.trafficCleared': 'Đã xóa lịch sử hoạt động',
      'toast.logsCleared': 'Đã xóa log console',
      'toast.rolesCleared': 'Đã bỏ hết vai trò Agent',
      'toast.logsCopied': 'Đã sao chép {n} dòng log',
      'toast.clipboardDenied': 'Không thể truy cập clipboard',
      'toast.launched': 'Đã mở {exe}',
      'toast.syncedModels': 'Đã đồng bộ {total} model ({diff})',
      'toast.remoteConnected': 'Đã kết nối ({n} model)',
      'toast.remoteFailed': 'Kết nối thất bại: {err}',
      'toast.ruleDeleted': 'Đã xóa quy tắc "{name}"',
      'toast.modelDeleted': 'Đã xóa model "{name}"',
      'toast.restored': 'Đã khôi phục',
      'toast.autoMapRoute': '{id} → khớp tự động',
      'toast.blurUploadFailed': 'Không tạo được ảnh nền mờ: {err}',
      'toast.syncFirst': 'Hãy đồng bộ model trước trong tab Nguồn & Model',
      'toast.noEnabledRemote': 'Hãy thêm hoặc bật một nguồn Remote trong tab Nguồn & Model trước',
      'toast.presetRestored': 'Đã khôi phục preset mặc định',
      'toast.allRemoteClean': 'Đã bật điều hướng 100% Remote',
      'toast.allRemoteMismatches': 'Đã bật 100% Remote (còn {n} model lệch tên cần chọn thay thế bên dưới)',
      'toast.wslMirroredOk': 'Đã bật chia sẻ mạng WSL2. Mở lại Antigravity nếu đang chạy WSL.',
      'toast.wslMirroredManual': 'Đã lưu cài đặt WSL2. Hãy chạy "wsl --shutdown" trong terminal để áp dụng.',
      'toast.wslMirroredAlready': 'Chia sẻ mạng WSL2 đã được bật sẵn.',
      'toast.tokensSaved': 'Đã lưu giới hạn token — mở lại hoặc reload Antigravity để áp dụng',
      'toast.tokensInvalid': 'Context phải từ 4.096–10.000.000 và Max Output từ 256–1.000.000',
      'toast.tokensReset': 'Đã mở khóa giới hạn token (sẽ tự cập nhật khi Đồng bộ Model)',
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
  let lastLogId = 0;
  let logsReqSeq = 0;
  let renderedLogFilter = null;
  let lastTrafficSig = '';
  let lastTotalRequests = 0;
  let lastLiveVisualSig = '';
  let lastLiveWslSig = '';
  let latestUpdateStatus = null;
  let extStateFilter = 'all';
  let extProviderFilter = 'all';
  let showUnusedBgMismatches = false;
  let antigravityPollTick = 0;
  let cdpActive = false;
  let agyRunning = false;
  let launchBusy = false;
  let stepModelsBusy = false;
  let autoAllBusy = false;
  let latestAntigravity = null;
  let wslEnabling = false;
  let wslBannerDismissed = false;
  let wslNeedsManualShutdown = false;
  let wslJustEnabledNeedsRelaunch = false;
  let envDisclosureInitialized = false;
  let sshAddOpen = false;
  let sshHostsState = { sshAvailable: true, defaultPort: 24190, hosts: [], loopbackWarnings: [] };
  const sshCustomHosts = (() => {
    try {
      const saved = JSON.parse(localStorage.getItem('agy_bridge_ssh_custom_hosts') || '[]');
      return Array.isArray(saved)
        ? saved.filter((h) => typeof h === 'string' && h.trim()).map((h) => ({ host: h.trim(), source: 'custom' }))
        : [];
    } catch { return []; }
  })();
  const sshSyncHashes = (() => {
    try {
      const saved = JSON.parse(localStorage.getItem('agy_bridge_ssh_sync_hashes') || '{}');
      return saved && typeof saved === 'object' ? saved : {};
    } catch { return {}; }
  })();
  const sshProbes = {};
  const sshProbeTs = {};
  const sshBusy = {};
  const remoteSyncBusy = new Set();
  const remoteTestBusy = new Set();
  let saveQueue = Promise.resolve();
  let sshBusyTimer = null;
  let sshAutoProbeRunning = false;
  let wallpaperImageRev = 1;
  let mascotImageRev = 1;
  let setupDismissed = localStorage.getItem('agy_bridge_setup_dismissed') === '1';
  const expandedRemoteEdits = new Set();
  const remoteStatusMap = {};
  let toastTimer = null;
  let toastActionHandler = null;

  const $ = (id) => document.getElementById(id);
  const t = (key) => I18N[lang]?.[key] || I18N.en[key] || key;

  function renderCodeAnnotatedText(el, text) {
    el.textContent = '';
    const s = String(text || '');
    const token = '*flash*';
    const idx = s.indexOf(token);
    if (idx === -1) {
      el.textContent = s;
      return;
    }
    el.appendChild(document.createTextNode(s.slice(0, idx)));
    const code = document.createElement('code');
    code.textContent = token;
    el.appendChild(code);
    el.appendChild(document.createTextNode(s.slice(idx + token.length)));
  }

  function currentLaunchButtonLabel() {
    const hs = latestAntigravity?.hookState
      || (agyRunning ? (latestAntigravity?.proxyConnected === false ? 'unhooked' : (cdpActive ? 'hooked' : 'proxy_only')) : 'off');
    return hs === 'unhooked' || hs === 'proxy_only'
      ? t('action.hookNow')
      : hs === 'hooked' || hs === 'hooking'
        ? t('action.relaunch')
        : t('action.launch');
  }

  function relaunchHintText(key) {
    return t(key).replace('{btn}', currentLaunchButtonLabel());
  }

  function syncLaunchButtons() {
    const label = launchBusy ? t('action.launching') : currentLaunchButtonLabel();
    ['btn-launch', 'btn-step-launch', 'btn-relaunch-bypass', 'btn-wsl-relaunch-banner'].forEach((id) => {
      const btn = $(id);
      if (!btn) return;
      btn.disabled = launchBusy;
      btn.setAttribute('aria-busy', String(launchBusy));
      if (id === 'btn-launch' || id === 'btn-step-launch') {
        btn.textContent = label;
      } else {
        btn.textContent = launchBusy ? t('action.launching') : t('action.relaunch');
      }
    });
    if ($('wp-relaunch-hint')) $('wp-relaunch-hint').textContent = relaunchHintText('wp.relaunchHint');
    if ($('fx-relaunch-hint')) $('fx-relaunch-hint').textContent = relaunchHintText('fx.relaunchHint');
  }

  function applyStaticI18n() {
    document.documentElement.lang = lang;
    document.querySelectorAll('[data-i18n]').forEach((el) => {
      if (el.dataset.i18n === 'rules.desc') {
        renderCodeAnnotatedText(el, t('rules.desc'));
      } else {
        el.textContent = t(el.dataset.i18n);
      }
    });
    document.querySelectorAll('[data-i18n-placeholder]').forEach((el) => {
      el.placeholder = t(el.dataset.i18nPlaceholder);
    });
    document.querySelectorAll('[data-i18n-aria-label]').forEach((el) => {
      el.setAttribute('aria-label', t(el.dataset.i18nAriaLabel));
    });
    document.querySelectorAll('[data-i18n-title]').forEach((el) => {
      el.title = t(el.dataset.i18nTitle);
    });
    document.querySelectorAll('.lang-btn').forEach((btn) => {
      const on = btn.dataset.lang === lang;
      btn.classList.toggle('is-remote', on);
      btn.setAttribute('aria-pressed', String(on));
    });
    document.querySelectorAll('.native-cat-btn').forEach((btn) => {
      btn.setAttribute('aria-pressed', String(btn.dataset.cat === nativeCategory));
    });
    document.querySelectorAll('.ext-state-btn').forEach((btn) => {
      btn.setAttribute('aria-pressed', String(btn.dataset.state === extStateFilter));
    });
    document.querySelectorAll('.log-src-btn').forEach((btn) => {
      btn.setAttribute('aria-pressed', String(btn.dataset.logSrc === logSourceFilter));
    });
    const logBtn = $('btn-toggle-logs');
    if (logBtn) logBtn.textContent = logsOpen ? t('logs.hide') : t('logs.open');
    const stepModelsBtn = $('btn-step-models');
    if (stepModelsBtn) {
      stepModelsBtn.disabled = stepModelsBusy;
      stepModelsBtn.setAttribute('aria-busy', String(stepModelsBusy));
      stepModelsBtn.textContent = stepModelsBusy ? t('prov.syncing') : t('setup.s2.btn');
    }
    const autoAllBtn = $('btn-auto-all-remote');
    if (autoAllBtn) {
      autoAllBtn.disabled = autoAllBusy;
      autoAllBtn.setAttribute('aria-busy', String(autoAllBusy));
    }
    if (wslEnabling) {
      const b = $('btn-enable-wsl-mirrored-banner');
      if (b) b.textContent = t('action.enablingWslMirrored');
    }
    syncLaunchButtons();
    requestAnimationFrame(syncTabIndicator);
  }

  function hideToast() {
    const el = $('toast');
    if (!el) return;
    clearTimeout(toastTimer);
    toastActionHandler = null;
    el.classList.add('hidden');
    el.classList.remove('is-error');
    const actionBtn = $('toast-action');
    if (actionBtn) actionBtn.classList.add('hidden');
  }

  function showToast(msg, opts = {}) {
    const options = typeof opts === 'boolean' ? { error: opts } : (opts || {});
    const isError = Boolean(options.error);
    const el = $('toast');
    const msgEl = $('toast-msg');
    const actionBtn = $('toast-action');
    if (!el || !msgEl) return;
    msgEl.textContent = msg;
    el.classList.toggle('is-error', isError);
    el.setAttribute('role', isError ? 'alert' : 'status');
    el.setAttribute('aria-live', isError ? 'assertive' : 'polite');
    toastActionHandler = typeof options.onAction === 'function' ? options.onAction : null;
    if (actionBtn) {
      if (toastActionHandler && options.actionLabel) {
        actionBtn.textContent = options.actionLabel;
        actionBtn.classList.remove('hidden');
      } else {
        actionBtn.classList.add('hidden');
      }
    }
    el.classList.remove('hidden');
    clearTimeout(toastTimer);
    const duration = options.duration || (toastActionHandler ? 7000 : isError ? 6000 : 3200);
    toastTimer = setTimeout(hideToast, duration);
  }

  function confirmAction({ title, body, confirmLabel = t('action.confirm'), danger = true }) {
    const dialog = $('confirm-dialog');
    if (!dialog || typeof dialog.showModal !== 'function') {
      return Promise.resolve(window.confirm(body));
    }
    $('confirm-dialog-title').textContent = title || t('confirm.title');
    $('confirm-dialog-body').textContent = body || '';
    const okBtn = $('confirm-dialog-ok');
    okBtn.textContent = confirmLabel;
    okBtn.className = danger ? 'btn btn-danger' : 'btn btn-primary';
    return new Promise((resolve) => {
      let settled = false;
      const finish = (val) => {
        if (settled) return;
        settled = true;
        dialog.removeEventListener('close', onClose);
        dialog.removeEventListener('click', onBackdropClick);
        resolve(val);
      };
      const onClose = () => finish(dialog.returnValue === 'ok');
      const onBackdropClick = (e) => {
        if (e.target === dialog) {
          dialog.close('cancel');
        }
      };
      dialog.returnValue = 'cancel';
      dialog.addEventListener('close', onClose);
      dialog.addEventListener('click', onBackdropClick);
      dialog.showModal();
      $('confirm-dialog-cancel')?.focus();
    });
  }

  async function writeClipboard(text) {
    if (navigator.clipboard?.writeText) {
      try {
        await navigator.clipboard.writeText(text);
        return true;
      } catch { /* fall back to textarea */ }
    }
    const ta = document.createElement('textarea');
    ta.value = text;
    ta.setAttribute('readonly', '');
    ta.style.position = 'fixed';
    ta.style.left = '-9999px';
    document.body.appendChild(ta);
    ta.select();
    let ok = false;
    try { ok = document.execCommand('copy'); } catch { ok = false; }
    ta.remove();
    return ok;
  }

  function shellQuote(val) {
    return `'${String(val || '').replace(/'/g, "'\\''")}'`;
  }

  function safeHttpsUrl(rawUrl, fallback) {
    try {
      const u = new URL(String(rawUrl || ''));
      if (u.protocol === 'https:') return u.href;
    } catch { /* fallback below */ }
    return fallback;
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
    const raw = String(id || '').trim().replace(/^models\//i, '').toLowerCase();
    const parts = raw.split('/');
    const leaf = parts[parts.length - 1] || raw;
    return leaf.includes('flash-lite')
      || leaf.includes('-tiered')
      || leaf.startsWith('tab_')
      || leaf.endsWith('-sonar')
      || leaf.includes('embedding')
      || leaf === 'gemini-2.5-flash'
      || leaf === 'gemini-2.5-flash-thinking'
      || leaf === 'gemini-3-flash'
      || leaf === 'gemini-flash-worker-agy';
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
      const cls = ['m-enabled', 'm-ctx', 'm-out', 'm-picker', 'm-fb'].find((c) => el.classList.contains(c));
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
    renderEnvironments();
    if (latestUpdateStatus) renderUpdateStatus(latestUpdateStatus);
  }

  function enqueueConfigOp(fn) {
    const run = saveQueue.then(fn, fn);
    saveQueue = run.catch(() => {});
    return run;
  }

  async function saveConfig(next, notice = t('toast.saved'), onBeforeRender = null) {
    const scrollY = window.scrollY;
    const focusSnap = captureFocusState();
    const prevPort = config?.server?.port;
    config = await api('/api/config', { method: 'PUT', body: JSON.stringify(next) });
    if (typeof onBeforeRender === 'function') onBeforeRender(config);
    const portChanged = Boolean(prevPort && config?.server?.port && prevPort !== config.server.port);
    if (portChanged) {
      Object.keys(sshProbes).forEach((k) => delete sshProbes[k]);
      Object.keys(sshProbeTs).forEach((k) => delete sshProbeTs[k]);
    }
    renderAll();
    if (activeTab === 'routing') {
      await refreshNativeModels(true);
    }
    if (activeTab === 'settings' || portChanged) {
      refreshSshHosts();
    }
    restoreFocusState(focusSnap, scrollY);
    if (notice) showToast(typeof notice === 'function' ? notice(config) : notice);
    return config;
  }

  function updateConfig(mutator, notice = t('toast.saved'), rollbackFn = null, onBeforeRender = null) {
    return enqueueConfigOp(async () => {
      if (!config) {
        if (typeof rollbackFn === 'function') rollbackFn();
        throw new Error(t('toast.notLoaded'));
      }
      const next = structuredClone(config);
      const keepGoing = mutator(next);
      if (keepGoing === false) return null;
      try {
        return await saveConfig(next, notice, onBeforeRender);
      } catch (err) {
        if (typeof rollbackFn === 'function') rollbackFn();
        throw err;
      }
    });
  }

  function renderHeader() {
    if (!config) return;
    if ($('proxy-addr')) $('proxy-addr').textContent = `${config.server.host}:${config.server.port}`;
    const isRemote = config.masterMode === 'remote';
    $('mode-remote').className = `seg-btn ${isRemote ? 'is-remote' : ''}`;
    $('mode-account').className = `seg-btn ${!isRemote ? 'is-account' : ''}`;
    $('mode-remote').setAttribute('aria-pressed', String(isRemote));
    $('mode-account').setAttribute('aria-pressed', String(!isRemote));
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
    $('btn-show-setup')?.classList.toggle('hidden', !setupDismissed || allDone);
    $('kpi-grid')?.classList.toggle('hidden', !allDone && lastTotalRequests === 0);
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
    return ['image', 'imagen', 'nano-banana', 'tts', 'audio', 'embedding', 'veo'].some((kw) => s.includes(kw));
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
    let outcomeNotice = '';
    await updateConfig((next) => {
      const exactRemote = findExactRemoteModel(next, nativeId);
      const exact = findExactNativeRule(next, nativeId);
      const fallbackModel = exactRemote || next.models.find((m) => m.enabled);
      const resolvedId = target === 'remote' ? (chosenModelId || exact?.targetModelId || fallbackModel?.id || null) : null;
      if (target === 'remote' && !resolvedId) {
        showToast(t('toast.syncFirst'), true);
        return false;
      }
      if (
        target === 'remote'
        && next.autoMapNative !== false
        && exactRemote
        && resolvedId === exactRemote.id
        && !hasBlockingAccountWildcard(next, nativeId)
      ) {
        removeExactNativeRules(next, nativeId);
        outcomeNotice = t('toast.autoMapRoute').replace('{id}', nativeId);
        return true;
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
      outcomeNotice = target === 'remote' ? `${nativeId} → ${resolvedId}` : `${nativeId} → ${t('mode.account')}`;
      return true;
    }, () => outcomeNotice, () => renderNativeTable());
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
      if (isAgentNative(m)) metaTags.push(`<span class="rule-chip">${esc(t('chip.agent'))}</span>`);
      if (m.hits > 0) metaTags.push(`<span class="badge badge-neutral mono">${esc(t('common.reqCount').replace('{n}', String(m.hits)))}</span>`);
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
          <select class="mm-pick mismatch-select" aria-label="${esc(t('aria.replacementFor').replace('{name}', m.id))}">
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
          showToast(err.message, true);
          refreshNativeModels(true);
        }
      });
    });
  }

  async function enableAllRemoteAuto() {
    if (!config || autoAllBusy) return;
    autoAllBusy = true;
    const btn = $('btn-auto-all-remote');
    if (btn) {
      btn.disabled = true;
      btn.setAttribute('aria-busy', 'true');
      btn.textContent = t('prov.syncing');
    }
    try {
      if (!(config.models || []).some((m) => m.enabled)) {
        const syncTargets = (config.remotes || []).filter((r) => r.enabled && r.baseUrl && r.baseUrl.trim());
        if (!syncTargets.length) {
          showToast(t('toast.noEnabledRemote'), true);
          switchTab('providers');
          return;
        }
        const syncErrors = [];
        for (const rem of syncTargets) {
          try {
            await enqueueConfigOp(async () => {
              const res = await api(`/api/remotes/${encodeURIComponent(rem.id)}/sync`, { method: 'POST' });
              remoteStatusMap[rem.id] = { state: 'ok', modelCount: res.total };
              if (res.config) config = res.config;
            });
          } catch (err) {
            if (err.message === 'Unauthorized') {
              showToast(err.message, true);
              return;
            }
            remoteStatusMap[rem.id] = { state: 'offline', error: err.message };
            syncErrors.push(`${rem.name}: ${err.message}`);
          }
        }
        renderRemotes();
        if (!(config.models || []).some((m) => m.enabled)) {
          showToast(syncErrors.length ? syncErrors[0] : t('toast.syncFirst'), true);
          return;
        }
      }

      const saved = await updateConfig((working) => {
        const enabledIds = new Set(working.models.filter((m) => m.enabled).map((m) => m.id));
        if (!enabledIds.size) {
          showToast(t('toast.syncFirst'), true);
          return false;
        }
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
        return true;
      }, '');
      if (saved) {
        const mmCount = getMismatchedModels().filter((m) => !m.isBackground || m.hits > 0).length;
        showToast(
          mmCount > 0
            ? t('toast.allRemoteMismatches').replace('{n}', String(mmCount))
            : t('toast.allRemoteClean'),
        );
      }
    } catch (err) {
      showToast(err.message, true);
    } finally {
      autoAllBusy = false;
      if (btn) {
        btn.disabled = false;
        btn.setAttribute('aria-busy', 'false');
        btn.textContent = t('routing.autoAllRemote');
      }
    }
  }

  async function resetRoutingPreset() {
    if (!config) return;
    const ok = await confirmAction({
      title: t('confirm.resetPresetTitle'),
      body: t('confirm.resetPreset'),
      confirmLabel: t('routing.resetPreset'),
      danger: true,
    });
    if (!ok) return;
    await updateConfig((next) => {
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
    }, t('toast.presetRestored'));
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
      if (m.hits > 0) metaParts.push(`<span class="mono">${esc(t('common.reqCount').replace('{n}', String(m.hits)))}</span>`);
      const exactOverride = findExactNativeRule(config, m.id);
      if (m.hiddenInPicker) {
        const resetBtn = exactOverride?.enabled
          ? `<button type="button" class="chip-reset" title="${esc(t('routing.resetAuto'))}" aria-label="${esc(t('aria.resetAutoFor').replace('{name}', m.id))}">&times;</button>`
          : '';
        metaParts.push(`<span class="rule-chip">${esc(t('chip.hiddenRemote'))}${resetBtn}</span>`);
      } else if (exactOverride?.enabled) {
        metaParts.push(`<span class="rule-chip rule-chip-override">${esc(t('routing.override'))}<button type="button" class="chip-reset" title="${esc(t('routing.resetAuto'))}" aria-label="${esc(t('aria.resetAutoFor').replace('{name}', m.id))}">&times;</button></span>`);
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
            <div class="segmented" role="group" aria-label="${esc(t('aria.routeFor').replace('{name}', m.id))}">
              <button type="button" class="seg-btn nm-ovr ${!isRemote ? 'is-account' : ''}" data-src="account" aria-pressed="${String(!isRemote)}">${esc(t('mode.account'))}</button>
              <button type="button" class="seg-btn nm-ovr ${isRemote ? 'is-remote' : ''}" data-src="remote" aria-pressed="${String(isRemote)}">${esc(t('mode.remote'))}</button>
            </div>
          </td>
          <td>
            <select class="nm-model ${isRemote ? 'select-remote-active' : ''}" ${!isRemote ? 'disabled' : ''} aria-label="${esc(t('aria.remoteModelFor').replace('{name}', m.id))}">
              ${modelOptionsForNativeHtml(m.id, isRemote ? (m.resolvedModelId || '') : '')}
            </select>
          </td>
        </tr>`;
    }).join('');

    tbody.querySelectorAll('tr[data-native-id]').forEach((row) => {
      const nativeId = row.dataset.nativeId;
      const selectEl = row.querySelector('.nm-model');

      row.querySelector('.chip-reset')?.addEventListener('click', async () => {
        try {
          await updateConfig(
            (next) => { removeExactNativeRules(next, nativeId); },
            t('toast.autoMapRoute').replace('{id}', nativeId),
            () => renderNativeTable(),
          );
        } catch (err) {
          showToast(err.message, true);
        }
      });

      row.querySelectorAll('.nm-ovr').forEach((btn) => {
        btn.addEventListener('click', async () => {
          try {
            await upsertNativeRule(nativeId, btn.dataset.src, selectEl.value || null);
          } catch (err) {
            showToast(err.message, true);
          }
        });
      });

      selectEl.addEventListener('change', async (e) => {
        const chosen = e.target.value;
        if (!chosen) return;
        try {
          await upsertNativeRule(nativeId, 'remote', chosen);
        } catch (err) {
          showToast(err.message, true);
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
              <button type="button" class="agent-chip-del" data-model-id="${esc(m.id)}" data-role="${c.role}" aria-label="${esc(t('aria.removeItem').replace('{name}', m.displayName))}">&times;</button>
            </span>`).join('')
        : `<span class="muted">${esc(t('roles.none'))}</span>`;

      chipsEl.querySelectorAll('.agent-chip-del').forEach((btn) => {
        btn.addEventListener('click', async () => {
          try {
            await updateConfig((next) => {
              const model = next.models.find((m) => m.id === btn.dataset.modelId);
              if (!model) return false;
              model.nativeRoles = (model.nativeRoles || []).filter((r) => r !== btn.dataset.role);
              return true;
            }, t('toast.saved'), () => renderAgentRolesCard());
          } catch (err) { showToast(err.message, true); }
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
    const ruleLabel = enabledCount === 1
      ? t('adv.ruleOne')
      : t('adv.ruleMany').replace('{n}', String(enabledCount));
    const autoState = config?.autoMapNative !== false ? t('adv.autoOn') : t('adv.autoOff');
    const badge = $('adv-summary-badge');
    if (badge) badge.textContent = `${ruleLabel} · ${autoState}`;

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
          <td><input type="checkbox" class="rule-enabled" ${r.enabled ? 'checked' : ''} aria-label="${esc(t('aria.enableItem').replace('{name}', r.label))}" /></td>
          <td><strong>${esc(r.label)}</strong></td>
          <td>${matchBadge}</td>
          <td>
            <div class="segmented" role="group" aria-label="${esc(t('aria.sourceFor').replace('{name}', r.label))}">
              <button type="button" class="seg-btn rule-src ${!isRemote ? 'is-account' : ''}" data-src="account" aria-pressed="${String(!isRemote)}">${esc(t('mode.account'))}</button>
              <button type="button" class="seg-btn rule-src ${isRemote ? 'is-remote' : ''}" data-src="remote" aria-pressed="${String(isRemote)}">${esc(t('mode.remote'))}</button>
            </div>
          </td>
          <td>
            <select class="rule-model ${isRemote ? 'select-remote-active' : ''}" ${!isRemote ? 'disabled' : ''} aria-label="${esc(t('aria.targetModelFor').replace('{name}', r.label))}">
              ${modelOptionsHtml(r.targetModelId || '', t('select.autoMount'))}
            </select>
          </td>
          <td><button type="button" class="btn-icon rule-del" title="${esc(t('action.remove'))}" aria-label="${esc(t('aria.removeItem').replace('{name}', r.label))}">&times;</button></td>
        </tr>`;
    }).join('');

    tbody.querySelectorAll('tr[data-rule-id]').forEach((row) => {
      const id = row.dataset.ruleId;

      row.querySelector('.rule-enabled').addEventListener('change', async (e) => {
        const checked = e.target.checked;
        try {
          await updateConfig((next) => {
            const target = next.rules.find((r) => r.id === id);
            if (!target) return false;
            target.enabled = checked;
            return true;
          }, t('toast.saved'), () => renderRules());
        } catch (err) {
          showToast(err.message, true);
        }
      });

      row.querySelectorAll('.rule-src').forEach((btn) => {
        btn.addEventListener('click', async () => {
          const src = btn.dataset.src;
          const r = config?.rules?.find((item) => item.id === id);
          if (!r) return;
          if (src === 'remote' && !(config.models || []).some((m) => m.enabled)) {
            showToast(t('toast.syncFirst'), true);
            return;
          }
          const targetModelId = src === 'remote' ? (r.targetModelId || '') : null;
          try {
            await enqueueConfigOp(async () => {
              config = await api(`/api/rules/${encodeURIComponent(id)}/target`, {
                method: 'POST',
                body: JSON.stringify({ target: src, targetModelId }),
              });
              renderRules();
              await refreshNativeModels(true);
              showToast(`${r.label} → ${src === 'remote' ? t('mode.remote') : t('mode.account')}`);
            });
          } catch (err) {
            showToast(err.message, true);
            renderRules();
          }
        });
      });

      row.querySelector('.rule-model').addEventListener('change', async (e) => {
        const val = e.target.value;
        try {
          await enqueueConfigOp(async () => {
            config = await api(`/api/rules/${encodeURIComponent(id)}/target`, {
              method: 'POST',
              body: JSON.stringify({ target: 'remote', targetModelId: val }),
            });
            renderRules();
            await refreshNativeModels(true);
            showToast(t('toast.saved'));
          });
        } catch (err) {
          showToast(err.message, true);
          renderRules();
        }
      });

      row.querySelector('.rule-del').addEventListener('click', async () => {
        const idx = (config?.rules || []).findIndex((r) => r.id === id);
        if (idx < 0) return;
        const removedRule = structuredClone(config.rules[idx]);
        try {
          await updateConfig((next) => {
            const i = next.rules.findIndex((r) => r.id === id);
            if (i < 0) return false;
            next.rules.splice(i, 1);
            return true;
          }, '');
          showToast(t('toast.ruleDeleted').replace('{name}', removedRule.label), {
            actionLabel: t('common.undo'),
            duration: 7000,
            onAction: async () => {
              try {
                await updateConfig((next) => {
                  if (next.rules.some((r) => r.id === removedRule.id)) return false;
                  next.rules.splice(Math.min(idx, next.rules.length), 0, removedRule);
                  return true;
                }, t('toast.restored'));
              } catch (err) { showToast(err.message, true); }
            },
          });
        } catch (err) { showToast(err.message, true); }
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
    if (remoteSyncBusy.has(id)) return;
    remoteSyncBusy.add(id);
    renderRemotes();
    try {
      const res = await enqueueConfigOp(async () => {
        const syncRes = await api(`/api/remotes/${encodeURIComponent(id)}/sync`, { method: 'POST' });
        remoteStatusMap[id] = { state: 'ok', modelCount: syncRes.total };
        config = syncRes.config;
        return syncRes;
      });
      renderAll();
      await refreshNativeModels(true);
      const diffParts = [`+${res.added}`];
      if (res.reenabled) diffParts.push(`↻${res.reenabled}`);
      if (res.updated) diffParts.push(`~${res.updated}`);
      if (res.disabled) diffParts.push(`-${res.disabled}`);
      showToast(t('toast.syncedModels').replace('{total}', String(res.total)).replace('{diff}', diffParts.join(', ')));
    } finally {
      remoteSyncBusy.delete(id);
      renderRemotes();
    }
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
      const countText = count === 1 ? t('prov.modelCountOne') : t('prov.modelCountMany').replace('{n}', String(count));
      const isEditing = expandedRemoteEdits.has(rem.id);
      const isSyncing = remoteSyncBusy.has(rem.id);
      const isTesting = remoteTestBusy.has(rem.id);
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
                <span class="mono badge badge-neutral">${esc(countText)}</span>
                ${statusBadge}
              </div>
              <div class="remote-url mono">${esc(rem.baseUrl)}</div>
            </div>
            <div class="inline-actions">
              <button type="button" class="btn btn-primary btn-sm rem-sync" ${isSyncing ? 'disabled aria-busy="true"' : ''}>${esc(isSyncing ? t('prov.syncing') : t('prov.sync'))}</button>
              <button type="button" class="btn btn-secondary btn-sm rem-test" ${isTesting ? 'disabled aria-busy="true"' : ''}>${esc(isTesting ? t('prov.checking') : t('action.test'))}</button>
              <button type="button" class="btn btn-ghost btn-sm rem-toggle-edit">${esc(isEditing ? t('action.done') : t('action.edit'))}</button>
            </div>
          </div>
          <div class="remote-edit-drawer ${isEditing ? '' : 'hidden'}">
            <input type="text" class="rem-edit-name" value="${esc(rem.name)}" placeholder="${esc(t('prov.f.name'))}" aria-label="${esc(t('prov.f.name'))}" />
            <input type="url" class="rem-edit-url mono" value="${esc(rem.baseUrl)}" placeholder="http://127.0.0.1:8317/v1beta" aria-label="${esc(t('prov.f.url'))}" />
            <select class="rem-edit-auth" aria-label="${esc(t('prov.f.auth'))}">
              <option value="goog_api_key"${rem.authStyle !== 'bearer' ? ' selected' : ''}>x-goog-api-key</option>
              <option value="bearer"${rem.authStyle === 'bearer' ? ' selected' : ''}>Authorization: Bearer</option>
            </select>
            <input type="password" class="rem-edit-key mono" value="${esc(rem.apiKey)}" placeholder="${esc(t('ph.apiKey'))}" aria-label="${esc(t('prov.f.key'))}" />
            <div class="inline-actions">
              <button type="button" class="btn btn-primary btn-sm rem-save">${esc(t('action.save'))}</button>
              <button type="button" class="btn btn-danger-ghost btn-sm rem-del">${esc(t('action.remove'))}</button>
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
        const nameVal = card.querySelector('.rem-edit-name').value.trim();
        const urlVal = card.querySelector('.rem-edit-url').value.trim();
        const authVal = card.querySelector('.rem-edit-auth').value;
        const keyVal = card.querySelector('.rem-edit-key').value.trim();
        let savedName = '';
        let hadModels = true;
        let savedUrl = '';
        try {
          const saved = await updateConfig(
            (next) => {
              const rem = next.remotes.find((r) => r.id === id);
              if (!rem) return false;
              rem.name = nameVal || rem.name;
              rem.baseUrl = urlVal;
              rem.authStyle = authVal;
              rem.apiKey = keyVal;
              savedName = rem.name;
              savedUrl = rem.baseUrl;
              hadModels = next.models.some((m) => m.remoteId === id);
              return true;
            },
            () => `${t('toast.saved')} ${savedName}`,
            null,
            () => { expandedRemoteEdits.delete(id); },
          );
          if (!saved) return;
          if (!hadModels && savedUrl) await syncRemoteById(id);
          else if (savedUrl) probeSingleRemote(id);
        } catch (err) { showToast(err.message, true); }
      });

      card.querySelector('.rem-test').addEventListener('click', async () => {
        if (remoteTestBusy.has(id)) return;
        remoteTestBusy.add(id);
        remoteStatusMap[id] = { state: 'checking' };
        renderRemotes();
        try {
          const res = await api(`/api/remotes/${encodeURIComponent(id)}/test`, { method: 'POST' });
          remoteStatusMap[id] = res.ok
            ? { state: 'ok', modelCount: res.modelCount }
            : { state: 'offline', error: res.error };
          renderSetupGuide();
          showToast(
            res.ok
              ? t('toast.remoteConnected').replace('{n}', String(res.modelCount))
              : t('toast.remoteFailed').replace('{err}', res.error),
            !res.ok,
          );
        } catch (err) {
          remoteStatusMap[id] = { state: 'offline', error: err.message };
          showToast(err.message, true);
        } finally {
          remoteTestBusy.delete(id);
          renderRemotes();
        }
      });

      card.querySelector('.rem-sync').addEventListener('click', async () => {
        try { await syncRemoteById(id); } catch (err) { showToast(err.message, true); }
      });

      card.querySelector('.rem-del').addEventListener('click', async () => {
        const rem = (config?.remotes || []).find((r) => r.id === id);
        if (!rem) return;
        const modelCount = (config?.models || []).filter((m) => m.remoteId === id).length;
        const ok = await confirmAction({
          title: t('confirm.deleteRemoteTitle'),
          body: t('confirm.deleteRemoteBody').replace('{name}', rem.name).replace('{n}', String(modelCount)),
          confirmLabel: t('action.remove'),
          danger: true,
        });
        if (!ok) return;
        try {
          await updateConfig(
            (next) => {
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
            },
            t('toast.saved'),
            null,
            () => {
              delete remoteStatusMap[id];
              expandedRemoteEdits.delete(id);
            },
          );
        } catch (err) { showToast(err.message, true); }
      });
    });

    $('nm-remote').innerHTML = remotes.map((r) => `<option value="${esc(r.id)}">${esc(r.name)}</option>`).join('');
  }

  const MIN_CONTEXT_WINDOW = 4096;
  const MAX_CONTEXT_WINDOW = 10000000;
  const MIN_MAX_OUTPUT_TOKENS = 256;
  const MAX_MAX_OUTPUT_TOKENS = 1000000;
  const GLOBAL_CTX_NOTCHES = [64000, 128000, 200000, 256000, 400000, 512000, 768000, 1000000, 0];
  let previewGlobalCtxCap; // undefined = use config; null = unlimited; number = live slider preview

  function activeGlobalCtxCap() {
    if (previewGlobalCtxCap !== undefined) return previewGlobalCtxCap;
    const raw = Number(config?.globalMaxContextWindow);
    return Number.isFinite(raw) && raw >= MIN_CONTEXT_WINDOW ? raw : null;
  }

  function activeGlobalCtxMode() {
    return config?.globalContextCapMode === 'soft_default' ? 'soft_default' : 'hard_cap';
  }

  function nearestGlobalCtxNotchIndex(cap) {
    if (!cap) return GLOBAL_CTX_NOTCHES.length - 1;
    let bestIdx = 0;
    let bestDist = Infinity;
    for (let i = 0; i < GLOBAL_CTX_NOTCHES.length - 1; i += 1) {
      const dist = Math.abs(GLOBAL_CTX_NOTCHES[i] - cap);
      if (dist < bestDist) {
        bestDist = dist;
        bestIdx = i;
      }
    }
    return bestIdx;
  }

  function resolveEffectiveContextWindows(modelCw, globalCap, capMode) {
    if (!globalCap || globalCap <= 0) return { defaultCw: modelCw, maxPresetCw: modelCw };
    const capped = Math.min(modelCw, globalCap);
    return capMode === 'soft_default'
      ? { defaultCw: capped, maxPresetCw: modelCw }
      : { defaultCw: capped, maxPresetCw: capped };
  }

  function computeUsableContext(cw, maxOut) {
    const c = Math.max(1, Number(cw) || 200000);
    const o = Math.max(0, Number(maxOut) || 65536);
    const reserve = Math.min(o, 32768, Math.floor(c / 4));
    return Math.max(c - reserve, Math.min(c, 4096));
  }

  function fmtTokenShort(n) {
    const v = Number(n) || 0;
    if (v >= 999500) {
      if (v % 1048576 === 0) return `${v / 1048576}M`;
      if (v % 1000000 === 0) return `${v / 1000000}M`;
      const tenths = Math.round(v / 100000);
      return tenths % 10 === 0 ? `${tenths / 10}M` : `${(tenths / 10).toFixed(1)}M`;
    }
    if (v >= 1000) return `${Math.round(v / 1000)}K`;
    return String(v);
  }

  function contextPresetLabels(defaultCw, maxPresetCw) {
    const def = Number(defaultCw) || 0;
    const maxV = Number(maxPresetCw ?? defaultCw) || 0;
    const softActive = def < maxV;
    const tiers = [
      [200000, '200K'],
      [500000, '500K'],
      [1000000, '1M'],
    ];
    const items = [];
    for (const [val, label] of tiers) {
      if (val + 96000 <= maxV) {
        if (softActive && Math.abs(val - def) < 64000) continue;
        items.push([val, label]);
      }
    }
    if (softActive) {
      const defLabel = fmtTokenShort(def);
      if (!items.some(([, x]) => x.toLowerCase() === defLabel.toLowerCase())) {
        items.push([def, defLabel]);
      }
    }
    if (!items.length) return [];
    const full = fmtTokenShort(maxV);
    if (!items.some(([, x]) => x.toLowerCase() === full.toLowerCase())) {
      items.push([maxV, full]);
    }
    items.sort((a, b) => a[0] - b[0]);
    return items.length >= 2 ? items.map(([, label]) => label) : [];
  }

  function renderGlobalContextCap() {
    const cap = activeGlobalCtxCap();
    const mode = activeGlobalCtxMode();
    const badge = $('global-ctx-badge');
    const slider = $('global-ctx-slider');
    const numInput = $('global-ctx-input');
    const resetBtn = $('btn-global-ctx-reset');
    const modeRow = $('global-ctx-mode-row');
    const hint = $('global-ctx-mode-hint');

    if (badge) {
      if (!cap) {
        badge.textContent = t('globalCtx.unlimited');
        badge.className = 'badge badge-neutral mono';
      } else {
        const capText = fmtTokenShort(cap);
        badge.textContent = t(mode === 'soft_default' ? 'globalCtx.badgeSoft' : 'globalCtx.badgeHard').replace('{cap}', capText);
        badge.className = 'badge badge-ok mono';
      }
    }
    if (slider) {
      slider.value = String(nearestGlobalCtxNotchIndex(cap));
    }
    if (numInput && document.activeElement !== numInput) {
      numInput.value = cap ? String(cap) : '';
      numInput.removeAttribute('aria-invalid');
    }
    if (resetBtn) {
      resetBtn.disabled = !cap;
    }
    document.querySelectorAll('#global-ctx-notches .ctx-notch').forEach((btn) => {
      const val = Number(btn.dataset.ctxVal) || 0;
      const active = cap ? val === cap : val === 0;
      btn.classList.toggle('is-active', active);
      btn.setAttribute('aria-pressed', String(active));
    });
    document.querySelectorAll('.ctx-mode-btn').forEach((btn) => {
      const isActive = btn.dataset.ctxMode === mode;
      btn.classList.toggle('is-remote', isActive);
      btn.setAttribute('aria-pressed', String(isActive));
      btn.disabled = !cap;
    });
    if (modeRow) {
      modeRow.classList.toggle('is-muted', !cap);
    }
    if (hint) {
      if (!cap) {
        hint.textContent = t('globalCtx.hintUnlimited');
      } else {
        const capText = fmtTokenShort(cap);
        hint.textContent = t(mode === 'soft_default' ? 'globalCtx.hintSoft' : 'globalCtx.hintHard').replace('{cap}', capText);
      }
    }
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
    renderGlobalContextCap();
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
    $('btn-delete-all-models')?.classList.toggle('hidden', !allModels.length);

    const colSpan = 6;
    const emptyOpt = `<option value="">${esc(t('select.model'))}</option>`;
    const enabledOpts = allModels
      .filter((m) => m.enabled)
      .map((m) => {
        const val = esc(m.id);
        const name = esc(m.displayName);
        return {
          id: m.id,
          opt: `<option value="${val}">${name}</option>`,
          sel: `<option value="${val}" selected>${name}</option>`,
        };
      });
    const buildBackupOptions = (selectedId, excludeId) => {
      const parts = [emptyOpt];
      for (const o of enabledOpts) {
        if (o.id === excludeId) continue;
        parts.push(o.id === selectedId ? o.sel : o.opt);
      }
      return parts.join('');
    };

    if (!allModels.length) {
      tbody.innerHTML = `<tr><td colspan="${colSpan}" class="empty-row">${esc(t('ext.empty'))}</td></tr>`;
      $('nm-fallback').innerHTML = emptyOpt;
      return;
    }
    if (!models.length) {
      tbody.innerHTML = `<tr><td colspan="${colSpan}" class="empty-row">${esc(t('ext.noMatch'))}</td></tr>`;
      $('nm-fallback').innerHTML = buildBackupOptions('', null);
      return;
    }

    tbody.innerHTML = models.map((m) => {
      const fb = (m.fallbackModels || [])[0] || '';
      const validFb = fb && fb !== m.id ? fb : '';
      const roles = m.nativeRoles || [];
      const thinkingLevels = Array.isArray(m.thinkingLevels) ? m.thinkingLevels : [];
      const upLower = String(m.upstreamModel || '').toLowerCase();
      const isEffortSuffixed = /-(minimal|low|medium|high|xhigh|max)$/.test(upLower);
      const isAgentNative = upLower === 'gemini-pro-coordinator'
        || upLower === 'gemini-pro-orchestrator'
        || upLower.startsWith('gemini-pro-orchestrator-')
        || upLower === 'gemini-flash-worker-agy';
      const fmtThinkingLvl = (lvl) => {
        switch (String(lvl || '').toLowerCase()) {
          case 'minimal': return 'Min';
          case 'low': return 'Low';
          case 'medium': return 'Med';
          case 'high': return 'High';
          case 'xhigh': return 'XHigh';
          case 'max': return 'Max';
          default: return String(lvl || '');
        }
      };
      const thinkingChip = config.groupThinkingLevels && !isEffortSuffixed && !isAgentNative && thinkingLevels.length >= 2
        ? `<span class="rule-chip thinking-levels-chip" title="${esc(t('ext.thinkingLevelsTip'))}">${esc(thinkingLevels.map(fmtThinkingLvl).join(' · '))}</span>`
        : '';
      const roleChips = [
        roles.includes('orchestrator') ? '<span class="rule-chip">Orchestrator</span>' : '',
        roles.includes('executor') ? '<span class="rule-chip">Worker</span>' : '',
        thinkingChip,
      ].filter(Boolean).join('');
      const cw = Number(m.contextWindow) || 200000;
      const out = Number(m.maxOutputTokens) || 65536;
      const globalCap = activeGlobalCtxCap();
      const globalMode = activeGlobalCtxMode();
      const { defaultCw, maxPresetCw } = resolveEffectiveContextWindows(cw, globalCap, globalMode);
      const isGloballyCapped = globalCap && defaultCw < cw;
      const usable = computeUsableContext(defaultCw, out);
      const presets = contextPresetLabels(defaultCw, maxPresetCw);
      const usableLabel = t('ext.usable').replace('{n}', fmtTokenShort(usable));
      const capChip = isGloballyCapped
        ? `<span class="rule-chip rule-chip-warn token-cap-chip">${esc(t(globalMode === 'soft_default' ? 'globalCtx.defaultChip' : 'globalCtx.cappedChip').replace('{n}', fmtTokenShort(defaultCw)))}</span>`
        : '';
      const presetChip = presets.length
        ? `<span class="rule-chip token-preset-chip" title="${esc(t('ext.presetsTip'))}">${esc(presets.join(' · '))}</span>`
        : '';
      const customChip = m.customTokenLimits
        ? `<span class="rule-chip">${esc(t('ext.custom'))}</span>`
        : '';
      const resetBtn = m.customTokenLimits
        ? `<button type="button" class="chip-reset m-tok-reset" title="${esc(t('ext.tokenResetTip'))}" aria-label="${esc(t('ext.tokenResetTip'))}">↺</button>`
        : '';
      return `
        <tr data-model-id="${esc(m.id)}">
          <td><input type="checkbox" class="m-enabled" ${m.enabled ? 'checked' : ''} aria-label="${esc(t('aria.enableItem').replace('{name}', m.displayName))}" /></td>
          <td>
            <div>
              <strong>${esc(m.displayName)}</strong>
              ${isBgModel(m.upstreamModel) ? `<span class="badge badge-neutral inline-tag">${esc(t('chip.bg'))}</span>` : ''}
              ${!m.enabled && m.disabledReason === 'sync' ? `<span class="badge badge-warn inline-tag" title="${esc(t('ext.autoDisabledTip'))}">${esc(t('ext.autoDisabled'))}</span>` : ''}
            </div>
            <div class="model-sub mono"><span>${esc(m.remoteId)} / ${esc(m.upstreamModel)}</span>${roleChips}</div>
          </td>
          <td>
            <div class="token-limits-cell">
              <div class="token-inputs">
                <input type="number" class="m-ctx mono" min="${MIN_CONTEXT_WINDOW}" max="${MAX_CONTEXT_WINDOW}" step="1" list="context-window-presets" value="${cw}" title="${esc(t('ext.ctxTip'))}" aria-label="${esc(t('aria.ctxFor').replace('{name}', m.displayName))}" />
                <span class="token-sep">/</span>
                <input type="number" class="m-out mono" min="${MIN_MAX_OUTPUT_TOKENS}" max="${MAX_MAX_OUTPUT_TOKENS}" step="1" list="max-output-presets" value="${out}" title="${esc(t('ext.outTip'))}" aria-label="${esc(t('aria.outFor').replace('{name}', m.displayName))}" />
                ${resetBtn}
              </div>
              <div class="token-err hidden" role="alert"></div>
              <div class="token-meta mono">
                <span>${esc(fmtTokenShort(cw))} → ${esc(usableLabel)}</span>
                ${capChip}${presetChip}${customChip}
              </div>
            </div>
          </td>
          <td>
            <label class="check-inline">
              <input type="checkbox" class="m-picker" ${m.showInPicker ? 'checked' : ''} />
              <span>${esc(t('ext.show'))}</span>
            </label>
          </td>
          <td>
            <select class="m-fb" aria-label="${esc(t('aria.backupFor').replace('{name}', m.displayName))}">${buildBackupOptions(validFb, m.id)}</select>
          </td>
          <td>
            <button type="button" class="btn-icon m-del" title="${esc(t('action.remove'))}" aria-label="${esc(t('aria.removeItem').replace('{name}', m.displayName))}">&times;</button>
          </td>
        </tr>`;
    }).join('');

    tbody.querySelectorAll('tr[data-model-id]').forEach((row) => {
      const id = row.dataset.modelId;
      row.querySelector('.m-enabled').addEventListener('change', async (e) => {
        const checked = e.target.checked;
        try {
          await updateConfig((next) => {
            const model = next.models.find((m) => m.id === id);
            if (!model) return false;
            model.enabled = checked;
            if (checked) delete model.disabledReason;
            else model.disabledReason = 'user';
            return true;
          }, t('toast.saved'), () => renderExternalModels());
        } catch (err) { showToast(err.message, true); }
      });

      const ctxInput = row.querySelector('.m-ctx');
      const outInput = row.querySelector('.m-out');
      const errEl = row.querySelector('.token-err');
      const clearTokErr = () => {
        ctxInput.removeAttribute('aria-invalid');
        outInput.removeAttribute('aria-invalid');
        if (errEl) { errEl.textContent = ''; errEl.classList.add('hidden'); }
      };
      ctxInput.addEventListener('input', clearTokErr);
      outInput.addEventListener('input', clearTokErr);
      const commitTokenLimits = async () => {
        const current = config?.models?.find((m) => m.id === id);
        if (!current) return;
        const cwVal = Math.round(Number(ctxInput.value));
        const outVal = Math.round(Number(outInput.value));
        const cwInvalid = !Number.isFinite(cwVal) || cwVal < MIN_CONTEXT_WINDOW || cwVal > MAX_CONTEXT_WINDOW;
        const outInvalid = !Number.isFinite(outVal) || outVal < MIN_MAX_OUTPUT_TOKENS || outVal > MAX_MAX_OUTPUT_TOKENS;
        if (cwInvalid || outInvalid) {
          ctxInput.setAttribute('aria-invalid', String(cwInvalid));
          outInput.setAttribute('aria-invalid', String(outInvalid));
          if (errEl) {
            errEl.textContent = t('toast.tokensInvalid');
            errEl.classList.remove('hidden');
          }
          showToast(t('toast.tokensInvalid'), true);
          return;
        }
        clearTokErr();
        if (cwVal === current.contextWindow && outVal === current.maxOutputTokens) return;
        try {
          await updateConfig((next) => {
            const model = next.models.find((m) => m.id === id);
            if (!model) return false;
            model.contextWindow = cwVal;
            model.maxOutputTokens = outVal;
            model.customTokenLimits = true;
            return true;
          }, t('toast.tokensSaved'), () => renderExternalModels());
        } catch (err) { showToast(err.message, true); }
      };
      ctxInput.addEventListener('change', commitTokenLimits);
      outInput.addEventListener('change', commitTokenLimits);
      row.querySelector('.m-tok-reset')?.addEventListener('click', async () => {
        try {
          await updateConfig((next) => {
            const model = next.models.find((m) => m.id === id);
            if (!model) return false;
            model.customTokenLimits = false;
            return true;
          }, t('toast.tokensReset'), () => renderExternalModels());
        } catch (err) { showToast(err.message, true); }
      });

      row.querySelector('.m-picker').addEventListener('change', async (e) => {
        const checked = e.target.checked;
        try {
          await updateConfig((next) => {
            const model = next.models.find((m) => m.id === id);
            if (!model) return false;
            model.showInPicker = checked;
            return true;
          }, t('toast.saved'), () => renderExternalModels());
        } catch (err) { showToast(err.message, true); }
      });

      row.querySelector('.m-fb').addEventListener('change', async (e) => {
        const val = e.target.value;
        if (val === id) return;
        try {
          await updateConfig((next) => {
            const model = next.models.find((m) => m.id === id);
            if (!model) return false;
            model.fallbackModels = val ? [val] : [];
            return true;
          }, t('toast.saved'), () => renderExternalModels());
        } catch (err) { showToast(err.message, true); }
      });

      row.querySelector('.m-del').addEventListener('click', async () => {
        const idx = (config?.models || []).findIndex((m) => m.id === id);
        if (idx < 0) return;
        const removedModel = structuredClone(config.models[idx]);
        const fallbackRefs = (config.models || [])
          .filter((m) => m.id !== id && Array.isArray(m.fallbackModels) && m.fallbackModels.includes(id))
          .map((m) => ({ modelId: m.id, fallbacks: structuredClone(m.fallbackModels) }));
        const ruleRefs = (config.rules || [])
          .filter((r) => r.targetModelId === id)
          .map((r) => ({ ruleId: r.id, target: r.target, targetModelId: r.targetModelId }));
        try {
          await updateConfig((next) => {
            const i = next.models.findIndex((m) => m.id === id);
            if (i < 0) return false;
            next.models.splice(i, 1);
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
            return true;
          }, '');
          showToast(t('toast.modelDeleted').replace('{name}', removedModel.displayName), {
            actionLabel: t('common.undo'),
            duration: 7000,
            onAction: async () => {
              try {
                await updateConfig((next) => {
                  if (next.models.some((m) => m.id === removedModel.id)) return false;
                  next.models.splice(Math.min(idx, next.models.length), 0, removedModel);
                  for (const ref of fallbackRefs) {
                    const m = next.models.find((x) => x.id === ref.modelId);
                    if (m) m.fallbackModels = ref.fallbacks;
                  }
                  for (const ref of ruleRefs) {
                    const r = next.rules.find((x) => x.id === ref.ruleId);
                    if (r) {
                      r.target = ref.target;
                      r.targetModelId = ref.targetModelId;
                    }
                  }
                  return true;
                }, t('toast.restored'));
              } catch (err) { showToast(err.message, true); }
            },
          });
        } catch (err) { showToast(err.message, true); }
      });
    });

    $('nm-fallback').innerHTML = buildBackupOptions('', null);
  }

  async function refreshTraffic() {
    try {
      const data = await api('/api/traffic');
      const s = data.stats || {};
      lastTotalRequests = Number(s.totalRequests) || 0;
      $('kpi-total').textContent = lastTotalRequests;
      $('kpi-remote').textContent = s.remoteRequests ?? 0;
      $('kpi-account').textContent = s.accountRequests ?? 0;
      $('kpi-failed').textContent = s.failedRequests ?? 0;
      renderSetupGuide();
      if (s.detectedRoute) {
        const rb = $('route-badge');
        rb.textContent = s.detectedRoute;
        rb.classList.remove('hidden');
      }

      if (activeTab !== 'activity') return;

      const events = data.events || [];
      const first = events[0];
      const sig = `${lang}:${lastTotalRequests}:${events.length}:${first?.id ?? 0}:${first?.status ?? 0}:${first?.latencyMs ?? 0}`;
      if (sig === lastTrafficSig) return;
      lastTrafficSig = sig;

      const tbody = $('traffic-tbody');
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
        parts.push(st.cdpTargets > 0 ? t('hook.windows').replace('{n}', String(st.cdpTargets)) : t('hook.tray'));
      }
      badge.title = parts.join(' · ');
    }

    syncLaunchButtons();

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
      const targetInfo = st.cdpTargets > 0 ? t('hook.windows').replace('{n}', String(st.cdpTargets)) : t('hook.tray');
      const cdpPart = st.cdpActive
        ? ` · :${st.cdpPort || '?'} (${targetInfo})`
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
    updateWslBanner();

    const wslSig = JSON.stringify([agyRunning, st.wsl || null]);
    if (wslSig !== lastLiveWslSig) {
      lastLiveWslSig = wslSig;
      renderEnvironments();
    }
    if (st.detectedLogRoute && $('route-badge').classList.contains('hidden')) {
      $('route-badge').textContent = st.detectedLogRoute;
      $('route-badge').classList.remove('hidden');
    }

    const visualSig = `${agyRunning ? 1 : 0}:${cdpActive ? 1 : 0}`;
    if (visualSig !== lastLiveVisualSig) {
      lastLiveVisualSig = visualSig;
      renderWallpaper();
      renderChatEffects();
    }
  }

  async function refreshAntigravity() {
    try {
      const st = await api('/api/antigravity');
      renderAntigravityLive(st);
    } catch { /* ignore */ }
  }

  function saveCustomSshHosts() {
    try {
      localStorage.setItem('agy_bridge_ssh_custom_hosts', JSON.stringify(sshCustomHosts.map((h) => h.host)));
    } catch { /* ignore */ }
  }

  function saveSshSyncHashes() {
    try {
      localStorage.setItem('agy_bridge_ssh_sync_hashes', JSON.stringify(sshSyncHashes));
    } catch { /* ignore */ }
  }

  function computeRemoteConfigHash(cfg) {
    if (!cfg) return '';
    const payload = JSON.stringify({
      masterMode: cfg.masterMode,
      port: cfg.server?.port,
      timeout: cfg.server?.upstreamTimeoutSec,
      autoMapNative: cfg.autoMapNative,
      hideBackgroundInPicker: cfg.hideBackgroundInPicker,
      hideMappedDuplicatesInPicker: cfg.hideMappedDuplicatesInPicker,
      mirrorRemoteCatalog: cfg.mirrorRemoteCatalog,
      groupThinkingLevels: cfg.groupThinkingLevels,
      globalMaxContextWindow: cfg.globalMaxContextWindow ?? null,
      globalContextCapMode: cfg.globalContextCapMode || 'hard_cap',
      remotes: cfg.remotes || [],
      models: cfg.models || [],
      rules: cfg.rules || [],
    });
    let hash = 0x811c9dc5;
    for (let i = 0; i < payload.length; i += 1) {
      hash ^= payload.charCodeAt(i);
      hash = Math.imul(hash, 0x01000193);
    }
    return (hash >>> 0).toString(16);
  }

  async function copyCommandText(cmd) {
    const ok = await writeClipboard(cmd);
    if (ok) showToast(t('toast.copied').replace('{cmd}', cmd));
    else showToast(cmd);
  }

  function classifySshError(rawErr, host) {
    const raw = String(rawErr || '').trim();
    const low = raw.toLowerCase();
    const qHost = shellQuote(host);
    if (!raw) return { text: t('ssh.unreachable'), copyCmd: null };
    if (low.includes('permission denied') || low.includes('publickey') || low.includes('authentication failed')) {
      return { text: t('ssh.errAuth'), copyCmd: `ssh-copy-id ${qHost}` };
    }
    if (low.includes('host key') || low.includes('not trusted')) {
      return { text: t('ssh.errHostKey'), copyCmd: `ssh ${qHost}` };
    }
    if (low.includes('could not resolve') || low.includes('name or service not known') || low.includes('no such host')) {
      return { text: t('ssh.errDns'), copyCmd: null };
    }
    if (low.includes('connection refused')) {
      return { text: t('ssh.errRefused'), copyCmd: null };
    }
    if (low.includes('timed out') || low.includes('timeout')) {
      return { text: t('ssh.errTimeout'), copyCmd: null };
    }
    const short = raw.length > 90 ? `${raw.slice(0, 87)}…` : raw;
    return { text: t('ssh.unreachableWithErr').replace('{err}', short), copyCmd: null };
  }

  function getMergedSshHosts() {
    const merged = [];
    const seen = new Set();
    for (const h of [...(sshHostsState.hosts || []), ...sshCustomHosts]) {
      if (!h?.host || seen.has(h.host)) continue;
      seen.add(h.host);
      merged.push(h);
    }
    return merged;
  }

  function formatBusyLabel(info) {
    if (!info) return '';
    const map = {
      probe: t('ssh.checking'),
      install: t('ssh.settingUp'),
      sync: t('ssh.syncing'),
      uninstall: t('ssh.uninstalling'),
    };
    const base = map[info.action] || t('ssh.checking');
    const sec = Math.floor((Date.now() - info.startedAt) / 1000);
    return sec >= 2 ? `${base} ${sec}s` : base;
  }

  function syncBusyTimer() {
    const activeHosts = Object.keys(sshBusy);
    if (!activeHosts.length) {
      if (sshBusyTimer) {
        clearInterval(sshBusyTimer);
        sshBusyTimer = null;
      }
      return;
    }
    if (!sshBusyTimer) {
      sshBusyTimer = setInterval(() => {
        const keys = Object.keys(sshBusy);
        if (!keys.length) {
          clearInterval(sshBusyTimer);
          sshBusyTimer = null;
          return;
        }
        keys.forEach((h) => {
          const el = document.querySelector(`[data-ssh-busy-label="${CSS.escape(h)}"]`);
          if (el) el.textContent = formatBusyLabel(sshBusy[h]);
        });
      }, 1000);
    }
  }

  function updateWslBanner() {
    const banner = $('wsl-mirrored-banner');
    if (!banner) return;
    const wsl = latestAntigravity?.wsl;
    const textEl = $('wsl-mirrored-banner-text');
    const enableBtn = $('btn-enable-wsl-mirrored-banner');
    const relaunchBtn = $('btn-wsl-relaunch-banner');
    const copyBtn = $('btn-wsl-copy-shutdown-banner');

    if (activeTab === 'settings' || wslBannerDismissed) {
      banner.classList.add('hidden');
      return;
    }

    if (wslNeedsManualShutdown) {
      banner.classList.remove('hidden');
      if (textEl) textEl.textContent = t('banner.wslManualShutdown');
      enableBtn?.classList.add('hidden');
      relaunchBtn?.classList.add('hidden');
      copyBtn?.classList.remove('hidden');
      return;
    }

    if (wslJustEnabledNeedsRelaunch && agyRunning) {
      banner.classList.remove('hidden');
      if (textEl) textEl.textContent = t('banner.wslRelaunch');
      enableBtn?.classList.add('hidden');
      relaunchBtn?.classList.remove('hidden');
      copyBtn?.classList.add('hidden');
      return;
    }

    const needsSetup = Boolean(wsl?.available && wsl.activeDistro && !wsl.mirroredEnabled);
    banner.classList.toggle('hidden', !needsSetup);
    if (needsSetup) {
      if (textEl) textEl.textContent = t('banner.wslMirrored').replace('{distro}', wsl.activeDistro);
      enableBtn?.classList.remove('hidden');
      if (enableBtn) {
        enableBtn.disabled = wslEnabling;
        enableBtn.textContent = wslEnabling ? t('action.enablingWslMirrored') : t('action.enableWslMirrored');
      }
      relaunchBtn?.classList.add('hidden');
      copyBtn?.classList.add('hidden');
    }
  }

  function setSshAddOpen(open) {
    sshAddOpen = Boolean(open);
    const form = $('ssh-add-form');
    if (form) form.classList.toggle('hidden', !sshAddOpen);
    if (sshAddOpen) {
      const disc = $('env-disclosure');
      if (disc) disc.open = true;
      setTimeout(() => $('ssh-host-input')?.focus(), 20);
    }
    renderEnvironments();
  }

  function renderEnvironments() {
    const listEl = $('env-list');
    const badgeEl = $('env-summary-badge');
    const discEl = $('env-disclosure');
    if (!listEl) return;

    const wsl = latestAntigravity?.wsl;
    const wslAvail = Boolean(wsl?.available);
    const merged = getMergedSshHosts();
    const sshUnavailable = sshHostsState.sshAvailable === false;
    const currentHash = computeRemoteConfigHash(config);
    const localVer = latestUpdateStatus?.currentVersion || '';

    // Auto-open disclosure once only when actively configured, warned, or SSH hosts exist
    const wslActiveOrWarned = Boolean(
      wslAvail && (wsl.mirroredEnabled || wsl.activeDistro || wslNeedsManualShutdown),
    );
    if (!envDisclosureInitialized && discEl && (wslActiveOrWarned || merged.length > 0)) {
      discEl.open = true;
      envDisclosureInitialized = true;
    }

    // Loopback warning only when SSH hosts exist or user is adding one
    const warns = sshHostsState.loopbackWarnings || [];
    const warnEl = $('ssh-loopback-warn');
    const warnTextEl = $('ssh-loopback-warn-text');
    const showWarn = warns.length > 0 && (merged.length > 0 || sshAddOpen);
    if (warnEl) {
      warnEl.classList.toggle('hidden', !showWarn);
      if (showWarn && warnTextEl) {
        const names = warns
          .map((w) => /Provider '([^']+)'/.exec(w)?.[1])
          .filter(Boolean);
        warnTextEl.textContent = names.length
          ? t('env.loopbackWarn').replace('{names}', names.join(', '))
          : warns.join(' ');
      }
    }

    const inputEl = $('ssh-host-input');
    const probeBtnEl = $('btn-ssh-probe-input');
    const addBtnEl = $('btn-ssh-toggle-add');
    if (inputEl) inputEl.disabled = sshUnavailable;
    if (addBtnEl) addBtnEl.disabled = sshUnavailable;
    if (probeBtnEl) {
      const typed = inputEl?.value.trim() || '';
      probeBtnEl.disabled = sshUnavailable || Boolean(typed && sshBusy[typed]);
    }

    const driftedHosts = merged
      .map((h) => h.host)
      .filter((h) => {
        const p = sshProbes[h];
        return Boolean(p?.bridgeInstalled && sshSyncHashes[h] && currentHash && sshSyncHashes[h] !== currentHash && !sshBusy[h]);
      });
    const syncAllBtn = $('btn-ssh-sync-all');
    if (syncAllBtn) {
      syncAllBtn.classList.toggle('hidden', driftedHosts.length < 2);
      if (driftedHosts.length >= 2) {
        syncAllBtn.textContent = t('env.syncAll').replace('{n}', String(driftedHosts.length));
      }
    }

    // Build rows
    const rows = [];
    let sshActiveCount = 0;
    let sshAttentionCount = 0;

    if (wslAvail) {
      const distro = wsl.activeDistro || '';
      let dotCls = 'env-dot-idle';
      let stateText = t('env.wslOptional');
      let actionHtml = '';

      if (wslNeedsManualShutdown) {
        dotCls = 'env-dot-warn';
        stateText = t('env.wslManualShutdown');
        actionHtml = `<button type="button" class="btn btn-secondary btn-sm" data-env-act="copy-wsl-shutdown">${esc(t('action.copyShutdown'))}</button>`;
      } else if (wslJustEnabledNeedsRelaunch && agyRunning) {
        dotCls = 'env-dot-ok';
        stateText = t('env.wslRelaunch');
        actionHtml = `<button type="button" class="btn btn-primary btn-sm" data-env-act="relaunch-agy">${esc(t('action.relaunch'))}</button>`;
      } else if (wsl.mirroredEnabled) {
        dotCls = 'env-dot-ok';
        stateText = distro ? t('env.wslReadyDistro').replace('{distro}', distro) : t('env.wslReady');
      } else if (distro) {
        dotCls = 'env-dot-warn';
        stateText = t('env.wslNeedsDistro').replace('{distro}', distro);
        actionHtml = `<button type="button" class="btn btn-primary btn-sm" data-env-act="enable-wsl" ${wslEnabling ? 'disabled' : ''}>${esc(wslEnabling ? t('action.enablingWslMirrored') : t('action.enableWslMirrored'))}</button>`;
      } else {
        dotCls = 'env-dot-idle';
        stateText = t('env.wslOptional');
        actionHtml = `<button type="button" class="btn btn-secondary btn-sm" data-env-act="enable-wsl" ${wslEnabling ? 'disabled' : ''}>${esc(wslEnabling ? t('action.enablingWslMirrored') : t('action.enableWslOpt'))}</button>`;
      }

      rows.push(`<div class="env-row${wslEnabling ? ' is-busy' : ''}" data-env-kind="wsl">
        <div class="env-main">
          <span class="live-dot env-dot ${dotCls}" aria-hidden="true"></span>
          <div class="env-copy">
            <div class="env-head">
              <strong class="env-name">${esc(t('env.wslName'))}</strong>
              ${distro ? `<span class="rule-chip mono">${esc(distro)}</span>` : ''}
            </div>
            <div class="env-state">${esc(stateText)}</div>
          </div>
        </div>
        ${actionHtml ? `<div class="env-actions">${actionHtml}</div>` : ''}
      </div>`);
    }

    if (sshUnavailable) {
      rows.push(`<div class="env-empty env-state is-err">${esc(t('ssh.noClient'))}</div>`);
    } else if (!merged.length) {
      rows.push(`<div class="env-empty">${esc(t('ssh.empty'))}</div>`);
    } else {
      for (const entry of merged) {
        const host = entry.host;
        const probe = sshProbes[host];
        const busy = sshBusy[host];
        const isCustom = entry.source === 'custom';
        const srcLabel = entry.source === 'both'
          ? `${t('ssh.srcRecent')} · ${t('ssh.srcConfig')}`
          : entry.source === 'recent'
            ? t('ssh.srcRecent')
            : isCustom
              ? t('ssh.srcCustom')
              : t('ssh.srcConfig');
        const metaAddr = entry.hostname
          ? `${entry.user ? `${entry.user}@` : ''}${entry.hostname}${entry.port ? `:${entry.port}` : ''}`
          : '';

        const installed = Boolean(probe?.bridgeInstalled);
        const ver = probe?.bridgeVersion ? `v${probe.bridgeVersion}` : '';
        const outdated = Boolean(installed && localVer && probe.bridgeVersion && isNewerSemver(probe.bridgeVersion, localVer));
        const drifted = Boolean(installed && sshSyncHashes[host] && currentHash && sshSyncHashes[host] !== currentHash);
        const needsLsRestart = Boolean(probe?.lsRunning && !probe.lsHooked);

        let dotCls = 'env-dot-idle';
        let stateText = t('ssh.notChecked');
        let stateTitle = '';
        let stateErr = false;
        let extraChip = '';
        let primaryHtml = '';
        let extraBtnHtml = '';

        if (busy) {
          dotCls = 'env-dot-warn';
          stateText = formatBusyLabel(busy);
          primaryHtml = `<button type="button" class="btn btn-secondary btn-sm" disabled data-ssh-busy-label="${esc(host)}">${esc(stateText)}</button>`;
        } else if (!probe) {
          dotCls = 'env-dot-idle';
          stateText = t('ssh.notChecked');
          primaryHtml = `<button type="button" class="btn btn-secondary btn-sm" data-ssh-act="probe" data-ssh-host="${esc(host)}">${esc(t('ssh.check'))}</button>`;
        } else if (!probe.reachable) {
          dotCls = 'env-dot-err';
          stateErr = true;
          sshAttentionCount += 1;
          const classified = classifySshError(probe.error, host);
          stateText = classified.text;
          stateTitle = probe.error || '';
          if (classified.copyCmd) {
            extraBtnHtml = `<button type="button" class="btn btn-ghost btn-sm" data-copy-cmd="${esc(classified.copyCmd)}">${esc(t('ssh.copyFix'))}</button>`;
          }
          primaryHtml = `<button type="button" class="btn btn-secondary btn-sm" data-ssh-act="probe" data-ssh-host="${esc(host)}">${esc(t('ssh.retry'))}</button>`;
        } else if (!probe.supported) {
          dotCls = 'env-dot-err';
          stateErr = true;
          stateText = t('ssh.unsupported').replace('{os}', probe.os || '?').replace('{arch}', probe.arch || '?');
        } else if (!installed) {
          dotCls = 'env-dot-idle';
          stateText = t('ssh.notInstalled').replace('{arch}', probe.arch || 'x86_64');
          const act = needsLsRestart ? 'install-restart' : 'install';
          primaryHtml = `<button type="button" class="btn btn-primary btn-sm" data-ssh-act="${act}" data-ssh-host="${esc(host)}">${esc(t('ssh.setup'))}</button>`;
        } else if (!probe.bridgeRunning) {
          dotCls = 'env-dot-warn';
          sshAttentionCount += 1;
          stateText = t('ssh.stopped').replace('{ver}', ver).trim();
          const act = probe.envHooked ? 'sync' : 'install';
          primaryHtml = `<button type="button" class="btn btn-primary btn-sm" data-ssh-act="${act}" data-ssh-host="${esc(host)}">${esc(t('ssh.start'))}</button>`;
        } else if (!probe.envHooked) {
          dotCls = 'env-dot-warn';
          sshAttentionCount += 1;
          stateText = t('ssh.needsRepair').replace('{ver}', ver).trim();
          primaryHtml = `<button type="button" class="btn btn-primary btn-sm" data-ssh-act="install" data-ssh-host="${esc(host)}">${esc(t('ssh.repair'))}</button>`;
        } else if (needsLsRestart) {
          dotCls = 'env-dot-warn';
          sshAttentionCount += 1;
          stateText = t('ssh.needsRestart').replace('{ver}', ver).trim();
          primaryHtml = `<button type="button" class="btn btn-primary btn-sm" data-ssh-act="sync-restart" data-ssh-host="${esc(host)}">${esc(t('ssh.syncRestart'))}</button>`;
        } else {
          dotCls = drifted ? 'env-dot-warn' : 'env-dot-ok';
          sshActiveCount += 1;
          if (drifted) {
            sshAttentionCount += 1;
            extraChip = `<span class="rule-chip rule-chip-warn">${esc(t('ssh.outOfSync'))}</span>`;
          }
          const activeKey = probe.lsHooked ? 'ssh.activeConnected' : 'ssh.activeReady';
          stateText = t(activeKey).replace('{ver}', ver).trim();
          if (outdated) {
            primaryHtml = `<button type="button" class="btn btn-primary btn-sm" data-ssh-act="install" data-ssh-host="${esc(host)}">${esc(t('ssh.updateTo').replace('{ver}', localVer))}</button>`;
          } else {
            const btnCls = drifted ? 'btn-primary' : 'btn-secondary';
            primaryHtml = `<button type="button" class="btn ${btnCls} btn-sm" data-ssh-act="sync" data-ssh-host="${esc(host)}">${esc(t('ssh.sync'))}</button>`;
          }
        }

        // Build compact overflow menu
        const menuItems = [];
        menuItems.push(`<button type="button" class="env-menu-item" data-ssh-act="probe" data-ssh-host="${esc(host)}">${esc(t('ssh.checkAgain'))}</button>`);
        if (!probe) {
          menuItems.push(`<button type="button" class="env-menu-item" data-ssh-act="install" data-ssh-host="${esc(host)}">${esc(t('ssh.setupNow'))}</button>`);
        }
        if (installed && needsLsRestart) {
          menuItems.push(`<button type="button" class="env-menu-item" data-ssh-act="sync" data-ssh-host="${esc(host)}">${esc(t('ssh.syncOnly'))}</button>`);
        }
        if (installed) {
          menuItems.push(`<button type="button" class="env-menu-item" data-ssh-act="install" data-ssh-host="${esc(host)}">${esc(t('ssh.reinstall'))}</button>`);
          menuItems.push('<div class="env-menu-sep"></div>');
          menuItems.push(`<button type="button" class="env-menu-item is-danger" data-ssh-act="uninstall" data-ssh-host="${esc(host)}">${esc(t('ssh.uninstall'))}</button>`);
        } else if (isCustom) {
          menuItems.push('<div class="env-menu-sep"></div>');
          menuItems.push(`<button type="button" class="env-menu-item is-danger" data-ssh-act="dismiss" data-ssh-host="${esc(host)}">${esc(t('ssh.removeList'))}</button>`);
        }

        const menuHtml = busy
          ? ''
          : `<details class="env-menu">
              <summary class="btn btn-icon" aria-label="${esc(t('aria.moreActions').replace('{name}', host))}">&ctdot;</summary>
              <div class="env-menu-pop">${menuItems.join('')}</div>
            </details>`;

        rows.push(`<div class="env-row${busy ? ' is-busy' : ''}" data-env-kind="ssh" data-ssh-host="${esc(host)}">
          <div class="env-main">
            <span class="live-dot env-dot ${dotCls}" aria-hidden="true"></span>
            <div class="env-copy">
              <div class="env-head">
                <strong class="env-name mono">${esc(host)}</strong>
                <span class="rule-chip">${esc(srcLabel)}</span>
                ${extraChip}
                ${metaAddr ? `<span class="env-host-addr mono">${esc(metaAddr)}</span>` : ''}
              </div>
              <div class="env-state${stateErr ? ' is-err' : ''}"${stateTitle ? ` title="${esc(stateTitle)}"` : ''}>${esc(stateText)}</div>
            </div>
          </div>
          <div class="env-actions">
            ${extraBtnHtml}
            ${primaryHtml}
            ${menuHtml}
          </div>
        </div>`);
      }
    }

    const openMenuHost = listEl.querySelector('details.env-menu[open]')?.closest('.env-row')?.dataset?.sshHost || null;
    listEl.innerHTML = rows.join('');
    if (openMenuHost) {
      const m = listEl.querySelector(`.env-row[data-ssh-host="${CSS.escape(openMenuHost)}"] details.env-menu`);
      if (m) m.open = true;
    }

    // Update disclosure summary badge
    if (badgeEl) {
      const wslNeeds = wslAvail && ((wsl.activeDistro && !wsl.mirroredEnabled) || wslNeedsManualShutdown);
      badgeEl.className = 'badge';
      if (wslNeeds) {
        badgeEl.classList.add('badge-warn');
        badgeEl.textContent = t('env.summaryWslNeeds');
      } else if (sshAttentionCount > 0) {
        badgeEl.classList.add('badge-warn');
        badgeEl.textContent = sshAttentionCount === 1
          ? t('env.summarySshNeedsOne')
          : t('env.summarySshNeeds').replace('{n}', String(sshAttentionCount));
      } else if ((wslAvail && wsl.mirroredEnabled) || sshActiveCount > 0) {
        badgeEl.classList.add('badge-ok');
        const parts = [];
        if (wslAvail && wsl.mirroredEnabled) parts.push('WSL2');
        if (sshActiveCount > 0) parts.push(`${sshActiveCount} SSH`);
        badgeEl.textContent = parts.join(' · ');
      } else if (wslAvail || merged.length > 0) {
        badgeEl.classList.add('badge-neutral');
        const parts = [];
        if (wslAvail) parts.push('WSL2');
        if (merged.length > 0) parts.push(`${merged.length} SSH`);
        badgeEl.textContent = parts.join(' · ');
      } else {
        badgeEl.classList.add('badge-neutral');
        badgeEl.textContent = t('env.localOnly');
      }
    }
  }

  async function autoProbeSshHosts(force = false) {
    if (sshAutoProbeRunning || sshHostsState.sshAvailable === false) return;
    const now = Date.now();
    const queue = getMergedSshHosts()
      .map((h) => h.host)
      .filter((h) => !sshBusy[h] && (force || !sshProbes[h] || (now - (sshProbeTs[h] || 0)) > 60_000));
    if (!queue.length) return;
    sshAutoProbeRunning = true;
    try {
      const workers = Array.from({ length: Math.min(2, queue.length) }, async () => {
        while (queue.length) {
          const host = queue.shift();
          if (!host || sshBusy[host]) continue;
          sshBusy[host] = { action: 'probe', startedAt: Date.now() };
          renderEnvironments();
          syncBusyTimer();
          try {
            sshProbes[host] = await api('/api/ssh/probe', { method: 'POST', body: JSON.stringify({ host }) });
            sshProbeTs[host] = Date.now();
          } catch { /* ignore individual background probe error */ }
          finally {
            delete sshBusy[host];
            renderEnvironments();
            syncBusyTimer();
          }
        }
      });
      await Promise.all(workers);
    } finally {
      sshAutoProbeRunning = false;
    }
  }

  async function refreshSshHosts(manual = false) {
    const btn = $('btn-ssh-refresh');
    if (manual && btn) btn.disabled = true;
    try {
      sshHostsState = await api('/api/ssh/hosts');
      renderEnvironments();
      if (activeTab === 'settings') {
        autoProbeSshHosts(manual);
      }
    } catch (err) {
      if (manual) showToast(err.message);
    } finally {
      if (manual && btn) btn.disabled = false;
    }
  }

  async function runSshAction(rawAction, host) {
    const clean = String(host || '').trim();
    if (!clean || sshHostsState.sshAvailable === false) return;
    if (rawAction === 'dismiss') {
      const idx = sshCustomHosts.findIndex((h) => h.host === clean);
      if (idx >= 0) {
        sshCustomHosts.splice(idx, 1);
        saveCustomSshHosts();
      }
      delete sshProbes[clean];
      delete sshProbeTs[clean];
      delete sshSyncHashes[clean];
      saveSshSyncHashes();
      renderEnvironments();
      return;
    }
    if (sshBusy[clean]) return;

    let action = rawAction;
    let restartLs = false;
    if (rawAction === 'install-restart') {
      action = 'install';
      restartLs = true;
    } else if (rawAction === 'sync-restart') {
      action = 'sync';
      restartLs = true;
    }

    if (action === 'uninstall') {
      const ok = await confirmAction({
        title: t('confirm.uninstallSshTitle'),
        body: t('ssh.confirmUninstall').replace('{host}', clean),
        confirmLabel: t('ssh.uninstall'),
        danger: true,
      });
      if (!ok) return;
    }
    if (![...(sshHostsState.hosts || []), ...sshCustomHosts].some((h) => h.host === clean)) {
      sshCustomHosts.unshift({ host: clean, source: 'custom' });
      saveCustomSshHosts();
    }

    sshBusy[clean] = { action, startedAt: Date.now() };
    renderEnvironments();
    syncBusyTimer();
    try {
      if (action === 'probe') {
        sshProbes[clean] = await api('/api/ssh/probe', { method: 'POST', body: JSON.stringify({ host: clean }) });
        sshProbeTs[clean] = Date.now();
      } else if (action === 'install') {
        const sentHash = computeRemoteConfigHash(config);
        const res = await api('/api/ssh/install', { method: 'POST', body: JSON.stringify({ host: clean, restartLs }) });
        sshProbes[clean] = res.probe;
        sshProbeTs[clean] = Date.now();
        sshSyncHashes[clean] = sentHash;
        saveSshSyncHashes();
        if (Array.isArray(res.warnings)) sshHostsState.loopbackWarnings = res.warnings;
        showToast(t('ssh.toastInstalled').replace('{host}', clean));
      } else if (action === 'sync') {
        const sentHash = computeRemoteConfigHash(config);
        const res = await api('/api/ssh/sync', { method: 'POST', body: JSON.stringify({ host: clean, restartLs }) });
        sshProbes[clean] = res.probe;
        sshProbeTs[clean] = Date.now();
        sshSyncHashes[clean] = sentHash;
        saveSshSyncHashes();
        if (Array.isArray(res.warnings)) sshHostsState.loopbackWarnings = res.warnings;
        showToast(t(res.restartedLs ? 'ssh.toastSyncedRestarted' : 'ssh.toastSynced').replace('{host}', clean));
      } else if (action === 'uninstall') {
        const res = await api('/api/ssh/uninstall', { method: 'POST', body: JSON.stringify({ host: clean }) });
        sshProbes[clean] = res.probe;
        sshProbeTs[clean] = Date.now();
        delete sshSyncHashes[clean];
        saveSshSyncHashes();
        showToast(t('ssh.toastUninstalled').replace('{host}', clean));
      }
    } catch (err) {
      showToast(err.message);
      if (action === 'install' || action === 'sync') {
        try {
          sshProbes[clean] = await api('/api/ssh/probe', { method: 'POST', body: JSON.stringify({ host: clean }) });
          sshProbeTs[clean] = Date.now();
        } catch { /* ignore */ }
      }
    } finally {
      delete sshBusy[clean];
      renderEnvironments();
      syncBusyTimer();
    }
  }

  function formatLogLineHtml(entry) {
    const tag = entry.source === 'antigravity' ? 'AGY' : entry.level;
    const lvlCls = entry.level === 'ERROR'
      ? 'log-tag-error'
      : entry.level === 'WARN'
        ? 'log-tag-warn'
        : '';
    return `<div class="log-line"><span class="log-ts">${fmtTime(entry.timestampMs)}</span><span class="log-tag ${lvlCls}">${esc(tag)}</span><span class="log-msg">${esc(entry.message)}</span></div>`;
  }

  async function refreshLogs(reset = false) {
    if (!logsOpen) return;
    const reqSeq = ++logsReqSeq;
    const reqFilter = logSourceFilter;
    try {
      const fullReload = reset || renderedLogFilter !== reqFilter || lastLogId === 0;
      const sinceParam = !fullReload && lastLogId > 0 ? `&sinceId=${lastLogId}` : '';
      const data = await api(`/api/logs?source=${encodeURIComponent(reqFilter)}${sinceParam}`);
      if (reqSeq !== logsReqSeq || !logsOpen || reqFilter !== logSourceFilter) return;
      const incoming = data.entries || [];
      const el = $('logs-output');
      const stickBottom = el.scrollHeight - el.scrollTop - el.clientHeight < 36;

      if (fullReload) {
        renderedLogFilter = reqFilter;
        latestLogEntries = incoming;
        lastLogId = incoming.length ? (incoming[incoming.length - 1].id || 0) : 0;
        if (!latestLogEntries.length) {
          el.innerHTML = `<div class="log-empty">${esc(t('logs.empty'))}</div>`;
          return;
        }
        el.innerHTML = latestLogEntries.map(formatLogLineHtml).join('');
        if (stickBottom) el.scrollTop = el.scrollHeight;
        return;
      }

      if (!incoming.length) return;
      if (!latestLogEntries.length) el.innerHTML = '';
      latestLogEntries.push(...incoming);
      el.insertAdjacentHTML('beforeend', incoming.map(formatLogLineHtml).join(''));
      while (latestLogEntries.length > 1000) {
        latestLogEntries.shift();
        el.firstElementChild?.remove();
      }
      lastLogId = incoming[incoming.length - 1].id || lastLogId;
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

  function isNewerSemver(current, latest) {
    const parse = (raw) => {
      const clean = String(raw || '').trim().replace(/^v/i, '').split('+')[0];
      const [core, pre] = clean.split('-');
      const parts = core.split('.').map((p) => Number.parseInt(p, 10));
      if (!parts.length || parts.some((n) => !Number.isFinite(n))) return null;
      return { major: parts[0] || 0, minor: parts[1] || 0, patch: parts[2] || 0, isPre: Boolean(pre) };
    };
    const c = parse(current);
    const l = parse(latest);
    if (!c || !l) return false;
    if (l.major !== c.major) return l.major > c.major;
    if (l.minor !== c.minor) return l.minor > c.minor;
    if (l.patch !== c.patch) return l.patch > c.patch;
    return c.isPre && !l.isPre;
  }

  function renderUpdateStatus(st) {
    if (!st) return;
    const prevVer = latestUpdateStatus?.currentVersion || '';
    latestUpdateStatus = st;

    const stateText = st.state === 'error'
      ? (st.error || t('update.st.error'))
      : (t(`update.st.${st.state}`) || st.state);
    const updSummary = $('upd-summary');
    if (updSummary) {
      updSummary.textContent = st.updateAvailable && st.latestVersion
        ? `v${st.currentVersion} → v${st.latestVersion} (${stateText})`
        : `v${st.currentVersion} · ${stateText}`;
    }

    const checkBtn = $('btn-check-update');
    const inFlight = st.state === 'downloading' || st.state === 'installing';
    const waitingIdle = st.state === 'waiting_idle';
    if (checkBtn) {
      checkBtn.disabled = inFlight || waitingIdle || st.state === 'checking';
    }

    const chkAutoUpdate = $('chk-auto-update');
    if (chkAutoUpdate) {
      const eligible = st.autoUpdateEligible !== false;
      chkAutoUpdate.disabled = !eligible;
      const item = chkAutoUpdate.closest('.setting-toggle-item');
      if (item) {
        item.title = eligible ? '' : t('update.autoIneligible');
        item.classList.toggle('is-ineligible', !eligible);
      }
    }

    const installBtn = $('btn-install-update');
    const hasAsset = Boolean(st.downloadUrl);
    const btnLabel = st.state === 'downloading'
      ? t('update.downloading')
      : st.state === 'installing'
        ? t('update.installing')
        : waitingIdle
          ? t('update.installNow')
          : t('update.install');
    installBtn.classList.toggle('hidden', !st.updateAvailable);
    installBtn.disabled = inFlight || !hasAsset;
    installBtn.textContent = btnLabel;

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
      let bannerMsg;
      if (waitingIdle) {
        bannerMsg = t('update.banner.waiting_idle').replace('{ver}', st.latestVersion);
      } else if (st.state === 'downloading') {
        bannerMsg = t('update.banner.downloading').replace('{ver}', st.latestVersion);
      } else if (st.state === 'installing') {
        bannerMsg = t('update.banner.installing').replace('{ver}', st.latestVersion);
      } else if (st.state === 'error' && st.error) {
        bannerMsg = t('update.banner.error').replace('{ver}', st.latestVersion).replace('{err}', st.error);
      } else {
        bannerMsg = t('update.banner.available').replace('{ver}', st.latestVersion).replace('{cur}', st.currentVersion);
      }
      $('update-banner-text').textContent = bannerMsg;
      $('update-banner-link').href = safeHttpsUrl(st.releaseUrl, 'https://github.com/h2yq2a2g/agy-bridge/releases');
      const bannerBtn = $('btn-banner-update');
      bannerBtn.disabled = inFlight || !hasAsset;
      bannerBtn.textContent = btnLabel;
    } else {
      banner.classList.add('hidden');
    }

    if (st.currentVersion && st.currentVersion !== prevVer) {
      renderEnvironments();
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
    if (latestUpdateStatus) {
      renderUpdateStatus({ ...latestUpdateStatus, state: 'downloading', error: null });
    }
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
      if (activeTab === 'settings') {
        vidEl.play?.().catch(() => {});
      } else {
        try { vidEl.pause(); } catch { /* ignore */ }
      }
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
    const wpBadge = $('wp-summary-badge');
    if (wpBadge) {
      if (!hasImg) {
        wpBadge.textContent = t('wp.noImage');
        wpBadge.className = 'badge badge-neutral';
      } else if (wp.enabled) {
        wpBadge.textContent = `${t('wp.statusOn')} · ${opacity}%`;
        wpBadge.className = 'badge badge-ok';
      } else {
        wpBadge.textContent = t('wp.statusOff');
        wpBadge.className = 'badge badge-neutral';
      }
    }
    if ($('wp-opacity')) $('wp-opacity').value = opacity;
    if ($('wp-opacity-val')) $('wp-opacity-val').textContent = `${opacity}%`;
    if ($('wp-blur')) $('wp-blur').value = blur;
    if ($('wp-blur-val')) $('wp-blur-val').textContent = `${blur}px`;
    if ($('wp-relaunch-hint')) {
      $('wp-relaunch-hint').textContent = relaunchHintText('wp.relaunchHint');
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
    if ($('chk-mascot-flip')) {
      $('chk-mascot-flip').checked = !!fx.mascotFlipX;
      $('chk-mascot-flip').disabled = !hasMascot;
    }
    if ($('chk-mascot-bounce')) {
      $('chk-mascot-bounce').checked = fx.mascotReactTyping !== false;
      $('chk-mascot-bounce').disabled = !hasMascot;
    }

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

    const fxBadge = $('fx-summary-badge');
    if (fxBadge) {
      const parts = [];
      if (fx.mascotEnabled && hasMascot) parts.push(t('fx.mascotBadge'));
      if (preset !== 'native') parts.push(t(`fx.p.${preset}`));
      if (parts.length) {
        fxBadge.textContent = parts.join(' · ');
        fxBadge.className = 'badge badge-ok';
      } else {
        fxBadge.textContent = t('set.advancedDefault');
        fxBadge.className = 'badge badge-neutral';
      }
    }

    const activeNeedsCdp = (fx.mascotEnabled && hasMascot) || preset !== 'native';
    if ($('fx-relaunch-hint')) {
      $('fx-relaunch-hint').textContent = relaunchHintText('fx.relaunchHint');
      $('fx-relaunch-hint').classList.toggle('hidden', !(activeNeedsCdp && agyRunning && !cdpActive));
    }
  }

  function renderSettings() {
    if (!config) return;
    if ($('chk-auto-update')) $('chk-auto-update').checked = config.autoUpdate !== false;
    if ($('chk-auto-hook')) $('chk-auto-hook').checked = config.autoHookAntigravity !== false;
    const hookAicode = config.hookAicodeEndpoint === true;
    const hookBaicodePred = config.hookBaicodePredictionEndpoint !== false;
    if ($('chk-hook-aicode')) $('chk-hook-aicode').checked = hookAicode;
    if ($('chk-hook-baicode-pred')) $('chk-hook-baicode-pred').checked = hookBaicodePred;
    const advBadge = $('advanced-summary-badge');
    if (advBadge) {
      const customCount = (hookAicode ? 1 : 0) + (!hookBaicodePred ? 1 : 0);
      advBadge.className = customCount > 0 ? 'badge badge-warn' : 'badge badge-neutral';
      advBadge.textContent = customCount > 0
        ? t('set.advancedCustom').replace('{n}', String(customCount))
        : t('set.advancedDefault');
    }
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

  function switchTab(tabName, { syncHash = true, focusTab = false } = {}) {
    const aliases = { native: 'routing', external: 'providers', orchestrator: 'providers', traffic: 'activity', antigravity: 'settings' };
    const resolved = aliases[tabName] || tabName;
    const tab = document.querySelector(`.tab[data-tab="${resolved}"]`);
    if (!tab) return;
    activeTab = resolved;
    document.querySelectorAll('.tab').forEach((el) => {
      const on = el === tab;
      el.classList.toggle('is-active', on);
      el.setAttribute('aria-selected', String(on));
      el.setAttribute('tabindex', on ? '0' : '-1');
    });
    if (focusTab) tab.focus();
    if (syncHash && location.hash !== `#${resolved}`) {
      history.replaceState(null, '', `#${resolved}`);
    }
    syncTabIndicator();
    document.querySelectorAll('.panel').forEach((p) => p.classList.toggle('hidden', p.id !== `tab-${activeTab}`));
    ['wp-preview-video', 'mascot-preview-video'].forEach((id) => {
      const v = $(id);
      if (!v || v.classList.contains('hidden')) return;
      if (activeTab === 'settings') v.play?.().catch(() => {});
      else try { v.pause(); } catch { /* ignore */ }
    });
    updateWslBanner();
    if (activeTab === 'routing') refreshNativeModels(true);
    if (activeTab === 'activity') {
      refreshTraffic();
      if (logsOpen) refreshLogs();
    }
    if (activeTab === 'settings') {
      refreshAntigravity();
      refreshUpdateStatus();
      refreshSshHosts();
    }
  }

  // Event Wiring
  $('toast-action')?.addEventListener('click', () => {
    const handler = toastActionHandler;
    hideToast();
    if (handler) handler();
  });

  document.querySelectorAll('.lang-btn').forEach((btn) => {
    btn.addEventListener('click', () => {
      lang = btn.dataset.lang;
      localStorage.setItem('agy_bridge_lang', lang);
      lastTrafficSig = '';
      renderedLogFilter = null;
      applyStaticI18n();
      renderAll();
      if (latestAntigravity) renderAntigravityLive(latestAntigravity);
      renderEnvironments();
      refreshAntigravity();
      if (activeTab === 'activity') refreshTraffic();
      if (logsOpen) refreshLogs(true);
    });
  });

  const tabList = document.querySelector('[role="tablist"]');
  const tabs = Array.from(document.querySelectorAll('.tab[role="tab"]'));
  tabs.forEach((tab) => {
    tab.addEventListener('click', () => switchTab(tab.dataset.tab));
  });
  tabList?.addEventListener('keydown', (e) => {
    const idx = tabs.indexOf(document.activeElement);
    if (idx < 0) return;
    let nextIdx = -1;
    if (e.key === 'ArrowRight') nextIdx = (idx + 1) % tabs.length;
    else if (e.key === 'ArrowLeft') nextIdx = (idx - 1 + tabs.length) % tabs.length;
    else if (e.key === 'Home') nextIdx = 0;
    else if (e.key === 'End') nextIdx = tabs.length - 1;
    if (nextIdx >= 0) {
      e.preventDefault();
      switchTab(tabs[nextIdx].dataset.tab, { focusTab: true });
    }
  });
  window.addEventListener('hashchange', () => {
    if (location.hash) switchTab(location.hash.slice(1), { syncHash: false });
  });
  window.addEventListener('resize', syncTabIndicator);

  ['mode-remote', 'mode-account'].forEach((id) => {
    $(id).addEventListener('click', async () => {
      const mode = $(id).dataset.mode;
      if (!config || config.masterMode === mode) return;
      try {
        await enqueueConfigOp(async () => {
          await api('/api/mode', { method: 'POST', body: JSON.stringify({ masterMode: mode }) });
          if (config) config.masterMode = mode;
        });
        renderHeader();
        renderCoverageBadge();
        renderMismatchCard();
        renderEnvironments();
        await refreshNativeModels(true);
        showToast(mode === 'remote' ? t('mode.remote') : t('mode.account'));
      } catch (err) {
        renderHeader();
        showToast(err.message, true);
      }
    });
  });

  $('btn-switch-remote')?.addEventListener('click', () => $('mode-remote').click());

  async function triggerLaunch() {
    if (launchBusy) return;
    launchBusy = true;
    syncLaunchButtons();
    try {
      const res = await api('/api/antigravity/launch', { method: 'POST' });
      cdpActive = !!res.cdpActive;
      agyRunning = true;
      renderWallpaper();
      renderChatEffects();
      showToast(t('toast.launched').replace('{exe}', res.executable));
      setTimeout(refreshAntigravity, 1200);
      setTimeout(refreshAntigravity, 3500);
    } catch (err) {
      showToast(err.message, true);
    } finally {
      launchBusy = false;
      syncLaunchButtons();
    }
  }
  $('btn-launch').addEventListener('click', triggerLaunch);
  $('btn-step-launch').addEventListener('click', triggerLaunch);
  $('btn-relaunch-bypass')?.addEventListener('click', triggerLaunch);

  async function triggerEnableWslMirrored() {
    if (wslEnabling) return;
    const ok = await confirmAction({
      title: t('confirm.wslTitle'),
      body: t('confirm.wslMirrored'),
      confirmLabel: t('action.enableWslMirrored'),
      danger: false,
    });
    if (!ok) return;
    wslEnabling = true;
    updateWslBanner();
    renderEnvironments();
    try {
      const res = await api('/api/antigravity/wsl/mirrored', { method: 'POST' });
      if (res.alreadyEnabled) {
        wslNeedsManualShutdown = false;
        showToast(t('toast.wslMirroredAlready'));
      } else if (res.wslShutdownRan) {
        wslNeedsManualShutdown = false;
        wslJustEnabledNeedsRelaunch = Boolean(agyRunning);
        showToast(t('toast.wslMirroredOk'));
      } else {
        wslNeedsManualShutdown = true;
        showToast(t('toast.wslMirroredManual'));
      }
      if (res.wsl && latestAntigravity) {
        renderAntigravityLive({ ...latestAntigravity, wsl: res.wsl });
      }
      await refreshAntigravity();
    } catch (err) {
      showToast(err.message);
    } finally {
      wslEnabling = false;
      updateWslBanner();
      renderEnvironments();
    }
  }
  $('btn-enable-wsl-mirrored-banner')?.addEventListener('click', triggerEnableWslMirrored);
  $('btn-wsl-relaunch-banner')?.addEventListener('click', () => {
    wslJustEnabledNeedsRelaunch = false;
    updateWslBanner();
    renderEnvironments();
    triggerLaunch();
  });
  $('btn-wsl-copy-shutdown-banner')?.addEventListener('click', () => copyCommandText('wsl --shutdown'));
  $('btn-dismiss-wsl-banner')?.addEventListener('click', () => {
    wslBannerDismissed = true;
    updateWslBanner();
  });
  $('btn-ssh-refresh')?.addEventListener('click', () => refreshSshHosts(true));
  $('btn-ssh-toggle-add')?.addEventListener('click', () => setSshAddOpen(!sshAddOpen));
  $('btn-ssh-close-add')?.addEventListener('click', () => setSshAddOpen(false));
  $('btn-ssh-open-providers')?.addEventListener('click', () => {
    switchTab('providers');
    const localRemote = (config?.remotes || []).find((r) => /localhost|127\.0\.0\.1|::1|0\.0\.0\.0/i.test(r.baseUrl || ''));
    if (localRemote) {
      expandedRemoteEdits.add(localRemote.id);
      renderRemotes();
    }
  });
  $('btn-ssh-sync-all')?.addEventListener('click', async () => {
    const currentHash = computeRemoteConfigHash(config);
    const targets = getMergedSshHosts()
      .map((h) => h.host)
      .filter((h) => sshProbes[h]?.bridgeInstalled && sshSyncHashes[h] && sshSyncHashes[h] !== currentHash && !sshBusy[h]);
    for (const h of targets) {
      await runSshAction('sync', h);
    }
  });
  $('ssh-add-form')?.addEventListener('submit', (e) => {
    e.preventDefault();
    const input = $('ssh-host-input');
    const host = input?.value.trim();
    if (!host) return;
    input.value = '';
    setSshAddOpen(false);
    runSshAction('probe', host);
  });
  $('ssh-host-input')?.addEventListener('keydown', (e) => {
    if (e.key === 'Escape') setSshAddOpen(false);
  });
  $('env-list')?.addEventListener('click', (e) => {
    const copyBtn = e.target.closest('button[data-copy-cmd]');
    if (copyBtn) {
      copyCommandText(copyBtn.dataset.copyCmd);
      return;
    }
    const envBtn = e.target.closest('button[data-env-act]');
    if (envBtn) {
      const act = envBtn.dataset.envAct;
      if (act === 'enable-wsl') triggerEnableWslMirrored();
      else if (act === 'copy-wsl-shutdown') copyCommandText('wsl --shutdown');
      else if (act === 'relaunch-agy') {
        wslJustEnabledNeedsRelaunch = false;
        renderEnvironments();
        triggerLaunch();
      }
      return;
    }
    const sshBtn = e.target.closest('button[data-ssh-act]');
    if (!sshBtn) return;
    const menu = sshBtn.closest('details.env-menu');
    if (menu) menu.open = false;
    runSshAction(sshBtn.dataset.sshAct, sshBtn.dataset.sshHost);
  });
  document.addEventListener('click', (e) => {
    document.querySelectorAll('details.env-menu[open]').forEach((m) => {
      if (!m.contains(e.target)) m.open = false;
    });
  });
  document.addEventListener('keydown', (e) => {
    if (e.key === 'Escape') {
      document.querySelectorAll('details.env-menu[open]').forEach((m) => { m.open = false; });
    }
  });

  $('btn-dismiss-setup').addEventListener('click', () => {
    setupDismissed = true;
    localStorage.setItem('agy_bridge_setup_dismissed', '1');
    renderSetupGuide();
  });
  $('btn-show-setup')?.addEventListener('click', () => {
    setupDismissed = false;
    localStorage.removeItem('agy_bridge_setup_dismissed');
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
    if (stepModelsBusy) return;
    const first = (config?.remotes || []).find((r) => r.baseUrl && r.baseUrl.trim());
    if (!first) {
      switchTab('providers');
      return;
    }
    stepModelsBusy = true;
    const btn = $('btn-step-models');
    if (btn) {
      btn.disabled = true;
      btn.setAttribute('aria-busy', 'true');
      btn.textContent = t('prov.syncing');
    }
    try {
      await syncRemoteById(first.id);
    } catch (err) {
      showToast(err.message, true);
    } finally {
      stepModelsBusy = false;
      if (btn) {
        btn.disabled = false;
        btn.setAttribute('aria-busy', 'false');
        btn.textContent = t('setup.s2.btn');
      }
    }
  });

  document.querySelectorAll('.native-cat-btn').forEach((btn) => {
    btn.addEventListener('click', () => {
      nativeCategory = btn.dataset.cat;
      document.querySelectorAll('.native-cat-btn').forEach((b) => {
        const on = b === btn;
        b.classList.toggle('is-remote', on);
        b.setAttribute('aria-pressed', String(on));
      });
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
      try {
        await updateConfig((next) => {
          const model = next.models.find((m) => m.id === modelId);
          if (!model) return false;
          model.nativeRoles = model.nativeRoles || [];
          if (!model.nativeRoles.includes(role)) model.nativeRoles.push(role);
          return true;
        }, t('toast.saved'), () => renderAgentRolesCard());
      } catch (err) { showToast(err.message, true); }
    });
  });

  $('native-filter').addEventListener('input', renderNativeTable);

  $('btn-reset-routing')?.addEventListener('click', () => resetRoutingPreset().catch((e) => showToast(e.message, true)));
  $('btn-auto-all-remote')?.addEventListener('click', () => enableAllRemoteAuto());
  $('routing-hidden-badge')?.addEventListener('click', () => {
    const allBtn = document.querySelector('.native-cat-btn[data-cat="all"]');
    if (allBtn) allBtn.click();
  });
  $('chk-mismatch-bg')?.addEventListener('change', (e) => {
    showUnusedBgMismatches = e.target.checked;
    renderMismatchCard();
  });

  $('chk-auto-update')?.addEventListener('change', async (e) => {
    const checked = e.target.checked;
    try {
      await updateConfig((next) => { next.autoUpdate = checked; }, t('toast.saved'), () => renderSettings());
    } catch (err) { showToast(err.message, true); }
  });

  $('chk-auto-hook')?.addEventListener('change', async (e) => {
    const checked = e.target.checked;
    try {
      await updateConfig((next) => { next.autoHookAntigravity = checked; }, t('toast.saved'), () => renderSettings());
      setTimeout(refreshAntigravity, 600);
    } catch (err) { showToast(err.message, true); }
  });
  $('chk-hook-aicode')?.addEventListener('change', async (e) => {
    const checked = e.target.checked;
    try {
      await updateConfig(
        (next) => { next.hookAicodeEndpoint = checked; },
        () => relaunchHintText('toast.relaunchHint'),
        () => renderSettings(),
      );
    } catch (err) {
      showToast(err.message, true);
    }
  });
  $('chk-hook-baicode-pred')?.addEventListener('change', async (e) => {
    const checked = e.target.checked;
    try {
      await updateConfig(
        (next) => { next.hookBaicodePredictionEndpoint = checked; },
        () => relaunchHintText('toast.relaunchHint'),
        () => renderSettings(),
      );
    } catch (err) {
      showToast(err.message, true);
    }
  });
  $('chk-auto-map').addEventListener('change', async (e) => {
    const checked = e.target.checked;
    try {
      await updateConfig((next) => { next.autoMapNative = checked; }, t('toast.saved'), () => renderSettings());
    } catch (err) { showToast(err.message, true); }
  });
  $('chk-hide-bg').addEventListener('change', async (e) => {
    const checked = e.target.checked;
    try {
      await updateConfig((next) => { next.hideBackgroundInPicker = checked; }, t('toast.saved'), () => renderSettings());
    } catch (err) { showToast(err.message, true); }
  });
  $('chk-hide-dups').addEventListener('change', async (e) => {
    const checked = e.target.checked;
    try {
      await updateConfig((next) => { next.hideMappedDuplicatesInPicker = checked; }, t('toast.saved'), () => renderSettings());
    } catch (err) { showToast(err.message, true); }
  });
  $('chk-mirror-remote')?.addEventListener('change', async (e) => {
    const checked = e.target.checked;
    try {
      await updateConfig((next) => { next.mirrorRemoteCatalog = checked; }, t('toast.saved'), () => renderSettings());
      await refreshNativeModels(true);
    } catch (err) { showToast(err.message, true); }
  });

  $('btn-add-rule').addEventListener('click', () => $('new-rule-form').classList.toggle('hidden'));
  $('btn-cancel-rule').addEventListener('click', () => $('new-rule-form').classList.add('hidden'));
  $('nr-kind').addEventListener('change', (e) => {
    $('nr-pattern-wrap').classList.toggle('hidden', e.target.value === 'web_search');
  });
  $('new-rule-form').addEventListener('submit', async (e) => {
    e.preventDefault();
    const kind = $('nr-kind').value;
    const target = $('nr-target').value;
    const targetModelId = $('nr-model').value || null;
    const label = $('nr-label').value.trim();
    const pattern = kind === 'web_search' ? '' : $('nr-pattern').value.trim();
    try {
      await updateConfig((next) => {
        next.rules.unshift({
          id: `rule-${Date.now()}`,
          label,
          enabled: true,
          kind,
          pattern,
          target,
          targetModelId: target === 'remote' ? targetModelId : null,
        });
      });
      $('new-rule-form').reset();
      $('nr-pattern-wrap').classList.remove('hidden');
      $('new-rule-form').classList.add('hidden');
    } catch (err) { showToast(err.message, true); }
  });

  $('btn-add-remote').addEventListener('click', () => $('new-remote-form').classList.toggle('hidden'));
  $('btn-cancel-remote').addEventListener('click', () => $('new-remote-form').classList.add('hidden'));
  $('new-remote-form').addEventListener('submit', async (e) => {
    e.preventDefault();
    const name = $('rem-name').value.trim();
    const baseUrl = $('rem-url').value.trim();
    const authStyle = $('rem-auth').value;
    const apiKey = $('rem-key').value.trim();
    let newRemoteId = '';
    try {
      await updateConfig((next) => {
        newRemoteId = slugifyRemoteId(name, next.remotes);
        next.remotes.push({
          id: newRemoteId,
          name,
          enabled: true,
          baseUrl,
          authStyle,
          apiKey,
          customHeaders: {},
        });
      });
      $('new-remote-form').reset();
      $('new-remote-form').classList.add('hidden');
      if (newRemoteId) {
        try { await syncRemoteById(newRemoteId); } catch { probeSingleRemote(newRemoteId); }
      }
    } catch (err) { showToast(err.message, true); }
  });

  async function setVisibleModelsEnabled(enabled) {
    const ids = new Set(visibleExternalModels().map((m) => m.id));
    if (!ids.size) return;
    try {
      await updateConfig((next) => {
        for (const m of next.models) {
          if (ids.has(m.id)) {
            m.enabled = enabled;
            if (enabled) delete m.disabledReason;
            else m.disabledReason = 'user';
          }
        }
      }, t('toast.saved'), () => renderExternalModels());
    } catch (err) { showToast(err.message, true); }
  }

  document.querySelectorAll('.ext-state-btn').forEach((btn) => {
    btn.addEventListener('click', () => {
      extStateFilter = btn.dataset.state;
      document.querySelectorAll('.ext-state-btn').forEach((b) => {
        const on = b === btn;
        b.classList.toggle('is-remote', on);
        b.setAttribute('aria-pressed', String(on));
      });
      renderExternalModels();
    });
  });
  $('ext-provider-filter')?.addEventListener('change', (e) => {
    extProviderFilter = e.target.value;
    renderExternalModels();
  });

  $('models-filter').addEventListener('input', renderExternalModels);

  async function saveGlobalContextCap(capVal, modeVal) {
    if (!config) return;
    previewGlobalCtxCap = undefined;
    try {
      await updateConfig((next) => {
        if (capVal === null || capVal === 0) {
          delete next.globalMaxContextWindow;
        } else {
          next.globalMaxContextWindow = capVal;
        }
        if (modeVal) {
          next.globalContextCapMode = modeVal;
        }
      }, t('toast.tokensSaved'), () => renderExternalModels());
    } catch (err) {
      showToast(err.message, true);
    }
  }

  $('global-ctx-slider')?.addEventListener('input', (e) => {
    const idx = Number(e.target.value);
    const val = GLOBAL_CTX_NOTCHES[idx] ?? 0;
    previewGlobalCtxCap = val > 0 ? val : null;
    renderExternalModels();
  });
  $('global-ctx-slider')?.addEventListener('change', (e) => {
    const idx = Number(e.target.value);
    const val = GLOBAL_CTX_NOTCHES[idx] ?? 0;
    saveGlobalContextCap(val > 0 ? val : null);
  });
  document.querySelectorAll('#global-ctx-notches .ctx-notch').forEach((btn) => {
    btn.addEventListener('click', () => {
      const val = Number(btn.dataset.ctxVal) || 0;
      saveGlobalContextCap(val > 0 ? val : null);
    });
  });
  $('global-ctx-input')?.addEventListener('input', (e) => {
    e.target.removeAttribute('aria-invalid');
  });
  $('global-ctx-input')?.addEventListener('change', (e) => {
    const raw = e.target.value.trim();
    if (!raw) {
      e.target.removeAttribute('aria-invalid');
      saveGlobalContextCap(null);
      return;
    }
    const parsed = Math.round(Number(raw));
    if (!Number.isFinite(parsed) || parsed < MIN_CONTEXT_WINDOW || parsed > MAX_CONTEXT_WINDOW) {
      e.target.setAttribute('aria-invalid', 'true');
      showToast(t('globalCtx.invalid'), true);
      return;
    }
    e.target.removeAttribute('aria-invalid');
    saveGlobalContextCap(parsed);
  });
  $('btn-global-ctx-reset')?.addEventListener('click', () => saveGlobalContextCap(null));
  document.querySelectorAll('.ctx-mode-btn').forEach((btn) => {
    btn.addEventListener('click', () => {
      const mode = btn.dataset.ctxMode;
      if (!mode || !activeGlobalCtxCap()) return;
      saveGlobalContextCap(activeGlobalCtxCap(), mode);
    });
  });

  $('chk-group-thinking').addEventListener('change', async (e) => {
    const checked = e.target.checked;
    try {
      await updateConfig((next) => { next.groupThinkingLevels = checked; }, t('toast.saved'), () => renderSettings());
    } catch (err) { showToast(err.message, true); }
  });
  $('chk-toggle-all-models').addEventListener('change', (e) => setVisibleModelsEnabled(e.target.checked));
  $('btn-clear-roles').addEventListener('click', async () => {
    if (!config) return;
    const ok = await confirmAction({
      title: t('confirm.clearRolesTitle'),
      body: t('confirm.clearRolesBody'),
      confirmLabel: t('ext.clearRoles'),
      danger: true,
    });
    if (!ok) return;
    try {
      await updateConfig((next) => {
        for (const m of next.models) m.nativeRoles = [];
      }, t('toast.rolesCleared'));
    } catch (err) { showToast(err.message, true); }
  });

  $('btn-delete-all-models')?.addEventListener('click', async () => {
    const count = (config?.models || []).length;
    if (!count) return;
    const ok = await confirmAction({
      title: t('confirm.deleteAllTitle'),
      body: t('confirm.deleteAllModels').replace('{n}', String(count)),
      confirmLabel: t('ext.deleteAll'),
      danger: true,
    });
    if (!ok) return;
    try {
      await updateConfig((next) => {
        next.models = [];
        for (const r of next.rules) {
          if (r.targetModelId) {
            r.targetModelId = null;
            r.target = 'account';
          }
        }
      }, t('toast.modelsCleared'));
    } catch (err) { showToast(err.message, true); }
  });

  $('btn-add-model').addEventListener('click', () => $('new-model-form').classList.toggle('hidden'));
  $('btn-cancel-model').addEventListener('click', () => $('new-model-form').classList.add('hidden'));
  $('new-model-form').addEventListener('submit', async (e) => {
    e.preventDefault();
    const cwVal = Math.round(Number($('nm-context')?.value));
    const outVal = Math.round(Number($('nm-max-output')?.value));
    if (
      !Number.isFinite(cwVal) || cwVal < MIN_CONTEXT_WINDOW || cwVal > MAX_CONTEXT_WINDOW
      || !Number.isFinite(outVal) || outVal < MIN_MAX_OUTPUT_TOKENS || outVal > MAX_MAX_OUTPUT_TOKENS
    ) {
      showToast(t('toast.tokensInvalid'), true);
      return;
    }
    const remoteId = $('nm-remote').value;
    const upstream = $('nm-upstream').value.trim();
    const displayName = $('nm-display').value.trim();
    const fb = $('nm-fallback').value;
    try {
      await updateConfig((next) => {
        next.models.push({
          id: `${remoteId}/${upstream}`,
          remoteId,
          upstreamModel: upstream,
          displayName,
          enabled: true,
          showInPicker: true,
          nativeRoles: [],
          fallbackModels: fb ? [fb] : [],
          contextWindow: cwVal,
          maxOutputTokens: outVal,
          customTokenLimits: true,
          supportsImages: true,
          supportsThinking: true,
        });
      }, t('toast.saved'));
      $('new-model-form').reset();
      $('new-model-form').classList.add('hidden');
    } catch (err) { showToast(err.message, true); }
  });

  $('btn-clear-traffic').addEventListener('click', async () => {
    const ok = await confirmAction({
      title: t('confirm.clearTrafficTitle'),
      body: t('confirm.clearTrafficBody'),
      confirmLabel: t('action.clear'),
      danger: true,
    });
    if (!ok) return;
    try {
      await api('/api/traffic', { method: 'DELETE' });
      lastTrafficSig = '';
      await refreshTraffic();
      showToast(t('toast.trafficCleared'));
    } catch (err) { showToast(err.message, true); }
  });

  $('btn-toggle-logs').addEventListener('click', () => setLogsOpen(!logsOpen));
  $('btn-close-logs').addEventListener('click', () => setLogsOpen(false));
  $('btn-clear-logs').addEventListener('click', async () => {
    const ok = await confirmAction({
      title: t('confirm.clearLogsTitle'),
      body: t('confirm.clearLogsBody'),
      confirmLabel: t('logs.clear'),
      danger: true,
    });
    if (!ok) return;
    try {
      logsReqSeq += 1;
      await api('/api/logs', { method: 'DELETE' });
      lastLogId = 0;
      latestLogEntries = [];
      renderedLogFilter = null;
      await refreshLogs(true);
      showToast(t('toast.logsCleared'));
    } catch (err) { showToast(err.message, true); }
  });
  $('btn-copy-logs').addEventListener('click', async () => {
    const text = latestLogEntries
      .map((e) => `${fmtTime(e.timestampMs)} [${e.source === 'antigravity' ? 'AGY' : e.level}] ${e.message}`)
      .join('\n');
    const ok = await writeClipboard(text);
    if (ok) showToast(t('toast.logsCopied').replace('{n}', String(latestLogEntries.length)));
    else showToast(t('toast.clipboardDenied'), true);
  });
  document.querySelectorAll('.log-src-btn').forEach((btn) => {
    btn.addEventListener('click', () => {
      logSourceFilter = btn.dataset.logSrc;
      lastLogId = 0;
      latestLogEntries = [];
      renderedLogFilter = null;
      document.querySelectorAll('.log-src-btn').forEach((b) => {
        const on = b === btn;
        b.classList.toggle('is-remote', on);
        b.setAttribute('aria-pressed', String(on));
      });
      refreshLogs(true);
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
    } catch (err) { showToast(err.message, true); }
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
      await enqueueConfigOp(async () => {
        const data = await uploadMediaTo('/api/wallpaper', file, 'btn-wp-choose');
        wallpaperImageRev += 1;
        blurRenderSeq += 1;
        config = data;
      });
      renderSettings();
      let blurErr = null;
      if ((config.wallpaper?.blurPx || 0) > 0 && isStaticImageFilename(config.wallpaper?.filename)) {
        try {
          await renderAndUploadBlurredImage(config.wallpaper.blurPx);
        } catch (err) {
          blurErr = err;
        }
      }
      if (blurErr) {
        showToast(t('toast.blurUploadFailed').replace('{err}', blurErr.message), true);
      } else {
        showToast(cdpActive || !agyRunning ? t('toast.saved') : relaunchHintText('wp.savedHint'));
      }
    } catch (err) {
      showToast(err.message, true);
    }
  });

  $('btn-wp-remove')?.addEventListener('click', async () => {
    try {
      await enqueueConfigOp(async () => {
        blurRenderSeq += 1;
        config = await api('/api/wallpaper', { method: 'DELETE' });
        wallpaperImageRev += 1;
      });
      renderSettings();
      showToast(t('toast.saved'));
    } catch (err) {
      showToast(err.message, true);
    }
  });

  $('chk-wp-enabled')?.addEventListener('change', async (e) => {
    const checked = e.target.checked;
    try {
      await updateConfig(
        (next) => {
          next.wallpaper = next.wallpaper || { enabled: false, filename: null, opacity: 22, blurPx: 0 };
          next.wallpaper.enabled = checked;
        },
        () => (checked && agyRunning && !cdpActive ? relaunchHintText('wp.savedHint') : t('toast.saved')),
        () => renderWallpaper(),
      );
    } catch (err) {
      showToast(err.message, true);
    }
  });

  $('wp-opacity')?.addEventListener('input', (e) => {
    if ($('wp-opacity-val')) $('wp-opacity-val').textContent = `${e.target.value}%`;
  });
  $('wp-opacity')?.addEventListener('change', async (e) => {
    const opacity = Number(e.target.value) || 22;
    try {
      await updateConfig(
        (next) => {
          next.wallpaper = next.wallpaper || { enabled: false, filename: null, opacity: 22, blurPx: 0 };
          next.wallpaper.opacity = opacity;
        },
        t('toast.saved'),
        () => renderWallpaper(),
      );
    } catch (err) { showToast(err.message, true); }
  });

  $('wp-blur')?.addEventListener('input', (e) => {
    if ($('wp-blur-val')) $('wp-blur-val').textContent = `${e.target.value}px`;
  });
  $('wp-blur')?.addEventListener('change', async (e) => {
    if (!config) {
      renderWallpaper();
      showToast(t('toast.notLoaded'), true);
      return;
    }
    const blur = Number(e.target.value) || 0;
    const expectedFilename = config.wallpaper?.filename || null;
    if (blur > 0 && isStaticImageFilename(expectedFilename)) {
      try {
        await renderAndUploadBlurredImage(blur);
      } catch (err) {
        renderWallpaper();
        showToast(t('toast.blurUploadFailed').replace('{err}', err.message), true);
        return;
      }
    } else {
      blurRenderSeq += 1;
    }
    try {
      await updateConfig(
        (next) => {
          next.wallpaper = next.wallpaper || { enabled: false, filename: null, opacity: 22, blurPx: 0 };
          if ((next.wallpaper.filename || null) !== expectedFilename) return false;
          next.wallpaper.blurPx = blur;
          return true;
        },
        t('toast.saved'),
        () => renderWallpaper(),
      );
    } catch (err) { showToast(err.message, true); }
  });

  async function saveChatEffectsUpdate(mutateFn, toastMsg) {
    try {
      await updateConfig((next) => {
        next.chatEffects = { ...defaultChatEffects(), ...(next.chatEffects || {}) };
        mutateFn(next.chatEffects);
      }, toastMsg, () => renderChatEffects());
    } catch (err) { showToast(err.message, true); }
  }

  $('btn-mascot-choose')?.addEventListener('click', () => $('mascot-file')?.click());
  $('mascot-file')?.addEventListener('change', async (e) => {
    const file = e.target.files?.[0];
    e.target.value = '';
    if (!file) return;
    try {
      await enqueueConfigOp(async () => {
        const data = await uploadMediaTo('/api/mascot', file, 'btn-mascot-choose');
        mascotImageRev += 1;
        config = data;
      });
      renderSettings();
      showToast(cdpActive || !agyRunning ? t('toast.saved') : relaunchHintText('fx.savedHint'));
    } catch (err) {
      showToast(err.message, true);
    }
  });
  $('btn-mascot-remove')?.addEventListener('click', async () => {
    try {
      await enqueueConfigOp(async () => {
        config = await api('/api/mascot', { method: 'DELETE' });
        mascotImageRev += 1;
      });
      renderSettings();
      showToast(t('toast.saved'));
    } catch (err) {
      showToast(err.message, true);
    }
  });

  [
    { id: 'chk-mascot-enabled', field: 'mascotEnabled', hintOnEnable: true },
    { id: 'chk-mascot-flip', field: 'mascotFlipX', hintOnEnable: false },
    { id: 'chk-mascot-bounce', field: 'mascotReactTyping', hintOnEnable: false },
  ].forEach(({ id, field, hintOnEnable }) => {
    $(id)?.addEventListener('change', (e) => {
      const checked = e.target.checked;
      const msg = () => (hintOnEnable && checked && agyRunning && !cdpActive ? relaunchHintText('fx.savedHint') : t('toast.saved'));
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
    const msg = () => (val !== 'native' && agyRunning && !cdpActive ? relaunchHintText('fx.savedHint') : t('toast.saved'));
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
    const port = Number($('cfg-port').value) || 24190;
    const timeout = Number($('cfg-timeout').value) || 180;
    const agyPath = $('cfg-agy-path').value.trim() || null;
    try {
      await updateConfig((next) => {
        next.server.port = port;
        next.server.upstreamTimeoutSec = timeout;
        next.antigravityResources = agyPath;
      }, t('toast.saved'), () => renderSettings());
    } catch (err) { showToast(err.message, true); }
  });

  // Boot
  applyStaticI18n();
  if (location.hash) switchTab(location.hash.slice(1), { syncHash: false });
  else requestAnimationFrame(syncTabIndicator);

  let updatePollTick = 0;
  loadAll().catch((err) => showToast(err.message, true));
  setInterval(() => {
    if (document.visibilityState === 'visible') {
      if (activeTab === 'routing' || activeTab === 'activity') refreshTraffic();
      if (activeTab === 'routing') refreshNativeModels();
      if (activeTab === 'activity' && logsOpen) refreshLogs();
      antigravityPollTick = (antigravityPollTick + 1) % 2;
      if (antigravityPollTick === 0) refreshAntigravity();
      const updSt = latestUpdateStatus?.state;
      const updActive = updSt === 'checking' || updSt === 'downloading' || updSt === 'waiting_idle' || updSt === 'installing';
      updatePollTick = (updatePollTick + 1) % 10;
      if (updActive || updatePollTick === 0) refreshUpdateStatus();
    }
  }, 2000);
})();
