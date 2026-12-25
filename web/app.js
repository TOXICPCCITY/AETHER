/* AETHER web client — no framework, no build dependencies, just the good stuff. */
(() => {
  'use strict';

  const $ = (selector, root = document) => root.querySelector(selector);
  const $$ = (selector, root = document) => Array.from(root.querySelectorAll(selector));
  const audio = $('#audio');
  const view = $('#view');
  const modalRoot = $('#modal-root');

  const ICONS = {
    compass: '<circle cx="12" cy="12" r="9"/><path d="m15.5 8.5-2 5-5 2 2-5z"/>',
    grid: '<rect x="3" y="3" width="7" height="7" rx="2"/><rect x="14" y="3" width="7" height="7" rx="2"/><rect x="3" y="14" width="7" height="7" rx="2"/><rect x="14" y="14" width="7" height="7" rx="2"/>',
    mic: '<rect x="9" y="3" width="6" height="12" rx="3"/><path d="M5 11a7 7 0 0 0 14 0M12 18v3M8 21h8"/>',
    globe: '<circle cx="12" cy="12" r="9"/><path d="M3 12h18M12 3c3 3 3 15 0 18M12 3c-3 3-3 15 0 18"/>',
    map: '<path d="m3 6 6-3 6 3 6-3v15l-6 3-6-3-6 3zM9 3v15M15 6v15"/>',
    heart: '<path d="M20.8 4.6a5.5 5.5 0 0 0-7.8 0L12 5.7l-1.1-1.1a5.5 5.5 0 0 0-7.8 7.8L12 21l8.8-8.6a5.5 5.5 0 0 0 0-7.8Z"/>',
    list: '<path d="M8 6h13M8 12h13M8 18h13M3 6h.01M3 12h.01M3 18h.01"/>',
    settings: '<circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.7 1.7 0 0 0 .3 1.9l.1.1-2.8 2.8-.1-.1a1.7 1.7 0 0 0-1.9-.3 1.7 1.7 0 0 0-1 1.6v.2h-4V21a1.7 1.7 0 0 0-1-1.6 1.7 1.7 0 0 0-1.9.3l-.1.1L4.2 17l.1-.1a1.7 1.7 0 0 0 .3-1.9A1.7 1.7 0 0 0 3 14H2.8v-4H3a1.7 1.7 0 0 0 1.6-1 1.7 1.7 0 0 0-.3-1.9L4.2 7 7 4.2l.1.1a1.7 1.7 0 0 0 1.9.3A1.7 1.7 0 0 0 10 3v-.2h4V3a1.7 1.7 0 0 0 1 1.6 1.7 1.7 0 0 0 1.9-.3l.1-.1L19.8 7l-.1.1a1.7 1.7 0 0 0-.3 1.9 1.7 1.7 0 0 0 1.6 1h.2v4H21a1.7 1.7 0 0 0-1.6 1Z"/>',
    search: '<circle cx="10.8" cy="10.8" r="7"/><path d="m16 16 5 5"/>',
    refresh: '<path d="M20 11a8 8 0 0 0-14-4L3 10M3 5v5h5M4 13a8 8 0 0 0 14 4l3-3M21 19v-5h-5"/>',
    menu: '<path d="M4 6h16M4 12h16M4 18h16"/>',
    play: '<path d="m8 5 11 7-11 7z" fill="currentColor" stroke="none"/>',
    pause: '<path d="M8 5v14M16 5v14" stroke-width="3"/>',
    previous: '<path d="M19 5v14L8 12zM5 5v14" fill="currentColor" stroke="none"/>',
    next: '<path d="M5 5v14l11-7zM19 5v14" fill="currentColor" stroke="none"/>',
    shuffle: '<path d="M16 3h5v5M4 20 21 3M21 16v5h-5M15 15l6 6M4 4l5 5"/>',
    repeat: '<path d="m17 2 4 4-4 4M3 11V9a3 3 0 0 1 3-3h15M7 22l-4-4 4-4M21 13v2a3 3 0 0 1-3 3H3"/>',
    volume: '<path d="M11 5 6 9H2v6h4l5 4zM15 9a4 4 0 0 1 0 6M18 6a8 8 0 0 1 0 12"/>',
    mute: '<path d="M11 5 6 9H2v6h4l5 4zM16 9l5 6M21 9l-5 6"/>',
    queue: '<path d="M4 6h11M4 12h11M4 18h7M18 12v8M15 17l3 3 3-3"/>',
    plus: '<path d="M12 5v14M5 12h14"/>',
    arrow: '<path d="M5 12h14M13 6l6 6-6 6"/>',
    chevron: '<path d="m9 18 6-6-6-6"/>',
    folder: '<path d="M3 6a2 2 0 0 1 2-2h5l2 3h7a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/>',
    disc: '<circle cx="12" cy="12" r="9"/><circle cx="12" cy="12" r="2"/><path d="M12 3a9 9 0 0 1 9 9"/>',
    music: '<path d="M9 18V5l11-2v13M9 9l11-2"/><circle cx="6" cy="18" r="3"/><circle cx="17" cy="16" r="3"/>',
    edit: '<path d="M12 20h9M16.5 3.5a2.1 2.1 0 0 1 3 3L8 18l-4 1 1-4z"/>',
    trash: '<path d="M3 6h18M8 6V4h8v2M19 6l-1 15H6L5 6M10 11v5M14 11v5"/>',
    close: '<path d="m6 6 12 12M18 6 6 18"/>',
    check: '<path d="m5 12 4 4L19 6"/>',
    spark: '<path d="m12 3 1.8 5.2L19 10l-5.2 1.8L12 17l-1.8-5.2L5 10l5.2-1.8zM19 17l.8 2.2L22 20l-2.2.8L19 23l-.8-2.2L16 20l2.2-.8z"/>',
    clock: '<circle cx="12" cy="12" r="9"/><path d="M12 7v5l3 2"/>',
    sliders: '<path d="M4 21v-7M4 10V3M12 21v-9M12 8V3M20 21v-5M20 12V3M1 14h6M9 8h6M17 16h6"/>'
  };

  function icon(name) {
    return `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${ICONS[name] || ICONS.music}</svg>`;
  }

  function hydrateIcons(root = document) {
    $$('[data-icon]', root).forEach((el) => {
      if (!el.querySelector('svg')) el.innerHTML = icon(el.dataset.icon);
    });
  }

  function esc(value) {
    return String(value ?? '').replace(/[&<>"']/g, (char) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[char]));
  }

  function formatMs(ms) {
    const total = Math.max(0, Math.floor((Number(ms) || 0) / 1000));
    const hours = Math.floor(total / 3600);
    const minutes = Math.floor((total % 3600) / 60);
    const seconds = total % 60;
    return hours ? `${hours}:${String(minutes).padStart(2, '0')}:${String(seconds).padStart(2, '0')}` : `${minutes}:${String(seconds).padStart(2, '0')}`;
  }

  function formatSeconds(seconds) {
    return formatMs((Number(seconds) || 0) * 1000);
  }

  function formatBytes(bytes) {
    const value = Number(bytes) || 0;
    if (value < 1024) return `${value} B`;
    if (value < 1024 * 1024) return `${(value / 1024).toFixed(1)} KB`;
    if (value < 1024 * 1024 * 1024) return `${(value / 1024 / 1024).toFixed(1)} MB`;
    return `${(value / 1024 / 1024 / 1024).toFixed(1)} GB`;
  }

  function formatNumber(value) {
    return new Intl.NumberFormat().format(Number(value) || 0);
  }

  function formatLongDuration(seconds) {
    const total = Math.max(0, Math.floor(Number(seconds) || 0));
    const hours = Math.floor(total / 3600);
    const minutes = Math.floor((total % 3600) / 60);
    return hours ? `${hours}h ${minutes}m` : `${minutes}m`;
  }

  function initials(name) {
    return String(name || '?').split(/\s+/).filter(Boolean).slice(0, 2).map((part) => part[0]).join('').toUpperCase() || '?';
  }

  function plural(count, singular, pluralForm = `${singular}s`) {
    return `${formatNumber(count)} ${Number(count) === 1 ? singular : pluralForm}`;
  }

  const state = {
    data: null,
    albums: [],
    tracks: [],
    trackMap: new Map(),
    artists: [],
    facets: { languages: [], regions: [], genres: [] },
    server: { languages: [], regions: [] },
    settings: {},
    favorites: new Set(),
    recents: [],
    playlists: [],
    playCounts: {},
    scan: null,
    view: 'discover',
    query: '',
    selectedAlbum: null,
    selectedPlaylist: null,
    albumDetails: new Map(),
    loadingAlbum: false,
    filters: { language: 'all', region: 'all', genre: 'all', artist: 'all', sort: 'recent' },
    queue: [],
    queueIndex: -1,
    current: null,
    isPlaying: false,
    shuffle: false,
    repeat: 'off',
    scanTimer: null,
    searchTimer: null,
    lastVolume: 0.8
  };

  async function api(path, options = {}) {
    const config = { ...options, headers: { ...(options.headers || {}) } };
    if (config.body && typeof config.body !== 'string') {
      config.headers['Content-Type'] = 'application/json';
      config.body = JSON.stringify(config.body);
    }
    const response = await fetch(path, config);
    if (!response.ok) {
      const message = await response.text();
      throw new Error(message || `Request failed (${response.status})`);
    }
    if (response.status === 204) return null;
    return response.json();
  }

  function toast(message, isError = false) {
    const region = $('#toast-region');
    const item = document.createElement('div');
    item.className = `toast${isError ? ' error' : ''}`;
    item.textContent = message;
    region.appendChild(item);
    window.setTimeout(() => item.remove(), 3600);
  }

  function setData(data) {
    state.data = data;
    state.albums = Array.isArray(data.albums) ? data.albums : [];
    state.tracks = Array.isArray(data.tracks) ? data.tracks : [];
    state.trackMap = new Map(state.tracks.map((track) => [track.id, track]));
    state.artists = Array.isArray(data.artists) ? data.artists : [];
    state.facets = data.facets || { languages: [], regions: [], genres: [] };
    state.server = data.server || { languages: [], regions: [] };
    state.settings = data.settings || {};
    state.favorites = new Set(data.favorites || []);
    state.recents = data.recents || [];
    state.playlists = data.playlists || [];
    state.playCounts = Object.fromEntries((data.play_counts || []).map((item) => [item.id, item.count]));
    state.scan = data.scan || state.scan;
    // A bootstrap refresh can follow an edit or a rescan. Never keep serving
    // stale album-detail snapshots after that happens.
    state.albumDetails.clear();
    state.tracks.forEach((track) => { track.favorite = state.favorites.has(track.id); });
    if (state.current && state.trackMap.has(state.current.id)) state.current = state.trackMap.get(state.current.id);
    applySettings();
  }

  async function refresh(shouldRender = true) {
    try {
      const data = await api('/api/bootstrap');
      setData(data);
      if (shouldRender) render();
      watchScan();
      return data;
    } catch (error) {
      toast(`Could not reach the Rust core: ${error.message}`, true);
      if (shouldRender) renderConnectionError();
      return null;
    }
  }

  function applySettings() {
    const settings = state.settings || {};
    const root = document.documentElement;
    root.dataset.accent = settings.accent || 'cyan';
    document.body.dataset.theme = settings.theme || 'midnight';
    document.body.dataset.density = settings.density || 'cozy';
    root.style.setProperty('--glass-opacity', String(settings.glass ?? 0.78));
    if (typeof settings.volume === 'number') {
      audio.volume = Math.max(0, Math.min(1, settings.volume));
      $('#volume').value = String(Math.round(audio.volume * 100));
      if (audio.volume > 0) state.lastVolume = audio.volume;
    }
    audio.muted = Boolean(settings.muted);
  }

  function renderConnectionError() {
    view.innerHTML = `<div class="empty-state"><div class="empty-icon">${icon('refresh')}</div><h2>The core is taking a breath.</h2><p>Could not reach the AETHER Rust server. Check that <code>aether serve</code> is running, then try again.</p><button class="primary-button" data-action="retry">${icon('refresh')} Reconnect</button></div>`;
  }

  function pageHeading(eyebrow, title, description, actions = '') {
    return `<div class="page-heading"><div><div class="eyebrow">${esc(eyebrow)}</div><h1>${title}</h1><p>${esc(description)}</p></div>${actions ? `<div class="heading-actions">${actions}</div>` : ''}</div>`;
  }

  function sectionHeading(title, count = '', action = '') {
    return `<div class="section-heading"><h2>${esc(title)} ${count ? `<span>${esc(count)}</span>` : ''}</h2>${action}</div>`;
  }

  function badge(text, className = '', flag = '') {
    return `<span class="badge ${className}">${flag ? `<span class="flag">${esc(flag)}</span>` : ''}${esc(text)}</span>`;
  }

  function albumBadges(album) {
    return `${badge(album.language_name || album.language || 'Unknown', '', album.language_flag || '🎵')}${badge(album.region_name || album.region || 'Global', '', album.region_flag || '🌐')}`;
  }

  function statsGrid() {
    const stats = state.data?.stats || {};
    const cards = [
      ['disc', stats.albums, 'albums indexed'],
      ['music', stats.tracks, 'tracks ready'],
      ['globe', stats.languages, 'languages'],
      ['map', stats.regions, 'regions']
    ];
    return `<div class="stats-grid">${cards.map(([iconName, value, label]) => `<div class="stat-card"><span class="stat-icon">${icon(iconName)}</span><div><strong>${formatNumber(value)}</strong><small>${esc(label)}</small></div></div>`).join('')}</div>`;
  }

  function filteredAlbums() {
    const filters = state.filters;
    let albums = state.albums.filter((album) => {
      if (filters.language !== 'all' && album.language !== filters.language) return false;
      if (filters.region !== 'all' && album.region !== filters.region) return false;
      if (filters.genre !== 'all' && album.genre !== filters.genre) return false;
      if (filters.artist !== 'all' && album.artist !== filters.artist) return false;
      return true;
    });
    // Keep the sort explicit: recent means newest file first, title is A–Z.
    if (filters.sort === 'title') albums.sort((a, b) => a.title.localeCompare(b.title));
    else if (filters.sort === 'artist') albums.sort((a, b) => a.artist.localeCompare(b.artist) || a.title.localeCompare(b.title));
    else if (filters.sort === 'year') albums.sort((a, b) => (b.year || 0) - (a.year || 0));
    else if (filters.sort === 'plays') albums.sort((a, b) => (b.play_count || 0) - (a.play_count || 0));
    else albums.sort((a, b) => (b.mtime_ms || 0) - (a.mtime_ms || 0));
    return albums;
  }

  function filterOptions(items, selected, valueKey, labelKey, allLabel) {
    return `<option value="all">${esc(allLabel)}</option>${items.map((item) => {
      const value = item[valueKey];
      const label = item[labelKey] || value;
      const count = item.count ? ` (${item.count})` : '';
      return `<option value="${esc(value)}" ${String(selected) === String(value) ? 'selected' : ''}>${esc(label)}${esc(count)}</option>`;
    }).join('')}`;
  }

  function filterBar() {
    const filters = state.filters;
    const languages = state.facets.languages?.length ? state.facets.languages : (state.server.languages || []).map((item) => ({ ...item, count: 0 }));
    const regions = state.facets.regions?.length ? state.facets.regions : (state.server.regions || []).map((item) => ({ ...item, count: 0 }));
    const genres = state.facets.genres || [];
    const active = filters.language !== 'all' || filters.region !== 'all' || filters.genre !== 'all' || filters.artist !== 'all';
    return `<div class="filter-bar">
      <label>Language <select data-filter="language">${filterOptions(languages, filters.language, 'code', 'name', 'All languages')}</select></label>
      <label>Region <select data-filter="region">${filterOptions(regions, filters.region, 'key', 'name', 'All regions')}</select></label>
      <label>Genre <select data-filter="genre">${filterOptions(genres, filters.genre, 'name', 'name', 'All genres')}</select></label>
      <label>Sort <select data-filter="sort">
        <option value="recent" ${filters.sort === 'recent' ? 'selected' : ''}>Recently added</option>
        <option value="title" ${filters.sort === 'title' ? 'selected' : ''}>Title A–Z</option>
        <option value="artist" ${filters.sort === 'artist' ? 'selected' : ''}>Artist A–Z</option>
        <option value="year" ${filters.sort === 'year' ? 'selected' : ''}>Newest release</option>
        <option value="plays" ${filters.sort === 'plays' ? 'selected' : ''}>Most played</option>
      </select></label>
      <span class="filter-spacer"></span>
      ${active ? '<button class="clear-filter" data-action="clear-filters">Clear filters</button>' : ''}
      <span class="filter-count">${plural(filteredAlbums().length, 'release')}</span>
    </div>`;
  }

  function albumCard(album) {
    return `<article class="album-card" data-action="open-album" data-id="${esc(album.id)}" tabindex="0" role="button" aria-label="Open ${esc(album.title)}">
      <div class="album-cover"><img src="${esc(album.cover_url)}" alt="${esc(album.title)} cover" loading="lazy" /><button class="album-play" data-action="play-album" data-id="${esc(album.id)}" aria-label="Play ${esc(album.title)}">${icon('play')}</button></div>
      <div class="album-card-copy"><h3>${esc(album.title)}</h3><p>${esc(album.artist)}</p><div class="album-card-meta"><span class="flag">${esc(album.language_flag || '🎵')}</span><span>${esc(album.language_name || album.language)}</span><span class="dot"></span><span>${esc(album.track_count)} tracks</span><span class="dot"></span><span>${esc(album.year || '—')}</span></div></div>
    </article>`;
  }

  function albumGrid(albums) {
    if (!albums.length) return `<div class="empty-state"><div class="empty-icon">${icon('disc')}</div><h2>No transmissions found.</h2><p>Try another language, region, or clear your filters. Your music is still out there.</p><button class="secondary-button" data-action="clear-filters">${icon('refresh')} Clear filters</button></div>`;
    return `<div class="album-grid">${albums.map(albumCard).join('')}</div>`;
  }

  function loadingGrid() {
    return `<div class="loading-grid">${Array.from({ length: 8 }, () => '<div class="skeleton"></div>').join('')}</div>`;
  }

  function hero(album) {
    return `<section class="hero">
      <div class="hero-copy"><div class="eyebrow">Featured transmission // ${esc(album.genre || 'Electronic')}</div><h2 class="hero-title">${esc(album.title)}</h2><p class="hero-artist">${esc(album.artist)} · ${esc(album.year || 'Unknown year')}</p><div class="hero-meta">${albumBadges(album)}${badge(`${album.track_count} tracks`, 'badge-accent')}</div><div class="hero-actions"><button class="primary-button" data-action="play-album" data-id="${esc(album.id)}">${icon('play')} Play album</button><button class="secondary-button" data-action="open-album" data-id="${esc(album.id)}">Explore album ${icon('arrow')}</button></div></div>
      <div class="hero-art"><img src="${esc(album.cover_url)}" alt="${esc(album.title)} cover" /></div>
    </section>`;
  }

  function recentStrip() {
    const tracks = state.recents.map((id) => state.trackMap.get(id)).filter(Boolean).slice(0, 8);
    if (!tracks.length) return '';
    return `${sectionHeading('Jump back in', 'recent transmissions', `<button class="text-button" data-action="navigate" data-view="favorites">Your favorites ${icon('arrow')}</button>`)}<div class="recent-strip">${tracks.map((track) => `<button class="recent-card" data-action="play-track" data-id="${esc(track.id)}" data-queue="${esc(tracks.map((item) => item.id).join(','))}"><img src="${esc(track.cover_url)}" alt="" /><span class="recent-card-copy"><strong>${esc(track.title)}</strong><small>${esc(track.artist)}</small></span>${icon('play')}</button>`).join('')}</div>`;
  }

  function renderDiscover() {
    if (!state.albums.length) {
      return `${pageHeading('AETHER // MUSIC CORE', 'Your universe.<br><span class="accent">On repeat.</span>', 'A glassy-black command center for every album, language and region.')}${state.scan?.running ? `<div class="empty-state"><div class="empty-icon">${icon('refresh')}</div><h2>Indexing your music universe…</h2><p>The Rust core is reading tags, durations and cover art. This usually takes a moment.</p>${loadingGrid()}</div>` : `<div class="empty-state"><div class="empty-icon">${icon('folder')}</div><h2>Your library is waiting.</h2><p>Add a music folder when you launch AETHER with <code>--library /path/to/music</code>, then hit scan. Every album, language and region will show up here.</p><button class="primary-button" data-action="rescan">${icon('refresh')} Scan library</button></div>`}`;
    }
    const featured = state.albums.find((album) => album.title === 'Neon District') || state.albums[0];
    const visible = filteredAlbums();
    return `${pageHeading('WELCOME BACK, PLAYER ONE', 'Your universe.<br><span class="accent">On repeat.</span>', 'Every album. Every language. Every region. One beautifully strange place to listen.', `<button class="secondary-button" data-action="navigate" data-view="library">${icon('grid')} Open library</button>`)}${hero(featured)}${statsGrid()}${recentStrip()}${sectionHeading('Fresh from the archive', `${visible.length} releases`, `<button class="text-button" data-action="navigate" data-view="library">View all ${icon('arrow')}</button>`)}${filterBar()}${albumGrid(visible)}`;
  }

  function renderLibrary() {
    const visible = filteredAlbums();
    return `${pageHeading('THE GLOBAL ARCHIVE', 'Every album.<br><span class="accent">Every world.</span>', 'Browse the complete catalogue without borders. Filter by language, region, genre or artist.', `<button class="primary-button" data-action="rescan">${icon('refresh')} Rescan</button>`)}${statsGrid()}${filterBar()}${albumGrid(visible)}`;
  }

  function renderArtists() {
    const artists = [...state.artists].sort((a, b) => a.name.localeCompare(b.name));
    return `${pageHeading('ARTIST SIGNALS', 'Find your<br><span class="accent">frequency.</span>', 'Artists from every corner of the catalogue, all in one place.')}${artists.length ? `<div class="artist-grid">${artists.map((artist) => `<button class="artist-card" data-action="filter-artist" data-name="${esc(artist.name)}"><span class="artist-avatar">${esc(initials(artist.name))}</span><span><strong>${esc(artist.name)}</strong><small>${plural(artist.albums, 'album')} · ${formatLongDuration(artist.seconds)}</small></span></button>`).join('')}</div>` : `<div class="empty-state"><div class="empty-icon">${icon('mic')}</div><h2>No artist signals yet.</h2><p>Scan your music library to meet the artists.</p></div>`}`;
  }

  function languageCards() {
    const counts = new Map((state.facets.languages || []).map((item) => [item.code, item]));
    const known = state.server.languages || [];
    const available = (state.facets.languages || []).map((item) => ({ ...item, native: item.native || known.find((lang) => lang.code === item.code)?.native || item.name }));
    const missing = known.filter((lang) => !counts.has(lang.code)).map((lang) => ({ ...lang, count: 0 }));
    const all = [...available, ...missing].sort((a, b) => (b.count || 0) - (a.count || 0) || a.name.localeCompare(b.name));
    if (!all.length) return `<div class="empty-state"><div class="empty-icon">${icon('globe')}</div><h2>No language signals yet.</h2><p>Scan a library to discover its languages.</p></div>`;
    return `<div class="atlas-grid">${all.map((lang) => `<button class="atlas-card ${lang.count ? '' : 'zero'}" data-action="filter-language" data-code="${esc(lang.code)}"><span class="atlas-flag">${esc(lang.flag || '🎵')}</span><span class="atlas-copy"><strong>${esc(lang.name)}</strong><small>${esc(lang.native || lang.name)}</small></span><span class="atlas-count">${lang.count ? plural(lang.count, 'album') : '—'}</span></button>`).join('')}</div>`;
  }

  function renderLanguages() {
    return `${pageHeading('LANGUAGE ATLAS', 'Speak in<br><span class="accent">every tongue.</span>', 'From Tamil to K-pop, Hindi to city pop. Explore the catalogue by the language it speaks.', `<button class="secondary-button" data-action="navigate" data-view="regions">${icon('map')} Explore regions</button>`)}${sectionHeading('Indexed languages', plural(state.facets.languages?.length || 0, 'language', 'languages'))}${languageCards()}${sectionHeading('The full AETHER language directory', 'including languages waiting for your music')}<p class="section-copy">Dimmed entries are supported by AETHER but not indexed yet. Add music in any language and rescan to light them up.</p>`;
  }

  function renderRegions() {
    const counts = new Map((state.facets.regions || []).map((item) => [item.key, item]));
    const regions = (state.server.regions || []).map((region) => ({ ...region, ...(counts.get(region.key) || {}), count: counts.get(region.key)?.count || 0 }));
    return `${pageHeading('REGION ATLAS', 'No borders.<br><span class="accent">Just bass.</span>', 'Travel through the sounds of South Asia, East Asia, Latin America, Africa, Europe and beyond.', `<button class="secondary-button" data-action="navigate" data-view="languages">${icon('globe')} Explore languages</button>`)}<div class="atlas-grid">${regions.map((region) => `<button class="atlas-card region-card ${region.count ? '' : 'zero'}" data-action="filter-region" data-key="${esc(region.key)}"><span class="atlas-flag">${esc(region.flag || '🌐')}</span><span class="atlas-copy"><strong>${esc(region.name)}</strong><small>${esc(region.blurb || 'Borderless sounds')}</small></span><span class="atlas-count">${region.count ? plural(region.count, 'album') : '—'}</span></button>`).join('')}</div>`;
  }

  function trackList(tracks, options = {}) {
    if (!tracks.length) return `<div class="empty-state"><div class="empty-icon">${icon('music')}</div><h2>${esc(options.emptyTitle || 'No tracks here yet.')}</h2><p>${esc(options.emptyCopy || 'Play something from the library and it will show up here.')}</p>${options.action || ''}</div>`;
    const queue = tracks.map((track) => track.id).join(',');
    return `<div class="track-list"><div class="track-list-header"><span>#</span><span>Title</span><span>Album</span><span>World</span><span>Time</span><span></span></div>${tracks.map((track, index) => {
      const favorite = state.favorites.has(track.id);
      const playing = state.current?.id === track.id;
      return `<div class="track-row ${playing ? 'playing' : ''}" data-action="play-track" data-id="${esc(track.id)}" data-queue="${esc(queue)}" tabindex="0" role="button" aria-label="Play ${esc(track.title)}"><span class="track-number"><span>${String(index + 1).padStart(2, '0')}</span></span><span class="track-main"><strong>${esc(track.title)}</strong><small>${esc(track.artist)} · ${esc(track.format || 'AUDIO')}${track.bitrate ? ` · ${track.bitrate} kbps` : ''}</small></span><span class="track-album">${esc(track.album || 'Single')}</span><span class="track-tags">${badge(track.language_name || track.language, '', track.language_flag)}${badge(track.region_name || track.region, '', track.region_flag)}</span><span class="track-duration">${esc(track.duration || formatMs(track.duration_ms))}</span><span class="track-actions"><button class="icon-button favorite ${favorite ? 'active' : ''}" data-action="toggle-favorite" data-id="${esc(track.id)}" aria-label="${favorite ? 'Remove from' : 'Add to'} favorites">${icon('heart')}</button><button class="icon-button add-playlist" data-action="add-playlist" data-id="${esc(track.id)}" aria-label="Add to playlist">${icon('plus')}</button></span></div>`;
    }).join('')}</div>`;
  }

  function favoriteTracks() {
    return state.tracks.filter((track) => state.favorites.has(track.id));
  }

  function renderFavorites() {
    const tracks = favoriteTracks();
    return `${pageHeading('YOUR STASH', 'The ones<br><span class="accent">you keep.</span>', 'Your favorite tracks, synced to the Rust core and ready for the next session.', tracks.length ? `<button class="primary-button" data-action="play-track" data-id="${esc(tracks[0].id)}" data-queue="${esc(tracks.map((track) => track.id).join(','))}">${icon('play')} Play favorites</button>` : '')}${tracks.length ? trackList(tracks, { emptyTitle: 'No favorites yet.' }) : `<div class="empty-state"><div class="empty-icon">${icon('heart')}</div><h2>Your stash is empty.</h2><p>Tap the heart on any track and it will be waiting here next time.</p><button class="primary-button" data-action="navigate" data-view="library">${icon('music')} Find something to love</button></div>`}`;
  }

  function renderPlaylists() {
    if (state.view === 'playlist') return renderPlaylistDetail();
    return `${pageHeading('CUSTOM TRANSMISSIONS', 'Playlists for<br><span class="accent">every mission.</span>', 'Build a queue for a boss fight, a late-night drive, or absolutely no reason at all.', `<button class="primary-button" data-action="create-playlist">${icon('plus')} New playlist</button>`)}${state.playlists.length ? `<div class="playlist-grid">${state.playlists.map((playlist) => `<button class="playlist-card" data-action="open-playlist" data-id="${esc(playlist.id)}"><span class="atlas-flag">${icon('list')}</span><h3>${esc(playlist.name)}</h3><p>${plural(playlist.count ?? playlist.track_ids?.length ?? 0, 'track')} · Created ${playlist.created_ms ? new Date(playlist.created_ms).toLocaleDateString() : 'recently'}</p></button>`).join('')}</div>` : `<div class="empty-state"><div class="empty-icon">${icon('list')}</div><h2>Create your first transmission.</h2><p>Playlists live on the server, so your custom queues stay with your library.</p><button class="primary-button" data-action="create-playlist">${icon('plus')} New playlist</button></div>`}`;
  }

  function renderPlaylistDetail() {
    const playlist = state.playlists.find((item) => item.id === state.selectedPlaylist);
    if (!playlist) return `<div class="empty-state"><h2>Playlist not found.</h2><button class="secondary-button" data-action="navigate" data-view="playlists">Back to playlists</button></div>`;
    const tracks = (playlist.track_ids || []).map((id) => state.trackMap.get(id)).filter(Boolean);
    return `${pageHeading('CUSTOM TRANSMISSION', esc(playlist.name), `${plural(tracks.length, 'track')} in this queue.`, `<button class="secondary-button" data-action="navigate" data-view="playlists">${icon('list')} All playlists</button><button class="danger-button" data-action="delete-playlist" data-id="${esc(playlist.id)}">${icon('trash')} Delete</button>`)}${tracks.length ? `<div class="hero-actions" style="margin-bottom:18px"><button class="primary-button" data-action="play-track" data-id="${esc(tracks[0].id)}" data-queue="${esc(tracks.map((track) => track.id).join(','))}">${icon('play')} Play playlist</button></div>${trackList(tracks)}` : `<div class="empty-state"><div class="empty-icon">${icon('list')}</div><h2>This playlist is ready for tracks.</h2><p>Use the + button beside any track to add it here.</p><button class="primary-button" data-action="navigate" data-view="library">Browse library</button></div>`}`;
  }

  function settingRow(title, description, control) {
    return `<div class="setting-row"><div class="setting-copy"><strong>${esc(title)}</strong><small>${esc(description)}</small></div><div class="setting-control">${control}</div></div>`;
  }

  function toggleSetting(key, label) {
    return `<label class="toggle" aria-label="${esc(label)}"><input type="checkbox" data-setting="${esc(key)}" ${state.settings[key] ? 'checked' : ''} /><span></span></label>`;
  }

  function renderSettings() {
    const settings = state.settings;
    const dirs = settings.library_dirs || [];
    const stats = state.data?.stats || {};
    return `${pageHeading('SYSTEM CONFIG', 'Tune your<br><span class="accent">cockpit.</span>', 'Make AETHER feel like yours. Changes are saved to your Rust core.')}<div class="settings-grid"><section class="settings-card"><h2>Look & feel</h2><p>Glass, colour and density. Pick your player one aesthetic.</p>${settingRow('Accent colour', 'The colour of your interface, controls and visualizer.', `<div class="swatches">${['cyan', 'violet', 'pink', 'lime', 'orange', 'blue'].map((color) => `<button class="swatch ${settings.accent === color || (!settings.accent && color === 'cyan') ? 'active' : ''}" data-action="set-accent" data-color="${color}" data-color-name="${color}" aria-label="${color} accent"></button>`).join('')}</div>`)}${settingRow('Theme', 'Choose the depth of your glass cockpit.', `<div class="segmented">${['midnight', 'carbon', 'neon'].map((theme) => `<button class="${(settings.theme || 'midnight') === theme ? 'active' : ''}" data-action="set-theme" data-theme-value="${theme}">${theme[0].toUpperCase() + theme.slice(1)}</button>`).join('')}</div>`)}${settingRow('Glass opacity', 'How much light gets through the panels.', `<input class="range-input" type="range" min="35" max="100" value="${Math.round((settings.glass ?? .78) * 100)}" data-setting="glass" data-scale="100" aria-label="Glass opacity" />`)}${settingRow('Density', 'Compact rows fit more music on screen.', `<div class="segmented">${['cozy', 'compact'].map((density) => `<button class="${(settings.density || 'cozy') === density ? 'active' : ''}" data-action="set-density" data-density-value="${density}">${density[0].toUpperCase() + density.slice(1)}</button>`).join('')}</div>`)}</section><section class="settings-card"><h2>Playback</h2><p>Small details for a smoother mission.</p>${settingRow('Autoplay', 'Continue into the next track when one ends.', toggleSetting('autoplay', 'Autoplay'))}${settingRow('Gapless playback', 'Keep the queue moving without a pause.', toggleSetting('gapless', 'Gapless playback'))}${settingRow('Visualizer', 'Choose the motion in the player.', `<select class="input" data-setting="visualizer" style="width:125px"><option value="bars" ${settings.visualizer === 'bars' ? 'selected' : ''}>Bars</option><option value="off" ${settings.visualizer === 'off' ? 'selected' : ''}>Off</option></select>`)}${settingRow('Mute', 'Silence the output without losing your place.', toggleSetting('muted', 'Mute'))}</section></div><div class="settings-grid" style="margin-top:16px"><section class="settings-card"><h2>Music folders</h2><p>These are the roots currently indexed by the Rust core. Launch with another <code>--library</code> flag to add more.</p>${dirs.length ? dirs.map((dir) => `<div class="library-path">${icon('folder')}<span>${esc(dir)}</span></div>`).join('') : '<p class="muted">No folders configured. Start AETHER with <code>--library /path/to/music</code>.</p>'}<div class="form-actions"><button class="secondary-button" data-action="rescan">${icon('refresh')} Rescan folders</button></div></section><section class="settings-card"><h2>Rust core telemetry</h2><p>Dependency-free audio, metadata and HTTP. No black boxes.</p>${settingRow('Indexed', `${plural(stats.tracks || 0, 'track')} across ${plural(stats.albums || 0, 'album')}`, `<span class="badge badge-accent">${icon('check')} ONLINE</span>`)}${settingRow('Coverage', `${plural(stats.languages || 0, 'language')} · ${plural(stats.regions || 0, 'region')}`, `<span class="accent">${formatLongDuration(stats.seconds || 0)}</span>`)}${settingRow('Core version', 'AETHER music core', `<span class="badge">v${esc(state.data?.server?.version || '0.1')}</span>`)}</section></div>`;
  }

  function renderAlbum() {
    const id = state.selectedAlbum;
    const album = state.albumDetails.get(id) || state.albums.find((item) => item.id === id);
    if (!album) return `<div class="empty-state"><div class="empty-icon">${icon('disc')}</div><h2>Loading transmission…</h2>${loadingGrid()}</div>`;
    const tracks = album.tracks || state.tracks.filter((track) => track.album_id === id).sort((a, b) => (a.track_no || 0) - (b.track_no || 0));
    return `<button class="text-button" data-action="navigate" data-view="library" style="margin:15px 0">${icon('arrow')} Back to library</button><section class="album-detail-hero"><img class="detail-cover" src="${esc(album.cover_url)}" alt="${esc(album.title)} cover" /><div class="detail-copy"><div class="eyebrow">${esc(album.genre || 'Release')} // ${esc(album.year || 'Unknown year')}</div><h1>${esc(album.title)}</h1><p class="detail-artist">${esc(album.artist)}</p><div class="detail-meta">${albumBadges(album)}${badge(`${tracks.length} tracks`, 'badge-accent')}${badge(formatMs(album.duration_ms), '')}</div><div class="detail-actions"><button class="primary-button" data-action="play-album" data-id="${esc(album.id)}">${icon('play')} Play album</button><button class="secondary-button" data-action="edit-album" data-id="${esc(album.id)}">${icon('edit')} Edit metadata</button></div></div></section>${sectionHeading('Tracklist', `${plural(tracks.length, 'track')} · ${formatMs(album.duration_ms)}`)}${trackList(tracks, { emptyTitle: 'No tracks in this release.', emptyCopy: 'Rescan the library to refresh this album.' })}`;
  }

  function renderSearch() {
    const query = state.query.trim().toLowerCase();
    if (!query) return `<div class="empty-state"><div class="empty-icon">${icon('search')}</div><h2>Search the whole universe.</h2><p>Try an artist, album, genre, language or region.</p></div>`;
    const matches = (item) => [item.title, item.artist, item.album, item.genre, item.language_name, item.language, item.region_name, item.region, item.composer, item.year].filter(Boolean).join(' ').toLowerCase().includes(query);
    const albums = state.albums.filter(matches);
    const tracks = state.tracks.filter(matches).slice(0, 150);
    return `${pageHeading('SEARCH SIGNALS', `Results for<br><span class="accent">“${esc(state.query.trim())}”</span>`, `${plural(albums.length, 'album')} and ${plural(tracks.length, 'track')} found.`)}${albums.length ? `${sectionHeading('Albums', plural(albums.length, 'release'))}${albumGrid(albums)}` : ''}${tracks.length ? `${sectionHeading('Tracks', plural(tracks.length, 'result'))}${trackList(tracks)}` : ''}${!albums.length && !tracks.length ? `<div class="empty-state"><div class="empty-icon">${icon('search')}</div><h2>No signals found.</h2><p>Try a shorter search or explore the language and region atlases.</p><button class="secondary-button" data-action="navigate" data-view="library">Browse library</button></div>` : ''}`;
  }

  function render() {
    hydrateIcons();
    $$('.nav-item').forEach((item) => item.classList.toggle('active', item.dataset.view === state.view || (state.view === 'album' && item.dataset.view === 'library') || (state.view === 'playlist' && item.dataset.view === 'playlists')));
    $('#favorite-count').textContent = String(state.favorites.size);
    updateScanUI();
    updatePlayer();
    if (!state.data) {
      view.innerHTML = `<div class="empty-state"><div class="empty-icon">${icon('refresh')}</div><h2>Waking up the Rust core…</h2><p>Loading your library and tuning the glass.</p></div>`;
      return;
    }
    const renderers = {
      discover: renderDiscover,
      library: renderLibrary,
      artists: renderArtists,
      languages: renderLanguages,
      regions: renderRegions,
      favorites: renderFavorites,
      playlists: renderPlaylists,
      playlist: renderPlaylistDetail,
      settings: renderSettings,
      album: renderAlbum,
      search: renderSearch
    };
    view.innerHTML = (renderers[state.view] || renderDiscover)();
    hydrateIcons(view);
  }

  function navigate(nextView) {
    window.clearTimeout(state.searchTimer);
    state.view = nextView;
    state.query = '';
    const search = $('#global-search');
    if (search) search.value = '';
    closeMobileNav();
    closeModal();
    render();
    window.scrollTo({ top: 0, behavior: 'smooth' });
  }

  async function openAlbum(id) {
    state.selectedAlbum = id;
    state.view = 'album';
    state.loadingAlbum = true;
    render();
    try {
      const detail = await api(`/api/albums/${encodeURIComponent(id)}`);
      state.albumDetails.set(id, detail);
      const index = state.albums.findIndex((album) => album.id === id);
      if (index >= 0) state.albums[index] = { ...state.albums[index], ...detail };
      (detail.tracks || []).forEach((track) => {
        state.trackMap.set(track.id, track);
        if (!state.tracks.some((item) => item.id === track.id)) state.tracks.push(track);
      });
    } catch (error) {
      toast(`Could not open album: ${error.message}`, true);
    } finally {
      state.loadingAlbum = false;
      if (state.view === 'album' && state.selectedAlbum === id) render();
    }
  }

  function getAlbumTracks(id) {
    const detail = state.albumDetails.get(id);
    if (detail?.tracks?.length) return detail.tracks;
    return state.tracks.filter((track) => track.album_id === id).sort((a, b) => (a.disc_no || 0) - (b.disc_no || 0) || (a.track_no || 0) - (b.track_no || 0) || a.title.localeCompare(b.title));
  }

  async function playAlbum(id) {
    let tracks = getAlbumTracks(id);
    if (!tracks.length) {
      try {
        const detail = await api(`/api/albums/${encodeURIComponent(id)}`);
        state.albumDetails.set(id, detail);
        tracks = detail.tracks || [];
      } catch (error) {
        toast(`Could not load album: ${error.message}`, true);
        return;
      }
    }
    if (!tracks.length) return toast('This album has no playable tracks.', true);
    playTrack(tracks[0], tracks);
  }

  function playTrack(track, queue = []) {
    if (!track) return;
    if (queue.length) state.queue = queue;
    if (!state.queue.some((item) => item.id === track.id)) state.queue = [track];
    state.queueIndex = Math.max(0, state.queue.findIndex((item) => item.id === track.id));
    state.current = track;
    audio.src = track.stream_url;
    audio.volume = Math.max(0, Math.min(1, Number(state.settings.volume ?? .8)));
    audio.muted = Boolean(state.settings.muted);
    ensureAudioGraph();
    const promise = audio.play();
    if (promise?.catch) promise.catch((error) => {
      state.isPlaying = false;
      updatePlayer();
      if (error.name !== 'AbortError') toast(`Playback could not start: ${error.message}`, true);
    });
    markPlayed(track);
    updatePlayer();
  }

  function markPlayed(track) {
    state.recents = [track.id, ...state.recents.filter((id) => id !== track.id)].slice(0, 60);
    state.playCounts[track.id] = (state.playCounts[track.id] || 0) + 1;
    track.play_count = state.playCounts[track.id];
    api(`/api/tracks/${encodeURIComponent(track.id)}/played`, { method: 'POST', body: {} }).catch(() => {});
  }

  function togglePlay() {
    if (!state.current) {
      const first = state.tracks[0] || (state.albums[0] ? getAlbumTracks(state.albums[0].id)[0] : null);
      if (first) playTrack(first, state.tracks.length ? state.tracks : undefined);
      else toast('Scan a library first, then press play.', true);
      return;
    }
    if (audio.paused) {
      ensureAudioGraph();
      audio.play().catch((error) => toast(error.message, true));
    } else audio.pause();
  }

  function nextTrack(auto = false) {
    if (!state.queue.length) return;
    if (state.repeat === 'one' && auto) {
      audio.currentTime = 0;
      audio.play().catch(() => {});
      return;
    }
    let index;
    if (state.shuffle && state.queue.length > 1) {
      do { index = Math.floor(Math.random() * state.queue.length); } while (index === state.queueIndex);
    } else {
      index = state.queueIndex + 1;
      if (index >= state.queue.length) {
        if (state.repeat === 'all' || !auto) index = 0;
        else { audio.pause(); return; }
      }
    }
    state.queueIndex = index;
    playTrack(state.queue[index], state.queue);
  }

  function previousTrack() {
    if (!state.queue.length) return;
    if (audio.currentTime > 3) { audio.currentTime = 0; return; }
    const index = (state.queueIndex - 1 + state.queue.length) % state.queue.length;
    state.queueIndex = index;
    playTrack(state.queue[index], state.queue);
  }

  async function toggleFavorite(id) {
    const trackId = id || state.current?.id;
    if (!trackId) return;
    const next = !state.favorites.has(trackId);
    if (next) state.favorites.add(trackId); else state.favorites.delete(trackId);
    state.tracks.forEach((track) => { if (track.id === trackId) track.favorite = next; });
    if (state.current?.id === trackId) state.current.favorite = next;
    state.albumDetails.forEach((album) => (album.tracks || []).forEach((track) => { if (track.id === trackId) track.favorite = next; }));
    render();
    try {
      await api(`/api/tracks/${encodeURIComponent(trackId)}/favorite`, { method: 'POST', body: { value: next } });
      toast(next ? 'Added to your stash.' : 'Removed from your stash.');
    } catch (error) {
      if (next) state.favorites.delete(trackId); else state.favorites.add(trackId);
      render();
      toast(error.message, true);
    }
  }

  function updatePlayer() {
    const current = state.current;
    const playButton = $('#play-button');
    playButton.disabled = !current && !state.tracks.length && !state.albums.length;
    playButton.classList.toggle('playing', state.isPlaying);
    playButton.innerHTML = icon(state.isPlaying ? 'pause' : 'play');
    playButton.setAttribute('aria-label', state.isPlaying ? 'Pause' : 'Play');
    $('#player-title').textContent = current?.title || 'Select a track';
    $('#player-artist').textContent = current?.artist || 'Your next world is loading';
    if (current) $('#player-cover').src = current.cover_url;
    const favoriteButton = $('#player-favorite');
    favoriteButton.disabled = !current;
    favoriteButton.classList.toggle('active', Boolean(current && state.favorites.has(current.id)));
    $('#shuffle-button').classList.toggle('active', state.shuffle);
    $('#repeat-button').classList.toggle('active', state.repeat !== 'off');
    $('#repeat-badge').textContent = state.repeat === 'one' ? '1' : '';
    $('#seek').disabled = !current;
    $('#mute-button').innerHTML = icon(audio.muted || audio.volume === 0 ? 'mute' : 'volume');
    $('#volume').value = String(Math.round((audio.muted ? 0 : audio.volume) * 100));
    if (current) document.title = `${current.title} · ${current.artist} // AETHER`;
    else document.title = 'AETHER // Music Core';
  }

  function updateProgress() {
    const duration = Number.isFinite(audio.duration) && audio.duration > 0 ? audio.duration : (state.current?.duration_ms || 0) / 1000;
    $('#current-time').textContent = formatSeconds(audio.currentTime);
    $('#duration').textContent = formatSeconds(duration);
    $('#seek').value = duration ? String(Math.min(1000, Math.round((audio.currentTime / duration) * 1000))) : '0';
  }

  function updateScanUI() {
    const running = Boolean(state.scan?.running);
    const button = $('#scan-button');
    button.classList.toggle('scanning', running);
    $('#scan-label').textContent = running ? 'Scanning…' : 'Scan library';
  }

  function watchScan() {
    if (state.scanTimer || !state.scan?.running) return;
    state.scanTimer = window.setInterval(async () => {
      try {
        const status = await api('/api/status');
        const wasRunning = state.scan?.running;
        state.scan = status.scan;
        updateScanUI();
        if (wasRunning && !state.scan.running) {
          window.clearInterval(state.scanTimer);
          state.scanTimer = null;
          toast(`Library indexed: ${status.tracks} tracks across ${status.albums} albums.`);
          await refresh();
        }
      } catch (_) { /* The next poll will retry. */ }
    }, 900);
  }

  async function rescan() {
    try {
      await api('/api/rescan', { method: 'POST', body: {} });
      state.scan = { ...(state.scan || {}), running: true };
      updateScanUI();
      toast('Rust core started a fresh scan.');
      watchScan();
      if (!state.scanTimer) {
        state.scanTimer = window.setInterval(async () => {
          try {
            const status = await api('/api/status');
            state.scan = status.scan;
            updateScanUI();
            if (!state.scan.running) {
              window.clearInterval(state.scanTimer);
              state.scanTimer = null;
              await refresh();
              toast('Library scan complete.');
            }
          } catch (_) {}
        }, 900);
      }
    } catch (error) { toast(error.message, true); }
  }

  function modalShell(title, subtitle, body) {
    return `<div class="modal-backdrop"><section class="modal" role="dialog" aria-modal="true" aria-label="${esc(title)}"><div class="modal-header"><div><h2>${esc(title)}</h2><p>${esc(subtitle)}</p></div><button class="icon-button modal-close" data-action="close-modal" aria-label="Close">${icon('close')}</button></div>${body}</section></div>`;
  }

  function openModal(content) {
    modalRoot.innerHTML = content;
    hydrateIcons(modalRoot);
    const first = $('input, select, button', modalRoot);
    if (first) window.setTimeout(() => first.focus(), 30);
  }

  function closeModal() { modalRoot.innerHTML = ''; }

  function openAlbumEdit(id) {
    const album = state.albumDetails.get(id) || state.albums.find((item) => item.id === id);
    if (!album) return;
    const languages = state.server.languages || [];
    const regions = state.server.regions || [];
    const languageOptions = languages.map((lang) => `<option value="${esc(lang.code)}" ${album.language === lang.code ? 'selected' : ''}>${esc(lang.flag)} ${esc(lang.name)} (${esc(lang.native)})</option>`).join('');
    const regionOptions = regions.map((region) => `<option value="${esc(region.key)}" ${album.region === region.key ? 'selected' : ''}>${esc(region.flag)} ${esc(region.name)}</option>`).join('');
    openModal(modalShell('Edit release metadata', 'Correct the album without touching the original audio files.', `<form data-form="album-edit" data-id="${esc(id)}"><div class="form-grid"><div class="form-field full"><label>Album title</label><input class="input" name="title" value="${esc(album.title)}" required /></div><div class="form-field"><label>Artist</label><input class="input" name="artist" value="${esc(album.artist)}" /></div><div class="form-field"><label>Genre</label><input class="input" name="genre" value="${esc(album.genre)}" /></div><div class="form-field"><label>Year</label><input class="input" name="year" type="number" min="1900" max="2100" value="${esc(album.year || '')}" /></div><div class="form-field"><label>Language</label><select class="input" name="language">${languageOptions || `<option value="${esc(album.language)}">${esc(album.language_name || album.language)}</option>`}</select></div><div class="form-field full"><label>Region</label><select class="input" name="region">${regionOptions || `<option value="${esc(album.region)}">${esc(album.region_name || album.region)}</option>`}</select></div></div><div class="form-actions"><button type="button" class="secondary-button" data-action="close-modal">Cancel</button><button type="submit" class="primary-button">${icon('check')} Save metadata</button></div></form>`));
  }

  function openPlaylistCreate(trackId = '') {
    openModal(modalShell('New playlist', 'Give your next mission a name.', `<form data-form="create-playlist" data-track="${esc(trackId)}"><div class="form-field"><label>Playlist name</label><input class="input" name="name" placeholder="Late night boss fight" required maxlength="80" /></div><div class="form-actions"><button type="button" class="secondary-button" data-action="close-modal">Cancel</button><button type="submit" class="primary-button">${icon('plus')} Create playlist</button></div></form>`));
  }

  function openAddToPlaylist(trackId) {
    const track = state.trackMap.get(trackId);
    if (!track) return;
    const body = `${state.playlists.length ? state.playlists.map((playlist) => `<button class="playlist-pick" data-action="add-to-playlist" data-playlist="${esc(playlist.id)}" data-track="${esc(trackId)}"><span class="atlas-flag">${icon('list')}</span><span><strong>${esc(playlist.name)}</strong><small>${plural(playlist.track_ids?.length || 0, 'track')}</small></span></button>`).join('') : '<p class="muted">No playlists yet. Create one below.</p>'}<form class="new-playlist-inline" data-form="create-playlist" data-track="${esc(trackId)}"><input class="input" name="name" placeholder="Or create a new playlist" required maxlength="80" /><button class="primary-button small-button" type="submit">${icon('plus')} Create</button></form>`;
    openModal(modalShell('Add to playlist', `Queue “${track.title}” into a transmission.`, body));
  }

  function openQueue() {
    if (!state.queue.length) return toast('Play an album or track to build a queue.');
    const body = `<div class="queue-list">${state.queue.map((track, index) => `<button class="queue-item ${index === state.queueIndex ? 'active' : ''}" data-action="play-queue-index" data-index="${index}"><img src="${esc(track.cover_url)}" alt="" /><span class="queue-item-copy"><strong>${esc(track.title)}</strong><small>${esc(track.artist)}</small></span><span>${index === state.queueIndex ? 'NOW' : formatMs(track.duration_ms)}</span></button>`).join('')}</div>`;
    openModal(modalShell('Up next', `${plural(state.queue.length, 'track')} in the current queue.`, body));
  }

  async function saveSettings(patch, shouldRender = false) {
    state.settings = { ...state.settings, ...patch };
    applySettings();
    try {
      const saved = await api('/api/settings', { method: 'PUT', body: patch });
      state.settings = saved;
      applySettings();
      if (shouldRender) render();
    } catch (error) { toast(`Could not save settings: ${error.message}`, true); }
  }

  async function handleAction(action, element) {
    const id = element.dataset.id;
    switch (action) {
      case 'navigate': navigate(element.dataset.view); break;
      case 'retry': refresh(); break;
      case 'toggle-mobile-nav': $('.sidebar').classList.toggle('open'); $('.mobile-scrim').classList.toggle('visible'); break;
      case 'rescan': rescan(); break;
      case 'open-album': openAlbum(id); break;
      case 'play-album': playAlbum(id); break;
      case 'play-track': {
        const track = state.trackMap.get(id) || state.current;
        const queue = (element.dataset.queue || '').split(',').filter(Boolean).map((trackId) => state.trackMap.get(trackId)).filter(Boolean);
        if (track) playTrack(track, queue);
        break;
      }
      case 'toggle-play': togglePlay(); break;
      case 'previous': previousTrack(); break;
      case 'next': nextTrack(); break;
      case 'toggle-shuffle': state.shuffle = !state.shuffle; updatePlayer(); toast(state.shuffle ? 'Shuffle engaged.' : 'Shuffle disengaged.'); break;
      case 'cycle-repeat': state.repeat = state.repeat === 'off' ? 'all' : state.repeat === 'all' ? 'one' : 'off'; updatePlayer(); toast(state.repeat === 'off' ? 'Repeat off.' : state.repeat === 'all' ? 'Repeat queue.' : 'Repeat one track.'); break;
      case 'toggle-favorite': toggleFavorite(id); break;
      case 'toggle-mute': await saveSettings({ muted: !audio.muted }); updatePlayer(); break;
      case 'clear-filters': state.filters = { language: 'all', region: 'all', genre: 'all', artist: 'all', sort: 'recent' }; render(); break;
      case 'filter-language': state.filters = { ...state.filters, language: element.dataset.code, region: 'all', artist: 'all' }; state.view = 'library'; render(); window.scrollTo({ top: 0, behavior: 'smooth' }); break;
      case 'filter-region': state.filters = { ...state.filters, region: element.dataset.key, language: 'all', artist: 'all' }; state.view = 'library'; render(); window.scrollTo({ top: 0, behavior: 'smooth' }); break;
      case 'filter-artist': state.filters = { ...state.filters, artist: element.dataset.name, language: 'all', region: 'all' }; state.view = 'library'; render(); window.scrollTo({ top: 0, behavior: 'smooth' }); break;
      case 'edit-album': openAlbumEdit(id); break;
      case 'create-playlist': openPlaylistCreate(); break;
      case 'add-playlist': openAddToPlaylist(id); break;
      case 'add-to-playlist': {
        const playlist = state.playlists.find((item) => item.id === element.dataset.playlist);
        const trackId = element.dataset.track;
        if (!playlist || !trackId) break;
        if ((playlist.track_ids || []).includes(trackId)) { toast('That track is already in this playlist.'); closeModal(); break; }
        try {
          await api(`/api/playlists/${encodeURIComponent(playlist.id)}`, { method: 'PUT', body: { track_ids: [...(playlist.track_ids || []), trackId] } });
          closeModal(); await refresh(); toast(`Added to ${playlist.name}.`);
        } catch (error) { toast(error.message, true); }
        break;
      }
      case 'open-playlist': state.selectedPlaylist = id; state.view = 'playlist'; render(); break;
      case 'delete-playlist': if (window.confirm('Delete this playlist? Your music will not be affected.')) { try { await api(`/api/playlists/${encodeURIComponent(id)}`, { method: 'DELETE' }); state.view = 'playlists'; await refresh(); toast('Playlist deleted.'); } catch (error) { toast(error.message, true); } } break;
      case 'play-queue-index': { const index = Number(element.dataset.index); closeModal(); if (state.queue[index]) playTrack(state.queue[index], state.queue); break; }
      case 'show-queue': openQueue(); break;
      case 'set-accent': saveSettings({ accent: element.dataset.color }, true); break;
      case 'set-theme': saveSettings({ theme: element.dataset.themeValue }, true); break;
      case 'set-density': saveSettings({ density: element.dataset.densityValue }, true); break;
      case 'close-modal': closeModal(); break;
      default: break;
    }
  }

  document.addEventListener('click', (event) => {
    if (event.target.classList?.contains('modal-backdrop')) { closeModal(); return; }
    const element = event.target.closest('[data-action]');
    if (!element) return;
    event.preventDefault();
    handleAction(element.dataset.action, element).catch((error) => toast(error.message, true));
  });

  document.addEventListener('keydown', (event) => {
    if (event.key === 'Escape') { closeModal(); closeMobileNav(); }
    if (event.key === '/' && !['INPUT', 'TEXTAREA', 'SELECT'].includes(document.activeElement?.tagName)) {
      event.preventDefault(); $('#global-search').focus();
    }
    if ((event.key === 'Enter' || event.key === ' ') && event.target.matches('[data-action="open-album"], [data-action="play-track"]')) {
      event.preventDefault(); event.target.click();
    }
    if (event.code === 'Space' && !['INPUT', 'TEXTAREA', 'SELECT', 'BUTTON'].includes(document.activeElement?.tagName) && state.current) {
      event.preventDefault(); togglePlay();
    }
  });

  document.addEventListener('input', (event) => {
    const element = event.target;
    if (element.id === 'global-search') {
      window.clearTimeout(state.searchTimer);
      state.searchTimer = window.setTimeout(() => {
        state.query = element.value;
        state.view = element.value.trim() ? 'search' : 'discover';
        render();
      }, 100);
    }
    if (element.id === 'seek' && state.current && Number.isFinite(audio.duration)) {
      const duration = audio.duration;
      audio.currentTime = (Number(element.value) / 1000) * duration;
      updateProgress();
    }
    if (element.id === 'volume') {
      const volume = Number(element.value) / 100;
      audio.volume = volume;
      audio.muted = false;
      state.settings.volume = volume;
      if (volume > 0) state.lastVolume = volume;
      updatePlayer();
    }
    if (element.dataset.setting === 'glass') {
      document.documentElement.style.setProperty('--glass-opacity', String(Number(element.value) / 100));
    }
  });

  document.addEventListener('change', (event) => {
    const element = event.target;
    if (element.dataset.filter) {
      state.filters[element.dataset.filter] = element.value;
      render();
    }
    if (element.id === 'volume') saveSettings({ volume: Number(element.value) / 100, muted: false });
    if (element.dataset.setting && element.dataset.setting !== 'glass') {
      const key = element.dataset.setting;
      let value = element.type === 'checkbox' ? element.checked : element.value;
      if (key === 'glass') value = Number(element.value) / 100;
      saveSettings({ [key]: value }, key === 'visualizer' || key === 'muted');
      if (key === 'muted') updatePlayer();
    }
    if (element.dataset.setting === 'glass') saveSettings({ glass: Number(element.value) / 100 });
  });

  document.addEventListener('submit', async (event) => {
    const form = event.target.closest('form[data-form]');
    if (!form) return;
    event.preventDefault();
    const data = new FormData(form);
    try {
      if (form.dataset.form === 'album-edit') {
        const payload = { title: data.get('title'), artist: data.get('artist'), genre: data.get('genre'), year: Number(data.get('year')) || 0, language: data.get('language'), region: data.get('region') };
        if (!payload.year) delete payload.year;
        await api(`/api/albums/${encodeURIComponent(form.dataset.id)}/edit`, { method: 'POST', body: payload });
        closeModal(); await refresh(); toast('Release metadata updated.');
      } else if (form.dataset.form === 'create-playlist') {
        const trackIds = form.dataset.track ? [form.dataset.track] : [];
        const result = await api('/api/playlists', { method: 'POST', body: { name: data.get('name'), track_ids: trackIds } });
        closeModal(); await refresh();
        if (result?.id) { state.selectedPlaylist = result.id; state.view = 'playlist'; render(); }
        toast('Playlist created.');
      }
    } catch (error) { toast(error.message, true); }
  });

  audio.addEventListener('play', () => { state.isPlaying = true; updatePlayer(); });
  audio.addEventListener('pause', () => { state.isPlaying = false; updatePlayer(); });
  audio.addEventListener('timeupdate', updateProgress);
  audio.addEventListener('loadedmetadata', updateProgress);
  audio.addEventListener('durationchange', updateProgress);
  audio.addEventListener('ended', () => { if (state.settings.autoplay !== false) nextTrack(true); else { state.isPlaying = false; updatePlayer(); } });
  audio.addEventListener('error', () => { if (state.current) toast('This audio file could not be played by your browser.', true); });

  function closeMobileNav() { $('.sidebar').classList.remove('open'); $('.mobile-scrim').classList.remove('visible'); }

  // Optional Web Audio analyser. If a browser declines it, the canvas falls
  // back to a lightweight rhythmic animation and playback keeps working.
  let audioContext = null;
  let analyser = null;
  let sourceNode = null;
  function ensureAudioGraph() {
    if (analyser || !window.AudioContext && !window.webkitAudioContext) return;
    try {
      const Context = window.AudioContext || window.webkitAudioContext;
      audioContext = new Context();
      sourceNode = audioContext.createMediaElementSource(audio);
      analyser = audioContext.createAnalyser();
      analyser.fftSize = 64;
      analyser.smoothingTimeConstant = .78;
      sourceNode.connect(analyser);
      analyser.connect(audioContext.destination);
      audioContext.resume().catch(() => {});
    } catch (_) { analyser = null; }
  }

  const canvas = $('#visualizer');
  const context = canvas.getContext('2d');
  const frequencies = new Uint8Array(32);
  function drawVisualizer(time) {
    requestAnimationFrame(drawVisualizer);
    if (state.settings.visualizer === 'off') { context.clearRect(0, 0, canvas.width, canvas.height); return; }
    const width = canvas.width;
    const height = canvas.height;
    context.clearRect(0, 0, width, height);
    if (analyser && state.isPlaying) analyser.getByteFrequencyData(frequencies);
    const accent = getComputedStyle(document.documentElement).getPropertyValue('--accent').trim() || '#54e8ff';
    context.fillStyle = accent;
    const bars = 22;
    const gap = 3;
    const barWidth = (width - gap * (bars - 1)) / bars;
    for (let index = 0; index < bars; index += 1) {
      const wave = state.isPlaying ? (Math.sin(time / 170 + index * .7) + Math.sin(time / 290 + index * 1.9) + 2) / 4 : .07;
      const value = analyser && state.isPlaying ? frequencies[index % frequencies.length] / 255 : wave;
      const barHeight = Math.max(2, value * height * .9);
      context.globalAlpha = state.isPlaying ? .35 + value * .65 : .2;
      context.fillRect(index * (barWidth + gap), height - barHeight, barWidth, barHeight);
    }
    context.globalAlpha = 1;
  }
  requestAnimationFrame(drawVisualizer);

  hydrateIcons();
  applySettings();
  refresh();
})();
