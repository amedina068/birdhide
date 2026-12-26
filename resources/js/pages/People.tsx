import { Head, router, useForm, usePage } from '@inertiajs/react';
import { type FormEvent, useEffect, useId, useRef, useState } from 'react';
import { ConfirmButton } from '@/components/confirm-button';
import { CopyBox } from '@/components/copy-box';
import { Field } from '@/components/field';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Dialog, DialogContent, DialogDescription, DialogHeader, DialogTitle } from '@/components/ui/dialog';
import { Label } from '@/components/ui/label';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { Switch } from '@/components/ui/switch';
import AppLayout from '@/layouts/app-layout';
import { formatDate } from '@/lib/format';

const ROLES = {
    viewer: ['Viewer', 'Reads the reports.'],
    editor: ['Editor', 'Reads the reports and changes the settings of the sites.'],
    admin: ['Administrator', 'Has all sites. Manages the people, the sites and the API keys.'],
} as const;

type Role = keyof typeof ROLES;

interface Access {
    role: Role;
    all_sites: boolean;
    sites: number[];
}

interface Person extends Access {
    id: number;
    email: string;
    provider: string | null;
    two_factor: boolean;
}

interface Invited extends Omit<Access, 'sites'> {
    id: number;
    email: string;
    /** A JSON list of IDs. */
    sites: string;
    expires_at: number;
}

interface SiteName {
    id: number;
    domain: string;
}

interface Props {
    people: Person[];
    sites: SiteName[];
    invited: Invited[];
    me: number;
    /** The two-step login of the administrator who reads this page. */
    two_factor: boolean;
    two_factor_required: boolean;
}

function scope(person: Access, sites: SiteName[]) {
    if (person.role === 'admin' || person.all_sites) return 'All sites';
    const names = sites.filter((site) => person.sites.includes(site.id)).map((site) => site.domain);
    return names.length ? names.join(', ') : 'No sites';
}

