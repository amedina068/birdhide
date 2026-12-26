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

interface TextAreaProps {
    label: string;
    value: string;
    onChange: (value: string) => void;
    placeholder?: string;
    hint?: string;
    error?: string;
}

/** A list with one item on each line. */
export function TextArea({ label, value, onChange, placeholder, hint, error }: TextAreaProps) {
    const id = useId();

    return (
        <div className="grid gap-1.5">
            <Label htmlFor={id}>{label}</Label>
            <textarea
                id={id}
                rows={3}
                spellCheck={false}
                autoCapitalize="none"
                value={value}
                onChange={(event) => onChange(event.target.value)}
                placeholder={placeholder}
                aria-invalid={!!error}
                aria-describedby={`${id}-message`}
                className="border-input placeholder:text-muted-foreground focus-visible:border-ring focus-visible:ring-ring aria-invalid:border-destructive dark:bg-input/30 w-full rounded-md border bg-transparent px-3 py-2 text-base shadow-xs outline-hidden focus-visible:ring-2 md:text-sm"
            />
            <p
                id={`${id}-message`}
                role={error ? 'alert' : undefined}
                className={error ? 'text-destructive text-sm' : 'text-muted-foreground text-sm'}
            >
                {error ?? hint}
            </p>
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
