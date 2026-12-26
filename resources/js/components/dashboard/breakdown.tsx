import { Download, Expand, ExternalLink } from 'lucide-react';
import { Fragment, useState } from 'react';
import { Button } from '@/components/ui/button';
import { Dialog, DialogContent, DialogDescription, DialogHeader, DialogTitle } from '@/components/ui/dialog';
import { Input } from '@/components/ui/input';
import { Skeleton } from '@/components/ui/skeleton';
import { dateRange, dimensionLabel, hasGoal, type Site, type View, withFilter } from '@/lib/dashboard';
import { flag, formatMetric, METRICS, valueName } from '@/lib/format';
import { type Filter, type Row, useReport } from '@/lib/stats';
import { cn } from '@/lib/utils';
import { Failure } from './failure';
import { Mark } from './mark';

export interface PanelProps {
    site: Site;
    view: View;
    change: (view: Partial<View>) => void;
    tick: number;
}

interface Props extends PanelProps {
    dimension: string;
    /** The endpoint of the site that answers the query. */
    source?: 'query' | 'searches';
    /** Filters that only this list uses. */
    filters?: Filter[];
    metrics?: string[];
    /** The second column. The default is the share, or the conversion rate of a goal. */
    second?: string;
}

/** The ten largest values of one dimension. A click on a value filters the dashboard. */
export function Breakdown({
    site,
    view,
    change,
    tick,
    dimension,
    source = 'query',
    filters = [],
    metrics: fixed,
    second,
}: Props) {
    const [open, setOpen] = useState(false);
    const converts = hasGoal(view.filters);
    const metrics = fixed ?? ['visitors', second ?? (converts ? 'group_conversion_rate' : 'percentage')];
    const { data, error, loading, retry } = useReport(
        `/sites/${site.domain}/${source}`,
        {
            metrics: source === 'query' ? metrics : ['visitors'],
            period: dateRange(view),
            by: source === 'query' ? [dimension] : [],
            filters: [...view.filters, ...filters],
            limit: 10,
            count: true,
        },
        tick,
    );
    const select = (value: string) => {
        setOpen(false);
        change({ filters: withFilter([...view.filters, ...filters], [dimension, 'is', [value]]) });
    };

    if (error) return <Failure error={error} retry={retry} />;
    if (!data) {
        return (
            <div className="grid gap-1.5 pt-7">
                {Array.from({ length: 8 }, (_, index) => (
                    <Skeleton key={index} className="h-8" />
                ))}
            </div>
        );
    }
    if (data.results.length === 0) {
        return <p className="text-muted-foreground py-16 text-center text-sm">No data for this period.</p>;
    }

    return (
        <div className={cn('flex flex-1 flex-col transition-opacity', loading && 'opacity-60')}>
            <Rows
                rows={data.results}
                dimension={dimension}
                metrics={metrics}
                site={site}
                onSelect={source === 'query' ? select : undefined}
            />
            {(data.meta.total_rows ?? 0) > data.results.length && (
                <Button variant="ghost" size="sm" className="mt-3 -ml-2.5 self-start" onClick={() => setOpen(true)}>
                    <Expand /> Show all {data.meta.total_rows}
                </Button>
            )}
            {open && (
                <Details
                    site={site}
                    view={view}
                    dimension={dimension}
                    filters={filters}
                    fixed={fixed}
                    onClose={() => setOpen(false)}
                    onSelect={select}
                />
            )}
        </div>
    );
}

interface RowsProps {
    rows: Row[];
    dimension: string;
    metrics: string[];
    site: Site;
    /** Without this function, a row is only text. */
    onSelect?: (value: string) => void;
}

/** The short names for the narrow columns. */
const HEADINGS: Record<string, string> = {
    visitors: 'Visitors',
    conversion_rate: 'Conversion',
    group_conversion_rate: 'Conversion',
};

