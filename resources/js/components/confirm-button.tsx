import { router } from '@inertiajs/react';
import { useRef, useState } from 'react';
import { Button } from '@/components/ui/button';
import { Dialog, DialogContent, DialogDescription, DialogHeader, DialogTitle } from '@/components/ui/dialog';

interface Props {
    /** The text of the row button. */
    label?: string;
    /** The thing that the action deletes, for a screen reader. */
    name: string;
    title: string;
    description: string;
    action: string;
    /** The address that deletes the thing, or a function that does it. */
    url: string | (() => Promise<unknown>);
    data?: Record<string, string>;
}

/** A button that asks before it deletes. After that, the focus goes to the card, because the row does not exist. */
export function ConfirmButton({ label = 'Delete', name, title, description, action, url, data }: Props) {
    const [open, setOpen] = useState(false);
    const [pending, setPending] = useState(false);
    const button = useRef<HTMLButtonElement>(null);
    const sent = useRef(false);

    function confirm() {
        // The second click of a double click can come before the button changes.
        if (sent.current) return;
        sent.current = true;
        const card = button.current?.closest<HTMLElement>('[data-slot="card"]');
        const finish = () => {
            sent.current = false;
            setPending(false);
            setOpen(false);
            requestAnimationFrame(() => card?.focus({ preventScroll: true }));
        };
        setPending(true);
        if (typeof url === 'function') void url().finally(finish);
        else router.delete(url, { data, preserveScroll: true, preserveState: true, onFinish: finish });
    }

    return (
        <>
            <Button
                ref={button}
                variant="ghost"
                size="sm"
                className="text-destructive hover:text-destructive"
                aria-label={`${label} ${name}`}
                onClick={() => setOpen(true)}
            >
                {label}
            </Button>
            <Dialog open={open} onOpenChange={setOpen}>
                <DialogContent>
                    <DialogHeader>
                        <DialogTitle className="break-words">{title}</DialogTitle>
                        <DialogDescription>{description}</DialogDescription>
                    </DialogHeader>
                    <Button variant="destructive" pending={pending} onClick={confirm}>
                        {action}
                    </Button>
                </DialogContent>
            </Dialog>
        </>
    );
}
