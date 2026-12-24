import { Form, Head } from '@inertiajs/react';
import { Field } from '@/components/field';
import { Button } from '@/components/ui/button';
import { Logo } from '@/layouts/app-layout';

export default function Setup({ token }: { token: string }) {
    return (
        <main className="flex min-h-screen items-center justify-center p-4">
            <Head title="Set up" />
            <Form
                action="/setup"
                method="post"
                resetOnError={['password', 'password_confirmation']}
                className="grid w-full max-w-sm gap-5"
            >
                {({ errors, processing }) => (
                    <>
                        <Logo />
                        <div className="grid gap-1">
                            <h1 className="text-xl font-semibold">Create your account</h1>
                            <p className="text-muted-foreground text-sm">This page closes after the first account.</p>
                        </div>
                        <input type="hidden" name="token" value={token} />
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
                            autoComplete="new-password"
                            minLength={10}
                            hint="Use 10 characters or more."
                            required
                            error={errors.password}
                        />
                        <Field
                            label="Repeat the password"
                            name="password_confirmation"
                            type="password"
                            autoComplete="new-password"
                            required
                        />
                        <Button type="submit" pending={processing}>
                            Create account
                        </Button>
                    </>
                )}
            </Form>
        </main>
    );
}
