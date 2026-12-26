#!/usr/bin/env node
// Measures how much CPU, memory and disk Plume needs. It needs Node.js 22, Docker, sudo and the sqlite3 command.
// Usage:
//   scripts/bench.mjs ingest  [--image=plume:ci] [--limits=0.25/128m,1/512m] [--seconds=30]
//   scripts/bench.mjs reports [--image=plume:ci] [--limits=1/512m] [--events=1000000,5000000]
// Each result is one JSON line. docs/benchmarks.md describes the method.
import { execFileSync, spawnSync } from 'node:child_process';
import http from 'node:http';

const [mode, ...rest] = process.argv.slice(2);
const options = Object.fromEntries(rest.map((text) => text.replace(/^--/, '').split('=')));
const image = options.image ?? 'plume:ci';
const seconds = Number(options.seconds ?? 30);
const limits = (options.limits ?? '1/512m').split(',').map((text) => text.split('/'));
const port = Number(options.port ?? 18090);
// The container and its volume have the same name. The script removes only these two.
const name = `plume-bench-${process.pid}`;
const DOMAIN = 'example.com';
const YEAR = 365 * 86_400;

const run = (command, ...args) => execFileSync(command, args, { encoding: 'utf8' }).trim();
const inside = (...args) => run('docker', 'exec', name, ...args);
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
const round = (value, digits = 0) => Number(value.toFixed(digits));
const at = (sorted, share) => round(sorted[Math.min(sorted.length - 1, Math.floor(sorted.length * share))] ?? 0, 1);
const print = (result) => console.log(JSON.stringify(result));

/** Start the server with limits and no swap, so too little memory stops it. Returns the start time. */
async function start([cpus, memory]) {
    const limit = [`--cpus=${cpus}`, `--memory=${memory}`, `--memory-swap=${memory}`];
    const env = ['-e', `APP_URL=http://localhost:${port}`];
    run(
        'docker',
        'run',
        '-d',
        '--name',
        name,
        ...limit,
        ...env,
        '-p',
        `127.0.0.1:${port}:8080`,
        '-v',
        `${name}:/data`,
        image,
    );
    const began = performance.now();
    while (performance.now() - began < 60_000) {
        const answer = await fetch(`http://localhost:${port}/js/plume.js`).catch(() => null);
        if (answer?.ok) return round(performance.now() - began);
        await sleep(50);
    }
    throw new Error(`The server did not start: ${run('docker', 'logs', '--tail', '20', name)}`);
}

function stop() {
    spawnSync('docker', ['stop', name], { stdio: 'ignore' });
    spawnSync('docker', ['rm', '--force', name], { stdio: 'ignore' });
}

const clean = () => spawnSync('docker', ['volume', 'rm', name], { stdio: 'ignore' });
const database = () => `${run('docker', 'volume', 'inspect', '--format', '{{.Mountpoint}}', name)}/plume.sqlite`;

/** `used` is the memory of the programs. The page cache is not in it, because the system can take it back. */
function usage() {
    const files = ['memory.stat', 'cpu.stat', 'memory.events'].map((file) => `/sys/fs/cgroup/${file}`);
    const text = inside('cat', ...files);
    const value = (key) => Number(text.match(new RegExp(`^${key} (\\d+)`, 'm'))?.[1] ?? 0);
    return { used: value('anon') / 2 ** 20, cpu: value('usage_usec') / 1e6, killed: value('oom_kill') };
}

/** Do the work, and record the highest memory and the average CPU at the same time. */
async function watch(work) {
    try {
        const before = usage();
        const began = performance.now();
        let peak = before.used;
        let running = true;
        const sampler = (async () => {
            while (running) {
                peak = Math.max(peak, usage().used);
                await sleep(500);
            }
        })();
        const result = await work().finally(() => (running = false));
        await sampler;
        const after = usage();
        const elapsed = (performance.now() - began) / 1000;
        return {
            ...result,
            peak_mb: round(peak),
            cpu_cores: round((after.cpu - before.cpu) / elapsed, 2),
            killed: after.killed,
        };
    } catch (error) {
        return { error: error.message.slice(0, 200) };
    }
}

const AGENTS = [
    'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0.0.0 Safari/537.36',
    'Mozilla/5.0 (iPhone; CPU iPhone OS 18_5 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.5 Mobile/15E148 Safari/604.1',
    'Mozilla/5.0 (Macintosh; Intel Mac OS X 10.15; rv:143.0) Gecko/20100101 Firefox/143.0',
];
const PAGES = ['/', '/', '/pricing', '/docs', '/blog/a', '/blog/b', '/blog/c', '/about'];

