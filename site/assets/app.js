/* Secret Vault Gateway — Progressive-enhancement client script
   Implements:
   1. Two-state theme toggle (system default vs explicit override) with storage sync
   2. Invoker Commands copy buttons (--copy) with CommandEvent fallback + VoiceOver dedup
   3. Scrollspy aria-current sync + IntersectionObserver fallback
   4. Mobile navigation drawer
   5. Interactive deployment config generator (.env, startup cmd, MCP JSON)
   6. Interactive OpenAPI 3.1 endpoint explorer driven by window.OPENAPI_DATA
   7. AI prompt studio switcher
*/

(() => {
  const LANG = document.documentElement.lang.toLowerCase().startsWith('zh') ? 'zh' : 'en';
  const T = LANG === 'zh'
    ? {
        copied: '已复制',
        failed: '复制失败',
        copy: '复制',
        copyCurl: '复制 curl 命令',
        allTags: '全部',
        searchEmpty: '没有匹配的接口，请尝试清除筛选条件。',
        showing: (n, total) => `显示 ${n} / ${total} 个操作`,
        authExempt: '免认证（供健康探针使用）',
        params: '参数',
        reqBody: '请求示例 (JSON)',
        responses: '响应状态码',
        curlCmd: 'curl 调用示例',
        required: '必填',
        defaultVal: '默认',
        noParams: '无查询或路径参数',
        tokenPlaceholder: '<YOUR_GATEWAY_TOKEN>',
        vwPlaceholder: '<YOUR_VW_PASSWORD>',
        envTitle: '.env',
        cmdTitle: '启动命令',
        mcpTitle: 'MCP 客户端配置 (mcpServers)',
      }
    : {
        copied: 'Copied',
        failed: 'Copy failed',
        copy: 'Copy',
        copyCurl: 'Copy curl command',
        allTags: 'All',
        searchEmpty: 'No matching operations. Try clearing your filter or search query.',
        showing: (n, total) => `Showing ${n} of ${total} operations`,
        authExempt: 'Auth exempt (health probe)',
        params: 'Parameters',
        reqBody: 'Request Example (JSON)',
        responses: 'Responses',
        curlCmd: 'curl Example',
        required: 'required',
        defaultVal: 'default',
        noParams: 'No path, query, or header parameters',
        tokenPlaceholder: '<YOUR_GATEWAY_TOKEN>',
        vwPlaceholder: '<YOUR_VW_PASSWORD>',
        envTitle: '.env',
        cmdTitle: 'Startup Command',
        mcpTitle: 'MCP Client Config (mcpServers)',
      };

  // ---------- 1. Theme Toggle (Two-State: System <-> Opposite Override) ----------
  const metaScheme = document.querySelector('meta[name="color-scheme"]');
  const darkMQ = window.matchMedia('(prefers-color-scheme: dark)');

  function currentRenderedScheme() {
    const stored = safeGetStorage('color-scheme');
    if (stored === 'light' || stored === 'dark') return stored;
    return darkMQ.matches ? 'dark' : 'light';
  }

  function safeGetStorage(key) {
    try {
      return localStorage.getItem(key);
    } catch {
      return null;
    }
  }

  function safeSetStorage(key, val) {
    try {
      if (val === null) localStorage.removeItem(key);
      else localStorage.setItem(key, val);
    } catch {
      // Storage blocked: still apply in-memory meta change
    }
  }

  function applyMetaScheme(val) {
    if (metaScheme) metaScheme.content = val ?? 'light dark';
  }

  document.querySelector('[data-theme-toggle]')?.addEventListener('click', () => {
    const sysScheme = darkMQ.matches ? 'dark' : 'light';
    const target = currentRenderedScheme() === 'dark' ? 'light' : 'dark';
    const nextStored = target === sysScheme ? null : target;
    safeSetStorage('color-scheme', nextStored);
    applyMetaScheme(nextStored);
  });

  window.addEventListener('storage', (e) => {
    if (e.key === 'color-scheme') applyMetaScheme(e.newValue);
  });

  // Keep language switch preserving hash fragment
  document.querySelectorAll('[data-lang-switch]').forEach((link) => {
    link.addEventListener('click', () => {
      if (location.hash) {
        const base = link.getAttribute('href').split('#')[0];
        link.setAttribute('href', base + location.hash);
      }
    });
  });

  // ---------- 2. Invoker Commands Copy Button + Fallback ----------
  const copyTimers = new WeakMap();
  let lastAnnouncement = '';

  function legacyCopy(text) {
    const prevFocus = document.activeElement;
    const field = Object.assign(document.createElement('textarea'), { value: text });
    field.setAttribute('readonly', '');
    field.style.cssText = 'position:fixed;inset-block-start:0;opacity:0';
    document.body.append(field);
    field.select();
    try {
      return document.execCommand('copy');
    } finally {
      field.remove();
      prevFocus?.focus({ preventScroll: true });
    }
  }

  function reportCopy(button, ok) {
    const tip = button.nextElementSibling;
    clearTimeout(copyTimers.get(button));
    button.removeAttribute('data-copied');
    button.removeAttribute('data-failed');
    let msg = ok ? T.copied : T.failed;
    if (msg === lastAnnouncement) msg += '\u00A0'; // Ensure VoiceOver repeats announcement
    lastAnnouncement = msg;
    if (tip) tip.textContent = '';
    void button.offsetWidth;
    button.setAttribute(ok ? 'data-copied' : 'data-failed', '');
    if (tip) requestAnimationFrame(() => { tip.textContent = msg; });
    copyTimers.set(button, setTimeout(() => {
      button.removeAttribute('data-copied');
      button.removeAttribute('data-failed');
      if (tip) tip.textContent = '';
    }, 1800));
  }

  async function runCopy(button, target) {
    const text = target.matches('input, textarea') ? target.value : target.innerText.trim();
    if (!text) return;
    try {
      await navigator.clipboard.writeText(text);
      reportCopy(button, true);
    } catch {
      reportCopy(button, legacyCopy(text));
    }
  }

  if ('CommandEvent' in window) {
    document.addEventListener('command', (event) => {
      if (event.command === '--copy') runCopy(event.source, event.target);
    }, true);
  } else {
    document.addEventListener('click', (event) => {
      if (event.defaultPrevented) return;
      const button = event.target.closest('button[command="--copy"]');
      if (!button) return;
      const target = document.getElementById(button.getAttribute('commandfor'));
      if (target) runCopy(button, target);
    });
  }

  // ---------- 3. Scrollspy aria-current + IntersectionObserver Fallback ----------
  const navLinks = Array.from(document.querySelectorAll('.sidebar-nav a[href^="#"]'));
  const sections = Array.from(document.querySelectorAll('main section[id]'));

  if (CSS.supports('scroll-target-group: auto')) {
    const syncAriaCurrent = () => {
      const current = document.querySelector('.sidebar-nav a:target-current');
      navLinks.forEach((link) => {
        link.setAttribute('aria-current', link === current ? 'true' : 'false');
      });
    };
    syncAriaCurrent();
    document.addEventListener('scrollend', syncAriaCurrent);
  } else if ('IntersectionObserver' in window) {
    const observer = new IntersectionObserver((entries) => {
      entries.forEach((entry) => {
        if (!entry.isIntersecting) return;
        const id = entry.target.getAttribute('id');
        navLinks.forEach((link) => {
          const isActive = link.getAttribute('href') === `#${id}`;
          link.classList.toggle('target-current', isActive);
          link.setAttribute('aria-current', isActive ? 'true' : 'false');
        });
      });
    }, { rootMargin: '-25% 0px -60% 0px', threshold: 0 });
    sections.forEach((s) => observer.observe(s));
  }

  // ---------- 4. Mobile Navigation Drawer ----------
  const menuBtn = document.querySelector('[data-menu-toggle]');
  const sidebar = document.getElementById('sidebar');
  const backdrop = document.querySelector('[data-drawer-backdrop]');

  function setDrawer(open) {
    sidebar?.classList.toggle('is-open', open);
    backdrop?.classList.toggle('is-open', open);
    menuBtn?.setAttribute('aria-expanded', open ? 'true' : 'false');
  }

  menuBtn?.addEventListener('click', () => {
    setDrawer(!sidebar?.classList.contains('is-open'));
  });
  backdrop?.addEventListener('click', () => setDrawer(false));
  sidebar?.addEventListener('click', (e) => {
    if (e.target.closest('a[href^="#"]')) setDrawer(false);
  });
  document.addEventListener('keydown', (e) => {
    if (e.key === 'Escape' && sidebar?.classList.contains('is-open')) {
      setDrawer(false);
      menuBtn?.focus();
    }
  });

  // ---------- 5. Interactive Deployment Config Studio ----------
  const studioState = {
    runtime: 'compose',
    approvalMode: 'chat',
    useToken: false,
    tokenValue: '',
    useVw: false,
    vwEmail: 'owner@example.local',
    vwDefaultPolicy: 'ask',
  };

  const envOut = document.getElementById('gen-env');
  const cmdOut = document.getElementById('gen-cmd');
  const mcpOut = document.getElementById('gen-mcp');
  const tokenWrap = document.getElementById('gen-token-wrap');
  const tokenInput = document.getElementById('gen-token-input');
  const vwWrap = document.getElementById('gen-vw-wrap');
  const vwEmailInput = document.getElementById('gen-vw-email');

  function effectiveToken() {
    if (!studioState.useToken) return '';
    return studioState.tokenValue.trim() || T.tokenPlaceholder;
  }

  function renderStudio() {
    if (!envOut || !cmdOut || !mcpOut) return;
    const tok = effectiveToken();
    const lines = [
      `APPROVAL_MODE=${studioState.approvalMode}`,
      `GATEWAY_API_TOKEN=${tok}`,
      `MASTER_KEY_HEX=`,
      `VW_URL=http://vaultwarden:80`,
      `VW_EMAIL=${studioState.useVw ? (studioState.vwEmail.trim() || 'owner@example.local') : ''}`,
      `VW_PASSWORD=${studioState.useVw ? T.vwPlaceholder : ''}`,
      `VW_DEFAULT_POLICY=${studioState.vwDefaultPolicy}`,
      `VW_SIGNUPS_ALLOWED=${studioState.useVw ? 'false' : 'true'}`,
    ];
    envOut.textContent = lines.join('\n');

    if (studioState.runtime === 'compose') {
      cmdOut.textContent = [
        'cp -n .env.example .env',
        '# Paste the generated .env values, then start:',
        'docker compose up -d --build',
        "curl -fsS --noproxy '*' http://127.0.0.1:4789/health",
      ].join('\n');
    } else if (studioState.runtime === 'kiri') {
      cmdOut.textContent = [
        'cp -n .env.example .env',
        '/Applications/Kiri.app/Contents/Resources/bin/cli-plugins/docker-compose up -d --build',
        "curl -fsS --noproxy '*' http://127.0.0.1:4789/health",
      ].join('\n');
    } else {
      const authEnv = tok ? `GATEWAY_API_TOKEN="${tok}" ` : '';
      cmdOut.textContent = [
        'cargo build --release --locked',
        `APPROVAL_MODE=${studioState.approvalMode} ${authEnv}DATA_DIR=./data BIND_ADDR=127.0.0.1:4789 ./target/release/secret-vault-gateway`,
      ].join('\n');
    }

    const mcpServer = { url: 'http://127.0.0.1:4789/mcp' };
    if (tok) mcpServer.headers = { Authorization: `Bearer ${tok}` };
    mcpOut.textContent = JSON.stringify({ mcpServers: { 'secret-vault': mcpServer } }, null, 2);

    if (tokenWrap) tokenWrap.hidden = !studioState.useToken;
    if (vwWrap) vwWrap.hidden = !studioState.useVw;

    // Refresh curl snippets in OpenAPI explorer if rendered
    renderApiList();
  }

  document.querySelectorAll('[data-runtime]').forEach((btn) => {
    btn.addEventListener('click', () => {
      studioState.runtime = btn.dataset.runtime;
      document.querySelectorAll('[data-runtime]').forEach((b) => {
        b.setAttribute('aria-pressed', b === btn ? 'true' : 'false');
      });
      renderStudio();
    });
  });

  document.querySelectorAll('[data-approval]').forEach((btn) => {
    btn.addEventListener('click', () => {
      studioState.approvalMode = btn.dataset.approval;
      document.querySelectorAll('[data-approval]').forEach((b) => {
        b.setAttribute('aria-pressed', b === btn ? 'true' : 'false');
      });
      renderStudio();
    });
  });

  document.getElementById('gen-use-token')?.addEventListener('change', (e) => {
    studioState.useToken = e.target.checked;
    renderStudio();
  });

  tokenInput?.addEventListener('input', (e) => {
    studioState.tokenValue = e.target.value;
    renderStudio();
  });

  document.getElementById('gen-random-token')?.addEventListener('click', () => {
    const bytes = new Uint8Array(24);
    crypto.getRandomValues(bytes);
    const hex = Array.from(bytes, (b) => b.toString(16).padStart(2, '0')).join('');
    studioState.tokenValue = `svg_${hex}`;
    if (tokenInput) tokenInput.value = studioState.tokenValue;
    renderStudio();
  });

  document.getElementById('gen-use-vw')?.addEventListener('change', (e) => {
    studioState.useVw = e.target.checked;
    renderStudio();
  });

  vwEmailInput?.addEventListener('input', (e) => {
    studioState.vwEmail = e.target.value;
    renderStudio();
  });

  document.getElementById('gen-vw-policy')?.addEventListener('change', (e) => {
    studioState.vwDefaultPolicy = e.target.value;
    renderStudio();
  });

  // ---------- 6. Interactive OpenAPI 3.1 Endpoint Explorer ----------
  const apiData = window.OPENAPI_DATA?.[LANG];
  const apiListEl = document.getElementById('api-list');
  const apiSearchEl = document.getElementById('api-search');
  const apiCountEl = document.getElementById('api-count');
  const apiTagsEl = document.getElementById('api-tags');
  let activeTag = '__all__';
  let searchQuery = '';

  const COPY_ICON = `<svg class="icon-copy" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="9" y="9" width="13" height="13" rx="2"/><path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1"/></svg><svg class="icon-check" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><polyline points="20 6 9 17 4 12"/></svg>`;

  function escapeHtml(str) {
    return String(str)
      .replace(/&/g, '&amp;')
      .replace(/</g, '&lt;')
      .replace(/>/g, '&gt;')
      .replace(/"/g, '&quot;');
  }

  function buildCurl(op) {
    const base = apiData?.server || 'http://127.0.0.1:4789';
    const path = op.path.replace('{id}', 'sec_0123456789abcdef');
    const tok = effectiveToken();
    const parts = [`curl -fsS --noproxy '*'`];
    if (op.method !== 'GET') parts.push(`-X ${op.method}`);
    if (tok && !op.authOptional) {
      parts.push(`-H "Authorization: Bearer ${tok}"`);
    }
    let url = `${base}${path}`;
    if (op.method === 'DELETE') url += '?user_confirmed=true';
    if (op.requestExample != null) {
      parts.push(`-H 'Content-Type: application/json'`);
      parts.push(`-d '${JSON.stringify(op.requestExample, null, 2)}'`);
    }
    parts.push(`'${url}'`);
    return parts.join(' \\\n  ');
  }

  function renderTagPills() {
    if (!apiData || !apiTagsEl) return;
    const tags = [{ id: '__all__', label: T.allTags }].concat(
      apiData.tags.map((t) => ({ id: t, label: t })),
    );
    apiTagsEl.innerHTML = tags
      .map(
        (t) =>
          `<button type="button" class="tag-pill" data-tag="${escapeHtml(t.id)}" aria-pressed="${activeTag === t.id}">${escapeHtml(t.label)}</button>`,
      )
      .join('');
    apiTagsEl.querySelectorAll('.tag-pill').forEach((btn) => {
      btn.addEventListener('click', () => {
        activeTag = btn.dataset.tag;
        apiTagsEl.querySelectorAll('.tag-pill').forEach((b) => {
          b.setAttribute('aria-pressed', b === btn ? 'true' : 'false');
        });
        renderApiList();
      });
    });
  }

  function renderApiList() {
    if (!apiData || !apiListEl) return;
    const q = searchQuery.trim().toLowerCase();
    const filtered = apiData.operations.filter((op) => {
      if (activeTag !== '__all__' && op.tag !== activeTag) return false;
      if (!q) return true;
      const haystack = `${op.method} ${op.path} ${op.summary} ${op.description} ${op.tag}`.toLowerCase();
      return haystack.includes(q);
    });

    if (apiCountEl) apiCountEl.textContent = T.showing(filtered.length, apiData.operations.length);

    if (filtered.length === 0) {
      apiListEl.innerHTML = `<div class="api-empty">${escapeHtml(T.searchEmpty)}</div>`;
      return;
    }

    apiListEl.innerHTML = filtered
      .map((op) => {
        const codeId = `curl-${op.id}`;
        const curl = buildCurl(op);
        const paramHtml = op.parameters.length
          ? `<div class="param-list">${op.parameters
              .map((p) => {
                const flags = [p.in, p.type];
                if (p.required) flags.push(T.required);
                if (p.default != null) flags.push(`${T.defaultVal}=${p.default}`);
                return `<div class="param-row"><div><span class="param-name">${escapeHtml(p.name)}</span><span class="param-meta">${escapeHtml(flags.join(' · '))}</span></div><div>${escapeHtml(p.description)}</div></div>`;
              })
              .join('')}</div>`
          : `<p class="api-summary" style="margin:0">${escapeHtml(T.noParams)}</p>`;

        const reqHtml =
          op.requestExample != null
            ? `<div><div class="api-subhead">${escapeHtml(T.reqBody)}</div><div class="code-block" style="margin:0"><pre><code>${escapeHtml(JSON.stringify(op.requestExample, null, 2))}</code></pre></div></div>`
            : '';

        const respHtml = `<div class="resp-pills">${op.responses
          .map((r) => `<span class="resp-pill"><strong>${escapeHtml(r.code)}</strong>${escapeHtml(r.description)}</span>`)
          .join('')}</div>`;

        return `<details class="api-item">
          <summary>
            <span class="badge method-${escapeHtml(op.method)}">${escapeHtml(op.method)}</span>
            <span class="api-path-wrap">
              <span class="api-path">${escapeHtml(op.path)}</span>
              <span class="api-summary">${escapeHtml(op.summary)}${op.authOptional ? ` · ${escapeHtml(T.authExempt)}` : ''}</span>
            </span>
            <span class="api-tag-badge">${escapeHtml(op.tag)}</span>
          </summary>
          <div class="api-detail">
            <p class="api-desc">${escapeHtml(op.description)}</p>
            <div><div class="api-subhead">${escapeHtml(T.params)}</div>${paramHtml}</div>
            ${reqHtml}
            <div><div class="api-subhead">${escapeHtml(T.responses)}</div>${respHtml}</div>
            <div>
              <div class="api-subhead">${escapeHtml(T.curlCmd)}</div>
              <div class="code-block" style="margin:0">
                <div class="code-header">
                  <span>bash</span>
                  <span class="copy">
                    <button type="button" class="copy-button" command="--copy" commandfor="${escapeHtml(codeId)}" aria-label="${escapeHtml(T.copyCurl + ' ' + op.method + ' ' + op.path)}">${COPY_ICON}</button>
                    <span class="tip" role="status"></span>
                  </span>
                </div>
                <pre><code id="${escapeHtml(codeId)}">${escapeHtml(curl)}</code></pre>
              </div>
            </div>
          </div>
        </details>`;
      })
      .join('');
  }

  apiSearchEl?.addEventListener('input', (e) => {
    searchQuery = e.target.value;
    renderApiList();
  });

  // ---------- 7. AI Prompt Studio Tabs ----------
  document.querySelectorAll('[data-prompt-tab]').forEach((btn) => {
    btn.addEventListener('click', () => {
      const target = btn.dataset.promptTab;
      document.querySelectorAll('[data-prompt-tab]').forEach((b) => {
        b.setAttribute('aria-pressed', b === btn ? 'true' : 'false');
      });
      document.querySelectorAll('[data-prompt-panel]').forEach((panel) => {
        panel.hidden = panel.dataset.promptPanel !== target;
      });
    });
  });

  renderTagPills();
  renderStudio();
})();
