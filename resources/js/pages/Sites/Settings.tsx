import { Form, Head, Link, router, useForm, usePage } from '@inertiajs/react';
import { ArrowLeft, Pencil, Plus, X } from 'lucide-react';
import { type FormEvent, type ReactNode, useEffect, useRef, useState } from 'react';
import { ConfirmButton } from '@/components/confirm-button';
import { CopyBox } from '@/components/copy-box';
import { Field, TextArea, TimezoneField } from '@/components/field';
import { FrameworkHelp } from '@/components/dashboard/welcome';
import { Transfers } from '@/components/transfers';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import {
    Dialog,
    DialogContent,
    DialogDescription,
    DialogHeader,
    DialogTitle,
    DialogTrigger,
} from '@/components/ui/dialog';
import { Label } from '@/components/ui/label';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { Switch } from '@/components/ui/switch';
import AppLayout from '@/layouts/app-layout';
import { cn } from '@/lib/utils';

interface Props {
    site: {
        domain: string;
        timezone: string;
        public: boolean;
        weekly_to: string;
        monthly_to: string;
        alert_to: string;
        alert_above: number;
        alert_below: number;
        exclude_addresses: string;
        exclude_pages: string;
        keep_months: number;
        currency: string;
    };
    goals: { id: number; path: string }[];
    funnels: { id: number; name: string; steps: string[]; kind: FunnelKind }[];
    segments: { id: number; name: string }[];
    links: { id: number; name: string; token: string }[];
    app_url: string;
    /** The server can send email. */
    sends_email: boolean;
    /** The address of this person, or its network. */
    my_address: string;
}

