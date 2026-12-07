(() => {
  const home = 'design/README.md';
  const { pages, seedNodes, practiceSections, outlinePath } = JSON.parse(document.getElementById('reader-data').textContent);
  const byPath = new Map(pages.map(page => [page.path, page]));
  const chapters = pages.filter(page => page.sections);
  const openChapters = new Map();
  const practiceHome = practiceSections[0].entries[0].path;
  const practiceEntries = practiceSections.flatMap(section => section.entries);
  const children = new Map();
  for (const node of seedNodes) {
    if (!children.has(node.parentId)) children.set(node.parentId, []);
    children.get(node.parentId).push(node);
  }
  const seeds = seedNodes.filter(node => node.path);
  const treeRows = new Map();
  const seedTree = document.createElement('ul');
  seedTree.className = 'seed-nav';
  seedTree.setAttribute('role', 'tree');
  seedTree.setAttribute('aria-labelledby', 'nav-title');
  seedTree.setAttribute('aria-describedby', 'tree-keys');
  const isSeedPage = path => path.startsWith('tests/e2e/seed_tree/');
  function shelf(path) {
    if (path === outlinePath) return 'outline';
    if (isSeedPage(path)) return 'seeds';
    return path.startsWith('tests/practice/') ? 'practice' : 'chapters';
  }

  const $ = id => document.getElementById(id);
  const article = $('article');
  const filter = $('filter');
  const mobile = matchMedia('(max-width: 720px)');
  const wide = matchMedia('(min-width: 1121px)');
  const caseMenu = $('case-menu');
  const caseNavigation = $('case-navigation');
  let listedSeed;
  let pagePath;
  let outline = [];
  let currentOutline;
  let resultLimit = 60;

  function route(path, section) {
    return '#/' + path.split('/').map(encodeURIComponent).join('/') + (section ? '#' + encodeURIComponent(section) : '');
  }

  $('outline-tab').href = route(outlinePath);
  $('chapters-tab').href = route(chapters[0].path);
  const seedHome = seeds[0].path;
  $('seeds-tab').href = route(seedHome);

  function readLocation() {
    const hash = location.hash.slice(1);
    if (!hash.startsWith('/')) return { path:outlinePath, section:'' };
    const [rawPath, rawSection] = hash.slice(1).split('#');
    return {path:decode(rawPath), section:decode(rawSection || '')};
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

  const preview = document.createElement('div');
  preview.id = 'citation-preview';
  preview.setAttribute('role', 'tooltip');
  preview.hidden = true;
  document.body.append(preview);
  const excerpts = new Map();
  let activeCitation;
  let closePreview;

  function citationExcerpt(anchor) {
    const [path, id] = anchor.hash.slice(2).split('#').map(decode);
    if (!id || !/^(?:design-|exp-)/.test(id)) return;
    const key = route(path, id);
    if (excerpts.has(key)) return excerpts.get(key);
    const page = byPath.get(path);
    if (!page) return;
    const template = document.createElement('template');
    template.innerHTML = page.html;
    const target = template.content.getElementById(id);
    if (!target?.textContent.trim()) return;
    const heading = target.parentElement?.closest('h1,h2,h3,h4,h5,h6');
    const section = heading?.textContent.trim() === target.textContent.trim();
    const excerpt = {
      title: page.title,
      scope: section ? '整节引用' : '原文节选',
      text: target.textContent.trim(),
      context: section && heading.nextElementSibling?.matches('p')
        ? heading.nextElementSibling.textContent.trim() : '',
    };
    excerpts.set(key, excerpt);
    return excerpt;
  }

  function hideCitation() {
    clearTimeout(closePreview);
    activeCitation?.removeAttribute('aria-describedby');
    if (activeCitation?.classList.contains('cited-excerpt')) activeCitation.setAttribute('aria-expanded', 'false');
    activeCitation = undefined;
    preview.hidden = true;
  }

  function showCitation(anchor, readers, excerpt) {
    hideCitation();
    activeCitation = anchor;
    const source = document.createElement('div');
    source.className = 'citation-source';
    preview.replaceChildren(source);
    if (readers) {
      const label = anchor.id.startsWith('design-') ? '引用此处的种子' : '引用此处的扩散用例';
      source.textContent = label + '（' + readers.length + '）';
      preview.setAttribute('role', 'navigation');
      preview.setAttribute('aria-label', label);
      anchor.setAttribute('aria-expanded', 'true');
      const list = document.createElement('ul');
      for (const path of readers) {
        const item = document.createElement('li');
        const page = byPath.get(path);
        item.append(link(page.intent || page.title, route(path, 'cite-' + anchor.id)));
        list.append(item);
      }
      preview.append(list);
    } else {
      preview.setAttribute('role', 'tooltip');
      preview.removeAttribute('aria-label');
      source.textContent = excerpt.title + ' · ' + excerpt.scope;
      const quote = document.createElement('mark');
      quote.textContent = excerpt.text;
      preview.append(quote);
      if (excerpt.context) {
        const context = document.createElement('p');
        context.textContent = excerpt.context;
        preview.append(context);
      }
      anchor.setAttribute('aria-describedby', preview.id);
    }
    preview.scrollTop = 0;
    preview.hidden = false;
    positionCitation();
  }

  function positionCitation() {
    const rect = activeCitation.getBoundingClientRect();
    const edge = 12;
    preview.style.left = Math.max(edge, Math.min(rect.left, innerWidth - preview.offsetWidth - edge)) + 'px';
    const below = rect.bottom + 6;
    const above = rect.top - preview.offsetHeight - 6;
    const maxTop = innerHeight - preview.offsetHeight - edge;
    preview.style.top = Math.max(edge, below <= maxTop ? below : Math.min(above, maxTop)) + 'px';
  }

  function openReaders(event) {
    if (event.target.closest('a')) return;
    const target = event.target.closest('.cited-excerpt');
    if (!target) return;
    if (activeCitation === target) {
      hideCitation();
      return;
    }
    showCitation(target, byPath.get(pagePath).citedBy[target.id]);
    preview.querySelector('a')?.focus({preventScroll:true});
  }
  article.addEventListener('click', openReaders);
  article.addEventListener('keydown', event => {
    if (event.target.matches('.cited-excerpt') && ['Enter', ' '].includes(event.key)) {
      event.preventDefault();
      openReaders(event);
    }
  });
  function readersOpen() {
    return activeCitation?.classList.contains('cited-excerpt');
  }

  function previewSource(event) {
    if (readersOpen()) return;
    const anchor = event.target.closest('a[href^="#/"]');
    if (!anchor) return;
    if (anchor === activeCitation) {
      clearTimeout(closePreview);
      return;
    }
    const excerpt = citationExcerpt(anchor);
    if (excerpt) showCitation(anchor, null, excerpt);
  }

  function leavePreview() {
    if (readersOpen() || document.activeElement === activeCitation) return;
    clearTimeout(closePreview);
    closePreview = setTimeout(hideCitation, 200);
  }

  article.addEventListener('pointerover', previewSource);
  article.addEventListener('focusin', previewSource);
  article.addEventListener('pointerout', event => {
    if (activeCitation?.contains(event.target) && !activeCitation.contains(event.relatedTarget)) leavePreview();
  });
  article.addEventListener('focusout', event => {
    if (!readersOpen() && event.target === activeCitation && !activeCitation.matches(':hover')) hideCitation();
  });
  preview.addEventListener('pointerenter', () => clearTimeout(closePreview));
  preview.addEventListener('pointerleave', leavePreview);
  preview.addEventListener('focusout', event => {
    const next = event.relatedTarget;
    if (next && next !== activeCitation && !preview.contains(next)) hideCitation();
  });
  document.addEventListener('click', event => {
    if (readersOpen() && !activeCitation.contains(event.target) && !preview.contains(event.target)) hideCitation();
  });
  function movePreview() {
    if (readersOpen()) positionCitation();
    else hideCitation();
  }
  window.addEventListener('resize', movePreview);
  window.addEventListener('scroll', movePreview, {passive:true});

  function setOpen(row, open) {
    row.item.setAttribute('aria-expanded', String(open));
    row.group.hidden = !open;
  }

  function buildTree(container, parentId) {
    for (const node of children.get(parentId) ?? []) {
      const item = document.createElement('li');
      item.setAttribute('role', 'treeitem');
      item.setAttribute('aria-label', node.title);
      item.dataset.node = node.id;
      item.tabIndex = -1;
      const line = document.createElement('div');
      line.className = 'seed-row';
      const caret = document.createElement('span');
      caret.className = 'seed-caret';
      caret.setAttribute('aria-hidden', 'true');
      const label = node.path ? link(node.title, route(node.path)) : document.createElement('span');
      label.className = 'seed-label';
      label.textContent = node.title + (!node.path && !children.has(node.id) ? '（预留）' : '');
      line.title = node.scope;
      if (node.path) label.tabIndex = -1;
      line.append(caret, label);
      item.append(line);
      container.append(item);
      const row = {node, item, line, label};
      treeRows.set(node.id, row);
      if (children.has(node.id)) {
        const group = document.createElement('ul');
        group.setAttribute('role', 'group');
        row.group = group;
        item.append(group);
        buildTree(group, node.id);
        setOpen(row, parentId === null);
      }
    }
  }
  buildTree(seedTree, null);

  function selectedNode() {
    return byPath.get(pagePath)?.seedNode;
  }

  function showTreeRow(row) {
    const panel = $('documents');
    const bounds = panel.getBoundingClientRect();
    const rect = row.line.getBoundingClientRect();
    if (rect.top < bounds.top) panel.scrollTop += rect.top - bounds.top;
    else if (rect.bottom > bounds.bottom) panel.scrollTop += rect.bottom - bounds.bottom;
  }

  function selectRow(row) {
    row.item.focus({preventScroll: true});
    if (row.node.path && readLocation().path !== row.node.path) location.hash = row.label.hash;
    else showTreeRow(row);
  }

  function toggleRow(row) {
    const open = row.group.hidden;
    if (!open && row.group.contains(document.activeElement)) row.item.focus({preventScroll:true});
    setOpen(row, open);
  }

  seedTree.addEventListener('focusin', event => {
    const row = treeRows.get(event.target.dataset.node);
    if (row) {
      const previous = seedTree.querySelector('[role="treeitem"][tabindex="0"]');
      if (previous) previous.tabIndex = -1;
      row.item.tabIndex = 0;
    }
    if (!mobile.matches && row?.node.path && readLocation().path !== row.node.path) {
      location.hash = row.label.hash;
    }
  });

  seedTree.addEventListener('click', event => {
    const line = event.target.closest('.seed-row');
    if (!line) return;
    const row = treeRows.get(line.parentElement.dataset.node);
    if (row.group) { row.item.focus({preventScroll:true}); toggleRow(row); }
    else if (!row.node.path) row.item.focus({preventScroll:true});
    else if (!event.target.closest('a')) row.label.click();
    else if (!mobile.matches) row.item.focus({preventScroll: true});
  });

  seedTree.addEventListener('keydown', event => {
    if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return;
    const row = treeRows.get(event.target.closest('[data-node]')?.dataset.node);
    if (!row) return;
    const visible = [...treeRows.values()].filter(r => r.line.getClientRects().length);
    const index = visible.indexOf(row);
    let target;
    switch (event.key) {
      case 'ArrowDown': target = visible[index + 1]; break;
      case 'ArrowUp': target = visible[index - 1]; break;
      case 'Home': target = visible[0]; break;
      case 'End': target = visible.at(-1); break;
      case 'ArrowRight':
        if (row.group?.hidden) setOpen(row, true);
        else target = treeRows.get(children.get(row.node.id)?.[0].id);
        break;
      case 'ArrowLeft':
        if (row.group && !row.group.hidden) toggleRow(row);
        else target = treeRows.get(row.node.parentId);
        break;
      case 'Enter': case ' ': if (row.group) toggleRow(row); else if (row.node.path) row.label.click(); break;
      default: return;
    }
    event.preventDefault();
    if (target) selectRow(target);
  });

  function syncTree(selected) {
    const active = treeRows.get(selected);
    for (let row = active; row?.node.parentId; ) {
      row = treeRows.get(row.node.parentId);
      setOpen(row, true);
    }
    const entry = active || treeRows.values().next().value;
    for (const row of treeRows.values()) {
      row.item.tabIndex = row === entry ? 0 : -1;
      row.item.setAttribute('aria-selected', String(row === active));
      if (row === active) row.label.setAttribute('aria-current', 'location');
      else row.label.removeAttribute('aria-current');
    }
    if (active) showTreeRow(active);
  }

  function adjacentSeed(direction) {
    let i = seedNodes.findIndex(node => node.id === selectedNode()) + direction;
    while (i >= 0 && i < seedNodes.length) {
      if (seedNodes[i].path) return seedNodes[i];
      i += direction;
    }
  }

  function stepSeed(direction) {
    const node = adjacentSeed(direction);
    if (!node) return;
    filter.value = '';
    setMenu(false);
    location.hash = route(node.path);
  }
  $('prev-seed').onclick = () => stepSeed(-1);
  $('next-seed').onclick = () => stepSeed(1);

  function drawChapterTree(nav, anchor) {
    const tree = document.createElement('ul');
    tree.className = 'chapter-tree';
    for (const page of chapters) {
      const chapter = document.createElement('li');
      const row = document.createElement('div');
      row.className = 'chapter-row';
      const toggle = document.createElement('button');
      toggle.type = 'button';
      toggle.className = 'chapter-toggle';
      const title = link(page.title, route(page.path));
      if (page.path === pagePath && !anchor) title.setAttribute('aria-current', 'location');
      row.append(toggle, title);
      const children = document.createElement('ul');
      const parents = [{level: 1, list: children}];
      for (const [index, {id, text, level}] of page.sections.entries()) {
        while (parents.at(-1).level >= level) parents.pop();
        const entry = document.createElement('li');
        const a = link(text, route(page.path, id));
        if (page.path === pagePath && id === anchor) a.setAttribute('aria-current', 'location');
        entry.append(a);
        parents.at(-1).list.append(entry);
        if (page.sections[index + 1]?.level > level) {
          const list = document.createElement('ul');
          entry.append(list);
          parents.push({level, list});
        }
      }
      function setOpen(open) {
        children.hidden = !open;
        toggle.setAttribute('aria-expanded', open);
        toggle.setAttribute('aria-label', (open ? '收起' : '展开') + page.title);
      }
      setOpen(openChapters.get(page.path) ?? true);
      toggle.onclick = () => {
        const open = children.hidden;
        openChapters.set(page.path, open);
        setOpen(open);
      };
      chapter.append(row, children);
      tree.append(chapter);
    }
    nav.append(tree);
  }

  function drawDocuments() {
    const query = filter.value.toLocaleLowerCase().trim();
    const nav = $('documents');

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
    const view = shelf(pagePath);
    const practiceView = view === 'practice';
    const selected = selectedNode();
    $('nav-title').textContent = seedView ? '种子树' : practiceView ? '松果实战' : '章节目录';
    $('tree-keys').hidden = !seedView || !!query;
    $('seed-steps').hidden = !seedView;
    if (seedView) {
      const index = seeds.findIndex(seed => seed.id === selected);
      $('seed-position').textContent = index < 0 ? seeds.length + ' 颗种子' : (index + 1) + ' / ' + seeds.length;
      $('prev-seed').disabled = !adjacentSeed(-1);
      $('next-seed').disabled = !adjacentSeed(1);
    }
    filter.placeholder = seedView ? '查找种子或用例' : practiceView ? '查找实战材料' : '查找章节';
    filter.setAttribute('aria-label', filter.placeholder);

    function item(container, title, path, section, current) {
      const a = link(title, route(path, section));
      if (current) a.setAttribute('aria-current', 'location');
      container.append(a);
    }

    nav.className = 'nav-group';
    if (seedView && !query) {
      if (seedTree.parentElement !== nav) nav.replaceChildren(seedTree);
      syncTree(selected);
      return;
    }
    nav.replaceChildren();
    if (!query && practiceView) {
      for (const section of practiceSections) {
        const container = group(section.title);
        for (const {label, path} of section.entries) item(container, label, path, '', pagePath === path);
      }
      return;
    }
    if (!query) {
      drawChapterTree(nav, anchor);
      return;
    }
    const results = [];
    if (seedView) {
      for (const node of seedNodes) {
        if (!node.path) continue;
        const trail = [node.title];
        for (let parent = node.parentId; parent; parent = treeRows.get(parent).node.parentId) trail.unshift(treeRows.get(parent).node.title);
        if (trail.join(' ').toLocaleLowerCase().includes(query)) results.push({title:trail.join(' › '), path:node.path});
      }
      for (const page of pages) {
        if (page.group !== '测试用例' || !(page.title + ' ' + page.path + ' ' + page.intent).toLocaleLowerCase().includes(query)) continue;
        results.push({title:page.title, path:page.path});
      }
    } else {
      const entries = practiceView ? practiceEntries.map(({label, path}) => ({...byPath.get(path), title:label})) : chapters;
      for (const page of entries) {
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
    caseMenu.inert = active;
    if (active) {
      const entry = $('documents').querySelector('[role="treeitem"][tabindex="0"]');
      if (entry) {
        entry.focus({preventScroll: true});
        showTreeRow(treeRows.get(entry.dataset.node));
      } else filter.focus();
    } else if (focusButton) $('menu-button').focus();
  }

  function revealOutlineLocation() {
    if (pagePath !== outlinePath || !currentOutline) return;
    for (const link of currentOutline.links) {
      if (!link.getClientRects().length) continue;
      const list = link.closest('.outline-index-list');
      const viewport = list.getBoundingClientRect();
      const row = link.getBoundingClientRect();
      const inset = 8;
      if (row.top < viewport.top + inset) list.scrollTop += row.top - viewport.top - inset;
      else if (row.bottom > viewport.bottom - inset) list.scrollTop += row.bottom - viewport.bottom + inset;
    }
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
    if (active === currentOutline) return;
    for (const link of currentOutline?.links ?? []) link.removeAttribute('aria-current');
    currentOutline = active;
    for (const link of currentOutline?.links ?? []) link.setAttribute('aria-current', 'location');
    revealOutlineLocation();
  }

  function drawOutlineIndex(nav, list) {
    const tools = document.createElement('div');
    tools.className = 'outline-index-tools';
    const search = document.createElement('input');
    search.type = 'search';
    search.className = 'outline-search';
    search.placeholder = '查找标题';
    search.setAttribute('aria-label', '查找提纲标题');
    const empty = document.createElement('p');
    empty.className = 'outline-empty';
    empty.setAttribute('role', 'status');
    empty.hidden = true;
    empty.textContent = '没有匹配的标题';
    tools.append(search);
    const index = document.createElement('div');
    index.className = 'outline-index-list';
    nav.append(tools, index);
    index.append(empty);

    const groups = [];
    for (const item of list) {
      if (item.dataset.level === '2') {
        const group = document.createElement('div');
        group.className = 'outline-index-group';
        groups.push(group);
        index.append(group);
      }
      groups.at(-1).append(item);
    }
    search.addEventListener('input', () => {
      const query = search.value.trim().toLocaleLowerCase();
      let found = false;
      for (const group of groups) {
        const [chapter, ...sections] = group.children;
        const matchesChapter = chapter.textContent.toLocaleLowerCase().includes(query);
        for (const section of sections) {
          section.hidden = !matchesChapter && !section.textContent.toLocaleLowerCase().includes(query);
        }
        group.hidden = !matchesChapter && sections.every(section => section.hidden);
        if (!group.hidden) found = true;
      }
      empty.hidden = found;
      revealOutlineLocation();
    });
  }

  function drawOutline(page) {
    const nav = $('sections');
    const compact = $('compact-outline');
    const compactNav = compact.querySelector('nav');
    nav.replaceChildren();
    compactNav.replaceChildren();
    outline = [];
    currentOutline = undefined;
    const overview = page?.path === outlinePath;
    const title = overview ? '提纲目录' : '本页章节';
    $('outline-title').textContent = title;
    compact.querySelector('summary').textContent = title;
    for (const {id, text, level} of page?.headings ?? []) {
      const el = document.getElementById(id);
      if (level < 2 || !el || !article.contains(el)) continue;
      const a = link(text, route(page.path, id));
      a.dataset.level = level;
      a.style.setProperty('--depth', level - 2);
      outline.push({el, links: [a, a.cloneNode(true)]});
    }
    $('outline').hidden = !outline.length;
    compact.hidden = !outline.length;
    compact.open = false;
    const links = outline.map(record => record.links[0]);
    const compactLinks = outline.map(record => record.links[1]);
    if (overview) {
      drawOutlineIndex(nav, links);
      drawOutlineIndex(compactNav, compactLinks);
    } else {
      nav.append(...links);
      compactNav.append(...compactLinks);
    }
  }

  wide.addEventListener('change', () => { caseMenu.open = wide.matches; });

  caseNavigation.addEventListener('click', event => {
    if (!wide.matches && event.target.closest('a') &&
        !event.metaKey && !event.ctrlKey && !event.shiftKey && !event.altKey) caseMenu.open = false;
  });

  function drawCaseNavigation(page) {
    const seed = byPath.get(treeRows.get(page?.seedNode)?.node.path);
    const paths = seed?.casePaths ?? [];
    const count = paths.length;
    caseMenu.hidden = !count;
    if (!count) return;
    if (listedSeed !== seed.path) {
      listedSeed = seed.path;
      $('case-menu-title').textContent = '扩散用例（' + count + '）';
      caseMenu.open = wide.matches;
      caseNavigation.replaceChildren(...paths.map(path => link(byPath.get(path).intent, route(path))));
      caseMenu.scrollTop = 0;
    }

    caseNavigation.querySelector('[aria-current]')?.removeAttribute('aria-current');
    const current = Array.from(caseNavigation.querySelectorAll('a')).find(item => item.hash === route(page.path));
    if (current) {
      current.setAttribute('aria-current', 'page');
      if (caseMenu.open) {
        const item = current.getBoundingClientRect();
        const panel = caseMenu.getBoundingClientRect();
        if (item.top < panel.top) caseMenu.scrollTop += item.top - panel.top;
        else if (item.bottom > panel.bottom) caseMenu.scrollTop += item.bottom - panel.bottom;
      }
    }
  }

  function wrapTables(container) {
    for (const table of container.querySelectorAll('table')) {
      const wrap = document.createElement('div');
      wrap.className = 'table-wrap';
      table.replaceWith(wrap);
      wrap.append(table);
    }
  }

  function mountOutlineReview() {
    const bodies = new Map();
    for (const chapter of chapters) {
      const source = document.createElement('template');
      source.innerHTML = chapter.html;
      const sections = new Map(chapter.sections.map(({id, hasBody}) => [id, hasBody ? document.createDocumentFragment() : null]));
      let body;
      for (const node of [...source.content.childNodes]) {
        if (/^H[2-6]$/.test(node.nodeName) && sections.has(node.id)) {
          body = sections.get(node.id);
        } else if (body) {
          body.append(node);
        }
      }
      bodies.set(chapter.path, sections);
    }

    const disclosures = [];
    for (const heading of article.querySelectorAll('.outline-topic-title')) {
      const [path, section] = heading.querySelector('a').hash.slice(2).split('#').map(decode);
      const body = bodies.get(path)?.get(section);
      if (!body?.childElementCount) continue;
      const details = document.createElement('details');
      details.className = 'outline-review';
      const summary = document.createElement('summary');
      summary.textContent = '审阅正文';
      const content = document.createElement('div');
      content.className = 'outline-review-body';
      details.append(summary, content);
      heading.parentElement.append(details);
      disclosures.push(details);
      details.addEventListener('toggle', () => {
        if (details.open && body.childElementCount) {
          content.append(body);
          wrapTables(content);
        }
      });
    }

    const controls = document.createElement('div');
    controls.className = 'outline-review-tools';
    for (const [open, label] of [[true, '展开全部正文'], [false, '收起全部正文']]) {
      const button = document.createElement('button');
      button.type = 'button';
      button.textContent = label;
      button.addEventListener('click', () => {
        for (const details of disclosures) details.open = open;
      });
      controls.append(button);
    }
    article.querySelector('.outline-intro').append(controls);
  }

  function render() {
    hideCitation();
    const {path, section} = readLocation();
    const page = byPath.get(path);
    if (!pagePath || shelf(path) !== shelf(pagePath)) {
      filter.value = '';
      resultLimit = 60;
    }
    const changed = path !== pagePath;
    const view = shelf(path);
    const navFocus = document.activeElement.closest('#documents .chapter-tree a')?.hash;
    pagePath = path;
    document.body.classList.toggle('outline-view', view === 'outline');
    if (view !== 'outline') drawDocuments();
    if (view === 'chapters' && navFocus) {
      const next = [...$('documents').querySelectorAll('.chapter-tree a')].find(a => a.hash === navFocus);
      next?.focus({preventScroll: true});
    }
    if (changed) {
      if (!seedTree.contains(document.activeElement) && !navFocus) setMenu(false);
      const breadcrumb = $('breadcrumb');
      for (const tab of document.querySelectorAll('.shelves a')) {
        if (tab.id === view + '-tab') tab.setAttribute('aria-current', 'true');
        else tab.removeAttribute('aria-current');
      }
      document.body.classList.toggle('seed-view', view === 'seeds');
      const owner = treeRows.get(page?.seedNode)?.node;
      const rootLink = view === 'seeds' ? link(owner?.title || '种子', route(owner?.path || seedHome)) :
        view === 'practice' ? link('松果实战', route(practiceHome)) : link('设计章节', route(home, '设计章节'));
      breadcrumb.replaceChildren(rootLink);
      const group = document.createElement('span');
      const section = view === 'practice' && practiceSections.find(s => s.entries.some(entry => entry.path === path));
      group.textContent = section?.title || page?.group || '文档';
      breadcrumb.append(group);
      document.title = (page ? page.title : '未找到文档') + ' · Normalizer';
      if (page) {
        article.innerHTML = page.html;
        for (const id of Object.keys(page.citedBy ?? {})) {
          const excerpt = document.getElementById(id);
          excerpt.classList.add('cited-excerpt');
          excerpt.tabIndex = 0;
          excerpt.setAttribute('role', 'button');
          excerpt.setAttribute('aria-controls', preview.id);
          excerpt.setAttribute('aria-expanded', 'false');
        }
        wrapTables(article);
        if (view === 'outline') mountOutlineReview();
      } else {
        const h1 = document.createElement('h1');
        h1.textContent = '未找到这篇文档';
        article.replaceChildren(h1, link('回到设计首页', route(home)));
      }
      drawOutline(page);
      drawCaseNavigation(page);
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
  $('documents').addEventListener('keydown', event => {
    if (!['ArrowUp', 'ArrowDown'].includes(event.key) || event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return;
    const current = event.target.closest('.chapter-tree a');
    if (!current) return;
    event.preventDefault();
    const entries = [...$('documents').querySelectorAll('.chapter-tree a')].filter(a => !a.closest('[hidden]'));
    const next = entries[entries.indexOf(current) + (event.key === 'ArrowDown' ? 1 : -1)];
    if (!next) return;
    next.focus();
    location.hash = next.hash;
  });
  $('documents').addEventListener('click', event => {
    if (event.target.closest('a') && filter.value && isSeedPage(pagePath) && !event.metaKey && !event.ctrlKey && !event.shiftKey && !event.altKey) filter.value = '';
    if (event.target.closest('a') && mobile.matches) {
      setMenu(false);
      article.focus({preventScroll: true});
    }
  });
  $('compact-outline').addEventListener('click', event => {
    if (event.target.closest('a')) $('compact-outline').open = false;
  });
  $('compact-outline').addEventListener('toggle', revealOutlineLocation);
  window.addEventListener('resize', revealOutlineLocation);
  article.addEventListener('click', event => {
    const heading = event.target.closest('a.outline-section')?.parentElement;
    if (!heading?.id || event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return;
    history.replaceState(history.state, '', route(outlinePath, heading.id));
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
      if (activeCitation) {
        if (preview.contains(document.activeElement)) activeCitation.focus({preventScroll:true});
        hideCitation();
      }
      else if (document.body.classList.contains('menu-open')) setMenu(false, true);
      else if (document.activeElement === filter) {
        filter.value = '';
        drawDocuments();
        filter.blur();
      }
    }
    if (event.key === '/' && !event.altKey && !event.ctrlKey && !event.metaKey &&
        !event.target.closest('input, textarea, [contenteditable="true"]')) {
      event.preventDefault();
      if (pagePath === outlinePath) {
        const compact = $('compact-outline');
        if (mobile.matches) compact.open = true;
        const nav = mobile.matches ? compact : $('outline');
        nav.querySelector('.outline-search')?.focus();
      } else {
        if (mobile.matches) setMenu(true);
        filter.focus();
      }
    }
    if (event.key === 'Tab' && document.body.classList.contains('menu-open')) {
      const focusables = Array.from($('sidebar').querySelectorAll('button:not(:disabled), input, [tabindex="0"], a[href]:not([tabindex="-1"])'))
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
