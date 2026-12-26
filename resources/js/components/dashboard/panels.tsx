import { Link } from '@inertiajs/react';
import { type LucideIcon, MapPin, MonitorSmartphone, Newspaper, Plus, Target, Waypoints } from 'lucide-react';
import { type ReactNode, useState } from 'react';
import { Button } from '@/components/ui/button';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { Skeleton } from '@/components/ui/skeleton';
import { dateRange, dimensionLabel, type View } from '@/lib/dashboard';
import { formatMetric } from '@/lib/format';
import { type Filter, useReport } from '@/lib/stats';
import { cn } from '@/lib/utils';
import { Breakdown, type PanelProps } from './breakdown';
import { Failure } from './failure';
import { Journeys } from './journeys';

const UTM = ['utm_campaign', 'utm_source', 'utm_medium', 'utm_content', 'utm_term'];

const ICONS: Record<string, LucideIcon> = {
    Sources: Waypoints,
    Pages: Newspaper,
    Locations: MapPin,
    Devices: MonitorSmartphone,
    Goals: Target,
};

interface PanelFrameProps {
    title: string;
    tabs: [key: string, label: string][];
    active: string;
    onChange: (key: string) => void;
    className?: string;
    children: ReactNode;
}

function PanelFrame({ title, tabs, active, onChange, className, children }: PanelFrameProps) {
    const Icon = ICONS[title];

    return (
        <section
            id={title.toLowerCase()}
            aria-labelledby={`${title}-title`}
            className={cn(
                'bg-card flex min-w-0 scroll-mt-20 flex-col gap-4 rounded-xl border p-5 shadow-xs',
                className,
            )}
        >
            <div className="grid gap-3">
                <h2 id={`${title}-title`} className="flex items-center gap-2.5 text-lg font-semibold tracking-tight">
                    <span
                        className="bg-tint text-tint-foreground grid size-8 place-items-center rounded-lg"
                        aria-hidden
                    >
                        <Icon className="size-4.5" />
                    </span>
                    {title}
                </h2>
                <div className="flex flex-wrap items-center gap-0.5" role="group" aria-label={`List of ${title}`}>
                    {tabs.map(([key, label]) => (
                        <button
                            key={key}
                            type="button"
                            aria-pressed={key === active}
                            onClick={() => onChange(key)}
                            className={cn(
                                'focus-visible:ring-ring rounded-full px-2 py-1 text-sm outline-hidden focus-visible:ring-2 pointer-coarse:min-h-11',
                                key === active
                                    ? 'bg-secondary font-medium'
                                    : 'text-muted-foreground hover:bg-accent hover:text-foreground',
                            )}
                        >
                            {label}
                        </button>
                    ))}
                </div>
            </div>
            {children}
        </section>
    );
}

interface DimensionPanelProps extends PanelProps {
    title: string;
    tabs: [string, string][];
    className?: string;
}

/** One card with one list for each tab. */
export function DimensionPanel({ title, tabs, className, ...props }: DimensionPanelProps) {
    const [active, setActive] = useState(tabs[0][0]);

    return (
        <PanelFrame className={className} title={title} tabs={tabs} active={active} onChange={setActive}>
            <Breakdown key={active} {...props} dimension={active} />
        </PanelFrame>
    );
}

