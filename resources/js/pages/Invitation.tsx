import { Form, Head, Link } from '@inertiajs/react';
import { Field } from '@/components/field';
import { type Provider, ProviderButtons } from '@/components/provider-buttons';
import { Button } from '@/components/ui/button';
import { Logo } from '@/layouts/app-layout';

interface Props {
    token: string;
    email: string | null;
    providers: Provider[];
}

export default function Invitation({ token, email, providers }: Props) {
    if (email === null) {
        return (
            <main className="flex min-h-screen flex-col items-center justify-center gap-4 p-6 text-center">
                <Head title="Invitation" />
                <h1 className="text-xl font-semibold">This link does not work anymore</h1>
                <p className="text-muted-foreground max-w-sm text-sm">
                    A link works one time, for seven days. If you have no account, ask your administrator for a new
                    link.
                </p>
                <Button asChild variant="outline">
                    <Link href="/login">Log in</Link>
                </Button>
            </main>
        );
    }

    return (
        <main className="flex min-h-screen items-center justify-center p-4">
            <Head title="Invitation" />
            <Form
                action={`/invitations/${token}`}
                method="post"
                resetOnError={['password', 'password_confirmation']}
                className="grid w-full max-w-sm grid-cols-1 gap-5"
            >
                {({ errors, processing }) => (
                    <>
                        <Logo />
                        <div className="grid gap-1">
                            <h1 className="text-xl font-semibold">
                                {providers.length > 0 ? 'Choose how you log in' : 'Choose a password'}
                            </h1>
                            <p className="text-muted-foreground text-sm wrap-anywhere">You then log in with {email}.</p>
                        </div>
                        {providers.length > 0 && (
                            <>
                                <ProviderButtons providers={providers} />
                                <p className="text-muted-foreground text-center text-sm">or with a password</p>
                            </>
                        )}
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
