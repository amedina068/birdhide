import { Form, Head } from '@inertiajs/react';
import { Field } from '@/components/field';
import { Button } from '@/components/ui/button';
import { Logo } from '@/layouts/app-layout';

export default function Invitation({ token, email }: { token: string; email: string }) {
    return (
        <main className="flex min-h-screen items-center justify-center p-4">
            <Head title="Invitation" />
            <Form
                action={`/invitations/${token}`}
                method="post"
                resetOnError={['password', 'password_confirmation']}
                className="grid w-full max-w-sm gap-5"
            >
                {({ errors, processing }) => (
                    <>
                        <Logo />
                        <div className="grid gap-1">
                            <h1 className="text-xl font-semibold">Choose a password</h1>
                            <p className="text-muted-foreground text-sm">You then log in with {email}.</p>
                        </div>
                        <input type="hidden" name="email" value={email} autoComplete="username" />
                        <Field
                            label="Password"
                            name="password"
                            type="password"
                            autoComplete="new-password"
                            minLength={10}
                            hint="Use 10 characters or more."
                            required
                            autoFocus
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
                            Save and log in
                        </Button>
                    </>
                )}
            </Form>
        </main>
    );
}
