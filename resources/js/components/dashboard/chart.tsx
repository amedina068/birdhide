import { type KeyboardEvent, type PointerEvent, useEffect, useRef, useState } from 'react';
import { formatMetric, formatTime, METRICS } from '@/lib/format';
import type { Note } from '@/lib/dashboard';
import type { Report } from '@/lib/stats';
import { cn } from '@/lib/utils';

const HEIGHT = 260;
const TOP = 12;
const BOTTOM = 26;
const LEFT = 40;
const RIGHT = 0;

interface Props {
    report: Report;
    metric: string;
    unit: string;
    timezone: string;
    notes: Note[];
    /** Show the days of one point. */
    onSelect: (from: string, to: string) => void;
}

/** Values for each time label. A bucket with no visitors is zero, and a bucket in the future has no value. */
function series(report: Report | undefined, length: number, now?: string) {
    const labels = report?.meta.time_labels ?? [];
    const values = new Map(report?.results.map((row) => [row.dimensions[0], row.metrics[0] ?? 0]));
    return labels.slice(0, length).map((label) => (now && label > now ? null : (values.get(label) ?? 0)));
}

const SECONDS = [1, 2, 5, 10, 15, 30, 60, 120, 300, 600, 900, 1800, 3600, 7200, 14_400, 36_000];

/** The lines of the axis: round numbers, from zero to a value that is not less than the largest value. */
function axis(metric: string, value: number) {
    if (metric === 'bounce_rate' || metric === 'scroll_depth') return [0, 25, 50, 75, 100];
    const least = Math.max(value / 4, metric.endsWith('_rate') || metric === 'views_per_visit' ? 0.5 : 1);
    const power = 10 ** Math.floor(Math.log10(least));
    const time = metric === 'visit_duration' || metric === 'time_on_page';
    const steps = time ? SECONDS : [1, 2, 5, 10].map((step) => step * power);
    const step = steps.find((candidate) => candidate >= least) ?? 10 * power;
    return Array.from({ length: Math.max(Math.ceil(value / step), 2) + 1 }, (_, index) => index * step);
}

/** The notes of each column. An hour chart shows a note at the start of its day. */
function placeNotes(notes: Note[], report: Report, unit: string) {
    const labels = (report.meta.time_labels ?? []).map((label) => label.slice(0, 10));
    const last = report.meta.days?.[1] ?? '';
    const places = new Map<number, string[]>();
    for (const { day, text } of notes) {
        const index =
            unit === 'hour' || unit === 'minute' ? labels.indexOf(day) : labels.findLastIndex((label) => label <= day);
        if (index >= 0 && day <= last) places.set(index, [...(places.get(index) ?? []), text]);
    }
    return places;
}

/** A bucket that contains the present time is not complete. */
function isNow(label: string, unit: string, now: string) {
    if (unit === 'week') return Date.parse(now.slice(0, 10)) - Date.parse(label.slice(0, 10)) < 7 * 86_400_000;
    const length = { hour: 13, day: 10, month: 7 }[unit];
    return length !== undefined && label.slice(0, length) === now.slice(0, length);
}

