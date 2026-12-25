import { Link, useForm } from '@inertiajs/react';
import { Bookmark, Calendar, Check, Filter as FilterIcon, X } from 'lucide-react';
import { type FormEvent, lazy, type ReactNode, Suspense, useRef, useState } from 'react';
import { Button } from '@/components/ui/button';
import {
    Dialog,
    DialogContent,
    DialogDescription,
    DialogHeader,
    DialogTitle,
    DialogTrigger,
} from '@/components/ui/dialog';
import {
    DropdownMenu,
    DropdownMenuContent,
    DropdownMenuItem,
    DropdownMenuLabel,
    DropdownMenuSeparator,
    DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import { Field } from '@/components/field';
import { dimensionLabel, OPERATORS, PERIODS, type Segment, type Site, type View } from '@/lib/dashboard';
import { formatRange, valueName } from '@/lib/format';
import type { Filter } from '@/lib/stats';
import { FilterDialog } from './filter-dialog';

const DateRange = lazy(() => import('./date-range'));

const COMPARISONS: [string, string][] = [
    ['previous_period', 'Previous period'],
    ['year_over_year', 'Same days last year'],
    ['none', 'No comparison'],
];
interface Props {
    view: View;
    change: (view: Partial<View>) => void;
}

export function PeriodMenu({ view, change }: Props) {
    const [custom, setCustom] = useState(false);
    const name =
        view.period === 'custom'
            ? formatRange(view.from, view.to)
            : (PERIODS.find(([key]) => key === view.period)?.[1] ?? view.period);

    const button = useRef<HTMLButtonElement>(null);

    return (
        <>
            <DropdownMenu>
                <DropdownMenuTrigger asChild>
                    <Button ref={button} variant="outline" size="sm" className="justify-start sm:min-w-40">
                        <Calendar /> {name}
                    </Button>
                </DropdownMenuTrigger>
                <DropdownMenuContent align="end" className="w-52">
                    {PERIODS.map(([key, label]) => (
                        <DropdownMenuItem key={key} onSelect={() => change({ period: key })}>
                            {label}
                            {view.period === key && <Check className="ml-auto" />}
                        </DropdownMenuItem>
                    ))}
                    <DropdownMenuItem onSelect={() => setCustom(true)}>
                        Select dates…{view.period === 'custom' && <Check className="ml-auto" />}
                    </DropdownMenuItem>
                    <DropdownMenuSeparator />
                    <DropdownMenuLabel>Compare with</DropdownMenuLabel>
                    {COMPARISONS.map(([key, label]) => (
                        <DropdownMenuItem key={key} onSelect={() => change({ comparison: key })}>
                            {label}
                            {view.comparison === key && <Check className="ml-auto" />}
                        </DropdownMenuItem>
                    ))}
                </DropdownMenuContent>
            </DropdownMenu>
            <Dialog open={custom} onOpenChange={setCustom}>
                <DialogContent
                    className="w-auto max-w-[calc(100%-2rem)] sm:max-w-none"
                    onCloseAutoFocus={(event) => {
                        event.preventDefault();
                        button.current?.focus();
                    }}
                >
                    <DialogHeader>
                        <DialogTitle>Select dates</DialogTitle>
                        <DialogDescription>The report includes the first day and the last day.</DialogDescription>
                    </DialogHeader>
                    <Suspense fallback={<div className="h-80 w-72 sm:w-[36rem]" />}>
                        <DateRange
                            from={view.from}
                            to={view.to}
                            onSelect={(from, to) => {
                                change({ period: 'custom', from, to, interval: '' });
                                setCustom(false);
                            }}
                        />
                    </Suspense>
                </DialogContent>
            </Dialog>
        </>
    );
}

export function FilterMenu({ site, view, change }: Props & { site: Site }) {
    const [open, setOpen] = useState(false);

    return (
        <>
            <Button variant="outline" size="sm" aria-haspopup="dialog" id="filter" onClick={() => setOpen(true)}>
                <FilterIcon /> Filter
            </Button>
            {open && <FilterDialog site={site} view={view} change={change} onClose={() => setOpen(false)} />}
        </>
    );
}

interface SegmentMenuProps {
    segments: Segment[];
    change: Props['change'];
    /** The page that deletes a segment, for a person who can open it. */
    settings?: string;
}

export function SegmentMenu({ segments, change, settings }: SegmentMenuProps) {
    if (segments.length === 0) return null;

    return (
        <DropdownMenu>
            <DropdownMenuTrigger asChild>
                <Button variant="outline" size="sm">
                    <Bookmark /> <span className="max-sm:sr-only">Segments</span>
                </Button>
            </DropdownMenuTrigger>
            <DropdownMenuContent align="end" className="max-w-[calc(100vw-2rem)]">
                {segments.map((segment) => (
                    <DropdownMenuItem key={segment.id} onSelect={() => change({ filters: segment.filters })}>
                        <span className="truncate">{segment.name}</span>
                    </DropdownMenuItem>
                ))}
                {settings && (
                    <>
                        <DropdownMenuSeparator />
                        <DropdownMenuItem asChild>
                            <Link href={settings}>Manage segments</Link>
                        </DropdownMenuItem>
                    </>
                )}
            </DropdownMenuContent>
        </DropdownMenu>
    );
}

export function SaveSegment({ site, view }: { site: Site; view: View }) {
    const [open, setOpen] = useState(false);
    const { data, setData, transform, post, processing, errors, reset } = useForm({ name: '' });
    const messages = errors as Record<string, string | undefined>;

    function submit(event: FormEvent) {
        event.preventDefault();
        transform((form) => ({ ...form, filters: view.filters }));
        post(`/sites/${site.domain}/segments`, {
            preserveScroll: true,
            preserveState: true,
            onSuccess: () => {
                reset();
                setOpen(false);
            },
        });
    }

    return (
        <Dialog open={open} onOpenChange={setOpen}>
            <DialogTrigger asChild>
                <Button variant="ghost" size="sm">
                    <Bookmark /> Save as segment
                </Button>
            </DialogTrigger>
            <DialogContent>
                <DialogHeader>
                    <DialogTitle>Save as segment</DialogTitle>
                    <DialogDescription>A segment applies the same filters again with one click.</DialogDescription>
                </DialogHeader>
                <form onSubmit={submit} className="grid gap-4">
                    <Field
                        label="Name"
                        value={data.name}
                        onChange={(event) => setData('name', event.target.value)}
                        required
                        error={messages.name ?? messages.filters}
                    />
                    <Button type="submit" pending={processing}>
                        Save segment
                    </Button>
                </form>
            </DialogContent>
        </Dialog>
    );
}

export function FilterList({ site, view, change, children }: Props & { site: Site; children?: ReactNode }) {
    const [edited, setEdited] = useState<Filter | null>(null);
    if (view.filters.length === 0) return null;

    return (
        <ul
            className="-mx-4 flex w-[calc(100%+2rem)] items-center gap-2 px-4 py-0.5 max-sm:overflow-x-auto sm:mx-0 sm:w-full sm:flex-wrap sm:px-0"
            aria-label="Active filters"
        >
            {view.filters.map((filter, index) => {
                const [dimension, operator, values] = filter;
                const names = values.map((value) => valueName(dimension, value));
                const text = `${dimensionLabel(dimension)} ${OPERATORS.find(([key]) => key === operator)?.[1] ?? operator}`;
                return (
                    <li
                        key={index}
                        className="bg-card flex max-w-full shrink-0 items-center rounded-md border py-0.5 pr-0.5 pl-3 text-sm"
                    >
                        <button
                            type="button"
                            title="Change this filter"
                            onClick={() => setEdited(filter)}
                            className="focus-visible:ring-ring min-w-0 truncate rounded-sm py-1 outline-hidden hover:underline focus-visible:ring-2"
                        >
                            <span className="text-muted-foreground">{text}</span> {names.join(' or ')}
                        </button>
                        <Button
                            variant="ghost"
                            size="icon"
                            className="ml-1 size-7 pointer-coarse:size-10"
                            aria-label={`Remove the filter ${text} ${names.join(' or ')}`}
                            onClick={() => {
                                change({ filters: view.filters.filter((_, at) => at !== index) });
                                document.getElementById('filter')?.focus();
                            }}
                        >
                            <X />
                        </Button>
                    </li>
                );
            })}
            {view.filters.length > 1 && (
                <li>
                    <Button
                        variant="ghost"
                        size="sm"
                        onClick={() => {
                            change({ filters: [] });
                            document.getElementById('filter')?.focus();
                        }}
                    >
                        Remove all
                    </Button>
                </li>
            )}
            {children && <li className="shrink-0">{children}</li>}
            {edited && (
                <FilterDialog site={site} view={view} change={change} filter={edited} onClose={() => setEdited(null)} />
            )}
        </ul>
    );
}