/** Search Console allows few requests, so the list of terms does not load again each minute. */
export function SourcesPanel({
    hasSearches,
    className,
    ...props
}: PanelProps & { hasSearches: boolean; className?: string }) {
    const [active, setActive] = useState('source');
    const [utm, setUtm] = useState(UTM[0]);
    const dimension = active === 'utm' ? utm : active;

    return (
        <PanelFrame
            className={className}
            title="Sources"
            tabs={[
                ['channel', 'Channels'],
                ['source', 'Sources'],
                ['referrer', 'Referrers'],
                ['utm', 'Campaigns'],
                ...(hasSearches ? [['search', 'Search terms'] as [string, string]] : []),
            ]}
            active={active}
            onChange={setActive}
        >
            {active === 'utm' && (
                <>
                    <Choice label="UTM tag" options={UTM} value={utm} onChange={setUtm} />
                    <p className="text-muted-foreground mb-2 text-xs">
                        You add UTM tags to your links, for example <code>?utm_campaign=spring</code>.
                    </p>
                </>
            )}
            {active === 'search' ? (
                <Breakdown
                    {...props}
                    tick={0}
                    dimension="search"
                    source="searches"
                    metrics={['clicks', 'impressions', 'position']}
                />
            ) : (
                <Breakdown
                    key={dimension}
                    {...props}
                    dimension={dimension}
                    second={props.site.revenue ? 'revenue' : undefined}
                />
            )}
        </PanelFrame>
    );
}

/** After a filter by one browser or system, the list shows its versions. */
export function DevicesPanel({ className, ...props }: PanelProps & { className?: string }) {
    const [active, setActive] = useState('browser');
    const filtered = props.view.filters.some(([dimension, operator]) => operator === 'is' && dimension === active);
    const dimension = filtered && active !== 'device' ? `${active}_version` : active;

    return (
        <PanelFrame
            className={className}
            title="Devices"
            tabs={[
                ['browser', 'Browsers'],
                ['os', 'Systems'],
                ['device', 'Sizes'],
            ]}
            active={active}
            onChange={setActive}
        >
            <Breakdown key={dimension} {...props} dimension={dimension} />
        </PanelFrame>
    );
}

function Choice({
    label,
    options,
    value,
    onChange,
    names = dimensionLabel,
}: {
    label: string;
    options: string[];
    value: string;
    onChange: (value: string) => void;
    names?: (value: string) => string;
}) {
    return (
        <Select value={value} onValueChange={onChange}>
            <SelectTrigger size="sm" aria-label={label} className="max-w-full">
                <SelectValue />
            </SelectTrigger>
            <SelectContent>
                {options.map((option) => (
                    <SelectItem key={option} value={option}>
                        {names(option)}
                    </SelectItem>
                ))}
            </SelectContent>
        </Select>
    );
}

export interface FunnelName {
    id: number;
    name: string;
    kind: 'ordered' | 'strict' | 'flexible';
}

interface GoalsPanelProps extends PanelProps {
    canEdit: boolean;
    className?: string;
    funnels: FunnelName[];
}

export function GoalsPanel({ funnels, className, ...props }: GoalsPanelProps) {
    const [active, setActive] = useState('goals');
    const tabs: [string, string][] = [
        ['goals', 'Goals'],
        ['properties', 'Properties'],
        // A funnel and a journey belong to one site.
        ...(props.site.all
            ? []
            : ([
                  ['funnels', 'Funnels'],
                  ['journeys', 'Journeys'],
              ] as [string, string][])),
    ];

    return (
        <PanelFrame className={className} title="Goals" tabs={tabs} active={active} onChange={setActive}>
            {active === 'goals' && (
                <Breakdown
                    {...props}
                    dimension="goal"
                    metrics={['visitors', 'conversion_rate', 'events', ...(props.site.revenue ? ['revenue'] : [])]}
                />
            )}
            {active === 'properties' && <Properties {...props} />}
            {active === 'journeys' && <Journeys {...props} />}
            {active === 'funnels' && <Funnels funnels={funnels} {...props} />}
        </PanelFrame>
    );
}

function Empty({ children }: { children: ReactNode }) {
    return <p className="text-muted-foreground mx-auto max-w-sm py-16 text-center text-sm">{children}</p>;
}

