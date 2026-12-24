import { Form, Head, router, usePage } from '@inertiajs/react';
import { ConfirmButton } from '@/components/confirm-button';
import { CopyBox } from '@/components/copy-box';
import { Field } from '@/components/field';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import AppLayout from '@/layouts/app-layout';

interface Props {
    /** Only an administrator gets the keys and the connection. */
    keys?: { name: string; created_at: number }[];
    search?: { email: string } | null;
}

export default function Account({ keys, search }: Props) {
    const { token } = usePage().flash;

    return (
        <AppLayout>
            <Head title="Account" />
            <h1 className="mt-4 mb-6 text-2xl font-semibold tracking-tight">Account</h1>
            <div className="grid max-w-2xl grid-cols-1 gap-6">
                {keys && (
                    <Card>
                        <CardHeader>
                            <CardTitle>API keys</CardTitle>
                            <CardDescription>
                                A key can read the reports of all sites with <code>POST /api/v2/query</code>.
                            </CardDescription>
                        </CardHeader>
                        <CardContent className="grid grid-cols-1 gap-5">
                            {typeof token === 'string' && (
                                <div className="grid gap-2">
                                    <p className="text-sm font-medium">Copy the key now. You cannot see it again.</p>
                                    <CopyBox text={token} />
                                </div>
                            )}
                            {keys.length > 0 && (
                                <ul className="divide-y rounded-md border">
                                    {keys.map((key) => (
                                        <li key={key.name} className="flex items-center gap-3 px-3 py-2 text-sm">
                                            <span className="min-w-0 flex-1 truncate font-medium">{key.name}</span>
                                            <span className="text-muted-foreground">
                                                {new Date(key.created_at * 1000).toLocaleDateString()}
                                            </span>
                                            <ConfirmButton
                                                name={`the key ${key.name}`}
                                                title={`Delete the key ${key.name}?`}
                                                description="Each program that uses this key loses access at once."
                                                action="Delete the key"
                                                url="/account/keys"
                                                data={{ name: key.name }}
                                            />
                                        </li>
                                    ))}
                                </ul>
                            )}
                            <Form
                                action="/account/keys"
                                method="post"
                                resetOnSuccess
                                options={{ preserveScroll: true }}
                            >
                                {({ errors, processing }) => (
                                    <div className="grid gap-3 sm:grid-cols-[1fr_auto] sm:items-start">
                                        <Field label="Name of the new key" name="name" required error={errors.name} />
                                        <Button type="submit" pending={processing} className="sm:mt-5">
                                            Create key
                                        </Button>
                                    </div>
                                )}
                            </Form>
                        </CardContent>
                    </Card>
                )}
                {keys && <SearchConsole account={search} />}
                <Card>
                    <CardHeader>
                        <CardTitle>Password</CardTitle>
                    </CardHeader>
                    <CardContent>
                        <Form
                            action="/account/password"
                            method="put"
                            resetOnSuccess
                            resetOnError
                            options={{ preserveScroll: true }}
                            className="grid gap-4"
                        >
                            {({ errors, processing }) => (
                                <>
                                    <Field
                                        label="Current password"
                                        name="current_password"
                                        type="password"
                                        autoComplete="current-password"
                                        required
                                        error={errors.current_password}
                                    />
                                    <Field
                                        label="New password"
                                        name="password"
                                        type="password"
                                        autoComplete="new-password"
                                        minLength={10}
                                        required
                                        hint="Use 10 characters or more."
                                        error={errors.password}
                                    />
                                    <Field
                                        label="Repeat the new password"
                                        name="password_confirmation"
                                        type="password"
                                        autoComplete="new-password"
                                        required
                                        error={errors.password_confirmation}
                                    />
                                    <Button type="submit" pending={processing} className="justify-self-start">
                                        Change password
                                    </Button>
                                </>
                            )}
                        </Form>
                    </CardContent>
                </Card>
            </div>
        </AppLayout>
    );
}

function SearchConsole({ account }: { account: Props['search'] }) {
    return (
        <Card>
            <CardHeader>
                <CardTitle>Google Search Console</CardTitle>
                <CardDescription>
                    Shows the search terms that people use to find your sites. One key serves all sites.
                </CardDescription>
            </CardHeader>
            <CardContent className="grid grid-cols-1 gap-4">
                {account ? (
                    <div className="flex flex-wrap items-center gap-3 text-sm">
                        <p className="min-w-0 flex-1 break-words">
                            Connected with <strong className="font-medium">{account.email}</strong>
                        </p>
                        <Button
                            variant="secondary"
                            size="sm"
                            onClick={() => router.delete('/account/search-console', { preserveScroll: true })}
                        >
                            Disconnect
                        </Button>
                    </div>
                ) : (
                    <ol className="text-muted-foreground list-decimal space-y-1 pl-5 text-sm">
                        <li>In Google Cloud, enable the Google Search Console API.</li>
                        <li>Create a service account. Then download its JSON key.</li>
                        <li>In Search Console, add the email of the service account as a user of each property.</li>
                    </ol>
                )}
                <Form action="/account/search-console" method="post" resetOnSuccess options={{ preserveScroll: true }}>
                    {({ errors, processing }) => (
                        <div className="grid gap-3">
                            <Field
                                label={account ? 'New JSON key' : 'JSON key'}
                                name="key"
                                type="file"
                                accept=".json"
                                hint="Birdhide encrypts the key and only reads data with it."
                                required
                                error={errors.key}
                            />
                            <Button
                                type="submit"
                                variant="secondary"
                                pending={processing}
                                className="justify-self-start"
                            >
                                {processing ? 'Connecting…' : account ? 'Replace the key' : 'Connect'}
                            </Button>
                        </div>
                    )}
                </Form>
            </CardContent>
        </Card>
    );
}
