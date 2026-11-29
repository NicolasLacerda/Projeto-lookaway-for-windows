window.BrowserStats = (() => {
  const browsers = [['msedge.exe', 'Microsoft Edge'], ['chrome.exe', 'Google Chrome'], ['firefox.exe', 'Mozilla Firefox']];
  let root, currentSettings, persist;
  const controls = new Map();
  function mount() {
    if (root) return true;
    const appList = document.getElementById('appUsage');
    if (!appList) return false;
    root = document.createElement('div');
    root.className = 'website-stats';
    const heading = document.createElement('div');
    heading.className = 'group-title';
    heading.style.marginTop = '24px';
    heading.textContent = 'Website usage';
    const hint = document.createElement('div');
    hint.className = 'hint';
    hint.textContent = 'Choose the browsers to include. Active time is saved on this PC by domain.';
    root.append(heading, hint);
    for (const [exe, label] of browsers) {
      const row = document.createElement('label');
      row.className = 'row';
      const name = document.createElement('span');
      name.className = 'label';
      name.textContent = label;
      const wrap = document.createElement('div');
      wrap.className = 'switch';
      const check = document.createElement('input');
      check.type = 'checkbox';
      check.setAttribute('aria-label', 'Track website usage in ' + label);
      const knob = document.createElement('div');
      knob.className = 'knob';
      check.onchange = () => {
        if (!currentSettings) return;
        const enabled = new Set(currentSettings.website_browsers || []);
        if (check.checked) enabled.add(exe);
        else enabled.delete(exe);
        currentSettings.website_browsers = [...enabled];
        persist();
      };
      wrap.append(check, knob); row.append(name, wrap); root.append(row);
      controls.set(exe, check);
    }
    const breakdown = document.createElement('div');
    breakdown.className = 'website-breakdown';
    root.append(breakdown);
    appList.after(root);
    return true;
  }
  function duration(seconds) {
    if (seconds < 60) return seconds + 's';
    if (seconds < 3600) return Math.floor(seconds / 60) + 'm';
    return Math.floor(seconds / 3600) + 'h ' + Math.floor(seconds % 3600 / 60) + 'm';
  }
  function period(days) {
    if (!mount()) return;
    const breakdown = root.querySelector('.website-breakdown');
    const fragment = document.createDocumentFragment();
    for (const [exe, browser] of browsers) {
      const times = new Map();
      for (const day of days || []) {
        for (const [host, time] of Object.entries(day.website_seconds?.[exe] || {})) {
          times.set(host, (times.get(host) || 0) + time);
        }
      }
      if (times.size === 0) continue;
      const title = document.createElement('div');
      title.className = 'group-title';
      title.style.marginTop = '12px';
      title.textContent = browser;
      fragment.append(title);
      for (const [host, seconds] of [...times].sort((a, b) => b[1] - a[1]).slice(0, 12)) {
        const row = document.createElement('div'); row.className = 'row';
        const name = document.createElement('span'); name.className = 'label'; name.textContent = host;
        const time = document.createElement('span'); time.textContent = duration(seconds);
        row.append(name, time); fragment.append(row);
      }
    }
    if (!fragment.childNodes.length && currentSettings?.website_browsers?.length) {
      const empty = document.createElement('div'); empty.className='hint';
      empty.textContent = 'No website activity in this period.'; fragment.append(empty);
    }
    breakdown.replaceChildren(fragment);
  }
  return {
    settings(s, save) {
      if (!mount()) return;
      currentSettings = s; persist = save;
      for (const [exe, check] of controls) check.checked = (s.website_browsers || []).includes(exe);
    },
    period
  };
})();
