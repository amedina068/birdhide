import { Form, usePage } from '@inertiajs/react';
import { useEffect, useState } from 'react';
import { CopyBox } from '@/components/copy-box';
import { Field } from '@/components/field';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';

interface Secret {
    secret: string;
    /** The QR code as a data address. */
    image: string;
}

/** The second step of the login. The server sends the secret and the recovery codes one time. */
export function TwoFactor({ on, required }: { on: boolean; required: boolean }) {
    const { two_factor, recovery_codes } = usePage().flash as { two_factor?: Secret; recovery_codes?: string[] };
    const [setup, setSetup] = useState<Secret | null>(null);
    const [codes, setCodes] = useState<string[] | null>(null);

    // The next answer of the server has no flash data, for example after a wrong code.
    useEffect(() => {
        if (two_factor) setSetup(two_factor);
    }, [two_factor]);
    useEffect(() => {
        if (recovery_codes) setCodes(recovery_codes);
    }, [recovery_codes]);

    return (
        <Card>
            <CardHeader>
                <CardTitle>Two-step login</CardTitle>
                <CardDescription>
                    {on
                        ? 'It is on. The login asks for your password and a code of your phone.'
                        : 'The login also asks for a code of your phone. A stolen password is then not sufficient.'}
                </CardDescription>
            </CardHeader>
            <CardContent className="grid grid-cols-1 gap-4">
                {on && codes && (
                    <div className="grid gap-2">
                        <p className="text-sm font-medium">
                            Keep these recovery codes in a safe place. You cannot see them again. Each code works one
                            time, when you do not have your phone.
                        </p>
                        <CopyBox text={codes.join('\n')} />
                    </div>
                )}
                {!on && setup ? (
                    <Form action="/account/two-factor" method="put" resetOnError options={{ preserveScroll: true }}>
                        {({ errors, processing }) => (
                            <div className="grid gap-4">
                                <p className="text-sm">
                                    Scan this image with an authenticator app. Then enter the code that the app shows.
                                </p>
                                <img
                                    src={setup.image}
                                    alt="The QR code for the authenticator app"
                                    className="size-48 rounded-md bg-white"
                                />
                                <div className="grid gap-1.5">
                                    <p className="text-muted-foreground text-sm">
                                        If you cannot scan the image, enter this key in the app.
                                    </p>
                                    <CopyBox text={setup.secret} />
                                </div>
                                <Field
                                    label="Code"
                                    name="code"
                                    inputMode="numeric"
                                    autoComplete="one-time-code"
                                    maxLength={6}
                                    required
                                    autoFocus
                                    error={errors.code}
                                />
                                <Button type="submit" pending={processing} className="justify-self-start">
                                    Turn on
                                </Button>
                            </div>
                        )}
                    </Form>
                ) : on && required ? (
                    <p className="text-muted-foreground text-sm">This server requires it.</p>
                ) : (
                    <Form
                        key={String(on)}
                        action="/account/two-factor"
                        method={on ? 'delete' : 'post'}
                        resetOnSuccess
                        resetOnError
                        options={{ preserveScroll: true }}
                        onSuccess={() => {
                            if (on) setSetup(null);
                            setCodes(null);
                        }}
                    >
                        {({ errors, processing }) => (
                            <div className="grid gap-4">
                                <Field
                                    label="Current password"
                                    name="current_password"
                                    type="password"
                                    autoComplete="current-password"
                                    required
                                    error={errors.current_password}
                                />
                                <Button
                                    type="submit"
                                    variant={on ? 'outline' : 'default'}
                                    pending={processing}
                                    className="justify-self-start"
                                >
                                    {on ? 'Turn off' : 'Set up'}
                                </Button>
                            </div>
                        )}
                    </Form>
                )}
            </CardContent>
        </Card>
    );
}
