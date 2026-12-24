import { router } from '@inertiajs/react';
import { useEffect, useState } from 'react';
import type { Filter, Query } from './stats';

export interface Site {
    domain: string;
    timezone: string;
    public: boolean;
}

export interface Segment {
    id: number;
    name: string;
    filters: Filter[];
}

export const PERIODS: [string, string][] = [
    ['realtime', 'Last 30 minutes'],
    ['day', 'Today'],
    ['yesterday', 'Yesterday'],
    ['24h', 'Last 24 hours'],
    ['7d', 'Last 7 days'],
    ['28d', 'Last 28 days'],
    ['91d', 'Last 91 days'],
    ['month', 'Month to date'],
    ['last_month', 'Last month'],
    ['year', 'Year to date'],
    ['12mo', 'Last 12 months'],
    ['all', 'All time'],
];

export const DIMENSIONS: Record<string, string> = {
    'visit:channel': 'Channel',
    'visit:source': 'Source',
    'visit:referrer': 'Referrer',
    'visit:utm_medium': 'UTM medium',
    'visit:utm_source': 'UTM source',
    'visit:utm_campaign': 'UTM campaign',
    'visit:utm_content': 'UTM content',
    'visit:utm_term': 'UTM term',
    'event:page': 'Page',
    'visit:entry_page': 'Entry page',
    'visit:exit_page': 'Exit page',
    'event:hostname': 'Hostname',
    'visit:country': 'Country',
    'visit:region': 'Region',
    'visit:city': 'City',
    'visit:browser': 'Browser',
    'visit:browser_version': 'Browser version',
    'visit:os': 'Operating system',
    'visit:os_version': 'OS version',
    'visit:device': 'Device',
    'event:goal': 'Goal',
    search: 'Search term',
};

export const OPERATORS: [Filter[0], string][] = [
    ['is', 'is'],
    ['is_not', 'is not'],
    ['contains', 'contains'],
    ['contains_not', 'does not contain'],
];

export function dimensionLabel(dimension: string) {
    return DIMENSIONS[dimension] ?? dimension.replace('event:props:', '');
}

export interface View {
    period: string;
    from: string;
    to: string;
    comparison: string;
    metric: string;
    interval: string;
    filters: Filter[];
}

const DEFAULTS: View = {
    period: '28d',
    from: '',
    to: '',
    comparison: 'previous_period',
    metric: 'visitors',
    interval: '',
    filters: [],
};

const TEXT_KEYS = ['period', 'from', 'to', 'comparison', 'metric', 'interval'] as const;

function readView(period: string): View {
    const params = new URLSearchParams(window.location.search);
    const view = { ...DEFAULTS, period };
    for (const key of TEXT_KEYS) view[key] = params.get(key) ?? view[key];
    view.filters = params.getAll('f').flatMap((text) => {
        try {
            const filter = JSON.parse(text) as Filter;
            return Array.isArray(filter) && Array.isArray(filter[2]) ? [filter] : [];
        } catch {
            return [];
        }
    });
    return view;
}

/**
 * The state of the dashboard is in the URL, so a bookmark or a shared link opens the same view. A change of the period
 * or of the filters adds an entry to the history, so the Back button goes to the previous view.
 */
export function useView(period: string) {
    const [view, setView] = useState(() => readView(period));

    useEffect(() => {
        const restore = () => setView(readView(period));
        window.addEventListener('popstate', restore);
        return () => window.removeEventListener('popstate', restore);
    }, [period]);

    function change(change: Partial<View>) {
        const next = { ...view, ...change };
        const params = new URLSearchParams();
        const defaults = { ...DEFAULTS, period };
        for (const key of TEXT_KEYS) if (next[key] !== defaults[key]) params.set(key, next[key]);
        for (const filter of next.filters) params.append('f', JSON.stringify(filter));
        const search = params.toString();
        const url = search ? `${window.location.pathname}?${search}` : window.location.pathname;
        const visit = { url, preserveState: true, preserveScroll: true };
        if ('period' in change || 'filters' in change) router.push(visit);
        else router.replace(visit);
        setView(next);
    }

    return [view, change] as const;
}

export function dateRange(view: View): Query['date_range'] {
    return view.period === 'custom' ? [view.from, view.to] : view.period;
}

/** Replace the filter of the same dimension, because two values of one dimension never match together. */
export function withFilter(filters: Filter[], filter: Filter): Filter[] {
    return [...filters.filter(([, dimension]) => dimension !== filter[1]), filter];
}

export function hasGoal(filters: Filter[]) {
    return filters.some(([, dimension]) => dimension === 'event:goal' || dimension.startsWith('event:props:'));
}

/** The first interval is the default. */
export function intervals(view: View): string[] {
    switch (view.period) {
        case 'realtime':
            return ['minute'];
        case 'day':
        case 'yesterday':
        case '24h':
            return ['hour'];
        case '7d':
            return ['day', 'hour'];
        case '28d':
        case 'month':
        case 'last_month':
            return ['day', 'week'];
        case '91d':
            return ['day', 'week', 'month'];
        case 'year':
        case '12mo':
        case 'all':
            return ['month', 'week', 'day'];
        default: {
            const days = (Date.parse(view.to) - Date.parse(view.from)) / 86_400_000;
            if (days < 2) return ['hour'];
            return days <= 92 ? ['day', 'week'] : ['month', 'week', 'day'];
        }
    }
}
