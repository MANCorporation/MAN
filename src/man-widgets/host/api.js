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
            look();
            emit(name, value);
        },
    };
    window.man = man;
    look();
    document.addEventListener('DOMContentLoaded', () => {
        look();
        root().lang = config.locale;
        root().dir = config.rtl ? 'rtl' : 'ltr';
        for (const e of document.querySelectorAll('[data-t]'))
            e.textContent = man.t(e.dataset.t);
    });
    // Dragging the widget: held and moved anywhere that is not a control.
    let from = null;
    const still = e => e.target.closest?.('button,a,input,select,textarea,label,[contenteditable],[data-no-drag]');
    window.addEventListener('mousedown', e => {
        from = e.button === 0 && !still(e) ? [e.screenX, e.screenY] : null;
    }, true);
    window.addEventListener('mousemove', e => {
        if (!from || !(e.buttons & 1))
            return;
        if (Math.hypot(e.screenX - from[0], e.screenY - from[1]) > 5) {
            from = null;
            call('drag').catch(() => {});
        }
    }, true);
    window.addEventListener('mouseup', () => (from = null), true);
    window.addEventListener('dragstart', e => e.preventDefault());
})();
