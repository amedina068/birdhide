import { X } from 'lucide-react';
import { useState } from 'react';
import { Button } from '@/components/ui/button';
import { Skeleton } from '@/components/ui/skeleton';
import { dateRange } from '@/lib/dashboard';
import { formatMetric } from '@/lib/format';
import { type Report, useReport } from '@/lib/stats';
import { cn } from '@/lib/utils';
import type { PanelProps } from './breakdown';
import { Failure } from './failure';

interface Journey {
    visits: number;
    ends: number;
    next: { step: string; visits: number }[];
}

const DIRECTIONS = [
    [false, 'After'],
    [true, 'Before'],
] as const;

const MAX_STEPS = 10;

/** The person selects an action, then the action that follows it, and so on. */
export function Journeys({ site, view, tick }: PanelProps) {
    const [steps, setSteps] = useState<string[]>([]);
    const [back, setBack] = useState(false);
    const query = { metrics: ['visits'], period: dateRange(view), filters: view.filters };
    const pages = useReport<Report>(`${site.base}/query`, { ...query, by: ['page'], limit: 8 }, tick);
    const goals = useReport<Report>(`${site.base}/query`, { ...query, by: ['goal'], limit: 20 }, tick);
    const journey = useReport<Journey>(`${site.base}/journeys`, steps.length > 0 ? { query, steps, back } : null, tick);

    const start = steps.length === 0;
    const failed = start ? (pages.error ? pages : goals) : journey;
    if (failed.error) return <Failure error={failed.error} retry={failed.retry} />;

    const visitsOf = (report: Report | null | undefined, name: (value: string) => string) =>
        (report?.results ?? []).map((row) => ({
            step: name(String(row.dimensions[0])),
            visits: Number(row.metrics[0]),
        }));
    const rows = start
        ? [
              ...visitsOf(pages.data, (page) => `Visit ${page}`),
              ...visitsOf(goals.data, (goal) => goal).filter((row) => !row.step.startsWith('Visit ')),
          ].sort((left, right) => right.visits - left.visits)
        : (journey.data?.next ?? []);
    const loading = start ? !pages.data || !goals.data : !journey.data;
    const total = start ? Math.max(1, ...rows.map((row) => row.visits)) : (journey.data?.visits ?? 0);
    const full = steps.length >= MAX_STEPS;

    return (
        <>
            <div className="flex flex-wrap items-center gap-2">
                <div className="flex rounded-md border p-0.5" role="group" aria-label="Direction of the journey">
                    {DIRECTIONS.map(([value, name]) => (
                        <button
                            key={name}
                            type="button"
                            aria-pressed={back === value}
                            onClick={() => {
                                setBack(value);
                                setSteps(steps.slice(0, 1));
                            }}
                            className={cn(
                                'focus-visible:ring-ring rounded-sm px-2 py-0.5 text-sm outline-hidden focus-visible:ring-2 pointer-coarse:min-h-11',
                                back === value ? 'bg-secondary font-medium' : 'text-muted-foreground',
                            )}
                        >
                            {name}
                        </button>
                    ))}
                </div>
                {!start && (
                    <Button variant="ghost" size="sm" onClick={() => setSteps([])}>
                        <X /> Start again
                    </Button>
                )}
            </div>
            {!start && (
                <ol className="flex flex-wrap items-center gap-1.5 text-sm" aria-label="Steps of the journey">
                    {steps.map((step, index) => (
                        <li key={index} className="flex min-w-0 items-center gap-1.5">
                            {index > 0 && (
                                <span className="text-muted-foreground" aria-hidden>
                                    {back ? '‹' : '›'}
                                </span>
                            )}
                            <button
                                type="button"
                                onClick={() => setSteps(steps.slice(0, index + 1))}
                                aria-current={index === steps.length - 1 ? 'step' : undefined}
                                className="bg-secondary focus-visible:ring-ring rounded-md px-2 py-1 text-left wrap-anywhere outline-hidden focus-visible:ring-2 pointer-coarse:min-h-11"
                            >
                                {step}
                            </button>
                        </li>
                    ))}
                </ol>
            )}
            <p className="text-muted-foreground text-sm" aria-live="polite">
                {start
                    ? `Select an action to see what the visitors do ${back ? 'before' : 'after'} it.`
                    : loading
                      ? 'The report loads.'
                      : `${formatMetric('visits', total)} ${total === 1 ? 'visit' : 'visits'}. ${back ? 'Before' : 'After'} the last step:`}
            </p>
            {loading ? (
                <Skeleton className="h-64" />
            ) : rows.length === 0 && (start || total === 0) ? (
                <p className="text-muted-foreground py-12 text-center text-sm">
                    No visit has these actions in this period.
                </p>
            ) : (
                <ul className="grid gap-1">
                    {rows.map((row) => (
                        <li key={row.step}>
                            <Row
                                {...row}
                                share={(row.visits / total) * 100}
                                showShare={!start}
                                onSelect={full ? undefined : () => setSteps([...steps, row.step])}
                            />
                        </li>
                    ))}
                    {!start && journey.data && journey.data.ends > 0 && (
                        <li>
                            <Row
                                step={back ? 'The visit starts here' : 'The visit ends here'}
                                visits={journey.data.ends}
                                share={(journey.data.ends / total) * 100}
                                showShare
                            />
                        </li>
                    )}
                </ul>
            )}
        </>
    );
}

interface RowProps {
    step: string;
    visits: number;
    share: number;
    showShare: boolean;
    onSelect?: () => void;
}

function Row({ step, visits, share, showShare, onSelect }: RowProps) {
    const content = (
        <>
            <span className="flex w-full items-baseline gap-4">
                <span className={cn('min-w-0 flex-1 wrap-anywhere', !onSelect && 'text-muted-foreground')}>{step}</span>
                <span className="font-medium tabular-nums">{formatMetric('visits', visits)}</span>
                {showShare && (
                    <span className="text-muted-foreground w-12 text-right tabular-nums">
                        {formatMetric('percentage', share)}
                    </span>
                )}
            </span>
            <span className="bg-muted mt-1.5 block h-1 w-full rounded-sm" aria-hidden>
                <span
                    className={cn('block h-full rounded-sm', onSelect ? 'bg-bar' : 'bg-muted-foreground')}
                    style={{ width: `${share}%` }}
                />
            </span>
        </>
    );
    if (!onSelect) return <div className="px-2 py-1.5 text-sm">{content}</div>;

    return (
        <button
            type="button"
            onClick={onSelect}
            className="hover:bg-accent focus-visible:ring-ring block w-full rounded-md px-2 py-1.5 text-left text-sm outline-hidden focus-visible:ring-2 pointer-coarse:min-h-11"
        >
            {content}
        </button>
    );
}
