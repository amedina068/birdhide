import { type FormEvent, useState } from 'react';
import { Field } from '@/components/field';
import { Button } from '@/components/ui/button';
import { Dialog, DialogContent, DialogDescription, DialogHeader, DialogTitle } from '@/components/ui/dialog';
import { Label } from '@/components/ui/label';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { dateRange, DIMENSIONS, dimensionLabel, OPERATORS, type Site, type View, withFilter } from '@/lib/dashboard';
import { flag, formatMetric, valueName } from '@/lib/format';
import { type Filter, type Operator, useReport } from '@/lib/stats';

interface Props {
    site: Site;
    view: View;
    change: (view: Partial<View>) => void;
    /** The filter to change. Without it, the dialog adds a filter. */
    filter?: Filter;
    onClose: () => void;
}

/** Shows the values of the period while the person types, so nobody has to know the exact value. */
export function FilterDialog({ site, view, change, filter, onClose }: Props) {
    const [dimension, setDimension] = useState(filter?.[0] ?? 'page');
    const [operator, setOperator] = useState<Operator>(filter?.[1] ?? 'is');
    const [text, setText] = useState(filter ? filter[2].map((value) => valueName(filter[0], value)).join(', ') : '');
    const [touched, setTouched] = useState(false);
    const others = view.filters.filter((other) => other[0] !== dimension && other !== filter);
    const { data } = useReport(`/sites/${site.domain}/query`, {
        metrics: ['visitors'],
        period: dateRange(view),
        by: [dimension],
        filters: others,
        limit: 300,
    });
    const search = touched ? text.trim().toLowerCase() : '';
    const values = (data?.results ?? []).filter((row) =>
        valueName(dimension, row.dimensions[0]).toLowerCase().includes(search),
    );

    function apply(operator: Operator, values: string[]) {
        const rest = view.filters.filter((other) => other !== filter);
        change({ filters: withFilter(rest, [dimension, operator, values]) });
        onClose();
    }

    function submit(event: FormEvent) {
        event.preventDefault();
        if (filter && !touched && dimension === filter[0]) return apply(operator, filter[2]);
        // The person can type the name of a country, but the filter needs its code.
        const known = data?.results.find((row) => valueName(dimension, row.dimensions[0]).toLowerCase() === search);
        apply(operator, [known?.dimensions[0] ?? text.trim()]);
    }

    const names = filter && !(filter[0] in DIMENSIONS) ? [filter[0]] : [];

    return (
        <Dialog open onOpenChange={(open) => !open && onClose()}>
            <DialogContent>
                <DialogHeader>
                    <DialogTitle>{filter ? 'Change filter' : 'Add filter'}</DialogTitle>
                    <DialogDescription>Select a value from this period, or type a part of it.</DialogDescription>
                </DialogHeader>
                <form onSubmit={submit} className="grid min-w-0 gap-4">
                    <div className="grid grid-cols-2 gap-3">
                        <div className="grid gap-1.5">
                            <Label htmlFor="filter-dimension">Filter by</Label>
                            <Select
                                value={dimension}
                                onValueChange={(value) => {
                                    setDimension(value);
                                    setText('');
                                    setTouched(true);
                                }}
                            >
                                <SelectTrigger id="filter-dimension" className="w-full">
                                    <SelectValue />
                                </SelectTrigger>
                                <SelectContent>
                                    {[...Object.keys(DIMENSIONS).filter((key) => key !== 'search'), ...names].map(
                                        (key) => (
                                            <SelectItem key={key} value={key}>
                                                {dimensionLabel(key)}
                                            </SelectItem>
                                        ),
                                    )}
                                </SelectContent>
                            </Select>
                        </div>
                        <div className="grid gap-1.5">
                            <Label htmlFor="filter-operator">Condition</Label>
                            <Select value={operator} onValueChange={(value) => setOperator(value as Operator)}>
                                <SelectTrigger id="filter-operator" className="w-full">
                                    <SelectValue />
                                </SelectTrigger>
                                <SelectContent>
                                    {OPERATORS.map(([key, label]) => (
                                        <SelectItem key={key} value={key}>
                                            {label}
                                        </SelectItem>
                                    ))}
                                </SelectContent>
                            </Select>
                        </div>
                    </div>
                    <Field
                        label="Value"
                        value={text}
                        onChange={(event) => {
                            setText(event.target.value);
                            setTouched(true);
                        }}
                        autoComplete="off"
                        autoCapitalize="none"
                        spellCheck={false}
                        required
                    />
                    <p role="status" className="sr-only">
                        {data && values.length === 0 && 'No value of this period has this text.'}
                    </p>
                    <ul
                        className="-mx-2 h-56 [@media(max-height:32rem)]:h-28 overflow-y-auto"
                        aria-label="Values of this period"
                    >
                        {values.slice(0, 50).map((row) => {
                            const value = row.dimensions[0];
                            return (
                                <li key={value}>
                                    <button
                                        type="button"
                                        onClick={() => apply(operator, [value])}
                                        className="hover:bg-accent focus-visible:ring-ring flex min-h-9 w-full items-center gap-2 rounded-md px-2 text-left text-sm outline-hidden focus-visible:ring-2 focus-visible:ring-inset pointer-coarse:min-h-11"
                                    >
                                        {dimension === 'country' && <span aria-hidden>{flag(value)}</span>}
                                        <span className="min-w-0 flex-1 truncate pointer-coarse:whitespace-normal pointer-coarse:wrap-anywhere">
                                            {valueName(dimension, value)}
                                        </span>
                                        <span className="text-muted-foreground tabular-nums">
                                            {formatMetric('visitors', row.metrics[0])}
                                        </span>
                                    </button>
                                </li>
                            );
                        })}
                        {data && values.length === 0 && (
                            <li className="text-muted-foreground px-2 py-8 text-center text-sm">
                                No value of this period has this text.
                            </li>
                        )}
                    </ul>
                    <Button type="submit" className="sticky bottom-0">
                        {filter ? 'Save filter' : 'Add filter'}
                    </Button>
                </form>
            </DialogContent>
        </Dialog>
    );
}
