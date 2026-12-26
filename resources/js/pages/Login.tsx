import { Form, Head, usePage } from '@inertiajs/react';
import { useState } from 'react';
import { Field } from '@/components/field';
import { type Provider, ProviderButtons } from '@/components/provider-buttons';
import { Button } from '@/components/ui/button';
import { Logo } from '@/layouts/app-layout';
import { sessionExpired } from '@/lib/session';

interface Props {
    providers: Provider[];
    /** Only an administrator can use a password. */
    only_providers: boolean;
}

export default function Login({ providers, only_providers }: Props) {
    const [expired] = useState(sessionExpired);
    const [withPassword, setWithPassword] = useState(!only_providers || providers.length === 0);
    const { refused } = usePage().flash;

    return (
        <main className="flex min-h-screen items-center justify-center p-4">
            <Head title="Log in" />
            <Form action="/login" method="post" resetOnError={['password']} className="grid w-full max-w-sm gap-5">
                {({ errors, processing }) => (
                    <>
                        <Logo />
                        <h1 className="text-xl font-semibold">Log in</h1>
                        {expired && (
                            <p role="status" className="bg-accent rounded-md px-3 py-2 text-sm">
                                Your session ended. The server did not save your last change.
                            </p>
                        )}
                        {typeof refused === 'string' && (
                            <p role="alert" className="text-destructive text-sm">
                                {refused}
                            </p>
                        )}
                        {providers.length > 0 && <ProviderButtons providers={providers} />}
                        {!withPassword && (
                            <Button type="button" variant="ghost" onClick={() => setWithPassword(true)}>
                                Log in as an administrator
                            </Button>
                        )}
                        {withPassword && (
                            <>
                                {providers.length > 0 && (
                                    <p className="text-muted-foreground text-center text-sm">or with your password</p>
                                )}
                                <Field
                                    label="Email"
                                    name="email"
                                    type="email"
                                    autoComplete="username"
                                    required
                                    autoFocus={providers.length === 0 || only_providers}
                                    error={errors.email}
                                />
                                <Field
                                    label="Password"
                                    name="password"
                                    type="password"
                                    autoComplete="current-password"
                                    required
                                    error={errors.password}
                                />
                                <Button type="submit" pending={processing}>
                                    Log in
                                </Button>
                            </>
                        )}
                    </>
                )}
            </Form>
        </main>
    );
}
