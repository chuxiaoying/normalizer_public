(() => {
  const home = 'design/README.md';
  const tree = 'tests/seeds/seed-tree.yaml';
  const expansions = 'tests/seeds/expanded-cases';
  const { pages, aliases = {} } = JSON.parse(document.getElementById('reader-data').textContent);
  const byPath = new Map(pages.map(page => [page.path, page]));
  const chapters = pages.filter(p => p.path.startsWith('design/chapters/')).sort((a,b) => a.path.localeCompare(b.path));
  const seedNodes = byPath.get(tree)?.navigation ?? [];
  const children = new Map();
  for (const node of seedNodes) {
    if (!children.has(node.parentId)) children.set(node.parentId, []);
    children.get(node.parentId).push(node);
  }
  const expandedNodes = new Set();
  const isSeedPage = path => path.startsWith('tests/seeds/');
  const $ = id => document.getElementById(id);
  const article = $('article');
  const filter = $('filter');
  const mobile = matchMedia('(max-width: 720px)');
  let pagePath;
  let outline = [];
  let resultLimit = 60;

  function route(path, section) {
    return '#/' + path.split('/').map(encodeURIComponent).join('/') + (section ? '#' + encodeURIComponent(section) : '');
  }

  function readLocation() {
    const hash = location.hash.slice(1);
    if (!hash.startsWith('/')) return { path: pagePath || chapters[0]?.path || home, section: decode(hash) };
    const [path, section] = hash.slice(1).split('#');
    const key = decode(path);
    const anchor = decode(section || '');
    const aliasKey = anchor ? key + '#' + anchor : key;
    if (Object.hasOwn(aliases, aliasKey)) return {path:aliases[aliasKey], section:''};
    return {path:key, section:anchor};
  }

  function decode(value) {
    try { return decodeURIComponent(value); } catch { return value; }
  }

  function link(text, url) {
    const a = document.createElement('a');
    a.href = url;
    a.textContent = text;
    return a;
  }

  function shortTitle(page) {
    return page.title.replace(/^Hello World\s*[:：]\s*/i, '');
  }

  function drawDocuments() {
    const query = filter.value.toLocaleLowerCase().trim();
    const nav = $('documents');
    nav.replaceChildren();
    function group(label) {
      const section = document.createElement('section');
      section.className = 'nav-group';
      const title = document.createElement('h3');
      title.textContent = label;
      section.append(title);
      nav.append(section);
      return section;
    }
    const {section: anchor} = readLocation();
    const seedView = isSeedPage(pagePath);
    const selected = byPath.get(pagePath)?.seedNode || ((pagePath === tree || pagePath === expansions) && anchor);
    $('nav-title').textContent = seedView ? '种子分类' : '章节目录';
    filter.placeholder = seedView ? '查找种子或用例' : '查找章节';
    filter.setAttribute('aria-label', filter.placeholder);

    function item(container, title, path, section, current) {
      const a = link(title, route(path, section));
      if (current) a.setAttribute('aria-current', 'location');
      container.append(a);
    }

    function addNodes(container, parent) {
      for (const node of children.get(parent) ?? []) {
        if (!children.has(node.id)) {
          item(container, node.title, tree, node.id, node.id === selected);
          continue;
        }
        const branch = document.createElement('details');
        branch.className = 'nav-topic';
        const row = document.createElement('summary');
        item(row, node.title, tree, node.id, node.id === selected);
        const list = document.createElement('div');
        list.className = 'nav-topic-children';
        addNodes(list, node.id);
        branch.append(row, list);
        branch.open = expandedNodes.has(node.id) || !!branch.querySelector('[aria-current]');
        row.addEventListener('click', event => {
          if (event.target.closest('a')) return;
          if (branch.open) expandedNodes.delete(node.id);
          else expandedNodes.add(node.id);
        });
        container.append(branch);
      }
    }
    if (!query) {
      nav.className = 'nav-group';
      if (seedView) {
        addNodes(nav, null);
        if (byPath.has(expansions)) {
          item(nav, '扩散用例索引', expansions, '', pagePath === expansions && !selected);
        }
      } else {
        for (const page of chapters) item(nav, shortTitle(page), page.path, '', page.path === pagePath);
      }
      return;
    }
    const results = [];
    if (seedView) {
      for (const node of seedNodes) {
        if (node.title.toLocaleLowerCase().includes(query)) results.push({title:node.title, path:tree, section:node.id});
      }
      for (const page of pages) {
        if (page.group !== '测试用例' || !(page.title + ' ' + page.path + ' ' + page.intent).toLocaleLowerCase().includes(query)) continue;
        results.push({title:shortTitle(page), path:page.path});
      }
    } else {
      for (const page of chapters) {
        if ((page.title + page.path).toLocaleLowerCase().includes(query)) results.push(page);
        for (const h of page.headings) {
          if (h.text.toLocaleLowerCase().includes(query)) results.push({title:page.title + ' · ' + h.text, path:page.path, section:h.id});
        }
      }
    }
    const matches = group('搜索结果 · ' + results.length);
    for (const r of results.slice(0, resultLimit)) {
      item(matches, r.title, r.path, r.section, r.path === pagePath && (r.section || '') === anchor);
    }
    if (!results.length) matches.append('没有匹配的文档或用例');
    if (results.length > resultLimit) {
      const more = document.createElement('button');
      more.type = 'button';
      more.textContent = '显示更多结果';
      more.onclick = () => { resultLimit += 60; drawDocuments(); };
      matches.append(more);
    }
  }

  function setMenu(open, focusButton = false) {
    const active = mobile.matches && open;
    document.body.classList.toggle('menu-open', active);
    $('menu-button').setAttribute('aria-expanded', String(active));
    $('scrim').hidden = !active;
    $('main').inert = active;
    if (active) filter.focus();
    else if (focusButton) $('menu-button').focus();
  }

  function setCurrentSection() {
    if (!outline.length) return;
    const top = $('main').getBoundingClientRect().top;
    const cutoff = document.querySelector('.masthead').offsetHeight + 40;
    let active = top < 0 ? outline[0] : null;
    for (const record of outline) {
      if (!record.el.getClientRects().length) continue;
      if (record.el.getBoundingClientRect().top > cutoff) break;
      active = record;
    }
    if (window.scrollY > 0 && window.scrollY + window.innerHeight >= document.documentElement.scrollHeight - 2) {
      const { section } = readLocation();
      const target = outline.find(record => record.el.id === section);
      const targetTop = target?.el.getBoundingClientRect().top;
      active = targetTop >= 0 && targetTop < window.innerHeight ? target : outline.at(-1);
    }
    for (const item of outline) {
      if (active === item) item.link.setAttribute('aria-current', 'location');
      else item.link.removeAttribute('aria-current');
    }
  }

  function drawOutline(page) {
    const nav = $('sections');
    nav.replaceChildren();
    outline = [];
    for (const {id, text, level} of page?.headings ?? []) {
      const el = document.getElementById(id);
      if (level < 2 || !el || !article.contains(el)) continue;
      const a = link(text, route(page.path, id));
      a.dataset.level = level;
      nav.append(a);
      outline.push({el, link: a});
    }
    $('outline').hidden = !outline.length;
    const compact = $('compact-outline');
    compact.hidden = !outline.length;
    compact.open = false;
    compact.querySelector('nav').replaceChildren(...outline.map(record => record.link.cloneNode(true)));
  }

  function render() {
    const {path, section} = readLocation();
    const page = byPath.get(path);
    if (!pagePath || isSeedPage(path) !== isSeedPage(pagePath)) {
      filter.value = '';
      resultLimit = 60;
    }
    const changed = path !== pagePath;
    pagePath = path;
    drawDocuments();
    if (changed) {
      setMenu(false);
      const breadcrumb = $('breadcrumb');
      const seedView = isSeedPage(path);
      for (const [id, active] of [['seeds-tab', seedView], ['chapters-tab', !seedView]]) {
        if (active) $(id).setAttribute('aria-current', 'true');
        else $(id).removeAttribute('aria-current');
      }
      breadcrumb.replaceChildren(seedView ? link('种子树', route(tree, page?.seedNode)) : link('设计九章', route(home, '设计章节')));
      const group = document.createElement('span');
      group.textContent = page?.group || '文档';
      breadcrumb.append(group);
      document.title = (page ? shortTitle(page) : '未找到文档') + ' · Normalizer';
      if (page) {
        article.innerHTML = page.html;
        for (const table of article.querySelectorAll('table')) {
          const wrap = document.createElement('div');
          wrap.className = 'table-wrap';
          table.replaceWith(wrap);
          wrap.append(table);
        }
      } else {
        const h1 = document.createElement('h1');
        h1.textContent = '未找到这篇文档';
        article.replaceChildren(h1, link('回到设计首页', route(home)));
      }
      drawOutline(page);
    }
    const target = section && document.getElementById(section);
    if (target && article.contains(target)) {
      for (let item = target; item && item !== article; item = item.parentElement) {
        if (item.tagName === 'DETAILS') item.open = true;
      }
      target.scrollIntoView();
    }
    else window.scrollTo(0, 0);
    setCurrentSection();
  }

  $('menu-button').addEventListener('click', () => setMenu(!document.body.classList.contains('menu-open')));
  $('menu-close').addEventListener('click', () => setMenu(false, true));
  $('scrim').addEventListener('click', () => setMenu(false, true));
  mobile.addEventListener('change', () => setMenu(false));
  filter.addEventListener('input', () => { resultLimit = 60; drawDocuments(); });
  $('documents').addEventListener('click', event => {
    if (event.target.closest('a') && mobile.matches) {
      setMenu(false);
      article.focus({preventScroll: true});
    }
  });
  $('compact-outline').addEventListener('click', event => {
    if (event.target.closest('a')) $('compact-outline').open = false;
  });
  document.addEventListener('click', event => {
    const a = event.target.closest('a[href^="#/"]');
    if (a && a.hash === location.hash && !event.ctrlKey && !event.metaKey && !event.shiftKey && !event.altKey) {
      event.preventDefault();
      render();
    }
  });
  document.querySelector('.skip').addEventListener('click', event => {
    event.preventDefault();
    setMenu(false);
    article.focus();
  });
  document.addEventListener('keydown', event => {
    if (event.key === 'Escape') {
      if (document.body.classList.contains('menu-open')) setMenu(false, true);
      else if (document.activeElement === filter) {
        filter.value = '';
        drawDocuments();
        filter.blur();
      }
    }
    if (event.key === '/' && !event.altKey && !event.ctrlKey && !event.metaKey &&
        !event.target.closest('input, textarea, [contenteditable="true"]')) {
      event.preventDefault();
      if (mobile.matches) setMenu(true); else filter.focus();
    }
    if (event.key === 'Tab' && document.body.classList.contains('menu-open')) {
      const focusables = Array.from($('sidebar').querySelectorAll('button, input, summary, a[href]'))
        .filter(el => el.getClientRects().length);
      const first = focusables[0];
      const last = focusables[focusables.length - 1];
      if (event.shiftKey && document.activeElement === first) {
        event.preventDefault(); last.focus();
      } else if (!event.shiftKey && document.activeElement === last) {
        event.preventDefault(); first.focus();
      }
    }
  });
  let pending = false;
  window.addEventListener('scroll', () => {
    if (pending) return;
    pending = true;
    requestAnimationFrame(() => { pending = false; setCurrentSection(); });
  }, {passive: true});
  window.addEventListener('hashchange', render);
  render();
})();