function Rows({ rows, dimension, metrics, site, onSelect }: RowsProps) {
    const max = Math.max(...rows.map((row) => row.metrics[0] ?? 0), 1);

    return (
        <table className="w-full table-fixed text-sm">
            <thead>
                <tr className="text-muted-foreground text-[0.8125rem]">
                    <th scope="col" className="pb-2 text-left font-medium">
                        {dimensionLabel(dimension)}
                    </th>
                    {metrics.map((metric, index) => (
                        <th
                            key={metric}
                            scope="col"
                            className={cn(
                                'w-16 pb-2 text-right align-bottom font-medium',
                                metric.endsWith('conversion_rate') && 'w-20',
                                metric === 'events' && 'w-24',
                                metric === 'revenue' && 'w-20',
                                index > 1 && 'w-28 max-sm:hidden',
                            )}
                        >
                            {HEADINGS[metric] ?? METRICS[metric]}
                        </th>
                    ))}
                </tr>
            </thead>
            <tbody>
                {rows.map((row) => {
                    const value = row.dimensions[0];
                    const name = valueName(dimension, value);
                    // A phone has no space for these columns, so they are a second line.
                    const rest = metrics.slice(2).map((metric, index) => {
                        const text = formatMetric(metric, row.metrics[index + 2]);
                        return `${METRICS[metric]} ${text}`;
                    });
                    const page = ['page', 'entry_page', 'exit_page'].includes(dimension);
                    return (
                        <Fragment key={value}>
                            <tr
                                className={cn('group border-b', onSelect && 'cursor-pointer')}
                                onClick={() => onSelect?.(value)}
                            >
                                <td>
                                    <div className="relative flex items-center">
                                        <span
                                            className="bg-bar absolute -bottom-px left-0 h-[3px]"
                                            style={{ width: `${((row.metrics[0] ?? 0) / max) * 100}%` }}
                                            aria-hidden
                                        />
                                        <span className="mr-2.5 flex w-6 shrink-0 justify-center" aria-hidden>
                                            {dimension === 'country' && flag(value) ? (
                                                <span className="text-lg leading-none">{flag(value)}</span>
                                            ) : (
                                                <Mark dimension={dimension} value={name} />
                                            )}
                                        </span>
                                        <button
                                            type="button"
                                            title={name}
                                            disabled={!onSelect}
                                            className="enabled:hover:underline focus-visible:ring-ring relative min-w-0 my-2 rounded-sm pr-2 text-left outline-hidden focus-visible:ring-2 line-clamp-2 wrap-anywhere pointer-coarse:line-clamp-6 pointer-coarse:min-h-11"
                                        >
                                            {page ? <Path text={name} /> : name}
                                        </button>
                                        {/* An imported value such as `@other.example` makes a link to another host. */}
                                        {page && value.startsWith('/') && (
                                            <a
                                                href={`https://${site.domain}${value}`}
                                                target="_blank"
                                                rel="noreferrer"
                                                onClick={(event) => event.stopPropagation()}
                                                aria-label={`Open ${value} in a new tab`}
                                                className="text-muted-foreground relative shrink-0 p-1.5 opacity-0 group-hover:opacity-100 focus-visible:opacity-100 pointer-coarse:p-3.5 pointer-coarse:opacity-100"
                                            >
                                                <ExternalLink className="size-3.5" />
                                            </a>
                                        )}
                                    </div>
                                </td>
                                {row.metrics.map((metric, index) => (
                                    <td
                                        key={metrics[index]}
                                        className={cn(
                                            'pl-2 text-right tabular-nums py-2 align-top',
                                            index === 0 ? 'font-medium' : 'text-muted-foreground',
                                            index > 1 && 'max-sm:hidden',
                                        )}
                                    >
                                        {formatMetric(metrics[index], metric)}
                                    </td>
                                ))}
                            </tr>
                            {rest.length > 0 && (
                                <tr className="sm:hidden">
                                    <td colSpan={3} className="text-muted-foreground pt-1.5 pb-3 text-xs">
                                        {rest.join(' · ')}
                                    </td>
                                </tr>
                            )}
                        </Fragment>
                    );
                })}
            </tbody>
        </table>
    );
}