export default function Settings({ site, goals, funnels, segments, links, app_url, sends_email, my_address }: Props) {
    const { admin } = usePage<{ admin: boolean }>().props;
    const url = `/sites/${site.domain}`;
    const host = app_url.replace(/\/$/, '');
    const panes = [
        ['script', 'Script'],
        ['general', 'General'],
        ['privacy', 'Exclude and keep'],
        ['email', 'Email and alerts'],
        ['goals', 'Goals'],
        ['funnels', 'Funnels'],
        ...(segments.length > 0 ? [['segments', 'Segments']] : []),
        ['links', 'Shared links'],
        ['data', 'Import and export'],
        ...(admin ? [['delete', 'Delete site']] : []),
    ];
    const [pane, setPane] = useState(() => window.location.hash.slice(1));
    const active = panes.some(([key]) => key === pane) ? pane : 'script';

    // The person changed the part after `#` in the address, or used a link to another part of this page.
    useEffect(() => {
        const read = () => setPane(window.location.hash.slice(1));
        window.addEventListener('hashchange', read);
        return () => window.removeEventListener('hashchange', read);
    }, []);

    function open(key: string) {
        setPane(key);
        window.history.replaceState(window.history.state, '', `#${key}`);
    }

    return (
        <AppLayout>
            <Head title={`Settings of ${site.domain}`} />
            <Button variant="ghost" size="sm" asChild className="mt-2 -ml-3">
                <Link href={url}>
                    <ArrowLeft /> Dashboard
                </Link>
            </Button>
            <h1 className="mt-2 mb-6 text-2xl font-semibold tracking-tight">{site.domain}</h1>
            <div className="grid grid-cols-1 gap-6 md:grid-cols-[11rem_minmax(0,42rem)] md:gap-10">
                <nav aria-label="Settings" className="md:sticky md:top-6 md:self-start">
                    <ul className="flex flex-wrap gap-1 md:flex-col">
                        {panes.map(([key, label]) => (
                            <li key={key}>
                                <a
                                    href={`#${key}`}
                                    aria-current={key === active ? 'page' : undefined}
                                    onClick={(event) => {
                                        event.preventDefault();
                                        open(key);
                                    }}
                                    className={cn(
                                        'text-muted-foreground hover:bg-accent hover:text-foreground focus-visible:ring-ring flex min-h-9 items-center rounded-md px-3 text-sm font-medium outline-hidden focus-visible:ring-2 pointer-coarse:min-h-11',
                                        key === active && 'bg-accent text-foreground',
                                    )}
                                >
                                    {label}
                                </a>
                            </li>
                        ))}
                    </ul>
                </nav>
                <div>
                    <Pane id="script" active={active}>
                        <Section
                            title="Script"
                            description="Put this tag in the <head> of each page. It uses no cookies and stores nothing in the browser."
                        >
                            <CopyBox text={`<script defer src="${host}/js/plume.js"></script>`} />
                            <FrameworkHelp />
                            <p className="text-muted-foreground text-sm">
                                If the pages are on another domain, add <code>data-site="{site.domain}"</code> to the
                                tag.
                            </p>
                        </Section>
                    </Pane>
                    <SiteForm
                        site={site}
                        link={host + url}
                        active={active}
                        open={open}
                        sendsEmail={sends_email}
                        myAddress={my_address}
                    />
                    <Pane id="goals" active={active}>
                        <Section
                            title="Goals"
                            description="Each custom event is a goal with no setup. Add a goal here to count the visits to a page."
                        >
                            {goals.length > 0 && (
                                <Items>
                                    {goals.map((goal) => (
                                        <Item
                                            key={goal.id}
                                            name={`Visit ${goal.path}`}
                                            action={
                                                <ConfirmButton
                                                    name={`the goal ${goal.path}`}
                                                    title={`Delete the goal ${goal.path}?`}
                                                    description="The events stay in the database. You can add the goal again."
                                                    action="Delete the goal"
                                                    url={`${url}/goals/${goal.id}`}
                                                />
                                            }
                                        />
                                    ))}
                                </Items>
                            )}
                            <Form
                                action={`${url}/goals`}
                                method="post"
                                resetOnSuccess
                                options={{ preserveScroll: true }}
                            >
                                {({ errors, processing }) => (
                                    <div className="grid gap-3 sm:grid-cols-[1fr_auto] sm:items-start">
                                        <Field
                                            label="Path of the page"
                                            name="path"
                                            placeholder="/thanks"
                                            hint="Use * for any text, for example /blog/*."
                                            required
                                            error={errors.path}
                                        />
                                        <Button type="submit" pending={processing} className="sm:mt-5">
                                            Add goal
                                        </Button>
                                    </div>
                                )}
                            </Form>
                        </Section>
                    </Pane>
                    <Pane id="funnels" active={active}>
                        <Section title="Funnels" description="A funnel shows how many visitors reach each step.">
                            {funnels.length > 0 && (
                                <Items>
                                    {funnels.map((funnel) => (
                                        <Item
                                            key={funnel.id}
                                            name={funnel.name}
                                            detail={`${FUNNEL_KINDS[funnel.kind][0]}: ${funnel.steps.join(' › ')}`}
                                            action={
                                                <ConfirmButton
                                                    name={`the funnel ${funnel.name}`}
                                                    title={`Delete the funnel ${funnel.name}?`}
                                                    description="The events stay in the database. You can add the funnel again."
                                                    action="Delete the funnel"
                                                    url={`${url}/funnels/${funnel.id}`}
                                                />
                                            }
                                        />
                                    ))}
                                </Items>
                            )}
                            <FunnelForm url={`${url}/funnels`} />
                        </Section>
                    </Pane>
                    <Pane id="segments" active={active}>
                        <Section title="Segments" description="A segment is a saved set of filters.">
                            <Items>
                                {segments.map((segment) => (
                                    <Item
                                        key={segment.id}
                                        name={segment.name}
                                        action={
                                            <>
                                                <RenameSegment
                                                    segment={segment}
                                                    url={`${url}/segments/${segment.id}`}
                                                />
                                                <ConfirmButton
                                                    name={`the segment ${segment.name}`}
                                                    title={`Delete the segment ${segment.name}?`}
                                                    description="Each person loses this saved set of filters."
                                                    action="Delete the segment"
                                                    url={`${url}/segments/${segment.id}`}
                                                />
                                            </>
                                        }
                                    />
                                ))}
                            </Items>
                        </Section>
                    </Pane>
                    <Pane id="links" active={active}>
                        <Section
                            title="Shared links"
                            description="Each person with the link can read the reports, with no account. The link does not show the revenue, the notes and the segments."
                        >
                            {links.length > 0 && (
                                <ul className="divide-y rounded-md border">
                                    {links.map((link) => (
                                        <SharedLink
                                            key={link.id}
                                            name={link.name}
                                            address={`${host}/share/${link.token}`}
                                            url={`${url}/links/${link.id}`}
                                        />
                                    ))}
                                </ul>
                            )}
                            <Form
                                action={`${url}/links`}
                                method="post"
                                resetOnSuccess
                                options={{ preserveScroll: true }}
                                onSuccess={() => open('links')}
                            >
                                {({ errors, processing }) => (
                                    <div className="grid gap-3 sm:grid-cols-[1fr_auto] sm:items-start">
                                        <Field
                                            label="Name of the link"
                                            name="name"
                                            placeholder="Client report"
                                            hint="Only the people of this site see the name."
                                            maxLength={100}
                                            required
                                            error={errors.name}
                                        />
                                        <Button type="submit" pending={processing} className="sm:mt-5">
                                            Create link
                                        </Button>
                                    </div>
                                )}
                            </Form>
                        </Section>
                    </Pane>
                    <Pane id="data" active={active}>
                        <Section
                            title="Import and export"
                            description="An import adds old days only. It does not change the days that Plume measured itself."
                        >
                            <Transfers url={url} />
                        </Section>
                    </Pane>
                    {admin && (
                        <Pane id="delete" active={active}>
                            <Section title="Delete site" description="This action deletes the site and all its data.">
                                <DeleteSite domain={site.domain} url={url} />
                            </Section>
                        </Pane>
                    )}
                </div>
            </div>
        </AppLayout>
    );
}

