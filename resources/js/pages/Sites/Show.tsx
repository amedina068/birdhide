import { Head, Link, router } from '@inertiajs/react';
import {
    Settings,
    WifiOff,
    ChartColumn,
    Layers,
    LayoutGrid,
    MapPin,
    MonitorSmartphone,
    Newspaper,
    Target,
    Waypoints,
} from 'lucide-react';
import { Monogram } from '@/components/dashboard/mark';
import { useCallback, useEffect, useState } from 'react';
import { Overview } from '@/components/dashboard/overview';
import { DevicesPanel, DimensionPanel, GoalsPanel, SourcesPanel } from '@/components/dashboard/panels';
import { SiteMenu } from '@/components/dashboard/site-menu';
import { FilterList, FilterMenu, PeriodMenu, SaveSegment, SegmentMenu } from '@/components/dashboard/toolbar';
import { Welcome } from '@/components/dashboard/welcome';
import { Button } from '@/components/ui/button';
import AppLayout, { RailLink } from '@/layouts/app-layout';
import { type Note, type Segment, type Site, useView } from '@/lib/dashboard';
import { setCurrency } from '@/lib/format';

interface Props {
    site: Omit<Site, 'revenue'>;
    has_revenue: boolean;
    funnels: { id: number; name: string }[];
    segments: Segment[];
    notes: Note[];
    has_data: boolean;
    /** The first visit was today. The period of 28 days ends yesterday, so it has no data yet. */
    is_new: boolean;
    can_edit: boolean;
    has_searches: boolean;
    /** The sites that the person can open. A guest gets an empty list. */
    sites: string[];
    app_url: string;
}

/** The first event changes the page from the setup to the dashboard, and that starts a new view. */
export default function Show(props: Props) {
    return <Dashboard key={String(props.has_data)} {...props} />;
}

function Dashboard({
    site: stored,
    has_revenue,
    funnels,
    segments,
    notes,
    has_data,
    is_new,
    can_edit,
    has_searches,
    sites,
    app_url,
}: Props) {
    const site = { ...stored, revenue: has_revenue };
    setCurrency(site.currency);
    const [view, change] = useView(is_new ? 'today' : '28d');
    const { current, tick, offline, refresh } = useLive(site.base, has_data);
    const panel = { site, view, change, tick };

    // The first event ends the setup.
    useEffect(() => {
        if (!has_data && current) router.reload();
    }, [has_data, current]);

    return (
        <AppLayout
            bare={site.base.startsWith('/share/')}
            rail={<Rail domain={site.domain} sites={sites} hasData={has_data} />}
        >
            <Head title={site.domain} />
            <div className="sticky-bar bg-background sticky top-0 z-20 -mx-4 mb-2 flex flex-wrap items-center gap-x-4 gap-y-2 px-4 py-3 sm:-mx-6 sm:px-6 lg:-mx-8 lg:px-8">
                <SiteMenu domain={site.domain} sites={sites} />
                {has_data && current !== null && (
                    <button
                        type="button"
                        onClick={() => change({ period: 'realtime' })}
                        className="text-muted-foreground hover:text-foreground flex items-center gap-2 rounded-sm text-sm pointer-coarse:min-h-11"
                    >
                        <i
                            className={`size-2 rounded-full ${current ? 'bg-live ring-live/25 ring-4' : 'bg-muted-foreground/50'}`}
                            aria-hidden
                        />
                        {current} current {current === 1 ? 'visitor' : 'visitors'}
                    </button>
                )}
                <div className="ml-auto flex flex-wrap items-center justify-end gap-2">
                    {has_data && (
                        <>
                            <FilterMenu site={site} view={view} change={change} />
                            <SegmentMenu
                                segments={segments}
                                change={change}
                                settings={can_edit ? `/sites/${site.domain}/settings#segments` : undefined}
                            />
                            <PeriodMenu view={view} change={change} />
                        </>
                    )}
                    {can_edit && (
                        <Button variant="ghost" size="icon-sm" asChild>
                            <Link href={`/sites/${site.domain}/settings`} aria-label="Settings of the site">
                                <Settings />
                            </Link>
                        </Button>
                    )}
                </div>
                {has_data && (
                    <FilterList site={site} view={view} change={change}>
                        {can_edit && <SaveSegment site={site} view={view} />}
                    </FilterList>
                )}
                {offline && (
                    <p role="alert" className="bg-accent flex w-full items-center gap-3 rounded-md px-3 py-1.5 text-sm">
                        <WifiOff className="size-4 shrink-0" aria-hidden />
                        Cannot connect to the server. The numbers can be old.
                        <Button variant="ghost" size="sm" className="ml-auto" onClick={refresh}>
                            Try again
                        </Button>
                    </p>
                )}
            </div>
            {has_data ? (
                <div className="grid gap-4 md:grid-cols-2 lg:gap-5 min-[84rem]:grid-cols-6">
                    <Overview
                        className="md:col-span-2 min-[84rem]:col-span-6"
                        notes={notes}
                        canEdit={can_edit}
                        {...panel}
                    />
                    <SourcesPanel className="min-[84rem]:col-span-2" hasSearches={has_searches} {...panel} />
                    <DimensionPanel
                        className="min-[84rem]:col-span-2"
                        title="Pages"
                        tabs={[
                            ['page', 'Top'],
                            ['entry_page', 'Entry'],
                            ['exit_page', 'Exit'],
                        ]}
                        {...panel}
                    />
                    <DimensionPanel
                        className="min-[84rem]:col-span-2"
                        title="Locations"
                        tabs={[
                            ['country', 'Countries'],
                            ['region', 'Regions'],
                            ['city', 'Cities'],
                        ]}
                        {...panel}
                    />
                    <DevicesPanel className="min-[84rem]:col-span-2" {...panel} />
                    <GoalsPanel
                        className="md:col-span-2 min-[84rem]:col-span-4"
                        funnels={funnels}
                        canEdit={can_edit}
                        {...panel}
                    />
                </div>
            ) : (
                <Welcome domain={site.domain} host={app_url.replace(/\/$/, '')} canEdit={can_edit} />
            )}
        </AppLayout>
    );
}

