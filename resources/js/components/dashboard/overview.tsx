import { useEffect, useRef, useState } from 'react';
import { ArrowDown, ArrowUp } from 'lucide-react';
import { Card } from '@/components/ui/card';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { Skeleton } from '@/components/ui/skeleton';
import { dateRange, hasGoal, intervals, PERIODS, type Site, type View } from '@/lib/dashboard';
import { formatMetric, formatRange, METRICS } from '@/lib/format';
import { type Report, useReport } from '@/lib/stats';
import { cn } from '@/lib/utils';
import { Chart } from './chart';
import { Failure } from './failure';

/** The headline numbers depend on the filters: a goal has conversions, and one page has a reading time. */
function headlineMetrics(view: View) {
    if (hasGoal(view.filters)) return ['visitors', 'events', 'conversion_rate'];
    if (view.period === 'realtime') return ['visitors', 'visits', 'pageviews'];
    if (view.filters.some(([, dimension]) => dimension === 'event:page')) {
        return ['visitors', 'visits', 'pageviews', 'bounce_rate', 'time_on_page', 'scroll_depth'];
    }
    return ['visitors', 'visits', 'pageviews', 'views_per_visit', 'bounce_rate', 'visit_duration'];
}

interface Props {
    site: Site;
    view: View;
    change: (view: Partial<View>) => void;
    tick: number;
}

export function Overview({ site, view, change, tick }: Props) {
    const metrics = headlineMetrics(view);
    const metric = metrics.includes(view.metric) ? view.metric : metrics[0];
    const units = intervals(view);
    const unit = units.includes(view.interval) ? view.interval : units[0];
    const comparison = view.comparison === 'none' || view.period === 'all' ? undefined : view.comparison;

    const base = { date_range: dateRange(view), filters: view.filters };
    const totals = useReport(`/sites/${site.domain}/query`, { ...base, metrics, include: { comparison } }, tick);
    const chart = useReport(
        `/sites/${site.domain}/query`,
        { ...base, metrics: [metric], dimensions: [`time:${unit}`], include: { comparison, time_labels: true } },
        tick,
    );
    const values = totals.data?.results[0]?.metrics;
    const previous = totals.data?.comparison?.results[0]?.metrics;
    const converts = hasGoal(view.filters);
    const name = (key: string) => {
        if (converts && key === 'visitors') return 'Unique conversions';
        return converts && key === 'events' ? 'Total conversions' : METRICS[key];
    };

    const error = totals.error ?? chart.error;
    const period = PERIODS.find(([key]) => key === view.period)?.[1] ?? 'Selected dates';
    const news = useNews(
        JSON.stringify([base, comparison, metric]),
        !totals.loading && values
            ? `${period}: ${formatMetric(metric, values[metrics.indexOf(metric)], true)} ${name(metric).toLowerCase()}.`
            : null,
    );

    return (
        <Card className="gap-0 overflow-hidden py-0">
            <p role="status" className="sr-only">
                {news}
            </p>
            <div
                className="grid grid-cols-2 sm:grid-cols-3 lg:grid-cols-6"
                role="group"
                aria-label="Metric of the chart"
            >
                {metrics.map((key, index) => (
                    <button
                        key={key}
                        type="button"
                        aria-pressed={key === metric}
                        onClick={() => change({ metric: key })}
                        className={cn(
                            'hover:bg-accent/60 focus-visible:ring-ring border-b-2 border-transparent px-4 py-3 text-left outline-hidden focus-visible:ring-2 focus-visible:ring-inset',
                            key === metric && 'border-chart',
                        )}
                    >
                        <span className="text-muted-foreground block truncate text-xs">{name(key)}</span>
                        {values || totals.error ? (
                            <span className="mt-1 block text-xl font-semibold">
                                {formatMetric(key, values?.[index])}
                            </span>
                        ) : (
                            <Skeleton className="mt-1.5 mb-0.5 h-6 w-16" />
                        )}
                        <Change metric={key} now={values?.[index]} before={previous?.[index]} shown={!!comparison} />
                    </button>
                ))}
            </div>
            <div className="border-t p-4">
                <div className="mb-2 flex min-h-8 items-center justify-between gap-4 pointer-coarse:min-h-11">
                    <Legend report={chart.data} />
                    {units.length > 1 && (
                        <Select value={unit} onValueChange={(interval) => change({ interval })}>
                            <SelectTrigger size="sm" aria-label="Interval of the chart">
                                <SelectValue />
                            </SelectTrigger>
                            <SelectContent>
                                {units.map((name) => (
                                    <SelectItem key={name} value={name}>
                                        By {name}
                                    </SelectItem>
                                ))}
                            </SelectContent>
                        </Select>
                    )}
                </div>
                {error ? (
                    <Failure
                        className="h-[260px] content-center py-0"
                        error={error}
                        retry={() => {
                            totals.retry();
                            chart.retry();
                        }}
                    />
                ) : chart.data ? (
                    <div className={cn('transition-opacity', chart.loading && 'opacity-60')}>
                        <Chart
                            report={chart.data}
                            metric={metric}
                            unit={unit}
                            timezone={site.timezone}
                            onSelect={(from, to) => change({ period: 'custom', from, to, interval: '' })}
                        />
                    </div>
                ) : (
                    <Skeleton className="h-[260px]" />
                )}
            </div>
        </Card>
    );
}

