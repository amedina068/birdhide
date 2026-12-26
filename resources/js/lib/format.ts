const compact = new Intl.NumberFormat('en', { notation: 'compact', maximumFractionDigits: 1 });
const full = new Intl.NumberFormat('en');
const regions = new Intl.DisplayNames(['en'], { type: 'region' });

export const METRICS: Record<string, string> = {
    visitors: 'Unique visitors',
    visits: 'Visits',
    pageviews: 'Page views',
    views_per_visit: 'Views per visit',
    bounce_rate: 'Bounce rate',
    visit_duration: 'Visit duration',
    events: 'Total events',
    conversion_rate: 'Conversion rate',
    group_conversion_rate: 'Conversion rate',
    scroll_depth: 'Scroll depth',
    time_on_page: 'Time on page',
    percentage: 'Share',
    revenue: 'Revenue',
    average_revenue: 'Average revenue',
    clicks: 'Clicks',
    impressions: 'Impressions',
    ctr: 'Click rate',
    position: 'Position',
};

/** What each headline number means, in plain words. */
export const MEANINGS: Record<string, string> = {
    visitors: 'Different people. A person counts one time each day.',
    visits: 'Each time that a person comes. A visit ends after 30 minutes with no action.',
    pageviews: 'Each time that a page opens.',
    views_per_visit: 'The pages that a person opens in one visit, on average.',
    bounce_rate: 'The visits with one page and no other action.',
    visit_duration: 'The time from the first to the last action of a visit, on average.',
    events: 'Each time that the goal happens. One person can count many times.',
    conversion_rate: 'The visitors that reach the goal.',
    revenue: 'The amounts of all the events, in the currency of the site.',
    average_revenue: 'The amount of one event, on average.',
    scroll_depth: 'The part of the page that a person sees, on average.',
    time_on_page: 'The time that a person looks at the page, on average.',
};

let currency = 'USD';

/** One dashboard is open at a time, so all its numbers have the same currency. */
export function setCurrency(code: string) {
    currency = code;
}

function formatMoney(value: number, exact: boolean) {
    const short = !exact && Math.abs(value) >= 10_000;
    return new Intl.NumberFormat('en', {
        style: 'currency',
        currency,
        currencyDisplay: 'narrowSymbol',
        ...(short && { notation: 'compact', maximumFractionDigits: 1 }),
        ...(!exact && !short && Number.isInteger(value) && { maximumFractionDigits: 0 }),
    }).format(value);
}

export function formatMetric(metric: string, value: number | null | undefined, exact = false) {
    if (value === null || value === undefined) return '–';
    switch (metric) {
        case 'bounce_rate':
        case 'scroll_depth':
            return `${value}%`;
        case 'conversion_rate':
        case 'group_conversion_rate':
        case 'percentage':
        case 'ctr':
            return `${value < 10 ? Math.round(value * 10) / 10 : Math.round(value)}%`;
        case 'revenue':
        case 'average_revenue':
            return formatMoney(value, exact);
        case 'visit_duration':
        case 'time_on_page':
            return formatDuration(value);
        case 'views_per_visit':
        case 'position':
            return value.toFixed(exact ? 2 : 1);
        default:
            return exact || value < 10_000 ? full.format(value) : compact.format(value);
    }
}

function formatDuration(seconds: number) {
    if (seconds < 60) return `${seconds}s`;
    if (seconds < 3600) return `${Math.floor(seconds / 60)}m ${String(seconds % 60).padStart(2, '0')}s`;
    return `${Math.floor(seconds / 3600)}h ${Math.floor((seconds % 3600) / 60)}m`;
}

/** The labels of the server are local times of the site, so this function must not convert them. */
export function formatTime(label: string, unit: string, long = false) {
    const date = new Date(`${label.replace(' ', 'T')}${label.includes(' ') ? '' : 'T00:00:00'}Z`);
    const format = (options: Intl.DateTimeFormatOptions) =>
        new Intl.DateTimeFormat('en', { timeZone: 'UTC', ...options }).format(date);
    switch (unit) {
        case 'minute':
        case 'hour':
            return format({
                hour: 'numeric',
                minute: '2-digit',
                ...(long && { weekday: 'short', month: 'short', day: 'numeric' }),
            });
        case 'month':
            return format({ month: long ? 'long' : 'short', year: 'numeric' });
        default: {
            const day = format({ month: 'short', day: 'numeric', ...(long && { weekday: 'short', year: 'numeric' }) });
            return unit === 'week' && long ? `Week of ${day}` : day;
        }
    }
}

/** Two days as one text, for example "Dec 1 – 23, 2026". */
export function formatRange(from: string, to: string) {
    const format = new Intl.DateTimeFormat('en', { timeZone: 'UTC', month: 'short', day: 'numeric', year: 'numeric' });
    return format.formatRange(new Date(`${from.slice(0, 10)}T00:00:00Z`), new Date(`${to.slice(0, 10)}T00:00:00Z`));
}

/** The day of a moment of the server, in seconds. */
export function formatDate(seconds: number) {
    return new Intl.DateTimeFormat('en', { dateStyle: 'medium' }).format(seconds * 1000);
}

export function countryName(code: string) {
    try {
        return /^[A-Z]{2}$/.test(code) ? (regions.of(code) ?? code) : code;
    } catch {
        return code;
    }
}

export function valueName(dimension: string, value: string) {
    return dimension === 'country' ? countryName(value) : value;
}

export function flag(code: string) {
    if (!/^[A-Z]{2}$/.test(code)) return '';
    return String.fromCodePoint(0x1f1a5 + code.charCodeAt(0), 0x1f1a5 + code.charCodeAt(1));
}