export default function People({ people, sites, invited, me, two_factor, two_factor_required }: Props) {
    const { link, known } = usePage().flash;
    const [edited, setEdited] = useState<Person | null>(null);
    const [deleted, setDeleted] = useState<Person | null>(null);
    const [deleting, setDeleting] = useState(false);
    const invitation = useRef<HTMLDivElement>(null);

    // The form starts again after an invitation, so its button cannot keep the focus.
    useEffect(() => {
        if (link) invitation.current?.querySelector('button')?.focus();
    }, [link]);

    return (
        <AppLayout>
            <Head title="People" />
            <h1 className="mt-4 mb-6 text-2xl font-semibold tracking-tight">People</h1>
            <div className="grid max-w-2xl grid-cols-1 gap-6">
                <Card>
                    <CardHeader>
                        <CardTitle>Access</CardTitle>
                        <CardDescription>Each person sees only the sites that you select.</CardDescription>
                    </CardHeader>
                    <CardContent>
                        <ul className="divide-y rounded-md border">
                            {people.map((person) => (
                                <li key={person.id} className="flex flex-wrap items-center gap-2 px-3 py-2 text-sm">
                                    <div className="min-w-48 flex-1">
                                        <p className="flex items-center gap-2 font-medium">
                                            <span className="min-w-0 wrap-anywhere">{person.email}</span>
                                            <Badge variant="secondary">{ROLES[person.role][0]}</Badge>
                                        </p>
                                        <p className="text-muted-foreground break-words">
                                            {scope(person, sites)}
                                            {person.two_factor && ' · Two-step login'}
                                            {person.provider && ' · Login of the organization'}
                                        </p>
                                    </div>
                                    {person.id === me ? (
                                        <span className="text-muted-foreground px-3">You</span>
                                    ) : (
                                        <div className="flex">
                                            <Button
                                                variant="ghost"
                                                size="sm"
                                                aria-label={`Change the access of ${person.email}`}
                                                onClick={() => setEdited(person)}
                                            >
                                                Change
                                            </Button>
                                            <Button
                                                variant="ghost"
                                                size="sm"
                                                className="text-destructive hover:text-destructive"
                                                aria-label={`Delete ${person.email}`}
                                                onClick={() => setDeleted(person)}
                                            >
                                                Delete
                                            </Button>
                                        </div>
                                    )}
                                </li>
                            ))}
                        </ul>
                    </CardContent>
                </Card>

                <Card>
                    <CardHeader>
                        <CardTitle>Security</CardTitle>
                    </CardHeader>
                    <CardContent>
                        <SecondStep on={two_factor_required} ready={two_factor} />
                    </CardContent>
                </Card>

                <Card>
                    <CardHeader>
                        <CardTitle>Invite a person</CardTitle>
                        <CardDescription>
                            You get a link to send. It works one time, for seven days. If the person has an account, the
                            link sets a new password and keeps the access.
                        </CardDescription>
                    </CardHeader>
                    <CardContent className="grid grid-cols-1 gap-5">
                        {typeof link === 'string' && (
                            <div ref={invitation} className="grid grid-cols-1 gap-2" role="status">
                                {known === true && (
                                    <p className="text-sm">
                                        This person has an account. The link sets a new password, and the access stays
                                        the same. To change the access, use the list of people.
                                    </p>
                                )}
                                <p className="text-sm font-medium">Send this link now. You cannot see it again.</p>
                                <CopyBox text={link} />
                            </div>
                        )}
                        {invited.length > 0 && (
                            <div className="grid gap-2">
                                <h3 className="text-sm font-medium">Open invitations</h3>
                                <ul aria-label="Open invitations" className="divide-y rounded-md border">
                                    {invited.map((invitation) => (
                                        <li
                                            key={invitation.id}
                                            className="flex flex-wrap items-center gap-x-3 px-3 py-2 text-sm"
                                        >
                                            <div className="min-w-48 flex-1">
                                                <p className="flex items-center gap-2 font-medium">
                                                    <span className="min-w-0 wrap-anywhere">{invitation.email}</span>
                                                    <Badge variant="secondary">{ROLES[invitation.role][0]}</Badge>
                                                </p>
                                                <p className="text-muted-foreground break-words">
                                                    {scope(
                                                        {
                                                            ...invitation,
                                                            sites: JSON.parse(invitation.sites) as number[],
                                                        },
                                                        sites,
                                                    )}
                                                </p>
                                            </div>
                                            <span className="text-muted-foreground">
                                                Until {formatDate(invitation.expires_at)}
                                            </span>
                                            <ConfirmButton
                                                label="Cancel"
                                                name={`the invitation of ${invitation.email}`}
                                                title={`Cancel the invitation of ${invitation.email}?`}
                                                description="The link stops at once. You can invite the person again."
                                                action="Cancel the invitation"
                                                url={`/people/invitations/${invitation.id}`}
                                            />
                                        </li>
                                    ))}
                                </ul>
                            </div>
                        )}
                        <AccessForm key={String(link)} sites={sites} />
                    </CardContent>
                </Card>
            </div>

            <Dialog open={!!edited} onOpenChange={(open) => !open && setEdited(null)}>
                <DialogContent>
                    <DialogHeader>
                        <DialogTitle>Change access</DialogTitle>
                        <DialogDescription>{edited?.email}</DialogDescription>
                    </DialogHeader>
                    {edited && <AccessForm sites={sites} person={edited} onDone={() => setEdited(null)} />}
                </DialogContent>
            </Dialog>
            <Dialog open={!!deleted} onOpenChange={(open) => !open && setDeleted(null)}>
                <DialogContent>
                    <DialogHeader>
                        <DialogTitle>Delete {deleted?.email}?</DialogTitle>
                        <DialogDescription>
                            The person loses access at once. The sites and their data do not change.
                        </DialogDescription>
                    </DialogHeader>
                    <Button
                        variant="destructive"
                        pending={deleting}
                        onClick={() => {
                            // The second click of a double click comes while the dialog closes.
                            if (!deleted || deleting) return;
                            router.delete(`/people/${deleted.id}`, {
                                preserveScroll: true,
                                onStart: () => setDeleting(true),
                                onFinish: () => {
                                    setDeleting(false);
                                    setDeleted(null);
                                },
                            });
                        }}
                    >
                        Delete the person
                    </Button>
                </DialogContent>
            </Dialog>
        </AppLayout>
    );
}

