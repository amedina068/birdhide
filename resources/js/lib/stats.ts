import { useEffect, useState } from 'react';

export type Operator = 'is' | 'is_not' | 'contains' | 'contains_not';
export type Filter = [dimension: string, operator: Operator, values: string[]];

export interface Query {
    metrics: string[];
    period: string | [string, string];
    by?: string[];
    filters?: Filter[];
    limit?: number;
    count?: boolean;
    labels?: boolean;
    compare?: string;
}

/** The actions that come after the steps, or before them. */
export interface JourneyQuery {
    query: Query;
    steps: string[];
    back: boolean;
}

export interface Row {
    dimensions: string[];
    metrics: (number | null)[];
}

export interface Report {
    results: Row[];
    meta: { time_labels?: string[]; days?: [string, string]; total_rows?: number };
    comparison?: Report;
}

export function csrfToken() {
    const match = document.cookie.match(/(?:^|; )XSRF-TOKEN=([^;]*)/);
    return match ? decodeURIComponent(match[1]) : '';
}

/** Post a query to a report endpoint of the site. */
async function fetchReport<T>(url: string, query: Query, signal: AbortSignal): Promise<T> {
    const response = await fetch(url, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json', Accept: 'application/json', 'X-XSRF-TOKEN': csrfToken() },
        body: JSON.stringify(query),
        signal,
    }).catch((error: Error) => {
        throw error.name === 'AbortError' ? error : new Error('Cannot connect to the server.');
    });
    if (response.ok) return (await response.json()) as T;
    if (response.status === 419 || response.status === 404)
        throw new Error('You cannot open this dashboard anymore. Reload the page.');
    const body = (await response.json().catch(() => null)) as { error?: string } | null;
    throw new Error(body?.error ?? 'The server did not answer the query.');
}

/** The last answers. A return to a tab or to a period then shows its data at once, and loads it again. */
const answers = new Map<string, unknown>();
const MAX_ANSWERS = 60;

function remember(key: string, data: unknown) {
    answers.delete(key);
    answers.set(key, data);
    if (answers.size > MAX_ANSWERS) answers.delete(answers.keys().next().value ?? '');
}

/** The next person on this computer must not see the reports of the last one. */
export function forgetReports() {
    answers.clear();
}

export interface Result<T> {
    data: T | null;
    error: string | null;
    loading: boolean;
    retry: () => void;
}

/**
 * Load a report again when the query changes, or when `tick` changes. The old data stays visible until then, unless
 * the new query has other columns. Old values under new column names are wrong.
 */
export function useReport<T = Report>(url: string, query: Query | JourneyQuery | null, tick = 0): Result<T> {
    const [result, setResult] = useState<Omit<Result<T>, 'retry'> & { shape: string; key: string }>({
        data: null,
        error: null,
        loading: true,
        shape: '',
        key: '',
    });
    const [tries, setTries] = useState(0);
    const retry = () => setTries((count) => count + 1);
    const key = query && JSON.stringify(query);
    const shape = `${url} ${JSON.stringify(query && ('steps' in query ? [query.steps, query.back] : [query.metrics, query.by]))}`;

    useEffect(() => {
        if (!key) return;
        const controller = new AbortController();
        const known = answers.get(url + key) as T | undefined;
        setResult((current) =>
            known ? { data: known, error: null, loading: true, shape, key } : { ...current, loading: true },
        );
        fetchReport<T>(url, JSON.parse(key) as Query, controller.signal).then(
            (data) => {
                remember(url + key, data);
                setResult({ data, error: null, loading: false, shape, key });
            },
            (error: Error) => {
                if (error.name === 'AbortError') return;
                // Old numbers are better than no numbers. The bar tells the person that the connection stopped.
                const data = (answers.get(url + key) as T | undefined) ?? null;
                setResult({ data, error: data ? null : error.message, loading: false, shape, key });
            },
        );
        return () => controller.abort();
    }, [url, key, shape, tick, tries]);

    // Until the effect starts, the result is the one of the previous query.
    const loading = result.loading || (!!key && result.key !== key);

    return result.shape === shape ? { ...result, loading, retry } : { data: null, error: null, loading: true, retry };
}
