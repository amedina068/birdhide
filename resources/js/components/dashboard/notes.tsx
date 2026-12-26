import { useForm } from '@inertiajs/react';
import { StickyNote } from 'lucide-react';
import type { FormEvent } from 'react';
import { ConfirmButton } from '@/components/confirm-button';
import { Field } from '@/components/field';
import { Button } from '@/components/ui/button';
import {
    Dialog,
    DialogContent,
    DialogDescription,
    DialogHeader,
    DialogTitle,
    DialogTrigger,
} from '@/components/ui/dialog';
import type { Note, Site } from '@/lib/dashboard';
import { formatTime } from '@/lib/format';

/** The texts of the chart. A person who can change the site can add and delete them. */
export function Notes({ site, notes, canEdit }: { site: Site; notes: Note[]; canEdit: boolean }) {
    const url = `/sites/${site.domain}/notes`;
    const today = new Date().toLocaleDateString('sv', { timeZone: site.timezone });
    const { data, setData, post, processing, errors, reset } = useForm({ day: today, text: '' });
    if (!canEdit && notes.length === 0) return null;

    function submit(event: FormEvent) {
        event.preventDefault();
        post(url, { preserveScroll: true, preserveState: true, onSuccess: () => reset('text') });
    }

    return (
        <Dialog>
            <DialogTrigger asChild>
                <Button variant="outline" size="sm">
                    <StickyNote /> Notes
                </Button>
            </DialogTrigger>
            <DialogContent className="flex max-h-[85dvh] flex-col">
                <DialogHeader>
                    <DialogTitle>Notes</DialogTitle>
                    <DialogDescription>
                        The chart shows each note on its day, for example the launch of a product.
                    </DialogDescription>
                </DialogHeader>
                {canEdit && (
                    <form onSubmit={submit} className="grid gap-3 sm:grid-cols-[10rem_1fr]">
                        <Field
                            label="Day"
                            type="date"
                            value={data.day}
                            onChange={(event) => setData('day', event.target.value)}
                            required
                            error={errors.day}
                        />
                        <Field
                            label="Text"
                            value={data.text}
                            onChange={(event) => setData('text', event.target.value)}
                            maxLength={200}
                            required
                            error={errors.text}
                        />
                        <Button type="submit" pending={processing} className="justify-self-start">
                            Add note
                        </Button>
                    </form>
                )}
                {notes.length > 0 && (
                    <ul data-slot="card" tabIndex={-1} className="min-h-0 divide-y overflow-y-auto rounded-md border">
                        {notes.map((note) => (
                            <li key={note.id} className="flex items-center gap-3 px-3 py-2 text-sm">
                                <div className="min-w-0 flex-1">
                                    <p className="text-muted-foreground text-xs">{formatTime(note.day, 'day', true)}</p>
                                    <p className="wrap-anywhere">{note.text}</p>
                                </div>
                                {canEdit && (
                                    <ConfirmButton
                                        name={`the note ${note.text}`}
                                        title="Delete this note?"
                                        description={note.text}
                                        action="Delete the note"
                                        url={`${url}/${note.id}`}
                                    />
                                )}
                            </li>
                        ))}
                    </ul>
                )}
            </DialogContent>
        </Dialog>
    );
}