/** The hidden panes stay in the page, so a change of the pane does not lose the text of a form. */
function Pane({ id, active, children }: { id: string; active: string; children: ReactNode }) {
    return <div hidden={id !== active}>{children}</div>;
}

function Section({ title, description, children }: { title: string; description: string; children: ReactNode }) {
    return (
        <Card>
            <CardHeader>
                <CardTitle>{title}</CardTitle>
                <CardDescription>{description}</CardDescription>
            </CardHeader>
            <CardContent className="grid grid-cols-1 gap-4">{children}</CardContent>
        </Card>
    );
}

interface SiteFormProps {
    site: Props['site'];
    /** The address of the dashboard. */
    link: string;
    active: string;
    open: (pane: string) => void;
    sendsEmail: boolean;
    myAddress: string;
}

/** Two panes with one form, because one request saves all the settings of the site. */
function SiteForm({ site, link, active, open, sendsEmail, myAddress }: SiteFormProps) {
    const { data, setData, put, processing, errors, isDirty, setDefaults } = useForm({
        timezone: site.timezone,
        public: site.public,
        weekly_to: site.weekly_to,
        monthly_to: site.monthly_to,
        alert_to: site.alert_to,
        alert_above: site.alert_above,
        alert_below: site.alert_below,
        exclude_addresses: site.exclude_addresses,
        exclude_pages: site.exclude_pages,
        keep_months: site.keep_months,
        currency: site.currency,
    });
    // Zero months means no limit.
    const deletes = data.keep_months > 0 && (site.keep_months === 0 || data.keep_months < site.keep_months);
    const addresses = data.exclude_addresses.split(/[\n,]/).map((item) => item.trim());

    useEffect(() => {
        if (!isDirty) return;
        const message = 'You did not save your changes. Do you want to leave this page?';
        // Only a visit to another page loses the text. A save or a deletion on this page does not.
        const stop = router.on('before', ({ detail: { visit } }) => {
            const leaves = visit.method === 'get' && visit.url.pathname !== window.location.pathname;
            return leaves ? window.confirm(message) : undefined;
        });
        const unload = (event: BeforeUnloadEvent) => event.preventDefault();
        window.addEventListener('beforeunload', unload);
        return () => {
            stop();
            window.removeEventListener('beforeunload', unload);
        };
    }, [isDirty]);

    function submit(event: FormEvent) {
        event.preventDefault();
        const question = `Plume deletes the data of ${site.domain} that is older than ${data.keep_months} months. You cannot undo this. Do you want to continue?`;
        if (deletes && !window.confirm(question)) return;
        put(`/sites/${site.domain}/settings`, {
            preserveScroll: true,
            preserveState: true,
            onSuccess: () => {
                setDefaults();
                // The answer of the server has no part after #.
                open(active);
            },
            onError: (errors) => {
                if (errors.timezone || errors.currency) open('general');
                else open(errors.exclude_addresses || errors.exclude_pages ? 'privacy' : 'email');
            },
        });
    }

    return (
        <form onSubmit={submit} noValidate>
            <Pane id="general" active={active}>
                <Section title="General" description="A change of the time zone also changes the days of old reports.">
                    <TimezoneField
                        value={data.timezone}
                        onChange={(event) => setData('timezone', event.target.value)}
                        required
                        error={errors.timezone}
                    />
                    <Field
                        label="Currency"
                        value={data.currency}
                        onChange={(event) => setData('currency', event.target.value.toUpperCase())}
                        maxLength={3}
                        required
                        hint="The reports add only the revenue in this currency. Plume does not convert money."
                        error={errors.currency}
                    />
                    <div className="flex items-center justify-between gap-4">
                        <div>
                            <Label htmlFor="public">Public dashboard</Label>
                            <p className="text-muted-foreground mt-1 text-sm">
                                Each person with the link can see the reports of this site.
                            </p>
                        </div>
                        <Switch
                            id="public"
                            checked={data.public}
                            onCheckedChange={(checked) => setData('public', checked)}
                        />
                    </div>
                    {data.public && (
                        <div className="grid grid-cols-1 gap-2">
                            <p className="text-sm font-medium">
                                {site.public
                                    ? 'Link to the dashboard'
                                    : 'After you save, this link opens the dashboard'}
                            </p>
                            <CopyBox text={link} />
                        </div>
                    )}
                    <Button type="submit" pending={processing} className="justify-self-start">
                        Save
                    </Button>
                </Section>
            </Pane>
            <Pane id="privacy" active={active}>
                <Section
                    title="Exclude and keep"
                    description="Plume does not store the excluded events. The old events do not change."
                >
                    <div className="grid gap-2">
                        <TextArea
                            label="Do not count these IP addresses"
                            value={data.exclude_addresses}
                            onChange={(value) => setData('exclude_addresses', value)}
                            placeholder="203.0.113.5"
                            hint="Write one address or network on each line, for example your office."
                            error={errors.exclude_addresses}
                        />
                        {!addresses.includes(myAddress) && (
                            <Button
                                variant="outline"
                                size="sm"
                                className="justify-self-start"
                                type="button"
                                onClick={() =>
                                    setData('exclude_addresses', [...addresses.filter(Boolean), myAddress].join('\n'))
                                }
                            >
                                <Plus /> Add my address ({myAddress})
                            </Button>
                        )}
                    </div>
                    <TextArea
                        label="Do not count these pages"
                        value={data.exclude_pages}
                        onChange={(value) => setData('exclude_pages', value)}
                        placeholder="/admin/*"
                        hint="Write one page on each line. A * matches any text."
                        error={errors.exclude_pages}
                    />
                    <div className="grid gap-1.5">
                        <Label htmlFor="keep">Keep the data for</Label>
                        <Select
                            value={String(data.keep_months)}
                            onValueChange={(value) => setData('keep_months', Number(value))}
                        >
                            <SelectTrigger id="keep" aria-describedby="keep-hint" className="w-full">
                                <SelectValue />
                            </SelectTrigger>
                            <SelectContent>
                                <SelectItem value="0">No limit</SelectItem>
                                {[...new Set([3, 6, 12, 24, 36, 60, site.keep_months])]
                                    .filter((months) => months > 0)
                                    .sort((left, right) => left - right)
                                    .map((months) => (
                                        <SelectItem key={months} value={String(months)}>
                                            {months} months
                                        </SelectItem>
                                    ))}
                            </SelectContent>
                        </Select>
                        <p
                            id="keep-hint"
                            className={deletes ? 'text-destructive text-sm' : 'text-muted-foreground text-sm'}
                        >
                            {deletes
                                ? 'After you save, Plume deletes the older data in about one hour, also the imported days. You cannot undo this.'
                                : 'Plume keeps complete months, and the current month.'}
                        </p>
                    </div>
                    <Button type="submit" pending={processing} className="justify-self-start">
                        Save
                    </Button>
                </Section>
            </Pane>
            <Pane id="email" active={active}>
                <Section title="Email and alerts" description="The addresses do not need an account in Plume.">
                    {!sendsEmail && (
                        <p role="note" className="bg-accent rounded-md px-3 py-2 text-sm">
                            This server cannot send email yet, so no report and no alert goes out. The person who
                            manages the server must set <code>MAIL_MAILER</code>.
                        </p>
                    )}
                    <Field
                        label="Send a weekly report to"
                        value={data.weekly_to}
                        onChange={(event) => setData('weekly_to', event.target.value)}
                        placeholder="ana@example.com, ben@example.com"
                        hint="The report goes out each Monday at 08:00, in the time zone of the site."
                        error={errors.weekly_to}
                    />
                    <Field
                        label="Send a monthly report to"
                        value={data.monthly_to}
                        onChange={(event) => setData('monthly_to', event.target.value)}
                        placeholder="ana@example.com"
                        hint="The report goes out on the first day of the month at 08:00."
                        error={errors.monthly_to}
                    />
                    <Field
                        label="Send traffic alerts to"
                        value={data.alert_to}
                        onChange={(event) => setData('alert_to', event.target.value)}
                        placeholder="ana@example.com"
                        hint="An address gets each type of alert one time in 12 hours."
                        error={errors.alert_to}
                    />
                    <div className="grid gap-4 sm:grid-cols-2">
                        <Field
                            label="Alert at this number of current visitors"
                            type="number"
                            min={0}
                            value={data.alert_above || ''}
                            onChange={(event) => setData('alert_above', Number(event.target.value))}
                            hint="Empty means no alert."
                            error={errors.alert_above}
                        />
                        <Field
                            label="Alert below this number of visitors in 12 hours"
                            type="number"
                            min={0}
                            value={data.alert_below || ''}
                            onChange={(event) => setData('alert_below', Number(event.target.value))}
                            hint="Empty means no alert."
                            error={errors.alert_below}
                        />
                    </div>
                    <Button type="submit" pending={processing} className="justify-self-start">
                        Save
                    </Button>
                </Section>
            </Pane>
        </form>
    );
}