/** Send page views of 50,000 visitors from 64 connections, as fast as the server answers. */
async function flood(duration) {
    const agent = new http.Agent({ keepAlive: true, maxSockets: 64 });
    const times = [];
    const failures = {};
    const fail = (reason) => (failures[reason] = (failures[reason] ?? 0) + 1);
    const end = performance.now() + duration * 1000;

    const send = () =>
        new Promise((resolve) => {
            const visitor = Math.floor(Math.random() * 50_000);
            const page = PAGES[Math.floor(Math.random() * PAGES.length)];
            const referrer = visitor % 2 ? 'https://www.google.com/' : null;
            const body = JSON.stringify({ name: 'pageview', url: `https://${DOMAIN}${page}`, site: DOMAIN, referrer });
            const headers = {
                Host: `localhost:${port}`,
                'Content-Type': 'text/plain',
                'Content-Length': Buffer.byteLength(body),
                'User-Agent': AGENTS[visitor % AGENTS.length],
                'X-Forwarded-For': `81.0.${visitor >> 8}.${visitor & 255}`,
            };
            const began = performance.now();
            const request = http.request(
                { agent, port, host: '127.0.0.1', method: 'POST', path: '/api/v1/events', headers },
                (answer) => {
                    answer.resume();
                    answer.on('end', () => {
                        if (answer.statusCode === 202 && !answer.headers['x-plume-drop-reason'])
                            times.push(performance.now() - began);
                        else fail(answer.headers['x-plume-drop-reason'] ?? answer.statusCode);
                        resolve();
                    });
                },
            );
            request.on('error', (error) => {
                fail(error.code);
                resolve();
            });
            request.end(body);
        });

    const connection = async () => {
        while (performance.now() < end) await send();
    };
    await Promise.all(Array.from({ length: 64 }, connection));
    agent.destroy();
    times.sort((a, b) => a - b);
    return {
        events_per_second: round(times.length / duration),
        p50_ms: at(times, 0.5),
        p95_ms: at(times, 0.95),
        p99_ms: at(times, 0.99),
        failures,
    };
}

/** Random visits of one year in the order of time, with two events for each visit. */
function seed(events) {
    const visits = Math.round(events / 2);
    const first = Math.floor(Date.now() / 1000) - YEAR;
    const pick = (values) =>
        `json_extract('${JSON.stringify(values)}', '$[' || abs(random() % ${values.length}) || ']')`;
    const sources = [
        ['Organic Search', 'Google'],
        ['Organic Search', 'Google'],
        ['Direct', ''],
        ['Organic Social', 'Reddit'],
        ['Email', 'newsletter'],
    ];
    const places = [
        ['US', 'California', 'San Francisco'],
        ['US', 'Texas', 'Austin'],
        ['MX', 'Jalisco', 'Guadalajara'],
        ['DE', 'Berlin', 'Berlin'],
    ];
    // Some pages are popular, and most pages get few views. A site with 12 million events has 240,000 pages.
    const share = 'abs(random() % 1000000) / 1000000.0';
    const page = `'/figures/marvel-legends-series-' || CAST(${share} * ${share} * ${share} * ${events / 50} AS INTEGER)`;
    const agents = [
        ['Desktop', 'Chrome', '140', 'Windows', '10'],
        ['Mobile', 'Safari', '18', 'iOS', '18'],
        ['Desktop', 'Firefox', '143', 'Mac', '15'],
    ];
    const input = `
        PRAGMA synchronous = OFF; PRAGMA cache_size = -400000; PRAGMA temp_store = MEMORY;
        WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < ${visits})
        INSERT INTO visits
        SELECT i, 1, visitor, at, at + 60, 60, 2, 2, 0, '${DOMAIN}', page, page, source ->> 0, source ->> 1, '', '', '', '', '', '',
            place ->> 0, place ->> 1, place ->> 2, agent ->> 0, agent ->> 1, agent ->> 2, agent ->> 3, agent ->> 4
        FROM (SELECT i, random() AS visitor, ${first} + i * ${YEAR} / ${visits} AS at,
            ${page} AS page,
            ${pick(sources)} AS source, ${pick(places)} AS place, ${pick(agents)} AS agent FROM n);
        INSERT INTO events (id, site_id, visit_id, visitor, at, name, hostname, path, props, scroll, engaged)
        SELECT v.id * 2 - 1 + s.step, 1, v.id, v.visitor, v.started_at + s.step * 60,
            CASE WHEN s.step = 1 AND v.id % 20 = 0 THEN 'Signup' ELSE 'pageview' END, v.hostname,
            CASE s.step WHEN 0 THEN v.entry_page ELSE ${page} END, NULL, abs(random() % 100), 30000
        FROM visits v CROSS JOIN (SELECT 0 AS step UNION ALL SELECT 1) s ORDER BY v.id, s.step;
        INSERT INTO goals (site_id, path) VALUES (1, 'Signup');
        PRAGMA wal_checkpoint(TRUNCATE);`;
    execFileSync('sudo', ['sqlite3', '-bail', database()], { input, stdio: ['pipe', 'ignore', 'inherit'] });
}