function Properties(props: PanelProps) {
    const { site, view, tick } = props;
    const [selected, setSelected] = useState('');
    const { data, error, retry } = useReport<string[]>(`${site.base}/properties`, listQuery(view), tick);
    if (error) return <Failure error={error} retry={retry} />;
    if (!data) return <Skeleton className="h-64" />;
    if (data.length === 0) return <Empty>The events of this period have no custom properties.</Empty>;

    const key = data.includes(selected) ? selected : data[0];
    const dimension = `prop:${key}`;
    const present: Filter[] = [[dimension, 'is_not', ['(none)']]];
    const filtered = view.filters.some(([name]) => name === dimension);

    return (
        <>
            <Choice label="Property" options={data} value={key} onChange={setSelected} names={(name) => name} />
            <Breakdown
                key={dimension}
                {...props}
                dimension={dimension}
                filters={filtered ? [] : present}
                metrics={['visitors', 'events']}
            />
        </>
    );
}

function listQuery(view: View) {
    return { metrics: ['visitors'], period: dateRange(view), filters: view.filters };
}

function Funnels({ funnels, canEdit, site, view, tick }: GoalsPanelProps) {
    const [selected, setSelected] = useState(String(funnels[0]?.id ?? ''));
    const { data, error, retry } = useReport<{ goal: string; visitors: number }[]>(
        `${site.base}/funnels/${selected}`,
        selected ? listQuery(view) : null,
        tick,
    );
    if (funnels.length === 0) {
        return (
            <div className="grid justify-items-center gap-3 py-12 text-center text-sm">
                <p className="text-muted-foreground">A funnel shows how many visitors reach each step, in order.</p>
                {canEdit && (
                    <Button variant="outline" size="sm" asChild>
                        <Link href={`/sites/${site.domain}/settings#funnels`}>
                            <Plus /> Add a funnel
                        </Link>
                    </Button>
                )}
            </div>
        );
    }
    if (error) return <Failure error={error} retry={retry} />;
    const flexible = funnels.find((funnel) => String(funnel.id) === selected)?.kind === 'flexible';
    // A visitor can start a flexible funnel at any step, so the largest step is 100%.
    const first = flexible ? Math.max(0, ...(data ?? []).map((step) => step.visitors)) : (data?.[0]?.visitors ?? 0);

    return (
        <>
            <div className="flex min-w-0 flex-wrap items-center gap-3">
                <Choice
                    label="Funnel"
                    options={funnels.map((funnel) => String(funnel.id))}
                    value={selected}
                    onChange={setSelected}
                    names={(id) => funnels.find((funnel) => String(funnel.id) === id)?.name ?? id}
                />
                {data && first > 0 && !flexible && (
                    <p className="text-muted-foreground text-sm">
                        <strong className="text-foreground">
                            {formatMetric('percentage', ((data.at(-1)?.visitors ?? 0) / first) * 100)}
                        </strong>{' '}
                        of the visitors reach the last step
                    </p>
                )}
            </div>
            {!data ? (
                <Skeleton className="h-64" />
            ) : first === 0 ? (
                <Empty>No visitor started this funnel in this period.</Empty>
            ) : (
                <ol className="grid gap-4">
                    {data.map((step, index) => {
                        const before = data[index - 1]?.visitors ?? step.visitors;
                        const share = (step.visitors / first) * 100;
                        return (
                            <li key={index}>
                                <div className="mb-1 flex justify-between gap-4 text-sm">
                                    <span className="min-w-0 font-medium wrap-anywhere">
                                        {index + 1}. {step.goal}
                                    </span>
                                    <span className="tabular-nums">
                                        {formatMetric('visitors', step.visitors)}
                                        <span className="text-muted-foreground">
                                            {' '}
                                            ({formatMetric('percentage', share)})
                                        </span>
                                    </span>
                                </div>
                                <div className="bg-muted h-3 rounded-sm">
                                    <div className="bg-bar h-full rounded-sm" style={{ width: `${share}%` }} />
                                </div>
                                {!flexible && index > 0 && before > step.visitors && (
                                    <p className="text-muted-foreground mt-1 text-xs">
                                        {formatMetric('visitors', before - step.visitors)} left before this step (
                                        {formatMetric('percentage', (1 - step.visitors / before) * 100)})
                                    </p>
                                )}
                            </li>
                        );
                    })}
                </ol>
            )}
        </>
    );
}
