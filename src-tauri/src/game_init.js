
(function() {
    // This script is a DMM host-page shim. It never reads or modifies the
    // cross-origin KanColle iframe document.
    var GAME_WIDTH = '__KC_GAME_WIDTH__px';
    var GAME_HEIGHT = '__KC_GAME_HEIGHT__px';
    var CONTROL_BAR_HEIGHT = '__KC_CONTROL_BAR_HEIGHT__px';
    var LAYOUT_DIAGNOSTICS = __KC_LAYOUT_DIAGNOSTICS__;

    // WebView2 runs initialization scripts in every frame. The KanColle gadget is
    // cross-origin and must remain indistinguishable from an unmodified browser
    // page, so only the top-level DMM container may be changed.
    var isTop = false;
    try { isTop = (window.self === window.top); } catch(e) {}
    if (!isTop) return;

    // Spoof navigator.userAgentData to look like Edge (instead of WebView2-flavored brands).
    // DMM appears to inspect Sec-CH-UA / userAgentData.brands and bounce non-Edge browsers
    // back to login. Without this, login succeeds but play.games.dmm.com immediately
    // redirects to /service/login/password.
    try {
        var fakeBrands = [
            { brand: "Microsoft Edge", version: "__KC_EDGE_MAJOR_VERSION__" },
            { brand: "Chromium", version: "__KC_EDGE_MAJOR_VERSION__" },
            { brand: "Not_A Brand", version: "24" }
        ];
        var fakeFullVersionList = [
            { brand: "Microsoft Edge", version: "__KC_EDGE_FULL_VERSION__" },
            { brand: "Chromium", version: "__KC_EDGE_FULL_VERSION__" },
            { brand: "Not_A Brand", version: "24.0.0.0" }
        ];
        var fakeUaData = {
            brands: fakeBrands,
            mobile: false,
            platform: "Windows",
            getHighEntropyValues: function(hints) {
                return Promise.resolve({
                    brands: fakeBrands,
                    mobile: false,
                    platform: "Windows",
                    platformVersion: "15.0.0",
                    architecture: "x86",
                    bitness: "64",
                    model: "",
                    uaFullVersion: "__KC_EDGE_FULL_VERSION__",
                    fullVersionList: fakeFullVersionList
                });
            },
            toJSON: function() {
                return { brands: fakeBrands, mobile: false, platform: "Windows" };
            }
        };
        Object.defineProperty(navigator, 'userAgentData', {
            get: function() { return fakeUaData; },
            configurable: true
        });
    } catch(e) {}

    // --- CSS applied only to the top-level DMM frame ---
    var COMMON_CSS = `
        html, body {
            margin: 0 !important;
            padding: 0 !important;
            overflow: hidden !important;
        }
        * {
            scrollbar-width: none !important;
            -ms-overflow-style: none !important;
        }
        *::-webkit-scrollbar { display: none !important; }
    `;

    // --- CSS applied only to the top-level DMM frame ---
    var TOP_CSS = `
        html, body {
            background-color: black !important;
            width: 100% !important;
            height: 100% !important;
        }
        .dmm-ntgnavi, .area-naviapp, #ntg-recommend,
        #foot, #foot+img,
        .gamesResetStyle > header,
        .gamesResetStyle > footer,
        .gamesResetStyle > aside,
        #page header, #page footer, .nav_area,
        .area-biling, .peri-header, .peri-footer {
            display: none !important;
        }
        #w, #main-ntg, #page {
            margin: 0 !important;
            padding: 0 !important;
            width: 100% !important;
            background: none !important;
            overflow: hidden !important;
        }
        #main-ntg {
            margin: 0 !important;
            position: static !important;
        }
        #area-game {
            margin: 0 !important;
            padding: 0 !important;
            width: __KC_GAME_WIDTH__px !important;
            height: __KC_GAME_HEIGHT__px !important;
            position: relative !important;
            overflow: hidden !important;
        }
        #game_frame {
            position: fixed !important;
            top: __KC_CONTROL_BAR_HEIGHT__px !important;
            left: 0 !important;
            z-index: 1 !important;
            width: __KC_GAME_WIDTH__px !important;
            height: __KC_GAME_HEIGHT__px !important;
            border: none !important;
            overflow: hidden !important;
        }
        /* Control bar */
        #kc-control-bar {
            position: fixed;
            top: 0;
            left: 0;
            right: 0;
            height: __KC_CONTROL_BAR_HEIGHT__px;
            z-index: 99999;
            background: #16213e;
            display: flex;
            align-items: center;
            padding: 0 6px;
            gap: 6px;
            font-family: -apple-system, BlinkMacSystemFont, sans-serif;
            font-size: 11px;
            color: #e0e0e0;
            border-bottom: 1px solid #0f3460;
            user-select: none;
            -webkit-user-select: none;
        }
        #kc-control-bar select {
            font-size: 11px;
            padding: 1px 4px;
            background: #0f3460;
            color: #e0e0e0;
            border: 1px solid #1a4080;
            border-radius: 3px;
            outline: none;
            cursor: pointer;
        }
        #kc-control-bar select:hover { background: #1a4080; }
        #kc-control-bar button {
            flex: none;
            font-size: 12px;
            padding: 1px 6px;
            background: #0f3460;
            color: #e0e0e0;
            border: 1px solid #1a4080;
            border-radius: 3px;
            cursor: pointer;
            line-height: 1.4;
            white-space: nowrap;
        }
        #kc-control-bar button:hover { background: #1a4080; }
        #kc-control-bar button:focus-visible { outline: 2px solid #4fc3f7; }
        /* Filled: switched on. Underlined: that window is open. */
        #kc-control-bar button[aria-pressed="true"] {
            background: #1f6fb2;
            border-color: #6cc4ff;
            color: #ffffff;
        }
        #kc-control-bar button[data-view][aria-pressed="true"] {
            background: #1a4080;
            border-color: #1a4080;
            box-shadow: inset 0 -3px 0 #ffca45;
        }
        #kc-control-bar #kc-display { min-width: 80px; }
        #kc-control-bar #kc-adjust[aria-pressed="true"] {
            background: #ffca45;
            border-color: #ffca45;
            color: #1a1a2e;
            font-weight: 700;
        }
        #kc-control-bar button.warn,
        #kc-control-bar button.muted {
            background: rgba(233,69,96,0.2);
            border-color: rgba(233,69,96,0.7);
        }
        #kc-control-bar .group { display: flex; align-items: center; gap: 4px; flex: none; }
        #kc-control-bar [hidden] { display: none; }
        #kc-control-bar .divider { flex: none; width: 1px; height: 16px; background: #34557a; }
        #kc-notices {
            flex: 1 1 0;
            min-width: 0;
            display: flex;
            gap: 8px;
            overflow: hidden;
            white-space: nowrap;
            font-size: 12px;
        }
        #kc-notices .due { color: #ffca45; font-weight: 700; }
        #kc-notices span { flex: none; }
        /* Right-aligned, but when space runs out the first notice stays whole. */
        #kc-notices span:first-child { margin-left: auto; }
        #kc-notices .danger {
            flex: 0 1 auto;
            overflow: hidden;
            text-overflow: ellipsis;
            padding: 0 6px;
            border-radius: 3px;
            background: #c62828;
            color: #ffffff;
            font-weight: 700;
        }
        #kc-airbase-supply-warning {
            position: fixed;
            left: 278px;
            top: calc(__KC_CONTROL_BAR_HEIGHT__px + 480px);
            z-index: 99998;
            display: none;
            align-items: center;
            gap: 7px;
            padding: 7px 13px;
            border: 2px solid #ffca45;
            border-radius: 8px;
            background: rgba(92, 35, 10, 0.94);
            color: #fff3b0;
            box-shadow: 0 0 15px rgba(255, 174, 32, 0.9);
            font-family: -apple-system, BlinkMacSystemFont, sans-serif;
            font-size: 17px;
            font-weight: 800;
            line-height: 1;
            pointer-events: none;
            user-select: none;
            animation: kc-airbase-supply-blink 0.85s steps(2, start) infinite;
        }
        #kc-airbase-supply-warning .fuel {
            font-size: 23px;
        }
        #kc-airbase-supply-warning .detail {
            display: block;
            margin-top: 3px;
            color: #ffd56b;
            font-size: 9px;
            font-weight: 600;
        }
        @keyframes kc-airbase-supply-blink {
            0%, 100% { opacity: 1; transform: scale(1); }
            50% { opacity: 0.35; transform: scale(0.97); }
        }
    `;

    // Persist a compact DOM/layout snapshot in the session log. DMM changes
    // its wrapper markup periodically, and this makes a blank/incorrect game
    // surface diagnosable without asking the player to open DevTools.
    function reportLayout(stage) {
        if (!LAYOUT_DIAGNOSTICS || !isTop || !window.__TAURI_INTERNALS__) return;
        try {
            function describe(el) {
                var rect = el.getBoundingClientRect();
                return {
                    tag: el.tagName,
                    id: el.id || '',
                    className: typeof el.className === 'string' ? el.className : '',
                    src: el.getAttribute && (el.getAttribute('src') || ''),
                    rect: [Math.round(rect.x), Math.round(rect.y), Math.round(rect.width), Math.round(rect.height)]
                };
            }
            var frames = Array.from(document.querySelectorAll('iframe')).map(describe);
            var candidates = Array.from(document.querySelectorAll('[id*="game" i], [class*="game" i]'))
                .slice(0, 40).map(describe);
            var children = document.body
                ? Array.from(document.body.children).slice(0, 40).map(describe)
                : [];
            window.__TAURI_INTERNALS__.invoke('log_frontend_event', {
                level: 'info',
                source: 'game-content:layout',
                message: JSON.stringify({
                    stage: stage,
                    url: location.href,
                    viewport: [window.innerWidth, window.innerHeight],
                    frames: frames,
                    candidates: candidates,
                    bodyChildren: children
                })
            });
        } catch(e) {}
    }

    if (isTop && LAYOUT_DIAGNOSTICS) {
        document.addEventListener('DOMContentLoaded', function() { reportLayout('dom-content-loaded'); });
        setTimeout(function() { reportLayout('after-3s'); }, 3000);
        setTimeout(function() { reportLayout('after-10s'); }, 10000);
    }

    // Flatten only the iframe's ancestor stacking contexts. DMM renders payment
    // confirmation as a sibling <dialog> (z-index 100), so siblings must remain
    // visible and the game iframe must stay below that dialog.
    function isolateGameFrame() {
        if (!isTop) return false;
        var frame = document.getElementById('game_frame');
        if (!frame || !document.body) return false;

        var node = frame;
        while (node.parentElement && node.parentElement !== document.body) {
            var parent = node.parentElement;
            parent.style.setProperty('position', 'static', 'important');
            parent.style.setProperty('transform', 'none', 'important');
            parent.style.setProperty('z-index', 'auto', 'important');
            parent.style.setProperty('overflow', 'visible', 'important');
            node = parent;
        }
        frame.style.setProperty('display', 'block', 'important');
        frame.style.setProperty('visibility', 'visible', 'important');
        frame.style.setProperty('opacity', '1', 'important');
        // CSS overflow on an iframe element does not suppress the embedded
        // WebView2 viewport's own scrollbars. The host-side scrolling attribute
        // does, without reading or modifying the cross-origin game document.
        frame.setAttribute('scrolling', 'no');
        frame.style.setProperty('position', 'fixed', 'important');
        frame.style.setProperty('top', CONTROL_BAR_HEIGHT, 'important');
        frame.style.setProperty('left', '0', 'important');
        frame.style.setProperty('width', GAME_WIDTH, 'important');
        frame.style.setProperty('height', GAME_HEIGHT, 'important');
        frame.style.setProperty('z-index', '1', 'important');
        return true;
    }

    if (isTop) {
        var layoutObserver = new MutationObserver(function() { isolateGameFrame(); });
        layoutObserver.observe(document, { childList: true, subtree: true });
        document.addEventListener('DOMContentLoaded', isolateGameFrame);
        var layoutChecks = 0;
        var layoutTimer = setInterval(function() {
            isolateGameFrame();
            layoutChecks += 1;
            if (layoutChecks >= 15) {
                clearInterval(layoutTimer);
                layoutObserver.disconnect();
            }
        }, 2000);
    }

    var cssText = COMMON_CSS + TOP_CSS;

    // Inject style — use MutationObserver on document for WebView2 compatibility
    function injectStyle() {
        if (document.getElementById('kc-browser-style')) return true;
        var target = document.head || document.documentElement;
        if (!target) return false;
        var style = document.createElement('style');
        style.id = 'kc-browser-style';
        style.textContent = cssText;
        target.appendChild(style);
        return true;
    }

    if (!injectStyle()) {
        var obs = new MutationObserver(function(mutations, observer) {
            if (injectStyle()) observer.disconnect();
        });
        obs.observe(document, { childList: true, subtree: true });
    }
    document.addEventListener('DOMContentLoaded', function() { injectStyle(); });

    // Control bar — top frame only
    if (!isTop) return;

    // One button per view: [id for toggle_view, icon, label, description].
    // The first three share the management window.
    var VIEWS = [
        ['homeport', '\u{1f4ca}', '母港', '資源・戦果・全艦隊'],
        ['battle', '\u{2694}', '戦闘', '出撃の記録'],
        ['equips', '\u{1f52b}', '装備', '所持装備の一覧'],
        ['quests', '\u{1f4dc}', '任務', '受注中の任務と条件'],
        ['kantai', '\u{2693}', '艦隊', '艦隊ごとの状態と基地航空隊'],
        ['ships', '\u{1f467}', '艦娘', '所持艦の一覧'],
        ['improvement', '\u{1f527}', '改修', '本日の改修'],
        ['event', '\u{1f3aa}', 'イベント', 'イベント海域の進行']
    ];
    var SETTINGS_VIEW = ['options', '\u{2699}', '設定', 'アプリの設定'];
    // Overlays switched from the 重ね表示 row: [state key, command, label, description].
    var OVERLAYS = [
        ['formation_hint', 'set_formation_hint_enabled', '陣形候補', '前回選んだ陣形を枠で示す'],
        ['battle_info', 'set_battle_info_enabled', '戦闘情報', '交戦形態と制空状態'],
        ['fleet_cond', 'set_fleet_cond_enabled', 'Cond', '編成画面と艦娘選択のCond値'],
        ['equipment_bonus', 'set_equipment_bonus_enabled', '装備★', '装備選択のボーナス'],
        ['support_timer', 'set_support_timer_enabled', '修理タイマー', '泊地修理・給糧の残り時間'],
        ['taiha_alert', 'set_taiha_alert_enabled', '大破警告', '大破艦がいるときの警告']
    ];
    var CIRCLED = ['', '①', '②', '③', '④'];
    var STATE_INTERVAL_MS = 1000;
    var RELOAD_CONFIRM_MS = 3000;
    var DISPLAY_ROW_IDLE_MS = 5000;
    var EXPEDITION_DUE_MS = 60000;
    var FAILURE_SHOWN_MS = 5000;
    var MISSES_SHOWN = 3;

    function viewButton(view) {
        return '<button data-view="' + view[0] + '" title="' + view[3] + '">'
            + view[1] + ' ' + view[2] + '</button>';
    }

    function overlayButton(overlay) {
        return '<button data-overlay="' + overlay[0] + '" title="' + overlay[3] + '">'
            + overlay[2] + '</button>';
    }

    function call(command, args) {
        if (!window.__TAURI_INTERNALS__) return Promise.reject(new Error('app is not ready'));
        return window.__TAURI_INTERNALS__.invoke(command, args);
    }

    // 45分 below an hour, 3:20 above it.
    function remaining(ms) {
        var minutes = Math.ceil(ms / 60000);
        if (minutes < 60) return minutes + '分';
        return Math.floor(minutes / 60) + ':' + String(minutes % 60).padStart(2, '0');
    }

    function addControlBar() {
        if (document.getElementById('kc-control-bar')) return;
        var parent = document.body || document.documentElement;
        if (!parent) return;
        var bar = document.createElement('div');
        bar.id = 'kc-control-bar';
        bar.innerHTML = '<select id="kc-zoom" title="ゲームの表示倍率">'
            + '<option value="0.5">50%</option>'
            + '<option value="0.67">67%</option>'
            + '<option value="0.75">75%</option>'
            + '<option value="1" selected>100%</option>'
            + '<option value="1.25">125%</option>'
            + '<option value="1.5">150%</option>'
            + '<option value="2">200%</option>'
            + '</select>'
            + '<button id="kc-mute" title="ゲームの音を消す">\u{1f50a}</button>'
            + '<button id="kc-screenshot" title="ゲーム画面をPNG保存">\u{1f4f7} 撮影</button>'
            + '<span class="divider"></span>'
            // Left of the row they swap, so that they never move under the mouse.
            + '<button id="kc-minimap" title="出撃中のミニマップを表示 / 非表示">\u{1f5fa} ミニマップ</button>'
            + '<button id="kc-display" title="ゲームに重ねる表示を選ぶ">\u{1f441} 重ね表示</button>'
            + '<span class="divider"></span>'
            + '<span class="group" id="kc-views">' + VIEWS.map(viewButton).join('') + '</span>'
            + '<span class="group" id="kc-switches" hidden>' + OVERLAYS.map(overlayButton).join('')
            + '<button id="kc-adjust" title="ミニマップをドラッグで動かす・大きさを変える">ミニマップを動かす</button>'
            + '<button id="kc-adjust-reset" hidden title="ミニマップを最初の位置と大きさに戻す">元の位置へ</button></span>'
            + '<span id="kc-notices"></span>'
            + '<span class="group">' + viewButton(SETTINGS_VIEW) + '</span>'
            + '<button id="kc-reload" title="ゲームをリロード">\u{21bb}</button>';
        parent.appendChild(bar);

        // Event-map LBAS supply warning. This lives in the trusted DMM host
        // frame, above the cross-origin game iframe.
        var airbaseWarning = document.createElement('div');
        airbaseWarning.id = 'kc-airbase-supply-warning';
        airbaseWarning.innerHTML = '<span class="fuel">\u{26FD}</span>'
            + '<span>\u{88DC}\u{7D66}'
            + '<small class="detail">\u{30A4}\u{30D9}\u{30F3}\u{30C8}\u{57FA}\u{5730}\u{822A}\u{7A7A}\u{968A}</small>'
            + '</span>';
        parent.appendChild(airbaseWarning);

        function refreshAirbaseSupplyWarning() {
            if (!window.__TAURI_INTERNALS__) return;
            Promise.all([
                window.__TAURI_INTERNALS__.invoke('get_current_screen'),
                window.__TAURI_INTERNALS__.invoke('get_air_bases')
            ]).then(function(values) {
                var screen = values[0];
                var bases = Array.isArray(values[1]) ? values[1] : [];
                var needsSupply = bases.some(function(base) {
                    // Event areas use IDs 20 and above. Ignore empty squadrons.
                    if (!base || Number(base.area_id) < 20 || !Array.isArray(base.planes)) {
                        return false;
                    }
                    return base.planes.some(function(plane) {
                        if (!plane || Number(plane.slotid) <= 0) return false;
                        return Number(plane.state) === 2
                            || Number(plane.count) < Number(plane.max_count);
                    });
                });
                airbaseWarning.style.display =
                    screen === 'SortieSelectEvent' && needsSupply ? 'flex' : 'none';
            }).catch(function() {
                airbaseWarning.style.display = 'none';
            });
        }
        refreshAirbaseSupplyWarning();
        setInterval(refreshAirbaseSupplyWarning, 500);

        // Restore saved zoom
        var saved = localStorage.getItem('kc-game-zoom');
        if (saved) {
            document.getElementById('kc-zoom').value = saved;
            var z = parseFloat(saved);
            if (z && z !== 1 && window.__TAURI_INTERNALS__) {
                window.__TAURI_INTERNALS__.invoke('set_game_zoom', { zoom: z });
            }
        }

        document.getElementById('kc-zoom').addEventListener('change', function() {
            var z = parseFloat(this.value);
            localStorage.setItem('kc-game-zoom', String(z));
            window.__TAURI_INTERNALS__ && window.__TAURI_INTERNALS__.invoke('set_game_zoom', { zoom: z });
        });

        // Restore mute state from backend
        var muted = false;
        var muteBtn = document.getElementById('kc-mute');
        if (window.__TAURI_INTERNALS__) {
            window.__TAURI_INTERNALS__.invoke('get_game_mute').then(function(m) {
                muted = !!m;
                muteBtn.textContent = muted ? '\u{1f507}' : '\u{1f50a}';
                muteBtn.className = muted ? 'muted' : '';
                if (muted) {
                    window.__TAURI_INTERNALS__.invoke('toggle_game_mute', { muted: true });
                }
            }).catch(function() {});
        }
        muteBtn.addEventListener('click', function() {
            muted = !muted;
            this.textContent = muted ? '\u{1f507}' : '\u{1f50a}';
            this.className = muted ? 'muted' : '';
            window.__TAURI_INTERNALS__ && window.__TAURI_INTERNALS__.invoke('toggle_game_mute', { muted: muted });
        });

        var screenshotBtn = document.getElementById('kc-screenshot');
        screenshotBtn.addEventListener('click', function() {
            if (!window.__TAURI_INTERNALS__ || screenshotBtn.disabled) return;
            var originalText = screenshotBtn.textContent;
            screenshotBtn.disabled = true;
            screenshotBtn.textContent = '\u{23f3} 保存中';
            window.__TAURI_INTERNALS__.invoke('take_game_screenshot')
                .then(function(path) {
                    screenshotBtn.textContent = '\u{2713} 保存';
                    screenshotBtn.title = '保存先: ' + path;
                })
                .catch(function(error) {
                    screenshotBtn.textContent = '\u{26a0} 失敗';
                    screenshotBtn.title = String(error);
                    console.error('Screenshot failed:', error);
                })
                .finally(function() {
                    setTimeout(function() {
                        screenshotBtn.textContent = originalText;
                        screenshotBtn.disabled = false;
                    }, 1500);
                });
        });

        // --- Views, overlay switches and notices, driven by one app state ---
        var barState = { open: [], overlays: {}, taiha: [], expeditions: [] };
        var failure = '';
        var misses = 0;
        var byId = function(id) { return document.getElementById(id); };
        var viewButtons = bar.querySelectorAll('[data-view]');
        var overlayButtons = bar.querySelectorAll('[data-overlay]');

        function press(button, on) {
            button.setAttribute('aria-pressed', on ? 'true' : 'false');
        }

        function notice(text, className, title) {
            var item = document.createElement('span');
            item.className = className;
            item.textContent = text;
            item.title = title || text;
            return item;
        }

        function renderNotices() {
            var items = [];
            if (misses >= MISSES_SHOWN) items.push(notice('アプリの状態を取得できません', 'danger', '表示が古い可能性があります'));
            else if (failure) items.push(notice('操作できませんでした', 'danger', failure));
            if (barState.taiha.length) {
                // Nothing else matters until the choice between advance and retreat.
                var ships = barState.taiha.join('・');
                var count = barState.taiha.length > 1 ? barState.taiha.length + '隻 ' : ' ';
                items.push(notice('\u{26a0} 大破' + count + ships, 'danger', '進撃すると沈む可能性があります: ' + ships));
                byId('kc-notices').replaceChildren.apply(byId('kc-notices'), items);
                return;
            }
            if (barState.exercise_minutes) {
                items.push(notice('演習 ' + barState.exercise_minutes + '分', 'due', '演習が残っています。あと' + barState.exercise_minutes + '分で相手が更新されます'));
            }
            barState.expeditions.forEach(function(expedition, index) {
                var left = expedition.return_time - Date.now();
                var due = left <= EXPEDITION_DUE_MS;
                items.push(notice(
                    (index ? '' : '\u{26f5} ') + CIRCLED[expedition.fleet_id] + (due ? '帰投' : remaining(left)),
                    due ? 'due' : '',
                    '第' + expedition.fleet_id + '艦隊 ' + expedition.name + (due ? ' 帰投' : ' あと ' + remaining(left))
                ));
            });
            byId('kc-notices').replaceChildren.apply(byId('kc-notices'), items);
        }

        function renderBar() {
            viewButtons.forEach(function(button) {
                press(button, barState.open.indexOf(button.dataset.view) >= 0);
            });
            overlayButtons.forEach(function(button) {
                press(button, !!barState.overlays[button.dataset.overlay]);
            });
            press(byId('kc-minimap'), !!barState.overlays.minimap);
            press(byId('kc-adjust'), !!barState.minimap_adjusting);
            byId('kc-adjust-reset').hidden = !barState.minimap_adjusting;
            byId('kc-adjust').textContent = barState.minimap_adjusting ? '位置を決定' : 'ミニマップを動かす';
            renderNotices();
        }

        function refreshBar() {
            return call('get_control_bar_state').then(function(state) {
                barState = state;
                misses = 0;
                renderBar();
            }).catch(function() {
                // One miss is normal while the page loads; more means that the
                // notices no longer follow the game.
                misses++;
                renderBar();
            });
        }

        function run(command, args) {
            return call(command, args).then(function() {
                failure = '';
            }, function(error) {
                failure = command + ': ' + error;
                console.error(failure);
                setTimeout(function() { failure = ''; }, FAILURE_SHOWN_MS);
            }).then(refreshBar);
        }

        viewButtons.forEach(function(button) {
            button.addEventListener('click', function() {
                run('toggle_view', { view: button.dataset.view });
            });
        });
        OVERLAYS.forEach(function(overlay) {
            bar.querySelector('[data-overlay="' + overlay[0] + '"]').addEventListener('click', function() {
                run(overlay[1], { enabled: !barState.overlays[overlay[0]] });
            });
        });
        byId('kc-minimap').addEventListener('click', function() {
            run('set_minimap_enabled', { enabled: !barState.overlays.minimap });
        });
        byId('kc-adjust').addEventListener('click', function() {
            run('set_minimap_adjusting', { adjusting: !barState.minimap_adjusting });
        });
        byId('kc-adjust-reset').addEventListener('click', function() { run('reset_minimap_layout'); });

        // 重ね表示 swaps the row of views for the overlay switches, so nothing has
        // to open over the game. It swaps back once the mouse has left the bar.
        var displayTimer = null;
        function showSwitches(on) {
            clearTimeout(displayTimer);
            byId('kc-switches').hidden = !on;
            byId('kc-views').hidden = on;
            byId('kc-display').textContent = on ? '\u{2190} 戻る' : '\u{1f441} 重ね表示';
        }
        byId('kc-display').addEventListener('click', function() {
            var opening = byId('kc-switches').hidden;
            showSwitches(opening);
            // Its button is out of sight now, and the map would keep the mouse.
            if (!opening && barState.minimap_adjusting) run('set_minimap_adjusting', { adjusting: false });
        });
        bar.addEventListener('mouseenter', function() { clearTimeout(displayTimer); });
        bar.addEventListener('mouseleave', function() {
            clearTimeout(displayTimer);
            displayTimer = setTimeout(function() {
                if (!barState.minimap_adjusting) showSwitches(false);
            }, DISPLAY_ROW_IDLE_MS);
        });

        // Reloading drops the connection, which during a sortie costs the
        // battle: ask for a second click then, and only then.
        var reloadBtn = byId('kc-reload');
        var reloadArmed = false;
        reloadBtn.addEventListener('click', function() {
            if (barState.in_sortie && !reloadArmed) {
                reloadArmed = true;
                reloadBtn.textContent = '出撃中 もう一度押すと再読込';
                reloadBtn.className = 'warn';
                setTimeout(function() {
                    reloadArmed = false;
                    reloadBtn.textContent = '\u{21bb}';
                    reloadBtn.className = '';
                }, RELOAD_CONFIRM_MS);
                return;
            }
            window.location.reload();
        });

        renderBar();
        refreshBar();
        setInterval(refreshBar, STATE_INTERVAL_MS);
    }

    if (document.body) addControlBar();
    else document.addEventListener('DOMContentLoaded', addControlBar);
})();