/** The rule that each person must use the two-step login. */
function SecondStep({ on, ready }: { on: boolean; ready: boolean }) {
    const id = useId();
    const { errors } = usePage().props;
    const [saving, setSaving] = useState(false);

    return (
        <div className="flex items-start gap-3">
            <div className="grid flex-1 gap-1">
                <Label htmlFor={id}>Require the two-step login</Label>
                <p id={`${id}-hint`} className="text-muted-foreground text-sm">
                    A person without it can open only the account page.
                    {!ready &&
                        !on &&
                        !errors.required &&
                        ' Turn on your own two-step login first, on the account page.'}
                </p>
                {errors.required && (
                    <p role="alert" className="text-destructive text-sm">
                        {errors.required}
                    </p>
                )}
            </div>
            <Switch
                id={id}
                aria-describedby={`${id}-hint`}
                checked={on}
                disabled={saving}
                onCheckedChange={(required) =>
                    router.put(
                        '/people/security',
                        { required },
                        {
                            preserveScroll: true,
                            onStart: () => setSaving(true),
                            onFinish: () => setSaving(false),
                        },
                    )
                }
            />
        </div>
    );
}

/** The form that invites a new person, or changes the access of `person`. */
function AccessForm({ sites, person, onDone }: { sites: SiteName[]; person?: Person; onDone?: () => void }) {
    const id = useId();
    const { data, setData, post, put, processing, errors } = useForm({
        email: '',
        role: person?.role ?? ('viewer' as Role),
        all_sites: person?.all_sites ?? false,
        sites: person?.sites ?? ([] as number[]),
    });

    function submit(event: FormEvent) {
        event.preventDefault();
        if (person) put(`/people/${person.id}`, { preserveScroll: true, onSuccess: onDone });
        else post('/people', { preserveScroll: true });
    }

    return (
        <form onSubmit={submit} className="grid gap-4">
            {!person && (
                <Field
                    label="Email"
                    type="email"
                    value={data.email}
                    onChange={(event) => setData('email', event.target.value)}
                    autoComplete="off"
                    required
                    error={errors.email}
                />
            )}
            <div className="grid gap-1.5">
                <Label htmlFor={id}>Role</Label>
                <Select value={data.role} onValueChange={(role) => setData('role', role as Role)}>
                    <SelectTrigger id={id} aria-describedby={`${id}-hint`} className="w-full">
                        <SelectValue />
                    </SelectTrigger>
                    <SelectContent>
                        {Object.entries(ROLES).map(([role, [name]]) => (
                            <SelectItem key={role} value={role}>
                                {name}
                            </SelectItem>
                        ))}
                    </SelectContent>
                </Select>
                <p id={`${id}-hint`} className="text-muted-foreground text-sm">
                    {ROLES[data.role][1]}
                </p>
            </div>
            {data.role !== 'admin' && (
                <fieldset className="grid gap-1 text-sm">
                    <legend className="mb-1.5 font-medium">Sites</legend>
                    <Check
                        label="All sites, also the new ones"
                        checked={data.all_sites}
                        onChange={(checked) => setData('all_sites', checked)}
                    />
                    {!data.all_sites &&
                        sites.map((site) => (
                            <Check
                                key={site.id}
                                label={site.domain}
                                checked={data.sites.includes(site.id)}
                                onChange={(checked) =>
                                    setData(
                                        'sites',
                                        checked
                                            ? [...data.sites, site.id]
                                            : data.sites.filter((other) => other !== site.id),
                                    )
                                }
                            />
                        ))}
                    {errors.sites && (
                        <p role="alert" className="text-destructive">
                            {errors.sites}
                        </p>
                    )}
                </fieldset>
            )}
            <Button type="submit" pending={processing} className="justify-self-start">
                {person ? 'Save' : 'Create link'}
            </Button>
        </form>
    );
}

function Check(props: { label: string; checked: boolean; onChange: (checked: boolean) => void }) {
    return (
        <label className="flex min-h-8 items-center gap-2 pointer-coarse:min-h-11">
            <input
                type="checkbox"
                className="accent-primary size-4"
                checked={props.checked}
                onChange={(event) => props.onChange(event.target.checked)}
            />
            <span className="min-w-0 break-words">{props.label}</span>
        </label>
    );
}
