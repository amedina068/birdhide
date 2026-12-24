/* Birdhide tracker. It speaks the event protocol of Plausible, so existing snippets and calls continue to work. */
(function (defaults) {
    'use strict';

    var win = window;
    var doc = document;
    var loc = location;
    var script = doc.currentScript;
    var previous = win.plausible;
    var queue = (previous && previous.q) || [];
    var config = defaults;
    var started = false;

    var FILES =
        'pdf,xlsx,docx,txt,rtf,csv,exe,key,pps,ppt,pptx,7z,pkg,rar,gz,zip,avi,mov,mp4,mpeg,wmv,midi,mp3,wav,wma,dmg'.split(
            ',',
        );

    /* The page that the visitor reads now. */
    var page = null;
    var maxScroll = 0;
    var visibleSince = 0;
    var engaged = 0;
    var sentScroll = -1;
    var listening = false;

    function attribute(name) {
        return script && script.getAttribute(name);
    }

    function send(payload, options) {
        var callback = options && options.callback;
        fetch(config.endpoint, {
            method: 'POST',
            headers: { 'Content-Type': 'text/plain' },
            keepalive: true,
            body: JSON.stringify(payload),
        }).then(
            function (response) {
                if (callback) callback({ status: response.status });
            },
            function (error) {
                if (callback) callback({ error: error });
            },
        );
    }

    function matchesPath(pattern) {
        var path = loc.pathname + (config.hashBasedRouting ? loc.hash : '');
        var source = pattern
            .trim()
            .split(/(\*+)/)
            .map(function (part) {
                if (part === '*') return '[^/]*';
                return part[0] === '*' ? '.*' : part.replace(/[.+?^${}()|[\]\\]/g, '\\$&');
            })
            .join('');
        return new RegExp('^' + source + '/?$').test(path);
    }

    /* The reason to not send an event, or an empty string. */
    function ignoreReason(isPageview) {
        var local = /^(localhost|127(\.\d+){1,3}|\[::1?\])$/.test(loc.hostname) || loc.protocol === 'file:';
        if (local && !config.captureOnLocalhost) return 'localhost';
        if ((navigator.webdriver || win._phantom || win.__nightmare || win.Cypress) && !win.__plausible) {
            return 'automated browser';
        }
        try {
            if (localStorage.plausible_ignore === 'true') return 'localStorage flag';
        } catch {
            /* The browser blocks storage. */
        }
        if (isPageview) {
            var include = attribute('data-include');
            var exclude = attribute('data-exclude');
            if (include && !include.split(',').some(matchesPath)) return 'exclusion rule';
            if (exclude && exclude.split(',').some(matchesPath)) return 'exclusion rule';
        }
        return '';
    }

    function customProperties(name) {
        var props = {};
        if (config.pageviewProps && script) {
            script.getAttributeNames().forEach(function (key) {
                if (key.indexOf('event-') === 0) props[key.slice(6)] = attribute(key);
            });
        }
        var custom = config.customProperties;
        if (typeof custom === 'function') custom = custom(name);
        return Object.assign(props, custom);
    }

    function track(name, options) {
        options = options || {};
        var isPageview = name === 'pageview';
        if (isPageview) endPage();

        var reason = ignoreReason(isPageview);
        var payload = null;
        if (!reason) {
            payload = { n: name, u: options.u || options.url || loc.href, d: config.domain, r: doc.referrer || null };
            var props = Object.assign(customProperties(name), options.props || options.meta);
            if (Object.keys(props).length) payload.p = props;
            if (options.interactive === false) payload.i = false;
            if (options.revenue) payload.$ = options.revenue;
            if (config.hashBasedRouting) payload.h = 1;
            if (typeof config.transformRequest === 'function') payload = config.transformRequest(payload);
            if (!payload) reason = 'transformRequest';
        }
        if (reason) {
            if (config.logging !== false) console.warn('Ignoring Event: ' + reason);
            if (isPageview) page = null;
            if (options.callback) options.callback();
            return;
        }

        if (isPageview) startPage(payload);
        send(payload, options);
    }

    /* Reading time and scroll depth. */

    function pageHeight() {
        var root = doc.documentElement;
        return Math.max(root.scrollHeight, root.offsetHeight, (doc.body && doc.body.scrollHeight) || 0, 1);
    }

    function readScroll() {
        maxScroll = Math.max(
            maxScroll,
            Math.min(100, Math.round(((win.scrollY + win.innerHeight) / pageHeight()) * 100)),
        );
    }

    function pauseClock() {
        if (visibleSince) engaged += Date.now() - visibleSince;
        visibleSince = 0;
    }

    function startPage(payload) {
        page = payload;
        maxScroll = 0;
        sentScroll = -1;
        engaged = 0;
        visibleSince = doc.visibilityState === 'visible' ? Date.now() : 0;
        readScroll();
        if (listening) return;
        listening = true;
        doc.addEventListener('visibilitychange', onAttention);
        win.addEventListener('blur', onAttention);
        win.addEventListener('focus', onAttention);
        doc.addEventListener('scroll', readScroll, { passive: true });
    }

    function onAttention() {
        if (doc.visibilityState === 'visible' && doc.hasFocus()) {
            if (!visibleSince) visibleSince = Date.now();
        } else {
            endPage();
        }
    }

    function endPage() {
        pauseClock();
        if (!page || (maxScroll <= sentScroll && engaged < 3000)) return;
        var payload = { n: 'engagement', u: page.u, d: page.d, sd: maxScroll, e: engaged };
        if (page.h) payload.h = 1;
        sentScroll = maxScroll;
        engaged = 0;
        send(payload);
    }

    /* Page views, with navigation in single-page apps. */

    function capturePageviews() {
        var last = null;
        function view(isNavigation) {
            var current = config.hashBasedRouting ? loc.href : loc.pathname;
            if (isNavigation && current === last) return;
            last = current;
            track('pageview');
        }
        function navigate() {
            view(true);
        }

        if (config.hashBasedRouting) {
            win.addEventListener('hashchange', navigate);
        } else if (history.pushState) {
            // eslint-disable-next-line typescript/unbound-method
            var push = history.pushState;
            history.pushState = function () {
                push.apply(this, arguments);
                navigate();
            };
            win.addEventListener('popstate', navigate);
        }
        win.addEventListener('pageshow', function (event) {
            if (event.persisted) view();
        });

        /* The browser can load a page that the visitor never opens. */
        if (doc.visibilityState === 'visible') {
            view();
        } else {
            doc.addEventListener('visibilitychange', function () {
                if (last === null && doc.visibilityState === 'visible') view();
            });
        }
    }

    /* Links, downloads, forms and elements with a `plausible-event-name=...` class. */

    function closest(element, test, limit) {
        for (var depth = 0; element && depth <= limit; depth++, element = element.parentElement) {
            if (test(element)) return element;
        }
        return null;
    }

    function taggedEvent(element) {
        var event = { props: {} };
        element.classList.forEach(function (name) {
            var match = name.match(/^plausible-event-(.+?)(?:=|--)(.+)$/);
            if (!match) return;
            var value = match[2].replace(/\+/g, ' ');
            if (match[1].toLowerCase() === 'name') event.name = value;
            else event.props[match[1]] = value;
        });
        return event.name ? event : null;
    }

    function isForm(element) {
        return element.tagName === 'FORM';
    }

    function onClick(event) {
        if (event.type === 'auxclick' && event.button !== 1) return;
        var target = event.target;
        if (!target || !target.closest) return;
        var link = target.closest('a[href]');
        var href = link && typeof link.href === 'string' ? link.href : '';

        if (config.taggedEvents) {
            var element = closest(target, taggedEvent, 3);
            if (element && !closest(target, isForm, 3)) {
                var tagged = taggedEvent(element);
                if (href) tagged.props.url = href;
                return track(tagged.name, { props: tagged.props });
            }
        }
        if (!href) return;
        if (config.outboundLinks && link.host && link.host !== loc.host) {
            return track('Outbound Link: Click', { props: { url: href } });
        }
        var file = href.split(/[?#]/)[0];
        if (config.fileDownloads && fileTypes().indexOf(file.split('.').pop().toLowerCase()) >= 0) {
            track('File Download', { props: { url: file } });
        }
    }

    function fileTypes() {
        if (config.fileDownloads.fileExtensions) return config.fileDownloads.fileExtensions;
        if (attribute('file-types')) return attribute('file-types').split(',');
        return FILES.concat((attribute('add-file-types') || '').split(',').filter(Boolean));
    }

    function onSubmit(event) {
        var form = event.target;
        var element = config.taggedEvents && closest(form, taggedEvent, 3);
        if (element) {
            var tagged = taggedEvent(element);
            track(tagged.name, { props: tagged.props });
        } else if (config.formSubmissions && (form.noValidate || form.checkValidity())) {
            track('Form: Submission', { props: { path: loc.pathname } });
        }
    }

    function start(options) {
        if (started) return;
        started = true;
        var domain = defaults.domain || attribute('data-domain') || loc.hostname;
        config = Object.assign({}, defaults, options, { domain: domain });
        config.endpoint =
            config.endpoint || attribute('data-api') || new URL('/api/event', script ? script.src : loc.href).href;

        doc.addEventListener('click', onClick, true);
        doc.addEventListener('auxclick', onClick, true);
        doc.addEventListener('submit', onSubmit, true);

        win.plausible = track;
        track.init = start;
        track.l = true;
        queue.forEach(function (call) {
            track.apply(null, call);
        });
        if (config.autoCapturePageviews !== false) capturePageviews();
    }

    /* The new snippet calls `plausible.init(options)`, before or after this script loads. */
    if (!defaults.waitForInit) {
        start();
    } else if (previous && previous.o) {
        start(previous.o);
    } else {
        var stub = function () {
            queue.push(arguments);
        };
        stub.q = queue;
        stub.init = function (options) {
            start(options || {});
        };
        win.plausible = stub;
    }
})(__CONFIG__);
