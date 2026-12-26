import { Form, Head, Link, usePage } from '@inertiajs/react';
import { Globe, Layers, Plus } from 'lucide-react';
import { useState } from 'react';
import { Field, TimezoneField } from '@/components/field';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import {
    Dialog,
    DialogContent,
    DialogDescription,
    DialogHeader,
    DialogTitle,
    DialogTrigger,
} from '@/components/ui/dialog';
import AppLayout from '@/layouts/app-layout';
import { Monogram } from '@/components/dashboard/mark';
import { formatMetric } from '@/lib/format';

interface SiteCard {
    domain: string;
    public: boolean;
    visitors: number;
    hours: number[];
}

export default function Index({ sites }: { sites: SiteCard[] }) {
    const { admin } = usePage<{ admin: boolean }>().props;

    return (
        <AppLayout>
            <Head title="Sites" />
            <div className="mt-4 mb-6 flex items-center justify-between gap-4">
                <h1 className="text-2xl font-semibold tracking-tight">Sites</h1>
                <div className="flex flex-wrap justify-end gap-2">
                    {sites.length > 1 && (
                        <Button variant="outline" asChild>
                            <Link href="/all">
                                <Layers /> All sites
                            </Link>
                        </Button>
                    )}
                    {admin && sites.length > 0 && <AddSite />}
                </div>
            </div>
            {sites.length === 0 && !admin ? (
                <p className="bg-card text-muted-foreground rounded-xl border px-6 py-16 text-center text-sm">
                    You have no sites. Ask an administrator for access.
                </p>
            ) : sites.length === 0 ? (
                <div className="bg-card flex flex-col items-center gap-3 rounded-xl border px-6 py-16 text-center">
                    <Globe className="text-muted-foreground size-8" aria-hidden />
                    <h2 className="font-medium">Add your first site</h2>
                    <p className="text-muted-foreground max-w-sm text-sm">
                        Plume then gives you a script tag. The first page view shows in the dashboard at once.
                    </p>
                    <AddSite />
                </div>
            ) : (
                <ul className="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:gap-5 xl:grid-cols-3">
                    {sites.map((site) => (
                        <li key={site.domain}>
                            <Link
                                href={`/sites/${site.domain}`}
                                aria-label={`${site.domain}, ${formatMetric('visitors', site.visitors)} ${site.visitors === 1 ? 'visitor' : 'visitors'} in 24 hours${site.public ? ', public' : ''}`}
                                className="group focus-visible:ring-ring bg-card hover:border-ring block overflow-hidden rounded-xl border shadow-xs outline-hidden focus-visible:ring-2"
                            >
                                <div className="px-4 pt-4">
                                    <p className="text-muted-foreground text-sm">
                                        <strong className="text-foreground mr-1.5 text-3xl font-semibold tracking-tight">
                                            {formatMetric('visitors', site.visitors)}
                                        </strong>
                                        {site.visitors === 1 ? 'visitor' : 'visitors'} in 24 hours
                                    </p>
                                    <Columns values={site.hours} />
                                </div>
                                <div className="flex min-h-12 items-center gap-2.5 border-t px-4">
                                    <Monogram name={site.domain} />
                                    <span className="min-w-0 flex-1 truncate font-medium">{site.domain}</span>
                                    {site.public && <Badge variant="secondary">Public</Badge>}
                                </div>
                            </Link>
                        </li>
                    ))}
                </ul>
            )}
        </AppLayout>
    );
}

/** The visitors of each hour. */
function Columns({ values }: { values: number[] }) {
    const max = Math.max(...values, 1);

    return (
        <div className="mt-4 flex h-20 items-end gap-0.5" aria-hidden>
            {values.map((value, index) => (
                <i
                    key={index}
                    className={`flex-1 rounded-t-[2px] ${value ? 'bg-chart' : 'bg-border'}`}
                    style={{ height: value ? `${Math.max((value / max) * 100, 4)}%` : 1 }}
                />
            ))}
        </div>
    );
}

function AddSite() {
    const [open, setOpen] = useState(false);

    return (
        <Dialog open={open} onOpenChange={setOpen}>
            <DialogTrigger asChild>
                <Button>
                    <Plus /> Add site
                </Button>
            </DialogTrigger>
            <DialogContent>
                <DialogHeader>
                    <DialogTitle>Add site</DialogTitle>
                    <DialogDescription>The time zone decides when a day starts in the reports.</DialogDescription>
                </DialogHeader>
                <Form action="/sites" method="post" className="grid gap-4">
                    {({ errors, processing }) => (
                        <>
                            <Field
                                label="Domain"
                                name="domain"
                                placeholder="example.com"
                                autoCapitalize="none"
                                spellCheck={false}
                                required
                                error={errors.domain}
                            />
                            <TimezoneField
                                name="timezone"
                                defaultValue={Intl.DateTimeFormat().resolvedOptions().timeZone}
                                required
                                error={errors.timezone}
                            />
                            <Button type="submit" pending={processing}>
                                Add site
                            </Button>
                        </>
                    )}
                </Form>
            </DialogContent>
        </Dialog>
    );
}
