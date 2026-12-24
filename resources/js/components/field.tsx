import { type ComponentProps, useId } from 'react';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';

interface Props extends ComponentProps<typeof Input> {
    label: string;
    error?: string;
    hint?: string;
}

/** A text input with its label, its hint and its error message. */
export function Field({ label, error, hint, ...props }: Props) {
    const id = useId();
    const message = error ?? hint;

    return (
        <div className="grid gap-1.5">
            <Label htmlFor={id}>{label}</Label>
            <Input id={id} aria-invalid={!!error} aria-describedby={message ? `${id}-message` : undefined} {...props} />
            {message && (
                <p
                    id={`${id}-message`}
                    role={error ? 'alert' : undefined}
                    className={error ? 'text-destructive text-sm' : 'text-muted-foreground text-sm'}
                >
                    {message}
                </p>
            )}
        </div>
    );
}

/** A time zone field that accepts each name that the browser knows. */
export function TimezoneField(props: Omit<Props, 'label' | 'list'>) {
    return (
        <>
            <Field label="Time zone" list="timezones" autoComplete="off" {...props} />
            <datalist id="timezones">
                {['UTC', ...Intl.supportedValuesOf('timeZone')].map((zone) => (
                    <option key={zone} value={zone} />
                ))}
            </datalist>
        </>
    );
}
