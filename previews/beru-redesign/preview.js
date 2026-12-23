const iconPaths = {
  music: 'M9 18V5l12-2v13M9 18a3 2.5 0 1 1-6 0 3 2.5 0 0 1 6 0Zm12-2a3 2.5 0 1 1-6 0 3 2.5 0 0 1 6 0ZM9 9l12-2',
  sound: 'M3 9h4l5-4v14l-5-4H3zM15 8a6 6 0 0 1 0 8m3-11a10 10 0 0 1 0 14',
  tools: 'M4 4h6v6H4zm10 0h6v6h-6zM4 14h6v6H4zm10 0h6v6h-6z',
  battery: 'M3 6h17v12H3zm19 4v4m-9-6-4 5h4l-2 3',
  pin: 'M8 3h8l-1 7 3 3v2H6v-2l3-3-1-7Zm4 12v6',
  settings: 'M4 7h16M4 17h16M8 4v6m8 4v6',
  mixer: 'M5 4v7m0 4v5m7-16v3m0 4v9m7-16v10m0 4v2M3 11h4v4H3zm7-4h4v4h-4zm7 7h4v4h-4z',
  chip: 'M7 7h10v10H7zm3-4v4m4-4v4m-4 10v4m4-4v4M3 10h4m-4 4h4m10-4h4m-4 4h4',
  memory: 'M3 7h18v10H3zm4 3v4m5-4v4m5-4v4m-10 3v3m5-3v3m5-3v3',
  headphones: 'M4 13v-2a8 8 0 0 1 16 0v2M4 13h4v7H6a2 2 0 0 1-2-2zm16 0h-4v7h2a2 2 0 0 0 2-2z',
  mouse: 'M6 9a6 6 0 0 1 12 0v6a6 6 0 0 1-12 0zm6-3v4',
  external: 'M13 4h7v7m0-7-9 9m8 1v6H4V5h6',
  arrowDown: 'M12 4v16m-5-5 5 5 5-5',
  arrowUp: 'M12 20V4m-5 5 5-5 5 5',
  close: 'm6 6 12 12M6 18 18 6',
  previous: 'm18 5-10 7 10 7V5ZM5 5v14',
  next: 'm6 5 10 7-10 7V5Zm13 0v14',
  pause: 'M9 5v14m6-14v14',
  play: 'm9 5 11 7-11 7Z',
  wifi: 'M4 9a12 12 0 0 1 16 0M7 12a8 8 0 0 1 10 0m-7 3a3 3 0 0 1 4 0m-2 4h.01',
  bluetooth: 'M7 7l10 10-5 4V3l5 4L7 17',
  network: 'M8 20V4m-4 4 4-4 4 4m4-4v16m-4-4 4 4 4-4',
  system: 'M2 12h5l3-7 4 14 3-7h5',
  clipboard: 'M9 5H5v16h14V5h-4M9 3h6v4H9z',
  focus: 'M9 3h6m-3 5v5l3 2m5-2a8 8 0 1 1-16 0 8 8 0 0 1 16 0Z',
  calculator: 'M6 3h12v18H6zm2 4h8m-8 4h1m3 0h1m3 0h.01M8 15h1m3 0h1m3 0h.01M8 18h1m3 0h1m3 0h.01',
  quick: 'm13 2-8 12h6l-1 8 9-12h-6l1-8Z',
  moon: 'M20.8 15.4A8.7 8.7 0 0 1 8.6 3.2 9.2 9.2 0 1 0 20.8 15.4Z',
  brightness: 'M12 7a5 5 0 1 1 0 10 5 5 0 0 1 0-10Zm0-5v2m0 16v2M2 12h2m16 0h2M5 5l1.5 1.5m11 11L19 19m0-14-1.5 1.5m-11 11L5 19',
  expand: 'M9 4H4v5m11-5h5v5m0 6v5h-5M4 15v5h5',
  down: 'm6 9 6 6 6-6',
  up: 'm6 15 6-6 6 6',
  backspace: 'M8 5h13v14H8l-6-7zM12 9l6 6m0-6-6 6',
  browser: 'M22 12a10 10 0 1 1-20 0 10 10 0 0 1 20 0ZM2 12h20M12 2a17 17 0 0 1 0 20 17 17 0 0 1 0-20Z',
  streaming: 'M4 9c5-3 11-3 16 0M6 13c4-2 8-2 12 0m-10 4c3-1 5-1 8 0',
}
const icon = (name, size = 15) => `<svg class="icon" width="${size}" height="${size}" viewBox="0 0 24 24" aria-hidden="true" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><path d="${iconPaths[name]}"/></svg>`
const mark = '<img class="mark" src="../../src/assets/beru.svg" alt="BERU">'
const wave = '<svg class="wave" viewBox="0 0 64 18" aria-hidden="true"><path d="M1 10C8 10 9 5 16 5S25 14 32 14 41 4 48 4 56 10 63 10" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"/></svg>'
const pages = {
  idle: ['Idle glow','system','A thin glow stays flush with the top edge. Click it to open the notch.'],
  pill: ['Playback pill','music','A brief, attached strip for a track change. Open Music or pause from the strip.'],
  mini: ['Hover preview','expand','A compact player attached to the edge, with just enough room to glance and act.'],
  media: ['Media player','music','Artwork, source badge, and track details above a thin seek bar and centered playback controls.'],
  display: ['Sound & display','sound','Switch output and adjust volume or brightness in the same view.'],
  mixer: ['App mixer','mixer','Adjust or mute individual apps without changing the system volume.'],
  wifi: ['Wi-Fi','wifi','See the active connection and nearby networks in a short list.'],
  bluetooth: ['Bluetooth','bluetooth','Check paired devices and battery levels where available.'],
  network: ['Network','network','Read upload and download rates side by side.'],
  system: ['System','system','CPU, RAM and GPU are readable at a glance.'],
  clipboard: ['Clipboard','clipboard','Find, copy or pin recent items from one list.'],
  focus: ['Focus timer','focus','Start, pause or reset your timer. Focus and break lengths are close by.'],
  calculator: ['Calculator','calculator','A clear result above a compact keypad, with operators easy to spot.'],
  quick: ['Quick actions','quick','Open Windows Do Not Disturb settings and jump to frequently used views.'],
  'volume-hud': ['Volume flyout','sound','A slim volume indicator uses the same attached silhouette.'],
  'brightness-hud': ['Brightness flyout','brightness','Brightness uses the same format, with its own icon and value.'],
  notch: ['Notch','expand','Adjust hover, panel dimensions and fullscreen behavior.'],
  appearance: ['Appearance','settings','Adjust the theme and see Music gradient use the steady album color.'],
  glow: ['Audio glow','brightness','Preview the existing color modes and connected glow styles.'],
  modules: ['Modules','tools','Enable or reorder modules. Scrolling and side dots follow this order.'],
}
const moduleOrder = ['media','system','network','quick','display','clipboard','mixer','bluetooth','focus','calculator','wifi']
const settingsPages = ['notch','appearance','glow','modules']
const screenGroups = { 'Notch states': ['idle','pill','mini'], Modules: moduleOrder, 'Level flyouts': ['volume-hud','brightness-hud'], Settings: settingsPages }
const tracks = [
  { source:'Browser', title:'Raya - Slowed', artist:'Zericxxn', album:'Raya (Versions)', duration:109, position:9, accent:'#ffa59d', tint:'#63262c', sky:'#df544e', ground:'#501b20', art:'red' },
  { source:'Spotify', title:'Midnight City', artist:'M83', album:'Hurry Up, We’re Dreaming', duration:243, position:102, accent:'#f7bf77', tint:'#74441e', sky:'#f4b45a', ground:'#794623', art:'landscape' },
]
const initial = () => ({
  track:0, playing:true, position:tracks[0].position, pin:false, volume:64, brightness:72,
  spotify:70, browser:43, muted:{}, wifi:true, scanned:false, wifiName:'Studio Wi-Fi',
  mouse:true, clips:[{text:'Meeting notes and next steps',pinned:true},{text:'Share the BERU preview',pinned:false},{text:'Weekly focus plan',pinned:false}],
  focus:25, rest:5, seconds:25 * 60, timer:false, phase:'Focus', expression:'',
  output:'Speakers', theme:'Dark', background:'Music gradient', start:'#161419', accent:'#f7bf77',
  end:'#422b3c', radius:22, opacity:100, blur:22, hover:150, hoverWidth:200, width:620, height:280, fullscreen:true,
  glowMode:'Music gradient', glowStyle:'Wave', intensity:90, spread:100, glowBlur:60, reactive:true,
  glowColor:'#f7bf77', sensitivity:100, syncColor:true,
  modules:moduleOrder.map(id => ({id,enabled:true})),
})
let state = initial()
let current = Object.hasOwn(pages, location.hash.slice(1)) ? location.hash.slice(1) : 'media'
let feedbackTimeout
const $ = (selector) => document.querySelector(selector)
const overview = new URLSearchParams(location.search).has('overview')
const time = (seconds) => `${Math.floor(seconds / 60)}:${String(Math.floor(seconds % 60)).padStart(2,'0')}`
const escapeText = (text) => String(text).replace(/[&<>"']/g, c => ({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]))
const iconButton = (name, label, action, cls = '') => `<button type="button" class="icon-btn ${cls}" data-action="${action}" title="${label}" aria-label="${label}"${action==='pin' ? ` aria-pressed="${state.pin}"` : ''}>${icon(name, 16)}</button>`
const small = (action, label, emphasized = false) => `<button type="button" class="small${emphasized?' strong':''}" data-action="${action}">${label}</button>`
const title = (name, actions = '') => `<div class="view-title"><h3>${name}</h3>${actions}</div>`
const slider = (key, label, iconName) => `<label class="slider"><span>${icon(iconName,14)}${label}</span><input type="range" min="0" max="100" data-field="${key}" value="${state[key]}" style="--fill:${state[key]}%"><output>${state[key]}%</output></label>`
const options = (items, value) => items.map(item => `<option${item===value?' selected':''}>${item}</option>`).join('')
const select = (key, label, items, cls='') => `<select class="select ${cls}" data-field="${key}" aria-label="${label}">${options(items,state[key])}</select>`
const battery = `<span class="battery" aria-label="Battery 82%, charging">${icon('battery',15)}<span>82%</span></span>`
const track = () => tracks[state.track]
function album() {
  const { sky, ground, art } = track()
  const artwork = art==='red'
    ? '<path d="M-4 71C2 42 13 24 30 13S64 1 86 8M-6 83C7 52 24 39 38 32s30-9 50-4M21 84c8-27 19-39 34-48s26-6 31 0" fill="none" stroke="#f08d83" stroke-opacity=".52" stroke-width="2"/><ellipse cx="42" cy="43" rx="16" ry="25" fill="#120e16" transform="rotate(29 42 43)"/><path d="M8 67C21 54 49 21 70 8M15 79C33 72 71 39 77 19" fill="none" stroke="#fa7061" stroke-width="4" stroke-linecap="round"/>'
    : `<circle cx="52" cy="30" r="12" fill="#ffe4b4"/><path d="M0 59l26-20 13 11 13-5 28 16v19H0Z" fill="${ground}"/><path d="M0 67l20-12 20 10 23-9 17 8v16H0Z" fill="#281d24"/><path d="M0 73l23-6 17 8 20-5 20 3v7H0Z" fill="#12131b"/>`
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 80 80"><defs><linearGradient id="sky" x2="0" y2="1"><stop stop-color="${ground}"/><stop offset="1" stop-color="${sky}"/></linearGradient></defs><rect width="80" height="80" fill="url(#sky)"/>${artwork}</svg>`
  return `<img class="album" alt="" src="data:image/svg+xml,${encodeURIComponent(svg)}">`
}
const trackCopy = (expanded = false) => `<div class="media-copy"><h3>${track().title}</h3><p>${track().artist}</p>${expanded ? `<p class="album-name">${track().album}</p>` : ''}</div>`
const togglePlayback = (cls = '') => iconButton(state.playing ? 'pause' : 'play', state.playing ? 'Pause' : 'Play', 'playback', cls)
function media() {
  const song = track()
  return `<section class="media-page" aria-label="Music player">
    <div class="media-summary"><div class="cover-with-source">${album()}
      <label class="source-badge" data-source="${song.source.toLowerCase()}" title="Media source · ${song.source}">${icon(song.source==='Browser'?'browser':'streaming',12)}
        <select aria-label="Media source" data-field="track">${tracks.map((entry, index) => `<option value="${index}"${index===state.track?' selected':''}>${entry.source}</option>`).join('')}</select>
      </label></div>${trackCopy(true)}${wave}
    </div>
    <label class="seek"><time>${time(state.position)}</time><input type="range" min="0" max="${song.duration}" value="${state.position}" aria-label="Playback position" data-field="position" style="--fill:${state.position / song.duration * 100}%"><time aria-label="Time remaining">−${time(song.duration - state.position)}</time></label>
    <div class="transport">${iconButton('previous','Previous track','previous')}${togglePlayback('play')}${iconButton('next','Next track','next')}</div>
  </section>`
}
const metric = (label, value, name, detail, percent) => `<div class="metric"><span>${icon(name,14)}${label}</span><strong>${value}</strong><small>${detail}</small>${percent===undefined?'':`<div class="meter" aria-hidden="true"><i style="width:${percent}%"></i></div>`}</div>`
const device = (name, detail, glyph, actions = '') => `<div class="list-row"><div class="item-label">${icon(glyph,16)}<span><strong>${name}</strong><small>${detail}</small></span></div>${actions}</div>`
const quickLink = (id, detail) => `<button type="button" data-page="${id}">${icon(pages[id][1],17)}<span><strong>${pages[id][0]}</strong><small>${detail}</small></span></button>`
const networks = [
  {name:'Studio Wi-Fi', detail:'Secured · 96%', saved:true},
  {name:'Guest Wi-Fi', detail:'Open · 82%', saved:true},
  {name:'Workshop', detail:'Secured · 61%', saved:false},
]
const views = {
  media,
  display: () => `<section>${title('Sound & display')}<label class="view-row output-row"><span>${icon('headphones',15)} Audio output</span>${select('output','Audio output',['Speakers','Studio Buds'])}</label><div class="volume-lines">${slider('volume','Volume','sound')}${slider('brightness','Brightness','brightness')}</div></section>`,
  mixer: () => `<section>${title('App mixer','<span class="aux">2 active apps</span>')}${[['spotify','Spotify','streaming'],['browser','Browser','browser']].map(([id,label,glyph]) => `<div class="list-row mixer-row" data-muted="${!!state.muted[id]}">${slider(id,label,glyph)}<button type="button" class="small" data-action="mute:${id}" aria-label="Mute ${label}" aria-pressed="${!!state.muted[id]}">${state.muted[id]?'Unmute':'Mute'}</button></div>`).join('')}</section>`,
  wifi: () => `<section>${title('Wi-Fi',small('wifi-settings','Windows settings'))}
    <div class="connection-row">${device(state.wifi ? state.wifiName || 'Wi-Fi on' : 'Wi-Fi off',state.wifi && state.wifiName ? '<span class="status-on">Connected</span>' : 'No active network','wifi',state.wifi && state.wifiName ? small('wifi-disconnect','Disconnect') : '')}<button type="button" class="small power" data-action="wifi" aria-label="Wi-Fi power" aria-pressed="${state.wifi}">${state.wifi?'On':'Off'}</button></div>
    ${state.wifi ? `<div class="list-caption"><span>Nearby networks</span>${small('scan',state.scanned?'Scan again':'Scan')}</div>
    <div class="device-list">${(state.scanned ? networks : networks.slice(1,2)).filter(({name})=>name!==state.wifiName).map(({name,detail,saved})=>device(name,detail,'wifi',saved ? small('network:'+name,'Connect') : '')).join('') || '<p class="muted">Scan for other networks.</p>'}</div>` : '<p class="muted">Turn on Wi-Fi to see nearby networks.</p>'}</section>`,
  bluetooth: () => `<section>${title('Bluetooth',small('bluetooth-settings','Windows settings'))}
    ${device('Studio Buds','<span class="status-on">Connected</span> · 68% battery','headphones',small('bluetooth-settings','Manage'))}
    ${device('Arc Mouse',state.mouse?'<span class="status-on">Connected</span> · 86% battery':'Disconnected','mouse',small('device:mouse',state.mouse?'Disconnect':'Connect'))}</section>`,
  network: () => `<section>${title('Network','<span class="aux">Current transfer rates</span>')}<div class="metric-grid network">${metric('Download','8.6','arrowDown','Mbps received')}${metric('Upload','1.2','arrowUp','Mbps sent')}</div></section>`,
  system: () => `<section>${title('System','<span class="aux">Current usage</span>')}<div class="metric-grid">${metric('CPU','34%','chip','Processor',34)}${metric('Memory','78%','memory','12.4 / 15.9 GB',78)}${metric('GPU','62%','system','Graphics',62)}</div></section>`,
  clipboard: () => `<section>${title('Clipboard',small('clear-clips','Clear unpinned'))}
    ${state.clips.map((clip,i)=>`<div class="list-row clip-row"><button class="clipboard-copy" data-action="copy:${i}" title="Copy ${escapeText(clip.text)}" aria-label="Copy ${escapeText(clip.text)}">${icon(clip.pinned?'pin':'clipboard',14)}<span>${escapeText(clip.text)}</span></button>${small('clip-pin:'+i,clip.pinned?'Unpin':'Pin')}</div>`).join('') || '<p class="muted">No clipboard items in the preview.</p>'}</section>`,
  focus: () => `<section>${title('Focus timer')}<div class="timer-layout"><div class="timer-readout"><span class="aux">${state.phase}</span><output id="timer-value">${time(state.seconds)}</output></div><div class="timer-actions">${small('timer',state.timer?'Pause':'Start',true)}${small('reset-timer','Reset')}${small('skip','Skip')}</div></div>
    <div class="duration-fields"><label>Focus <input class="select" type="number" min="1" max="180" value="${state.focus}" data-field="focus"> min</label><label>Break <input class="select" type="number" min="1" max="90" value="${state.rest}" data-field="rest"> min</label></div></section>`,
  calculator: () => `<section class="calc" aria-label="Calculator">${title('Calculator')}<output class="calc-display" aria-live="polite">${escapeText(state.expression || '0')}</output><div class="calc-keys">
    ${['AC','(',')','⌫','7','8','9','/','4','5','6','*','1','2','3','-','0','.','%','+','='].map(key => `<button type="button" class="small${key==='='?' strong':'+-*/%'.includes(key)?' operator':''}" data-action="calc:${key}"${key==='⌫'?' aria-label="Backspace"':''}>${({'/':'÷','*':'×','-':'−','⌫':icon('backspace',13)})[key] ?? key}</button>`).join('')}</div></section>`,
  quick: () => `<section>${title('Quick actions')}<div class="quick-grid">${modulePages().includes('calculator')?quickLink('calculator','Open keypad'):''}${modulePages().includes('display')?quickLink('display','Volume and brightness'):''}<button type="button" data-action="dnd">${icon('moon',17)}<span><strong>Do Not Disturb</strong><small>Windows settings</small></span>${icon('external',12)}</button></div></section>`,
}

const modulePages = () => state.modules.filter(({enabled})=>enabled).map(({id})=>id)
function neighborModule(index, delta) {
  const next = index + delta
  return next >= 0 && next < state.modules.length ? next : -1
}
function header(modules) {
  const tabs = modules.map(id => {
    const [label,glyph] = pages[id]
    return `<button type="button" data-page="${id}" aria-label="${label}" title="${label}"${id===current?' aria-current="page"':''}>${icon(glyph,15)}</button>`
  }).join('')
  return `<header class="notch-head">${mark}<nav class="primary-nav" aria-label="Notch modules">${tabs}</nav><div class="head-actions">${battery}${iconButton('pin',state.pin?'Unpin panel':'Pin panel','pin')}${iconButton('settings','Settings','settings')}${iconButton('close','Close panel','close')}</div></header>`
}
const styleFor = () => `--accent:${track().accent};--tint:${track().tint}`
function expanded() {
  const modules = modulePages()
  const dots = modules.length > 1 ? `<nav class="page-dots" aria-label="Module pages">${modules.map(id=>`<button type="button" data-page="${id}" aria-label="${pages[id][0]}" aria-controls="notch-module" title="${pages[id][0]}"${current===id?' aria-current="page"':''}><span aria-hidden="true"></span></button>`).join('')}</nav>` : ''
  return `<div class="notch" data-section="${current}" style="${styleFor()}"><span class="edge-light" aria-hidden="true"></span>${header(modules)}<div class="dashboard-layout"><div class="view-body" id="notch-module" role="region" aria-label="${pages[current][0]}">${views[current]()}</div>${dots}</div></div>`
}
function compact() {
  const mini = current==='mini'
  return `<section class="notch compact${mini?' mini':''}" style="${styleFor()}"><span class="edge-light" aria-hidden="true"></span>
    ${mini ? `<header class="notch-head">${mark}<div class="head-actions">${battery}${iconButton('expand','Expand panel','expand')}${iconButton('pin','Pin panel','pin')}${iconButton('settings','Settings','settings')}${iconButton('close','Close panel','close')}</div></header>` : ''}
    <div class="compact-row">${mini?'':mark}<button class="compact-open" type="button" data-page="media" aria-label="Open Music">${album()}${trackCopy()}</button>${mini?'':wave}${togglePlayback()}</div>
    ${mini ? `<div class="mini-progress"><span style="width:${state.position/track().duration*100}%"></span></div>` : ''}</section>`
}
function hud() {
  const volume = current==='volume-hud'
  const level = volume ? state.volume : state.brightness
  return `<div class="notch compact" data-section="level" style="--accent:#eeeaf3"><div class="hud-row" aria-label="${volume?'Volume':'Brightness'} ${level}%">${icon(volume?'sound':'brightness',18)}<div class="hud-meter" style="--level:${level}%"></div><output>${level}%</output></div></div>`
}
const settingLine = (label, control) => `<label class="setting-line"><span>${label}</span>${control}</label>`
const check = (key) => `<input type="checkbox" data-field="${key}"${state[key]?' checked':''}>`
const range = (key,min,max,unit) => `<span class="settings-split"><input type="range" min="${min}" max="${max}" value="${state[key]}" data-field="${key}" data-unit="${unit}"><output>${state[key]}${unit}</output></span>`
const colorInput = (key) => `<input type="color" data-field="${key}" value="${state[key]}">`
const settingsViews = {
  notch: () => settingLine('Hover delay',range('hover',60,1000,' ms'))+settingLine('Hover zone',range('hoverWidth',50,600,' px'))+settingLine('Notch width',range('width',420,850,' px'))+settingLine('Maximum height',range('height',180,600,' px'))+settingLine('Hide over fullscreen apps',check('fullscreen')),
  appearance: () => settingLine('Theme',select('theme','Theme',['Dark','Light','Glass','AMOLED','Custom']))+settingLine('Background',select('background','Background',['Theme default','Solid color','Gradient','Music gradient','Image','Blurred album art']))+settingLine('Start color',colorInput('start'))+(state.background==='Gradient'?settingLine('End color',colorInput('end')):'')+settingLine('Accent color',colorInput('accent'))+`<details><summary>Shape and material</summary>${settingLine('Corner radius',range('radius',0,44,' px'))}${settingLine('Panel blur',range('blur',0,50,' px'))}${settingLine('Opacity',range('opacity',55,100,'%'))}</details>`,
  glow: () => settingLine('Color mode',select('glowMode','Color mode',['Custom','Adaptive · Album','Adaptive · Music','Gradient','Music gradient']))+settingLine('Glow style',select('glowStyle','Glow style',['Single bar','Mirrored','Spectrum','Wave','Pulse','Sweep']))+settingLine('Glow color',colorInput('glowColor'))+settingLine('React to audio',check('reactive'))+`<details><summary>Fine tuning</summary>${settingLine('Intensity',range('intensity',5,150,'%'))}${settingLine('Spread',range('spread',50,160,'%'))}${settingLine('Glow blur',range('glowBlur',0,140,'%'))}${settingLine('Sensitivity',range('sensitivity',25,300,'%'))}${settingLine('Sync accent',check('syncColor'))}</details>`,
  modules: () => `<div class="modules-review">${state.modules.map(({id,enabled},i)=>`<div class="setting-line"><label><input type="checkbox" data-field="module:${i}"${enabled?' checked':''}> ${pages[id][0]}</label><span class="settings-split">
    <button class="settings-action" data-action="move:${i}:-1" aria-label="Move ${pages[id][0]} up"${neighborModule(i,-1)===-1?' disabled':''}>${icon('up',12)}</button>
    <button class="settings-action" data-action="move:${i}:1" aria-label="Move ${pages[id][0]} down"${neighborModule(i,1)===-1?' disabled':''}>${icon('down',12)}</button></span></div>`).join('')}</div>`,
}
function settings() {
  return `<section class="settings-demo" aria-label="BERU Settings"><header class="settings-titlebar">${mark}<span>Settings</span>${iconButton('close','Close Settings','expand')}</header>
    <div class="settings-grid"><nav class="settings-nav" aria-label="Settings sections">${settingsPages.map(id=>`<button type="button" data-page="${id}"${id===current?' aria-current="page"':''}>${icon(pages[id][1],13)}${pages[id][0]}</button>`).join('')}</nav>
    <div class="settings-content"><h3>${pages[current][0]}</h3><p>${pages[current][2]}</p>
      ${current==='modules'?'':`<div class="settings-sample"><div class="sample-notch">${mark}<span>${track().title}</span>${current==='glow' ? wave : ''}</div></div>`}
      ${settingsViews[current]()}<div class="settings-footer">Preview changes stay in this demo.</div>
    </div></div></section>`
}
function updateSettingsSample() {
  const sample = $('.sample-notch')
  if (!sample) return
  const end = state.background==='Gradient' ? state.end : track().tint
  const start = state.theme==='Light' ? '#f7edf9' : state.start
  const fill = state.background==='Music gradient' || state.background==='Gradient' ? `linear-gradient(135deg,${start},${end})` : start
  sample.style.setProperty('--sample-bg',fill)
  sample.style.setProperty('--sample-ink',state.theme==='Light' && !state.background.includes('gradient')?'#1b141e':'#fff')
  sample.style.setProperty('--sample-accent',state.accent)
  sample.style.setProperty('--accent',state.accent)
  sample.style.width = `min(${Math.round(state.width/9)}%, 290px)`
  sample.style.borderRadius = `0 0 ${state.radius / 2}px ${state.radius / 2}px`
  sample.style.opacity = state.opacity / 100
  if (current==='glow') {
    const previewWave = sample.querySelector('.wave')
    const profiles = {
      'Single bar':'M1 10H63','Mirrored':'M1 10C14 10 18 5 23 5S27 12 32 12 36 5 41 5 50 10 63 10',
      'Spectrum':'M1 10C9 10 9 3 16 3S21 11 25 11 32 4 37 4 41 12 48 12 55 7 63 7',
      'Wave':'M1 10C8 10 9 5 16 5S25 14 32 14 41 4 48 4 56 10 63 10',
      'Pulse':'M1 11C19 11 20 3 32 3S45 11 63 11','Sweep':'M1 11H22C35 11 39 3 47 3S56 10 63 10',
    }
    previewWave.querySelector('path').setAttribute('d',profiles[state.glowStyle])
    previewWave.style.color = state.glowMode.includes('Album') ? track().accent : state.glowColor
    previewWave.style.width = (48 * state.spread / 100)+'px'
    previewWave.style.opacity = Math.min(1,state.intensity/100)
    previewWave.style.filter = `drop-shadow(0 1px ${Math.round(state.glowBlur/19)}px currentColor)`
  }
}
const surface = () => current==='idle' ? '<button type="button" class="idle-glow" data-page="media" aria-label="Open BERU"></button>'
  : current==='mini' || current==='pill' ? compact()
  : current.endsWith('-hud') ? hud()
  : settingsPages.includes(current) ? settings()
  : expanded()

function render() {
  $('#pages').innerHTML = Object.entries(screenGroups).map(([group, ids])=>`<section class="rail-group"><h3>${group}</h3>${ids.map(id=>`<button type="button" data-page="${id}"${id===current?' aria-current="page"':''}>${icon(pages[id][1],13)}${pages[id][0]}</button>`).join('')}</section>`).join('')
  $('#screen-picker').innerHTML = Object.entries(screenGroups).map(([group, ids])=>`<optgroup label="${group}">${ids.map(id=>`<option value="${id}"${id===current?' selected':''}>${pages[id][0]}</option>`).join('')}</optgroup>`).join('')
  $('#screen-title').textContent = pages[current][0]
  $('#screen-description').textContent = pages[current][2]
  $('#surface').innerHTML = surface()
  const tab = $('.primary-nav [aria-current=page]')
  if (tab) {
    const nav = tab.parentElement
    if (nav.scrollWidth > nav.clientWidth) nav.scrollLeft = tab.offsetLeft - (nav.clientWidth - tab.offsetWidth) / 2
  }
  updateSettingsSample()
}
function renderGallery() {
  const review = $('.review')
  review.className = 'gallery'
  const link = $('#review-link')
  link.href = 'index.html#media'
  link.textContent = 'Interactive preview'
  const categories = {
    notch: ['idle','pill','mini','media','volume-hud','brightness-hud'],
    modules: moduleOrder,
    settings: settingsPages,
    scroll: moduleOrder,
  }
  const category = new URLSearchParams(location.search).get('group')
  const selected = categories[category] ?? [...new Set([...categories.notch, ...moduleOrder, ...settingsPages])]
  const moduleGallery = category==='scroll' || category==='modules'
  const heading = moduleGallery ? 'All 11 module pages' : 'BERU preview screens'
  const description = moduleGallery ? 'Read left to right in scroll order. Each view highlights its own dot on the right.' : 'The notch stays attached to the top edge. Expanded views share one header.'
  review.innerHTML = `<div class="gallery-title"><h2>${heading}</h2><p>${description}</p></div><div class="gallery-grid">
    ${selected.map((id,index)=>{current=id;return `<article class="gallery-item${settingsPages.includes(id)?' gallery-setting':''}"><h3>${moduleGallery?`<span class="gallery-number">${String(index+1).padStart(2,'0')}</span>`:''}<a href="index.html#${id}">${pages[id][0]}</a></h3><div class="desktop" inert>${surface()}</div></article>`}).join('')}
    </div>`
  document.querySelectorAll('.sample-notch').forEach(sample=>{
    sample.style.setProperty('--sample-bg','linear-gradient(135deg,#161419,#74441e)')
    sample.style.setProperty('--accent','#f7bf77')
  })
}
function go(id) {
  if (!Object.hasOwn(pages,id)) return
  current=id
  try { history.replaceState(null,'','#'+id) } catch { /* File preview still navigates without a URL change. */ }
  render()
}
function moveModule(direction, focusDot = false) {
  const modules = modulePages()
  if (modules.length < 2) return
  const origin = current==='mini' || current==='pill' ? 'media' : current
  const index = modules.indexOf(origin)
  const next = index < 0 ? (direction > 0 ? 0 : modules.length - 1) : (index + direction + modules.length) % modules.length
  go(modules[next])
  if (focusDot) $('.page-dots [aria-current=page]')?.focus({preventScroll:true})
}

let lastWheel = -Infinity
let wheelDistance = 0
let wheelLocked = false
$('#surface').addEventListener('wheel',event=>{
  const notch = event.target.closest('.notch')
  if (!notch || event.ctrlKey || event.shiftKey || Math.abs(event.deltaX)>Math.abs(event.deltaY)
    || !(Object.hasOwn(views,current) || current==='mini' || current==='pill') || modulePages().length<2
    || event.target.closest('input,select,textarea')) return

  // Scrollable views and device lists keep their wheel gesture for their own content.
  for (let node = event.target; node && node!==notch; node=node.parentElement) {
    if (node.matches('.view-body,.device-list') && node.scrollHeight>node.clientHeight+1) return
  }
  if (!event.deltaY || !event.cancelable) return
  event.preventDefault()

  const now = performance.now()
  if (now-lastWheel>175) {
    wheelDistance=0
    wheelLocked=false
  }
  lastWheel=now
  if (wheelLocked) return
  const unit = event.deltaMode===WheelEvent.DOM_DELTA_LINE ? 16
    : event.deltaMode===WheelEvent.DOM_DELTA_PAGE ? notch.clientHeight : 1
  const distance = event.deltaY*unit
  if (Math.sign(distance)!==Math.sign(wheelDistance)) wheelDistance=0
  wheelDistance+=distance
  if (Math.abs(wheelDistance)<28) return
  wheelLocked=true
  moveModule(Math.sign(wheelDistance))
},{passive:false})

function announce(message) {
  $('#message').textContent = message
  $('.feedback')?.remove()
  const box = document.createElement('span')
  box.className = 'feedback'
  box.textContent = message
  $('#desktop').append(box)
  clearTimeout(feedbackTimeout)
  feedbackTimeout = setTimeout(() => box.remove(),2200)
}
function setTrack(index) {
  state.track = index
  state.position = track().position
}
function calculate(expression) {
  let rest = expression
  const take = (token) => rest.startsWith(token) && (rest=rest.slice(1),true)
  function term() {
    if (take('-')) return -term()
    let value
    if (take('(')) { value=sum(); if (!take(')')) throw new Error() }
    else {
      const token = rest.match(/^(?:\d+(?:\.\d*)?|\.\d+)/)?.[0]
      if (!token) throw new Error()
      rest=rest.slice(token.length)
      value=Number(token)
    }
    return take('%') ? value/100 : value
  }
  function product() { let value=term(); while (/^[*/]/.test(rest)) value=take('*') ? value*term() : (take('/'),value/term()); return value }
  function sum() { let value=product(); while (/^[+-]/.test(rest)) value=take('+') ? value+product() : (take('-'),value-product()); return value }
  const result=sum()
  if (rest || !Number.isFinite(result)) throw new Error()
  return String(Number(result.toPrecision(10)))
}
function action(value) {
  const [name,arg,delta] = value.split(':')
  switch(name) {
    case 'close': state.pin=false; go('idle'); return
    case 'expand': go('media'); return
    case 'settings': go('notch'); return
    case 'pin': state.pin=!state.pin; break
    case 'playback': state.playing=!state.playing; break
    case 'previous': case 'next': setTrack((state.track+1)%tracks.length); break
    case 'wifi': state.wifi=!state.wifi; break
    case 'wifi-disconnect': state.wifiName=''; break
    case 'wifi-settings': announce('Opens Windows Wi-Fi settings in BERU'); return
    case 'scan': state.scanned=true; break
    case 'network': state.wifiName=arg; break
    case 'bluetooth-settings': announce('Opens Windows Bluetooth settings in BERU'); return
    case 'device': state[arg]=!state[arg]; break
    case 'mute': state.muted[arg]=!state.muted[arg]; break
    case 'clip-pin': state.clips[+arg].pinned=!state.clips[+arg].pinned; break
    case 'clear-clips': state.clips=state.clips.filter(clip=>clip.pinned); break
    case 'copy': announce('Copied in preview'); return
    case 'dnd': announce('Opens Windows notification settings in BERU'); return
    case 'timer': if (!state.seconds) state.seconds=state.focus*60; state.timer=!state.timer; break
    case 'reset-timer': state.seconds=(state.phase==='Focus'?state.focus:state.rest)*60; state.timer=false; break
    case 'skip': state.phase=state.phase==='Focus'?'Break':'Focus'; state.seconds=(state.phase==='Focus'?state.focus:state.rest)*60; state.timer=false; break
    case 'move': {
      const index=Number(arg), next=neighborModule(index,Number(delta))
      if(next>=0) [state.modules[index],state.modules[next]]=[state.modules[next],state.modules[index]]
      break
    }
    case 'calc':
      if (state.expression==='Error') state.expression=''
      if(arg==='AC') state.expression=''
      else if(arg==='⌫') state.expression=state.expression.slice(0,-1)
      else if(arg==='=') { try { state.expression=calculate(state.expression) } catch { state.expression='Error' } }
      else if(state.expression.length<65) state.expression+=arg
      break
    default: return
  }
  render()
  document.querySelectorAll('[data-action]').forEach(button => {
    if (button.dataset.action===value) button.focus({preventScroll:true})
  })
}

document.addEventListener('click', event => {
  const button = event.target.closest('button')
  if (!button) return
  if (button.dataset.page) {
    const id=button.dataset.page
    const from=button.closest('#pages') ? '#pages' : button.closest('.page-dots') ? '.page-dots' : '#surface'
    go(id)
    document.querySelector(from+' [data-page="'+id+'"]')?.focus({preventScroll:true})
  } else if (button.dataset.action) action(button.dataset.action)
})
$('#screen-picker').addEventListener('change',event=>go(event.target.value))
$('#reset').addEventListener('click',()=>{state=initial();render();announce('Demo reset')})
$('#surface').addEventListener('input',event=>{
  const input=event.target,key=input.dataset.field
  if(!key) return
  if(key.startsWith('module:')) { state.modules[Number(key.split(':')[1])].enabled=input.checked; return }
  if(key==='track') { setTrack(Number(input.value)); render(); $('[data-field="track"]')?.focus(); return }
  state[key]=input.type==='checkbox' ? input.checked : input.type==='range' || input.type==='number' ? Number(input.value) : input.value
  if(key==='background') { render(); $('[data-field="background"]')?.focus(); return }
  if(input.type==='range') {
    if(key==='position') {
      input.style.setProperty('--fill',`${state.position/track().duration*100}%`)
      input.parentElement.querySelector('time').textContent=time(state.position)
      input.parentElement.querySelector('time:last-child').textContent='−'+time(track().duration-state.position)
    } else {
      input.style.setProperty('--fill',input.value+'%')
      const output=input.parentElement.querySelector('output')
      if(output) output.textContent=input.value+(input.dataset.unit ?? '%')
    }
  }
  updateSettingsSample()
})
document.addEventListener('keydown',event=>{
  if(overview) return
  if(event.key==='Escape' && current!=='idle') { go('idle'); $('.idle-glow')?.focus(); return }
  if (event.target.closest('.page-dots') && (event.key==='ArrowDown' || event.key==='ArrowUp')) {
    event.preventDefault()
    moveModule(event.key==='ArrowDown' ? 1 : -1,true)
    return
  }
  if(current!=='calculator' || !event.target.closest('.calc') || event.ctrlKey || event.altKey || event.metaKey) return
  if(event.key==='Enter' && event.target.tagName==='BUTTON') return
  const key=event.key==='Enter'?'=':event.key==='Backspace'?'⌫':event.key
  if (/^[0-9+*/().%=-]$/.test(key) || key==='⌫') {event.preventDefault();action('calc:'+key)}
})
setInterval(()=>{
  if (!state.timer || !state.seconds) return
  state.seconds--
  const display=$('#timer-value')
  if(display) display.textContent=time(state.seconds)
  if(!state.seconds) {state.timer=false; if(display)render()}
},1000)
window.addEventListener('hashchange',()=>{ if(!overview) go(location.hash.slice(1)) })
if (overview) renderGallery()
else render()
