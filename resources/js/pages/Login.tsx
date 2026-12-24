import { Form, Head } from '@inertiajs/react';
import { Field } from '@/components/field';
import { Button } from '@/components/ui/button';
import { Logo } from '@/layouts/app-layout';

export default function Login() {
    return (
        <main className="flex min-h-screen items-center justify-center p-4">
            <Head title="Log in" />
            <Form action="/login" method="post" resetOnError={['password']} className="grid w-full max-w-sm gap-5">
                {({ errors, processing }) => (
                    <>
                        <Logo />
                        <h1 className="text-xl font-semibold">Log in</h1>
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