/** The text for a screen reader. It changes when the person changes the report, and not at each automatic update. */
function useNews(key: string, text: string | null) {
    const [news, setNews] = useState('');
    const said = useRef('');

    useEffect(() => {
        if (text === null || said.current === key) return;
        said.current = key;
        setNews(text);
    }, [key, text]);

    return news;
}

function Legend({ report }: { report: Report | null }) {
    const range = (labels?: string[]) => labels?.length && formatRange(labels[0], labels[labels.length - 1]);
    const now = range(report?.meta.time_labels);
    const before = report?.comparison?.results.length ? range(report.comparison.meta.time_labels) : null;

    return (
        <ul className="text-muted-foreground flex flex-wrap gap-x-4 text-xs">
            {now && (
                <li className="flex items-center gap-2">
                    <i className="bg-chart h-0.5 w-4" aria-hidden /> {now}
                </li>
            )}
            {before && (
                <li className="flex items-center gap-2">
                    <i className="border-muted-foreground w-4 border-t-2 border-dashed" aria-hidden /> {before}
                </li>
            )}
        </ul>
    );
}

interface ChangeProps {
    metric: string;
    now?: number | null;
    before?: number | null;
    shown: boolean;
}

function Change({ metric, now, before, shown }: ChangeProps) {
    // The empty line keeps the height of the card.
    if (!shown) return <span className="block h-4" />;
    if (typeof now !== 'number' || typeof before !== 'number' || before === 0) {
        return <span className="text-muted-foreground block text-xs">–</span>;
    }
    // A change of a rate is a difference in points. A change of a count is a share of the old count.
    const rate = metric.endsWith('_rate') || metric === 'scroll_depth';
    const change = rate ? Math.round((now - before) * 10) / 10 : Math.round(((now - before) / before) * 100);
    if (change === 0) return <span className="text-muted-foreground block text-xs">No change</span>;
    const good = metric === 'bounce_rate' ? change < 0 : change > 0;
    const Arrow = change > 0 ? ArrowUp : ArrowDown;

    return (
        <span className={cn('flex items-center gap-0.5 text-xs', good ? 'text-good' : 'text-destructive')}>
            <Arrow className="size-3" aria-hidden />
            <span className="sr-only">{change > 0 ? 'Increase of' : 'Decrease of'}</span>
            {Math.abs(change)}
            {rate ? (Math.abs(change) === 1 ? ' point' : ' points') : '%'}
        </span>
    );
}
