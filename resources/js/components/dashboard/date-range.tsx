import { ChevronLeft, ChevronRight } from 'lucide-react';
import { useState } from 'react';
import { type DateRange as Range, DayPicker } from 'react-day-picker';
import { Button } from '@/components/ui/button';
import { formatRange } from '@/lib/format';

const text = (date: Date) =>
    [date.getFullYear(), date.getMonth() + 1, date.getDate()].map((part) => String(part).padStart(2, '0')).join('-');
const date = (value: string) => (value ? new Date(`${value}T00:00:00`) : undefined);
const arrow =
    'hover:bg-accent focus-visible:ring-ring inline-flex size-9 items-center justify-center rounded-md outline-hidden focus-visible:ring-2 aria-disabled:opacity-40 pointer-coarse:size-11';

interface Props {
    from: string;
    to: string;
    onSelect: (from: string, to: string) => void;
}

export default function DateRange({ from, to, onSelect }: Props) {
    const [range, setRange] = useState<Range | undefined>({ from: date(from), to: date(to) });
    const today = new Date();
    const months = window.matchMedia('(min-width: 640px)').matches ? 2 : 1;
    const last = range?.to ?? range?.from;

    return (
        <div className="grid gap-4">
            <DayPicker
                mode="range"
                autoFocus
                selected={range}
                onSelect={setRange}
                numberOfMonths={months}
                defaultMonth={date(from) ?? new Date(today.getFullYear(), today.getMonth() - months + 1, 1)}
                endMonth={today}
                disabled={{ after: today }}
                components={{
                    Chevron: ({ orientation }) => (orientation === 'left' ? <ChevronLeft /> : <ChevronRight />),
                }}
                classNames={{
                    root: 'relative mx-auto text-sm',
                    months: 'flex gap-8',
                    nav: 'absolute inset-x-0 top-0 flex justify-between [&_svg]:size-4',
                    button_previous: arrow,
                    button_next: arrow,
                    month_caption: 'flex h-9 items-center justify-center font-medium pointer-coarse:h-11',
                    month_grid: 'mt-2 border-collapse',
                    weekday: 'text-muted-foreground h-8 text-xs font-normal',
                    day: 'p-0 py-0.5 text-center',
                    day_button:
                        'hover:bg-accent focus-visible:ring-ring size-9 rounded-md tabular-nums outline-hidden focus-visible:ring-2 disabled:pointer-events-none disabled:opacity-40 max-sm:size-10',
                    today: 'font-semibold underline underline-offset-4',
                    range_start: '[&>button]:bg-primary [&>button]:text-primary-foreground bg-accent rounded-l-md',
                    range_end: '[&>button]:bg-primary [&>button]:text-primary-foreground bg-accent rounded-r-md',
                    range_middle: 'bg-accent',
                }}
            />
            <div className="flex items-center justify-between gap-4">
                <p className="text-muted-foreground text-sm" role="status">
                    {range?.from && last ? formatRange(text(range.from), text(last)) : 'Select the first day.'}
                </p>
                <Button
                    disabled={!range?.from}
                    onClick={() => range?.from && last && onSelect(text(range.from), text(last))}
                >
                    Show report
                </Button>
            </div>
        </div>
    );
}
