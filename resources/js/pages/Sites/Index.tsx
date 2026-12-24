import { Form, Head, Link, usePage } from '@inertiajs/react';
import { Globe, Plus } from 'lucide-react';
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
                {admin && sites.length > 0 && <AddSite />}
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
                        Birdhide then gives you a script tag. The first page view shows in the dashboard at once.
                    </p>
                    <AddSite />
                </div>
            ) : (
                <ul className="grid gap-x-5 gap-y-6 sm:grid-cols-2 xl:grid-cols-3">
                    {sites.map((site) => (
                        <li key={site.domain}>
                            <Link
                                href={`/sites/${site.domain}`}
                                className="group focus-visible:ring-ring block rounded-xl outline-hidden focus-visible:ring-2 focus-visible:ring-offset-2"
                            >
                                <div className="view rounded-xl px-4 pt-4 transition-transform group-hover:-translate-y-0.5">
                                    <p className="text-muted-foreground text-sm">
                                        <strong className="text-foreground mr-1.5 text-3xl font-semibold tracking-tight">
                                            {formatMetric('visitors', site.visitors)}
                                        </strong>
                                        {site.visitors === 1 ? 'visitor' : 'visitors'} in 24 hours
                                    </p>
                                    <Columns values={site.hours} />
                                </div>
                                <div className="flex min-h-10 items-center gap-2 px-1 pt-1">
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