function Items({ children }: { children: ReactNode }) {
    return <ul className="divide-y rounded-md border">{children}</ul>;
}

function Item({ name, detail, action }: { name: string; detail?: string; action: ReactNode }) {
    return (
        <li className="flex items-center gap-3 px-3 py-2 text-sm">
            <div className="min-w-0 flex-1">
                <p className="font-medium wrap-anywhere">{name}</p>
                {detail && <p className="text-muted-foreground break-words">{detail}</p>}
            </div>
            {action}
        </li>
    );
}

function SharedLink({ name, address, url }: { name: string; address: string; url: string }) {
    const [embed, setEmbed] = useState(false);
    const frame = `<iframe src="${address}" title="Statistics" loading="lazy" style="width: 100%; height: 1600px; border: 0"></iframe>`;

    return (
        <li className="grid grid-cols-1 gap-2 px-3 py-2 text-sm">
            <div className="flex items-center gap-1">
                <p className="min-w-0 flex-1 font-medium wrap-anywhere">{name}</p>
                <Button variant="ghost" size="sm" aria-expanded={embed} onClick={() => setEmbed(!embed)}>
                    Embed
                </Button>
                <ConfirmButton
                    name={`the link ${name}`}
                    title={`Delete the link ${name}?`}
                    description="The link and the pages that embed it stop at once."
                    action="Delete the link"
                    url={url}
                />
            </div>
            <CopyBox text={address} />
            {embed && (
                <>
                    <p className="text-muted-foreground">Put this code in your page to show the dashboard there.</p>
                    <CopyBox text={frame} />
                </>
            )}
        </li>
    );
}