const SECTIONS = [
    ['Overview', ChartColumn],
    ['Sources', Waypoints],
    ['Pages', Newspaper],
    ['Locations', MapPin],
    ['Devices', MonitorSmartphone],
    ['Goals', Target],
] as const;

/** The sections of the page and the other sites, in the side bar. */
function Rail({ domain, sites, hasData }: { domain: string; sites: string[]; hasData: boolean }) {
    const heading = 'text-muted-foreground mb-1 px-2 text-xs';

    return (
        <div className="grid gap-6">
            {hasData && (
                <nav aria-labelledby="rail-reports">
                    <h2 id="rail-reports" className={heading}>
                        Reports
                    </h2>
                    <ul className="grid grid-cols-1 gap-0.5">
                        {SECTIONS.map(([title, Icon]) => (
                            <RailLink key={title} href={`#${title.toLowerCase()}`}>
                                <Icon aria-hidden /> {title}
                            </RailLink>
                        ))}
                    </ul>
                </nav>
            )}
            {sites.length > 0 && (
                <nav aria-labelledby="rail-sites">
                    <h2 id="rail-sites" className={heading}>
                        Sites
                    </h2>
                    <ul className="grid grid-cols-1 gap-0.5">
                        {sites.length > 1 && (
                            <RailLink href="/all" current={domain === 'All sites'}>
                                <Layers aria-hidden /> All sites
                            </RailLink>
                        )}
                        {sites.slice(0, 12).map((name) => (
                            <RailLink key={name} href={`/sites/${name}`} current={name === domain}>
                                <Monogram name={name} className="size-5" />
                                <span className="truncate">{name}</span>
                            </RailLink>
                        ))}
                        <RailLink href="/">
                            <LayoutGrid aria-hidden /> Sites
                        </RailLink>
                    </ul>
                </nav>
            )}
        </div>
    );
}

/** The current visitors, and a tick that loads the reports again each minute while the tab is visible. */
function useLive(base: string, hasData: boolean) {
    const [current, setCurrent] = useState<number | null>(null);
    const [offline, setOffline] = useState(false);
    const [tick, setTick] = useState(0);

    const load = useCallback(async () => {
        try {
            const response = await fetch(`${base}/current`, { headers: { Accept: 'application/json' } });
            setOffline(!response.ok);
            if (response.ok) setCurrent((await response.json()) as number);
        } catch {
            setOffline(true);
        }
    }, [base]);
    const refresh = useCallback(() => {
        void load();
        setTick((value) => value + 1);
    }, [load]);

    useEffect(() => {
        void load();
        const timer = setInterval(() => document.visibilityState === 'visible' && refresh(), hasData ? 60_000 : 5_000);
        window.addEventListener('online', refresh);
        window.addEventListener('offline', load);
        return () => {
            clearInterval(timer);
            window.removeEventListener('online', refresh);
            window.removeEventListener('offline', load);
        };
    }, [load, refresh, hasData]);

    return { current, tick, offline, refresh };
}
