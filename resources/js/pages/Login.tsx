import { Form, Head } from '@inertiajs/react';
import { useState } from 'react';
import { Field } from '@/components/field';
import { Button } from '@/components/ui/button';
import { Logo } from '@/layouts/app-layout';
import { sessionExpired } from '@/lib/session';

export default function Login() {
    const [expired] = useState(sessionExpired);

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
                        <Field
                            label="Email"
                            name="email"
                            type="email"
                            autoComplete="username"
                            required
                            autoFocus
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
            </Form>
        </main>
    );
}