type FunnelKind = 'ordered' | 'strict' | 'flexible';

const FUNNEL_KINDS: Record<FunnelKind, [name: string, text: string]> = {
    ordered: ['In order', 'Other actions can come between two steps.'],
    strict: ['Strict', 'The next action of the visitor must be the next step.'],
    flexible: ['Flexible', 'A visitor can start at any step and miss steps.'],
};

function FunnelForm({ url }: { url: string }) {
    const { data, setData, post, processing, errors, reset } = useForm({
        name: '',
        steps: ['', ''],
        kind: 'ordered' as FunnelKind,
    });
    const messages = errors as Record<string, string | undefined>;
    const steps = useRef<HTMLFieldSetElement>(null);

    /** The focus goes to the step before, because the button of the removed step does not exist. */
    function remove(index: number) {
        setData(
            'steps',
            data.steps.filter((_, at) => at !== index),
        );
        requestAnimationFrame(() => steps.current?.querySelectorAll('input')[Math.max(index - 1, 0)]?.focus());
    }

    function submit(event: FormEvent) {
        event.preventDefault();
        post(url, { preserveScroll: true, onSuccess: () => reset() });
    }

    return (
        <form onSubmit={submit} className="grid gap-4">
            <Field
                label="Name of the funnel"
                value={data.name}
                onChange={(event) => setData('name', event.target.value)}
                required
                error={errors.name}
            />
            <fieldset ref={steps} className="grid gap-2">
                <legend className="mb-1.5 text-sm font-medium">Steps</legend>
                <p className="text-muted-foreground mb-1 text-sm">
                    Write the name of a custom event, or a page: <code>Visit /pricing</code>.
                </p>
                {data.steps.map((step, index) => (
                    <div key={index} className="flex items-start gap-2">
                        <div className="flex-1">
                            <Field
                                label={`Step ${index + 1}`}
                                value={step}
                                onChange={(event) =>
                                    setData(
                                        'steps',
                                        data.steps.map((old, at) => (at === index ? event.target.value : old)),
                                    )
                                }
                                required
                                error={messages[`steps.${index}`]}
                            />
                        </div>
                        {data.steps.length > 2 && (
                            <Button
                                type="button"
                                variant="ghost"
                                size="icon"
                                className="mt-5"
                                aria-label={`Remove step ${index + 1}`}
                                onClick={() => remove(index)}
                            >
                                <X />
                            </Button>
                        )}
                    </div>
                ))}
                {messages.steps && <p className="text-destructive text-sm">{messages.steps}</p>}
            </fieldset>
            <fieldset className="grid gap-2">
                <legend className="mb-1.5 text-sm font-medium">Order of the steps</legend>
                {Object.entries(FUNNEL_KINDS).map(([kind, [name, text]]) => (
                    <label key={kind} className="flex min-h-6 items-start gap-2 text-sm">
                        <input
                            type="radio"
                            name="kind"
                            className="accent-primary mt-0.5 size-4 shrink-0"
                            checked={data.kind === kind}
                            onChange={() => setData('kind', kind as FunnelKind)}
                        />
                        <span>
                            <strong className="font-medium">{name}.</strong>{' '}
                            <span className="text-muted-foreground">{text}</span>
                        </span>
                    </label>
                ))}
            </fieldset>
            <div className="flex gap-2">
                <Button type="submit" pending={processing}>
                    Add funnel
                </Button>
                {data.steps.length < 8 && (
                    <Button type="button" variant="ghost" onClick={() => setData('steps', [...data.steps, ''])}>
                        <Plus /> Add step
                    </Button>
                )}
            </div>
        </form>
    );
}