/** The queries of the dashboard at the same time, as in a browser. Returns the seconds until the last answer. */
async function dashboard(key, range, filters = []) {
    const list = (dimension) => ({
        metrics: ['visitors', 'percentage'],
        by: [dimension],
        limit: 10,
    });
    const queries = [
        { metrics: ['visitors', 'visits', 'pageviews', 'views_per_visit', 'bounce_rate', 'visit_duration'] },
        { metrics: ['visitors'], by: ['day'] },
        ...['source', 'page', 'country', 'browser'].map(list),
        { metrics: ['visitors', 'events'], by: ['goal'] },
    ];
    const headers = { Authorization: `Bearer ${key}`, 'Content-Type': 'application/json' };
    const began = performance.now();
    await Promise.all(
        queries.map(async (query) => {
            const body = JSON.stringify({ site: DOMAIN, period: range, filters, ...query });
            const answer = await fetch(`http://localhost:${port}/api/v1/query`, { method: 'POST', headers, body });
            const text = await answer.text();
            if (!answer.ok) throw new Error(`${answer.status} ${text}`);
        }),
    );
    return round((performance.now() - began) / 1000, 2);
}

async function ingest() {
    for (const limit of limits) {
        const start_ms = await start(limit);
        inside('plume', 'site:add', DOMAIN);
        await sleep(5000);
        const idle_mb = round(usage().used);
        await flood(3);
        print({ mode, cpus: limit[0], memory: limit[1], start_ms, idle_mb, ...(await watch(() => flood(seconds))) });
        stop();
        clean();
    }
}

async function reports() {
    for (const events of (options.events ?? '1000000').split(',').map(Number)) {
        await start(['2', '1g']);
        inside('plume', 'site:add', DOMAIN);
        const key = inside('plume', 'key:create', 'bench').split('\n').pop();
        stop();
        seed(events);
        await start(['2', '1g']);
        const began = performance.now();
        inside('plume', 'totals:build');
        print({ mode: 'totals', events, seconds: round((performance.now() - began) / 1000) });
        stop();
        const disk_gb = round(Number(run('sudo', 'stat', '-c', '%s', database())) / 1e9, 2);

        for (const limit of limits) {
            const facts = { events, disk_gb, cpus: limit[0], memory: limit[1] };
            // The last case has a filter, so it reads the visits and not the totals.
            const country = [['is', 'country', ['MX']]];
            for (const [range, filters] of [['28d'], ['12mo'], ['all'], ['28d', country], ['12mo', country]]) {
                await start(limit);
                spawnSync('sudo', ['sh', '-c', 'sync; echo 3 > /proc/sys/vm/drop_caches']);
                const load = await watch(async () => {
                    const first_s = await dashboard(key, range, filters).catch(() => null);
                    if (first_s === null) return { failed: true };
                    const next = [];
                    for (let i = 0; i < 3; i++) next.push(await dashboard(key, range, filters));
                    return { first_s, next_s: next.sort((a, b) => a - b)[1] };
                });
                print({ mode, range, filter: Boolean(filters), ...facts, ...load });
                stop();
            }
            await start(limit);
            const load = await watch(async () => {
                const people = async () => {
                    for (let i = 0; i < 4; i++) await dashboard(key, '28d');
                };
                const [result] = await Promise.all([flood(15), people()]);
                return result;
            });
            print({ mode: 'ingest with reports', ...facts, ...load });
            stop();
        }
        clean();
    }
}

process.on('exit', () => {
    stop();
    clean();
});

if (mode === 'ingest') await ingest();
else if (mode === 'reports') await reports();
else {
    console.error('Usage: scripts/bench.mjs ingest|reports [--image=] [--limits=] [--events=] [--seconds=]');
    process.exitCode = 1;
}