export function Chart({ report, metric, unit, timezone, notes, onSelect }: Props) {
    const box = useRef<HTMLDivElement>(null);
    const [width, setWidth] = useState(800);
    const [active, setActive] = useState<number | null>(null);

    useEffect(() => {
        const observer = new ResizeObserver(([entry]) => setWidth(entry.contentRect.width));
        if (box.current) observer.observe(box.current);
        return () => observer.disconnect();
    }, []);

    // After a tap, the value stays until a tap outside of the chart.
    useEffect(() => {
        if (active === null) return;
        const leave = (event: globalThis.PointerEvent) => {
            if (!box.current?.contains(event.target as Node)) setActive(null);
        };
        document.addEventListener('pointerdown', leave);
        return () => document.removeEventListener('pointerdown', leave);
    }, [active]);

    const labels = report.meta.time_labels ?? [];
    const now = new Date().toLocaleString('sv', { timeZone: timezone });
    const current = series(report, labels.length, now);
    const compared = series(report.comparison, labels.length);
    const previous = compared.some((value) => value) ? compared : [];
    const previousLabels = report.comparison?.meta.time_labels ?? [];

    const places = placeNotes(notes, report, unit);
    const ticks = axis(metric, Math.max(...current.map((value) => value ?? 0), ...previous.map((value) => value ?? 0)));
    const max = ticks[ticks.length - 1];
    const plot = Math.max(width - LEFT - RIGHT, 1);
    const band = plot / Math.max(labels.length, 1);
    const back = Math.max(Math.min(band * 0.86, 56), 1);
    const bar = previous.length > 0 ? back * 0.58 : Math.max(Math.min(band * 0.72, 44), 1);
    /** The middle of a column. */
    const x = (index: number) => LEFT + (index + 0.5) * band;
    const y = (value: number) => TOP + (1 - value / max) * (HEIGHT - TOP - BOTTOM);

    const drawn = current.filter((value) => value !== null).length;
    const every = Math.max(1, Math.ceil(labels.length / Math.max(2, Math.floor(plot / 84))));
    const open = drawn > 0 && isNow(labels[drawn - 1], unit, now);

    function move(event: PointerEvent) {
        const left = event.clientX - (box.current?.getBoundingClientRect().left ?? 0) - LEFT;
        const index = Math.floor(left / band) || 0;
        setActive(Math.min(Math.max(index, 0), labels.length - 1));
    }

    const zooms = ['day', 'week', 'month'].includes(unit) && labels.length > 1;

    function zoom() {
        if (active === null || !zooms || current[active] === null) return;
        const from = labels[active];
        const next = labels[active + 1];
        const last = next ? new Date(Date.parse(next) - 86_400_000).toISOString().slice(0, 10) : now.slice(0, 10);
        onSelect(from, unit === 'day' ? from : last);
    }

    function press(event: KeyboardEvent) {
        const steps: Record<string, number> = {
            ArrowLeft: -1,
            ArrowRight: 1,
            Home: -labels.length,
            End: labels.length,
        };
        if (event.key === 'Escape') setActive(null);
        if (event.key === 'Enter') zoom();
        if (!(event.key in steps)) return;
        event.preventDefault();
        setActive((index) => Math.min(Math.max((index ?? drawn) + steps[event.key], 0), labels.length - 1));
    }

    return (
        <div
            ref={box}
            role="group"
            tabIndex={0}
            aria-label={`Chart: ${METRICS[metric]}. Use the arrow keys to read each value.${zooms ? ' Press Enter to open the period.' : ''}`}
            onKeyDown={press}
            onBlur={() => setActive(null)}
            className="focus-visible:ring-ring relative rounded-md outline-hidden focus-visible:ring-2"
        >
            <svg
                width={width}
                height={HEIGHT}
                role="img"
                aria-label={`${METRICS[metric]} over time`}
                className={cn('block touch-pan-y select-none', zooms && 'cursor-pointer')}
                onClick={(event) => (event.nativeEvent as globalThis.PointerEvent).pointerType !== 'touch' && zoom()}
                onPointerMove={move}
                onPointerDown={move}
                onPointerLeave={(event) => event.pointerType === 'mouse' && setActive(null)}
            >
                {ticks.map((tick) => (
                    <g key={tick}>
                        <line x1={LEFT} x2={width - RIGHT} y1={y(tick)} y2={y(tick)} className="stroke-border" />
                        <text
                            x={LEFT - 8}
                            y={y(tick)}
                            dy="0.32em"
                            textAnchor="end"
                            className="fill-muted-foreground text-[11px] tabular-nums"
                        >
                            {formatMetric(metric, tick)}
                        </text>
                    </g>
                ))}
                {labels.map(
                    (label, index) =>
                        index % every === 0 && (
                            <text
                                key={label}
                                x={x(index)}
                                y={HEIGHT - 6}
                                textAnchor={x(index) > width - 30 ? 'end' : 'middle'}
                                className="fill-muted-foreground text-[11px]"
                            >
                                {formatTime(label, unit)}
                            </text>
                        ),
                )}
                {previous.map((value, index) =>
                    value ? (
                        <rect
                            key={labels[index]}
                            x={x(index) - back / 2}
                            y={y(value)}
                            width={back}
                            height={y(0) - y(value)}
                            rx={Math.min(back / 6, 3)}
                            className="fill-before stroke-input"
                        />
                    ) : null,
                )}
                {current.map((value, index) => {
                    if (value === null) return null;
                    const top = value ? Math.min(y(value), y(0) - 2) : y(0) - 1;
                    return (
                        <rect
                            key={labels[index]}
                            x={x(index) - bar / 2}
                            y={top}
                            width={bar}
                            height={y(0) - top}
                            rx={Math.min(bar / 4, 3)}
                            className={cn(
                                value ? 'fill-chart' : 'fill-border',
                                open && index === drawn - 1 && 'stroke-chart fill-chart/25',
                                active !== null && active !== index && 'opacity-45',
                            )}
                            strokeDasharray="3 3"
                        />
                    );
                })}
                {[...places.keys()].map((index) => (
                    <g key={index} className="stroke-foreground" aria-hidden>
                        <line x1={x(index)} x2={x(index)} y1={TOP} y2={y(0)} strokeDasharray="2 3" opacity="0.5" />
                        <circle cx={x(index)} cy={TOP - 5} r="4" strokeWidth="2" className="fill-card" />
                    </g>
                ))}
            </svg>
            {active !== null && labels[active] && (
                <div
                    role="status"
                    className="bg-popover text-popover-foreground pointer-events-none absolute top-2 z-10 grid gap-1 rounded-md border px-3 py-2 text-xs whitespace-nowrap shadow-md"
                    style={
                        width < 480
                            ? { left: '50%', transform: 'translateX(-50%)' }
                            : x(active) > width / 2
                              ? { right: width - x(active) + 12 }
                              : { left: x(active) + 12 }
                    }
                >
                    <span className="flex items-center gap-2">
                        <i className="bg-chart size-2 rounded-[2px]" aria-hidden />
                        {formatTime(labels[active], unit, true)}
                        <strong className="ml-auto pl-3 tabular-nums">
                            {formatMetric(metric, current[active], true)}
                        </strong>
                    </span>
                    {open && active === drawn - 1 && <span className="opacity-70">Not complete</span>}
                    {places.get(active)?.map((text, index) => (
                        <span key={index} className="order-last max-w-64 border-t pt-1 whitespace-normal wrap-anywhere">
                            {text}
                        </span>
                    ))}
                    {previous.length > 0 && previousLabels[active] && (
                        <span className="flex items-center gap-2 opacity-75">
                            <i className="bg-before size-2 rounded-[2px]" aria-hidden />
                            {formatTime(previousLabels[active], unit, true)}
                            <span className="ml-auto pl-3 tabular-nums">
                                {formatMetric(metric, previous[active], true)}
                            </span>
                        </span>
                    )}
                </div>
            )}
            <table className="sr-only">
                <caption>{METRICS[metric]} over time</caption>
                <thead>
                    <tr>
                        <th scope="col">Time</th>
                        <th scope="col">{METRICS[metric]}</th>
                        {previous.length > 0 && <th scope="col">Comparison</th>}
                        {places.size > 0 && <th scope="col">Notes</th>}
                    </tr>
                </thead>
                <tbody>
                    {labels.map((label, index) => (
                        <tr key={label}>
                            <th scope="row">{formatTime(label, unit, true)}</th>
                            <td>{formatMetric(metric, current[index], true)}</td>
                            {previous.length > 0 && <td>{formatMetric(metric, previous[index], true)}</td>}
                            {places.size > 0 && <td>{places.get(index)?.join('. ')}</td>}
                        </tr>
                    ))}
                </tbody>
            </table>
        </div>
    );
}