/** A long path breaks after a slash, not in a word. */
function Path({ text }: { text: string }) {
    return text.split(/(?<=\/)/).map((part, index) => (
        <Fragment key={index}>
            {part}
            <wbr />
        </Fragment>
    ));
}

interface DetailsProps extends Omit<PanelProps, 'change' | 'tick'> {
    dimension: string;
    filters: Filter[];
    fixed?: string[];
    onClose: () => void;
    onSelect: (value: string) => void;
}

function detailMetrics(dimension: string, converts: boolean, fixed?: string[]) {
    if (fixed) return fixed;
    if (converts) return ['visitors', 'group_conversion_rate'];
    if (dimension === 'page') return ['visitors', 'pageviews', 'bounce_rate', 'time_on_page', 'scroll_depth'];
    return ['visitors', 'visits', 'bounce_rate', 'visit_duration'];
}

function Details({ site, view, dimension, filters, fixed, onClose, onSelect }: DetailsProps) {
    const [search, setSearch] = useState('');
    const metrics = [
        ...detailMetrics(dimension, hasGoal(view.filters), fixed),
        ...(site.revenue && !fixed && dimension !== 'page' ? ['revenue'] : []),
    ];
    const { data, error, retry } = useReport(`/sites/${site.domain}/query`, {
        metrics,
        period: dateRange(view),
        by: [dimension],
        filters: [...view.filters, ...filters],
    });
    const text = search.toLowerCase();
    const rows = data?.results.filter((row) => valueName(dimension, row.dimensions[0]).toLowerCase().includes(text));

    function download() {
        // A spreadsheet runs a cell that starts with one of these characters as a formula.
        const cell = (value: string | number | null) => {
            const plain = String(value ?? '');
            const safe = typeof value === 'string' && /^[=+\-@\t\r]/.test(plain) ? `'${plain}` : plain;
            return `"${safe.replaceAll('"', '""')}"`;
        };
        const lines = [
            [dimensionLabel(dimension), ...metrics],
            ...(rows ?? []).map((row) => [...row.dimensions, ...row.metrics]),
        ];
        const csv = lines.map((line) => line.map(cell).join(',')).join('\n');
        const link = document.createElement('a');
        link.href = URL.createObjectURL(new Blob([csv], { type: 'text/csv' }));
        link.download = `${site.domain}-${dimension.replace(/^.*:/, '')}.csv`;
        link.click();
        URL.revokeObjectURL(link.href);
    }

    return (
        <Dialog open onOpenChange={(open) => !open && onClose()}>
            <DialogContent className="flex max-h-[85dvh] flex-col sm:max-w-3xl">
                <DialogHeader>
                    <DialogTitle>{dimensionLabel(dimension)}</DialogTitle>
                    <DialogDescription>Select a row to filter the dashboard.</DialogDescription>
                </DialogHeader>
                <div className="flex gap-2">
                    <Input
                        type="search"
                        placeholder="Search"
                        aria-label="Search the list"
                        value={search}
                        onChange={(event) => setSearch(event.target.value)}
                    />
                    <Button variant="outline" onClick={download} disabled={!rows?.length}>
                        <Download /> CSV
                    </Button>
                </div>
                <div className="min-h-0 flex-1 overflow-y-auto [@media(max-height:32rem)]:flex-none [@media(max-height:32rem)]:overflow-visible">
                    {error && <Failure error={error} retry={retry} />}
                    {!data && !error && <Skeleton className="h-64" />}
                    {rows && (
                        <Rows
                            rows={rows.slice(0, 500)}
                            dimension={dimension}
                            metrics={metrics}
                            site={site}
                            onSelect={onSelect}
                        />
                    )}
                    {rows && rows.length > 500 && (
                        <p className="text-muted-foreground py-3 text-center text-sm">
                            The list shows the first 500 rows. The CSV file has all {rows.length} rows.
                        </p>
                    )}
                </div>
            </DialogContent>
        </Dialog>
    );
}