function DeleteSite({ domain, url }: { domain: string; url: string }) {
    const [text, setText] = useState('');
    const { delete: destroy, processing } = useForm({});

    return (
        <Dialog onOpenChange={() => setText('')}>
            <DialogTrigger asChild>
                <Button variant="destructive" className="justify-self-start">
                    Delete site
                </Button>
            </DialogTrigger>
            <DialogContent>
                <DialogHeader>
                    <DialogTitle>Delete {domain}?</DialogTitle>
                    <DialogDescription>
                        You cannot get the data back. Write the domain to confirm the action.
                    </DialogDescription>
                </DialogHeader>
                <Field
                    label="Domain"
                    value={text}
                    onChange={(event) => setText(event.target.value)}
                    autoComplete="off"
                />
                <Button
                    variant="destructive"
                    disabled={text !== domain}
                    pending={processing}
                    onClick={() => destroy(url)}
                >
                    Delete the site and its data
                </Button>
            </DialogContent>
        </Dialog>
    );
}

function RenameSegment({ segment, url }: { segment: { name: string }; url: string }) {
    const [open, setOpen] = useState(false);
    const { data, setData, put, processing, errors, resetAndClearErrors } = useForm({ name: segment.name });

    function change(next: boolean) {
        setOpen(next);
        if (next) {
            resetAndClearErrors();
            setData('name', segment.name);
        }
    }

    function submit(event: FormEvent) {
        event.preventDefault();
        put(url, { preserveScroll: true, preserveState: true, onSuccess: () => setOpen(false) });
    }

    return (
        <Dialog open={open} onOpenChange={change}>
            <DialogTrigger asChild>
                <Button variant="ghost" size="icon" aria-label={`Rename the segment ${segment.name}`}>
                    <Pencil />
                </Button>
            </DialogTrigger>
            <DialogContent>
                <DialogHeader>
                    <DialogTitle>Rename the segment</DialogTitle>
                    <DialogDescription>The filters do not change.</DialogDescription>
                </DialogHeader>
                <form onSubmit={submit} className="grid gap-4">
                    <Field
                        label="Name"
                        value={data.name}
                        onChange={(event) => setData('name', event.target.value)}
                        maxLength={100}
                        required
                        error={errors.name}
                    />
                    <Button type="submit" pending={processing}>
                        Rename
                    </Button>
                </form>
            </DialogContent>
        </Dialog>
    );
}
