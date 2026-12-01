(() => {
  'use strict';

  let config = null;
  let activeTab = 'routing';
  let toastTimer = null;

  const $ = (id) => document.getElementById(id);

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

  async function loadAll() {
    config = await api('/api/config');
    renderHeader();
    renderRules();
    renderRemotes();
    renderModels();
    renderSettings();
    await Promise.all([refreshTraffic(), refreshAntigravity(), refreshNativeModels()]);
  }

  async function saveConfig(next, notice = 'Saved') {
    config = await api('/api/config', { method: 'PUT', body: JSON.stringify(next) });
    renderHeader();
    renderRules();
    renderRemotes();
    renderModels();
    renderSettings();
    refreshNativeModels();
    showToast(notice);
  }

  function renderHeader() {
    if (!config) return;
    $('proxy-addr').textContent = `${config.server.host}:${config.server.port}`;
    const isRemote = config.masterMode === 'remote';
    $('mode-remote').className = `seg-btn ${isRemote ? 'is-remote' : ''}`;
    $('mode-account').className = `seg-btn ${!isRemote ? 'is-account' : ''}`;
  }

  function modelOptionsHtml(selectedId) {
    const models = (config?.models || []).filter((m) => m.enabled);
    const opts = ['<option value="">— select model —</option>'];
    for (const m of models) {
      const sel = m.id === selectedId ? ' selected' : '';
      opts.push(`<option value="${esc(m.id)}"${sel}>${esc(m.displayName)} (${esc(m.upstreamModel)})</option>`);
    }
    return opts.join('');
  }

  function renderRules() {
    if ($('chk-auto-map')) $('chk-auto-map').checked = config?.autoMapNative !== false;
    if ($('chk-hide-bg')) $('chk-hide-bg').checked = config?.hideBackgroundInPicker !== false;
    if ($('chk-hide-dups')) $('chk-hide-dups').checked = config?.hideMappedDuplicatesInPicker !== false;
    const tbody = $('rules-tbody');
    const rules = config?.rules || [];
    if (!rules.length) {
      tbody.innerHTML = '<tr><td colspan="6" class="empty-row">No intercept rules configured.</td></tr>';
      return;
    }
    tbody.innerHTML = rules.map((r) => {
      const isRemote = r.target === 'remote';
      const matchBadge = r.kind === 'web_search'
        ? '<span class="badge badge-neutral mono">requestType:web_search / googleSearch</span>'
        : `<span class="mono">${esc(r.pattern || '*')}</span>`;
      return `
        <tr data-rule-id="${esc(r.id)}">
          <td><input type="checkbox" class="rule-enabled" ${r.enabled ? 'checked' : ''} aria-label="Enable ${esc(r.label)}" /></td>
          <td><strong>${esc(r.label)}</strong></td>
          <td>${matchBadge}</td>
          <td>
            <div class="segmented" role="group" aria-label="Source for ${esc(r.label)}">
              <button type="button" class="seg-btn rule-src ${!isRemote ? 'is-account' : ''}" data-src="account">Account</button>
              <button type="button" class="seg-btn rule-src ${isRemote ? 'is-remote' : ''}" data-src="remote">Remote</button>
            </div>
          </td>
          <td>
            <select class="rule-model" ${!isRemote ? 'disabled' : ''} aria-label="Target model for ${esc(r.label)}">
              ${modelOptionsHtml(r.targetModelId || '')}
            </select>
          </td>
          <td><button type="button" class="btn-icon rule-del" title="Delete rule">&times;</button></td>
        </tr>`;
    }).join('');

    tbody.querySelectorAll('tr[data-rule-id]').forEach((row) => {
      const id = row.dataset.ruleId;
      const rule = () => config.rules.find((r) => r.id === id);

      row.querySelector('.rule-enabled').addEventListener('change', async (e) => {
        const next = structuredClone(config);
        const target = next.rules.find((r) => r.id === id);
        target.enabled = e.target.checked;
        try { await saveConfig(next, target.enabled ? 'Rule enabled' : 'Rule disabled'); }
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
              showToast('Add at least one Remote model first in Remotes & Models');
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
            showToast(`${r.label} → ${src === 'remote' ? 'Remote' : 'Account Quota'}`);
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
          showToast('Rule target updated');
        } catch (err) {
          showToast(err.message);
          renderRules();
        }
      });

      row.querySelector('.rule-del').addEventListener('click', async () => {
        const next = structuredClone(config);
        next.rules = next.rules.filter((r) => r.id !== id);
        try { await saveConfig(next, 'Rule removed'); } catch (err) { showToast(err.message); }
      });
    });

    $('nr-model').innerHTML = modelOptionsHtml('');
  }

  function renderRemotes() {
    const list = $('remotes-list');
    const remotes = config?.remotes || [];
    list.innerHTML = remotes.map((rem) => `
      <div class="card remote-card" data-remote-id="${esc(rem.id)}">
        <div class="remote-meta">
          <div>
            <strong>${esc(rem.name)}</strong>
            <span class="mono badge badge-neutral">${esc(rem.id)}</span>
          </div>
          <div class="remote-url mono">${esc(rem.baseUrl)}</div>
        </div>
        <div class="inline-actions">
          <input type="url" class="rem-edit-url mono" value="${esc(rem.baseUrl)}" style="flex:1;min-width:180px" aria-label="Base URL" />
          <input type="password" class="rem-edit-key mono" value="${esc(rem.apiKey)}" placeholder="API key" style="width:150px" aria-label="API Key" />
          <button type="button" class="btn btn-secondary btn-sm rem-save">Save</button>
        </div>
        <div class="inline-actions">
          <button type="button" class="btn btn-secondary btn-sm rem-test">Test</button>
          <button type="button" class="btn btn-primary btn-sm rem-sync">Sync Models</button>
          <button type="button" class="btn-icon rem-del" title="Remove remote">&times;</button>
        </div>
      </div>
    `).join('');

    async function syncRemote(id) {
      const res = await api(`/api/remotes/${encodeURIComponent(id)}/sync`, { method: 'POST' });
      config = res.config;
      renderHeader();
      renderRules();
      renderRemotes();
      renderModels();
      renderSettings();
      showToast(`Synced ${res.total} model(s) from ${id} (+${res.added} new)`);
    }

    list.querySelectorAll('.remote-card').forEach((card) => {
      const id = card.dataset.remoteId;
      card.querySelector('.rem-save').addEventListener('click', async () => {
        const next = structuredClone(config);
        const rem = next.remotes.find((r) => r.id === id);
        rem.baseUrl = card.querySelector('.rem-edit-url').value.trim();
        rem.apiKey = card.querySelector('.rem-edit-key').value.trim();
        const hadModels = next.models.some((m) => m.remoteId === id);
        try {
          await saveConfig(next, `Saved ${rem.name}`);
          if (!hadModels && rem.baseUrl) {
            await syncRemote(id);
          }
        } catch (err) { showToast(err.message); }
      });

      card.querySelector('.rem-test').addEventListener('click', async () => {
        try {
          const res = await api(`/api/remotes/${encodeURIComponent(id)}/test`, { method: 'POST' });
          showToast(res.ok ? `Connected (${res.modelCount} models)` : `Failed: ${res.error}`);
        } catch (err) { showToast(err.message); }
      });

      card.querySelector('.rem-sync').addEventListener('click', async () => {
        try { await syncRemote(id); } catch (err) { showToast(err.message); }
      });

      card.querySelector('.rem-del').addEventListener('click', async () => {
        const next = structuredClone(config);
        next.remotes = next.remotes.filter((r) => r.id !== id);
        next.models = next.models.filter((m) => m.remoteId !== id);
        try { await saveConfig(next, 'Remote removed'); } catch (err) { showToast(err.message); }
      });
    });

    $('nm-remote').innerHTML = remotes.map((r) => `<option value="${esc(r.id)}">${esc(r.name)}</option>`).join('');
  }

  function visibleModels() {
    const q = ($('models-filter')?.value || '').trim().toLowerCase();
    return (config?.models || []).filter(
      (m) => !q || m.displayName.toLowerCase().includes(q) || m.upstreamModel.toLowerCase().includes(q) || m.id.toLowerCase().includes(q),
    );
  }

  function isBgModel(id) {
    const s = String(id || '').toLowerCase();
    return s.includes('flash-lite') || s.startsWith('tab_') || s.endsWith('-sonar') || s.includes('embedding') || s === 'gemini-2.5-flash' || s === 'gemini-2.5-flash-thinking' || s === 'gemini-3-flash';
  }

  function renderModels() {
    $('chk-group-thinking').checked = !!config?.groupThinkingLevels;
    const tbody = $('models-tbody');
    const allModels = config?.models || [];
    const models = visibleModels();
    const toggleAll = $('chk-toggle-all-models');
    if (toggleAll) {
      toggleAll.checked = models.length > 0 && models.every((m) => m.enabled);
      toggleAll.indeterminate = models.some((m) => m.enabled) && !toggleAll.checked;
    }
    if (!allModels.length) {
      tbody.innerHTML = '<tr><td colspan="7" class="empty-row">No models yet. Click <strong>Sync Models</strong> on a remote above to import all models automatically.</td></tr>';
      $('nm-fallback').innerHTML = modelOptionsHtml('');
      return;
    }
    if (!models.length) {
      tbody.innerHTML = '<tr><td colspan="7" class="empty-row">No models match the current filter.</td></tr>';
      return;
    }

    tbody.innerHTML = models.map((m) => {
      const roles = m.nativeRoles || [];
      const hasOrch = roles.includes('orchestrator');
      const hasExec = roles.includes('executor');
      const fb = (m.fallbackModels || [])[0] || '';
      return `
        <tr data-model-id="${esc(m.id)}">
          <td><input type="checkbox" class="m-enabled" ${m.enabled ? 'checked' : ''} aria-label="Enable ${esc(m.displayName)}" /></td>
          <td>
            <div>
              <strong>${esc(m.displayName)}</strong>
              ${isBgModel(m.upstreamModel) ? '<span class="badge badge-neutral mono" style="margin-left:6px">background</span>' : ''}
            </div>
            <div class="muted mono" style="margin:0;font-size:11.5px">${esc(m.id)}</div>
          </td>
          <td class="mono">${esc(m.remoteId)} / ${esc(m.upstreamModel)}</td>
          <td>
            <label class="check-inline">
              <input type="checkbox" class="m-picker" ${m.showInPicker ? 'checked' : ''} />
              <span>Show</span>
            </label>
          </td>
          <td>
            <button type="button" class="role-pill m-role ${hasOrch ? 'is-on' : ''}" data-role="orchestrator">Orch</button>
            <button type="button" class="role-pill m-role ${hasExec ? 'is-on' : ''}" data-role="executor">Exec</button>
          </td>
          <td>
            <select class="m-fb" aria-label="Fallback for ${esc(m.displayName)}">${modelOptionsHtml(fb)}</select>
          </td>
          <td><button type="button" class="btn-icon m-del" title="Remove model">&times;</button></td>
        </tr>`;
    }).join('');

    tbody.querySelectorAll('tr[data-model-id]').forEach((row) => {
      const id = row.dataset.modelId;
      row.querySelector('.m-enabled').addEventListener('change', async (e) => {
        const next = structuredClone(config);
        next.models.find((m) => m.id === id).enabled = e.target.checked;
        try { await saveConfig(next, 'Model updated'); } catch (err) { showToast(err.message); }
      });

      row.querySelector('.m-picker').addEventListener('change', async (e) => {
        const next = structuredClone(config);
        next.models.find((m) => m.id === id).showInPicker = e.target.checked;
        try { await saveConfig(next, 'Picker visibility updated'); } catch (err) { showToast(err.message); }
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
          try { await saveConfig(next, 'Orchestrator/Executor role updated'); }
          catch (err) { showToast(err.message); }
        });
      });

      row.querySelector('.m-fb').addEventListener('change', async (e) => {
        const next = structuredClone(config);
        const model = next.models.find((m) => m.id === id);
        model.fallbackModels = e.target.value ? [e.target.value] : [];
        try { await saveConfig(next, 'Fallback updated'); } catch (err) { showToast(err.message); }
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
        try { await saveConfig(next, 'Model removed'); } catch (err) { showToast(err.message); }
      });
    });

    $('nm-fallback').innerHTML = modelOptionsHtml('');
  }

  async function refreshNativeModels(force = false) {
    try {
      const tbody = $('native-models-tbody');
      if (!tbody) return;
      if (!force && document.activeElement && tbody.contains(document.activeElement)) return;
      const data = await api('/api/native-models');
      const rows = data.models || [];
      if (!rows.length) {
        tbody.innerHTML = '<tr><td colspan="6" class="empty-row">Launch Antigravity once to detect all native chat &amp; background models automatically.</td></tr>';
        return;
      }
      tbody.innerHTML = rows.map((m) => {
        const isRemote = m.resolvedTarget === 'remote';
        const routeBadge = isRemote
          ? `<span class="badge badge-remote mono">${esc(m.resolvedModel)}</span>`
          : '<span class="badge badge-account">Account Quota</span>';
        const via = m.matchedRule ? `<span class="muted" style="margin-left:6px">(${esc(m.matchedRule)})</span>` : '';
        const typeBadge = m.isBackground
          ? '<span class="badge badge-neutral">background</span>'
          : '<span class="badge badge-neutral">picker</span>';
        return `
          <tr data-native-id="${esc(m.id)}">
            <td>
              <div class="mono"><strong>${esc(m.id)}</strong></div>
              ${m.displayName && m.displayName !== m.id ? `<div class="muted" style="margin:0;font-size:11.5px">${esc(m.displayName)}</div>` : ''}
            </td>
            <td>${typeBadge}</td>
            <td class="mono muted">${m.hits}</td>
            <td>${routeBadge}${via}</td>
            <td>
              <div class="segmented" role="group" aria-label="Quota source for ${esc(m.id)}">
                <button type="button" class="seg-btn nm-ovr ${!isRemote ? 'is-account' : ''}" data-src="account">Account</button>
                <button type="button" class="seg-btn nm-ovr ${isRemote ? 'is-remote' : ''}" data-src="remote">Remote</button>
              </div>
            </td>
            <td>
              <select class="nm-model ${isRemote ? 'select-remote-active' : ''}" ${!isRemote ? 'disabled' : ''} aria-label="Remote replacement for ${esc(m.id)}">
                ${modelOptionsHtml(isRemote ? (m.resolvedModelId || '') : '')}
              </select>
            </td>
          </tr>`;
      }).join('');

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
          showToast('Sync remote models first before routing to Remote');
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
        await saveConfig(next, target === 'remote' ? `${nativeId} → ${resolvedId}` : `${nativeId} → Account Quota`);
        await refreshNativeModels(true);
      }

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
    } catch { /* ignore */ }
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
        $('route-badge').textContent = `route: ${s.detectedRoute}`;
      }

      const tbody = $('traffic-tbody');
      const events = data.events || [];
      if (!events.length) {
        tbody.innerHTML = '<tr><td colspan="7" class="empty-row">No traffic recorded yet. Launch Antigravity to inspect live requests.</td></tr>';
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
      $('st-found').textContent = st.found ? 'Detected' : 'Not found';
      $('st-version').textContent = st.version || '—';
      $('st-exe').textContent = st.executable || '—';
      $('st-route').textContent = st.detectedLogRoute || '—';
      $('st-proxy').textContent = st.proxyUrl || '—';
      if (st.detectedLogRoute && $('route-badge').textContent === 'route: —') {
        $('route-badge').textContent = `route: ${st.detectedLogRoute}`;
      }
    } catch { /* ignore */ }
  }

  function renderSettings() {
    if (!config) return;
    $('cfg-port').value = config.server.port;
    $('cfg-timeout').value = config.server.upstreamTimeoutSec;
    $('cfg-agy-path').value = config.antigravityResources || '';
  }

  // Event wiring
  document.querySelectorAll('.tab').forEach((tab) => {
    tab.addEventListener('click', () => {
      activeTab = tab.dataset.tab;
      document.querySelectorAll('.tab').forEach((t) => t.classList.toggle('is-active', t === tab));
      document.querySelectorAll('.panel').forEach((p) => p.classList.toggle('hidden', p.id !== `tab-${activeTab}`));
      if (activeTab === 'traffic') refreshTraffic();
      if (activeTab === 'antigravity') refreshAntigravity();
    });
  });

  ['mode-remote', 'mode-account'].forEach((id) => {
    $(id).addEventListener('click', async () => {
      const mode = $(id).dataset.mode;
      try {
        await api('/api/mode', { method: 'POST', body: JSON.stringify({ masterMode: mode }) });
        config.masterMode = mode;
        renderHeader();
        showToast(`Master mode → ${mode === 'remote' ? 'Remote' : 'Account Quota'}`);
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

  $('chk-auto-map').addEventListener('change', async (e) => {
    const next = structuredClone(config);
    next.autoMapNative = e.target.checked;
    try { await saveConfig(next, next.autoMapNative ? 'Auto-Map Native ON' : 'Auto-Map Native OFF'); }
    catch (err) { showToast(err.message); }
  });
  $('chk-hide-bg').addEventListener('change', async (e) => {
    const next = structuredClone(config);
    next.hideBackgroundInPicker = e.target.checked;
    try { await saveConfig(next, 'Background picker visibility updated'); }
    catch (err) { showToast(err.message); }
  });
  $('chk-hide-dups').addEventListener('change', async (e) => {
    const next = structuredClone(config);
    next.hideMappedDuplicatesInPicker = e.target.checked;
    try { await saveConfig(next, 'Duplicate picker hiding updated'); }
    catch (err) { showToast(err.message); }
  });
  $('btn-refresh-native').addEventListener('click', () => refreshNativeModels(true));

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
      await saveConfig(next, 'Intercept rule added');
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
      await saveConfig(next, 'Remote added');
      $('new-remote-form').reset();
      $('new-remote-form').classList.add('hidden');
      try {
        const res = await api(`/api/remotes/${encodeURIComponent(newRemoteId)}/sync`, { method: 'POST' });
        config = res.config;
        renderRules();
        renderModels();
        showToast(`Auto-synced ${res.total} model(s) from ${newRemoteId}`);
      } catch { /* remote may need auth/url adjustments first */ }
    } catch (err) { showToast(err.message); }
  });

  async function setVisibleModelsEnabled(enabled) {
    const ids = new Set(visibleModels().map((m) => m.id));
    if (!ids.size) return;
    const next = structuredClone(config);
    for (const m of next.models) {
      if (ids.has(m.id)) m.enabled = enabled;
    }
    try {
      await saveConfig(next, `${enabled ? 'Enabled' : 'Disabled'} ${ids.size} model(s)`);
    } catch (err) { showToast(err.message); }
  }

  $('models-filter').addEventListener('input', renderModels);
  $('btn-enable-all').addEventListener('click', () => setVisibleModelsEnabled(true));
  $('btn-disable-all').addEventListener('click', () => setVisibleModelsEnabled(false));
  $('chk-toggle-all-models').addEventListener('change', (e) => setVisibleModelsEnabled(e.target.checked));

  $('chk-group-thinking').addEventListener('change', async (e) => {
    const next = structuredClone(config);
    next.groupThinkingLevels = e.target.checked;
    try { await saveConfig(next, 'Thinking level grouping updated'); } catch (err) { showToast(err.message); }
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
      await saveConfig(next, 'Model added');
      $('new-model-form').reset();
      $('new-model-form').classList.add('hidden');
    } catch (err) { showToast(err.message); }
  });

  $('btn-refresh-traffic').addEventListener('click', refreshTraffic);
  $('btn-clear-traffic').addEventListener('click', async () => {
    await api('/api/traffic', { method: 'DELETE' });
    refreshTraffic();
    showToast('Traffic cleared');
  });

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
    try { await saveConfig(next, 'Settings saved'); } catch (err) { showToast(err.message); }
  });

  loadAll().catch((err) => showToast(err.message));
  setInterval(() => {
    if (document.visibilityState === 'visible') {
      refreshTraffic();
      if (activeTab === 'routing') refreshNativeModels();
    }
  }, 2500);
})();
