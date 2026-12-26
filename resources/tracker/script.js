/* The Plume script. The attributes of its tag are its only configuration. */
(function () {
    'use strict';

    var win = window;
    var doc = document;
    var loc = location;
    var script = doc.currentScript || doc.querySelector('script[src*="/js/plume.js"]');
    if (!script || (win.plume && win.plume.ready)) return;

    var queue = (win.plume && win.plume.q) || [];
    var site = attribute('data-site') || loc.hostname;
    var endpoint = attribute('data-api') || new URL('/api/v1/events', script.src).href;
    var hash = script.hasAttribute('data-hash');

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
        return script.getAttribute(name);
    }

    function send(payload, options) {
        var callback = options && options.callback;
        fetch(endpoint, {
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
        var path = loc.pathname + (hash ? loc.hash : '');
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
        if (local && !script.hasAttribute('data-local'))
            return 'localhost. Add data-local to the script tag to send events';
        if (navigator.webdriver || win._phantom || win.__nightmare || win.Cypress) {
            return 'automated browser';
        }
        try {
            if (localStorage.plume_ignore === 'true') return 'localStorage flag';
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

    /* The attributes that start with a prefix, as properties. `data-prop-plan="pro"` is `{ plan: 'pro' }`. */
    function properties(element, prefix) {
        var props = {};
        element.getAttributeNames().forEach(function (name) {
            if (name.indexOf(prefix) === 0) props[name.slice(prefix.length)] = element.getAttribute(name);
        });
        return props;
    }

    function track(name, options) {
        options = options || {};
        var isPageview = name === 'pageview';
        if (isPageview) endPage();

        var reason = ignoreReason(isPageview);
        if (reason) {
            console.warn('Plume did not send the event: ' + reason + '.');
            if (isPageview) page = null;
            if (options.callback) options.callback();
            return;
        }

        var payload = { name: name, url: options.url || loc.href, site: site, referrer: doc.referrer || undefined };
        var props = Object.assign(properties(script, 'data-prop-'), options.props);
        if (Object.keys(props).length) payload.props = props;
        if (options.revenue) payload.revenue = options.revenue;
        if (options.interactive === false) payload.interactive = false;
        if (hash) payload.hash = true;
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
        var payload = { name: 'engagement', url: page.url, site: site, scroll: maxScroll, engaged_ms: engaged };
        if (hash) payload.hash = true;
        sentScroll = maxScroll;
        engaged = 0;
        send(payload);
    }

    /* Page views, with navigation in single-page apps. */

    function capturePageviews() {
        var last = null;
        function view(isNavigation) {
            var current = hash ? loc.href : loc.pathname;
            if (isNavigation && current === last) return;
            last = current;
            track('pageview');
        }
        function navigate() {
            view(true);
        }

        if (hash) {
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

    /* Links, downloads, forms and elements with `data-plume-event` or with a `plume-event=...` class. */

    function closest(element, test, limit) {
        for (var depth = 0; element && depth <= limit; depth++, element = element.parentElement) {
            if (test(element)) return element;
        }
        return null;
    }

    function taggedEvent(element) {
        var name = element.getAttribute('data-plume-event');
        var props = properties(element, 'data-plume-prop-');
        /* Some site builders can add a class but no attribute. */
        element.classList.forEach(function (text) {
            var match = text.match(/^plume-(event|prop-(.+?))=(.+)$/);
            if (!match) return;
            var value = match[3].replace(/\+/g, ' ');
            if (match[2]) props[match[2]] = value;
            else name = name || value;
        });
        return name ? { name: name, props: props } : null;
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

        var element = closest(target, taggedEvent, 3);
        if (element && !closest(target, isForm, 3)) {
            var tagged = taggedEvent(element);
            if (href) tagged.props.url = href;
            return track(tagged.name, { props: tagged.props });
        }
        if (!href) return;
        if (link.host && link.host !== loc.host) {
            return track('Outbound link', { props: { url: href } });
        }
        var file = href.split(/[?#]/)[0];
        if (fileTypes().indexOf(file.split('.').pop().toLowerCase()) >= 0) {
            track('File download', { props: { url: file } });
        }
    }

    function fileTypes() {
        return FILES.concat((attribute('data-file-types') || '').split(',').filter(Boolean));
    }

    function onSubmit(event) {
        var form = event.target;
        var element = closest(form, taggedEvent, 3);
        if (element) {
            var tagged = taggedEvent(element);
            track(tagged.name, { props: tagged.props });
        } else if (script.hasAttribute('data-forms') && (form.noValidate || form.checkValidity())) {
            track('Form submission', { props: { path: loc.pathname } });
        }
    }

    track.ready = true;
    win.plume = track;
    doc.addEventListener('click', onClick, true);
    doc.addEventListener('auxclick', onClick, true);
    doc.addEventListener('submit', onSubmit, true);
    queue.forEach(function (call) {
        track.apply(null, call);
    });
    if (!script.hasAttribute('data-manual')) capturePageviews();
})();
