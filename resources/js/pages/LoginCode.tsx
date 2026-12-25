import { Form, Head, Link } from '@inertiajs/react';
import { Field } from '@/components/field';
import { Button } from '@/components/ui/button';
import { Logo } from '@/layouts/app-layout';

export default function LoginCode() {
    return (
        <main className="flex min-h-screen items-center justify-center p-4">
            <Head title="Enter the code" />
            <Form action="/login/code" method="post" resetOnError className="grid w-full max-w-sm gap-5">
                {({ errors, processing }) => (
                    <>
                        <Logo />
                        <h1 className="text-xl font-semibold">Enter the code</h1>
                        <Field
                            label="Code"
                            name="code"
                            autoComplete="one-time-code"
                            autoCapitalize="none"
                            spellCheck={false}
                            maxLength={40}
                            required
                            autoFocus
                            hint="Open your authenticator app. If you do not have your phone, use a recovery code."
                            error={errors.code}
                        />
                        <Button type="submit" pending={processing}>
                            Log in
                        </Button>
                        <Button asChild variant="ghost">
                            <Link href="/login">Use another account</Link>
                        </Button>
                    </>
                )}
            </Form>
        </main>
    );
}
