import { Form, Head, Link, router, useForm, usePage } from '@inertiajs/react';
import { ArrowLeft, Plus, X } from 'lucide-react';
import { type FormEvent, type ReactNode, useState } from 'react';
import { ConfirmButton } from '@/components/confirm-button';
import { CopyBox } from '@/components/copy-box';
import { Field, TimezoneField } from '@/components/field';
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
import { Switch } from '@/components/ui/switch';
import AppLayout from '@/layouts/app-layout';
import { cn } from '@/lib/utils';

interface Props {
    site: {
        domain: string;
        script_id: string;
        timezone: string;
        public: boolean;
        weekly_to: string;
        monthly_to: string;
        alert_to: string;
        alert_above: number;
        alert_below: number;
    };
    goals: { id: number; path: string }[];
    funnels: { id: number; name: string; steps: string[] }[];
    segments: { id: number; name: string }[];
    app_url: string;
}

export default function Settings({ site, goals, funnels, segments, app_url }: Props) {
    const { admin } = usePage<{ admin: boolean }>().props;
    const url = `/sites/${site.domain}`;
    const host = app_url.replace(/\/$/, '');
    const panes = [
        ['script', 'Script'],
        ['general', 'General'],
        ['email', 'Email and alerts'],
        ['goals', 'Goals'],
        ['funnels', 'Funnels'],
        ...(segments.length > 0 ? [['segments', 'Segments']] : []),
        ['data', 'Import and export'],
        ...(admin ? [['delete', 'Delete site']] : []),
    ];
    const [pane, setPane] = useState(() => window.location.hash.slice(1));
    const active = panes.some(([key]) => key === pane) ? pane : 'script';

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
                            <CopyBox text={`<script defer src="${host}/js/birdhide.js"></script>`} />
                            <p className="text-muted-foreground text-sm">
                                If the pages are on another domain, add <code>data-domain="{site.domain}"</code> to the
                                tag.
                            </p>
                            <details className="text-sm">
                                <summary className="cursor-pointer font-medium">Use your Plausible snippet</summary>
                                <div className="text-muted-foreground mt-3 grid grid-cols-1 gap-3">
                                    <p>
                                        Your snippet also works. Change only the host. For a script with the name{' '}
                                        <code>pa-….js</code>, put its ID in the field <em>Script ID</em> of the page
                                        General. The URL is then:
                                    </p>
                                    <CopyBox text={`${host}/js/pa-${site.script_id}.js`} />
                                </div>
                            </details>
                        </Section>
                    </Pane>
                    <SiteForm site={site} link={host + url} active={active} open={open} />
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
                                        <Button
                                            type="submit"
                                            variant="secondary"
                                            pending={processing}
                                            className="sm:mt-5"
                                        >
                                            Add goal
                                        </Button>
                                    </div>
                                )}
                            </Form>
                        </Section>
                    </Pane>
                    <Pane id="funnels" active={active}>
                        <Section
                            title="Funnels"
                            description="A funnel shows how many visitors reach each step, in order."
                        >
                            {funnels.length > 0 && (
                                <Items>
                                    {funnels.map((funnel) => (
                                        <Item
                                            key={funnel.id}
                                            name={funnel.name}
                                            detail={funnel.steps.join(' › ')}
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
                                            <ConfirmButton
                                                name={`the segment ${segment.name}`}
                                                title={`Delete the segment ${segment.name}?`}
                                                description="Each person loses this saved set of filters."
                                                action="Delete the segment"
                                                url={`${url}/segments/${segment.id}`}
                                            />
                                        }
                                    />
                                ))}
                            </Items>
                        </Section>
                    </Pane>
                    <Pane id="data" active={active}>
                        <Section
                            title="Import and export"
                            description="An import adds old days only. It does not change the days that Birdhide measured itself."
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
}

/** Two panes with one form, because one request saves all the settings of the site. */
function SiteForm({ site, link, active, open }: SiteFormProps) {
    const { data, setData, put, processing, errors } = useForm({
        timezone: site.timezone,
        script_id: site.script_id,
        public: site.public,
        weekly_to: site.weekly_to,
        monthly_to: site.monthly_to,
        alert_to: site.alert_to,
        alert_above: site.alert_above,
        alert_below: site.alert_below,
    });

    function submit(event: FormEvent) {
        event.preventDefault();
        put(`/sites/${site.domain}/settings`, {
            preserveScroll: true,
            preserveState: true,
            onError: (errors) => open(errors.timezone || errors.script_id ? 'general' : 'email'),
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
                        label="Script ID"
                        value={data.script_id}
                        onChange={(event) => setData('script_id', event.target.value.replace(/^pa-|\.js$/g, ''))}
                        spellCheck={false}
                        required
                        error={errors.script_id}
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
            <Pane id="email" active={active}>
                <Section title="Email and alerts" description="The addresses do not need an account in Birdhide.">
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

function FunnelForm({ url }: { url: string }) {
    const { data, setData, post, processing, errors, reset } = useForm({ name: '', steps: ['', ''] });
    const messages = errors as Record<string, string | undefined>;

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
            <fieldset className="grid gap-2">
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
                                onClick={() =>
                                    setData(
                                        'steps',
                                        data.steps.filter((_, at) => at !== index),
                                    )
                                }
                            >
                                <X />
                            </Button>
                        )}
                    </div>
                ))}
                {messages.steps && <p className="text-destructive text-sm">{messages.steps}</p>}
            </fieldset>
            <div className="flex gap-2">
                <Button type="submit" variant="secondary" pending={processing}>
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
                <Button variant="destructive" disabled={text !== domain} onClick={() => router.delete(url)}>
                    Delete the site and its data
                </Button>
            </DialogContent>
        </Dialog>
    );
}
