// The "man" object of MAN Widgets (see WIDGETS.md). Put into every widget's page before
// its own scripts run. CONFIG is filled in by man-widgets-host.
(() => {
    const config = /*CONFIG*/null;
    const port = window.webkit.messageHandlers.man;
    const listeners = {};
    const call = async (method, ...args) => {
        const reply = JSON.parse(await port.postMessage(JSON.stringify({method, args})));
        if (reply.error)
            throw new Error(reply.error);
        return reply.value;
    };
    const emit = (name, value) => {
        for (const f of listeners[name] ?? []) {
            try {
                f(value);
            } catch (e) {
                console.error(e);
            }
        }
    };
    const root = () => document.documentElement;
    const look = () => {
        if (!root())
            return;
        root().dataset.place = man.place;
        root().dataset.glass = config.glass ? 'on' : 'off';
        root().style.setProperty('--man-accent', config.accent);
    };
    const man = {
        version: 1,
        id: config.id,
        widget: config.widget,
        place: config.place,              // 'sidebar' or 'desktop'
        locale: config.locale,            // 'cs', 'pt-BR'…
        settings: Object.freeze({...config.settings}),
        t: (text, ...values) => {
            let i = 0;
            return (config.words[text] ?? text).replace(/%s/g, () => values[i++] ?? '');
        },
        on: (name, f) => {
            (listeners[name] ??= []).push(f);
            if (['media', 'system'].includes(name))
                call('watch', name).then(v => v && f(v)).catch(e => console.error(e.message));
        },
        // Keeps small things between starts.
        storage: {
            get: key => call('storageGet', key),
            set: (key, value) => call('storageSet', key, value),
        },
        // Web addresses named in widget.json: {status, ok, text(), json()}.
        fetch: async (url, options = {}) => {
            const r = await call('fetch', String(url), options);
            return {status: r.status, ok: r.status >= 200 && r.status < 300, text: () => r.body, json: () => JSON.parse(r.body)};
        },
        media: {
            playPause: () => call('media', 'PlayPause'),
            next: () => call('media', 'Next'),
            previous: () => call('media', 'Previous'),
            open: () => call('media', 'Raise'),
        },
        pictures: key => call('pictures', key),
        picture: (key, name) => call('picture', key, name),
        findPlace: text => call('findPlace', text),
        open: url => call('open', String(url)),
        resize: height => call('resize', Number(height)),
        openSettings: () => call('openSettings'),
        _host: (name, value) => {
            if (name === 'place')
                man.place = value;
            else if (name === 'settings')
                man.settings = Object.freeze(value);
            else if (name === 'accent')
                config.accent = value;
            else if (name === 'glass')
                config.glass = value;
            look();
            emit(name, value);
        },
    };
    // Real glass: the desktop draws it behind the first element with class "man-tile" or
    // "man-glass" that shows, in its shape. Told again when that changes.
    let told = '';
    const glass = () => {
        let shape = null;
        for (const e of document.querySelectorAll('.man-tile, .man-glass')) {
            const r = e.getBoundingClientRect();
            if (r.width < 8 || r.height < 8)
                continue;
            const css = getComputedStyle(e).borderTopLeftRadius;
            const radius = css.endsWith('%') ? parseFloat(css) / 100 * r.width : parseFloat(css) || 0;
            shape = [r.x, r.y, r.width, r.height, Math.min(radius, r.width / 2, r.height / 2)].map(n => Math.round(n * 10) / 10);
            break;
        }
        const now = JSON.stringify(shape);
        if (now === told)
            return;
        told = now;
        call('glass', shape).catch(() => {});
    };
    window.man = man;
    look();
    document.addEventListener('DOMContentLoaded', () => {
        look();
        root().lang = config.locale;
        root().dir = config.rtl ? 'rtl' : 'ltr';
        for (const e of document.querySelectorAll('[data-t]'))
            e.textContent = man.t(e.dataset.t);
        glass();
        const sizes = new ResizeObserver(glass);
        for (const e of document.querySelectorAll('.man-tile, .man-glass'))
            sizes.observe(e);
        sizes.observe(document.body);
    });
    // Dragging the widget: held and moved anywhere, also on a button (a click stays a click).
    // Only what needs the mouse itself is left alone, and text that is being written.
    let from = null, moved = false;
    const own = e => e.target.closest?.('input,select,[data-no-drag]');
    const text = e => e.target.closest?.('textarea,[contenteditable]');
    const writing = e => text(e) && document.hasFocus() && text(e).contains(document.activeElement);
    window.addEventListener('mousedown', e => {
        moved = false;
        from = e.button === 0 && !own(e) && !writing(e)
            ? {x: e.screenX, y: e.screenY, far: e.target.closest?.('button,a,label') ? 9 : 5, text: text(e)} : null;
    }, true);
    window.addEventListener('mousemove', e => {
        if (!from || !(e.buttons & 1))
            return;
        if (Math.hypot(e.screenX - from.x, e.screenY - from.y) > from.far) {
            // Moved, not written in: the next hold moves it again.
            from.text?.blur();
            getSelection().removeAllRanges();
            from = null;
            moved = true;
            call('drag').catch(() => {});
        }
    }, true);
    window.addEventListener('mouseup', () => (from = null), true);
    // What was held to move the widget is not pressed, and no text gets marked on the way.
    window.addEventListener('click', e => {
        if (moved) {
            e.preventDefault();
            e.stopImmediatePropagation();
        }
    }, true);
    window.addEventListener('selectstart', e => (from || moved) && e.preventDefault(), true);
    window.addEventListener('dragstart', e => e.preventDefault());
})();
