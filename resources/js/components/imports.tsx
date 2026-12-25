import { Trash2 } from 'lucide-react';
import { type FormEvent, useCallback, useEffect, useState } from 'react';
import { ConfirmButton } from '@/components/confirm-button';
import { Field } from '@/components/field';
import { Button } from '@/components/ui/button';
import { csrfToken } from '@/lib/stats';

interface Import {
    id: number;
    name: string;
    size: number;
    status: 'uploading' | 'waiting' | 'reading' | 'saving' | 'cleaning' | 'done' | 'failed' | 'deleting';
    progress: number;
    message: string;
}

/** Many proxies refuse a large body, and a small part is cheap to send again. */
const PART = 4 * 1024 * 1024;
const TRIES = 5;

const LABELS: Record<Import['status'], string> = {
    uploading: 'Uploading',
    waiting: 'Waiting',
    reading: 'Reading the file',
    saving: 'Adding to the reports',
    cleaning: 'Almost done',
    done: 'Done',
    failed: 'Failed',
    deleting: 'Deleting its data',
};

const wait = (time: number) => new Promise((resolve) => setTimeout(resolve, time));

async function send<T>(url: string, method: string, body?: BodyInit): Promise<T> {
    const type = body instanceof Blob ? 'application/octet-stream' : 'application/json';
    const response = await fetch(url, {
        method,
        headers: { Accept: 'application/json', 'Content-Type': type, 'X-XSRF-TOKEN': csrfToken() },
        body,
    });
    if (response.status === 204) return undefined as T;
    const answer = (await response.json().catch(() => null)) as (T & { message?: string }) | null;
    if (!response.ok || !answer) {
        const error = new Error(answer?.message ?? 'The server did not accept the file.');
        // A second try can help only if the server or the connection failed.
        throw Object.assign(error, { final: response.status < 500 });
    }
    return answer;
}

/** Send the file in parts. If the connection stops, the upload continues from the last part. */
async function upload(url: string, file: File, onPart: () => void) {
    const { id } = await send<{ id: number }>(url, 'POST', JSON.stringify({ name: file.name, size: file.size }));
    onPart();
    let offset = 0;
    let tries = 0;
    while (offset < file.size) {
        try {
            const part = file.slice(offset, offset + PART);
            const { received } = await send<{ received: number }>(`${url}/${id}?offset=${offset}`, 'PUT', part);
            offset = received;
            tries = 0;
            onPart();
        } catch (error) {
            tries += 1;
            if (tries === TRIES || (error as { final?: boolean }).final) throw error;
            await wait(1000 * 2 ** tries);
        }
    }
}

/** The upload form, and the imports that run in the background. */
export function Imports({ url }: { url: string }) {
    const [imports, setImports] = useState<Import[]>([]);
    const [uploading, setUploading] = useState(false);
    const [error, setError] = useState<string>();
    const running = imports.some(({ status }) => status !== 'done' && status !== 'failed');

    const load = useCallback(() => {
        send<Import[]>(url, 'GET').then(setImports, () => undefined);
    }, [url]);

    useEffect(() => {
        load();
        // A Google import starts in another form, so the list also reads slowly when nothing runs.
        const timer = setInterval(load, running ? 1500 : 10_000);
        return () => clearInterval(timer);
    }, [load, running]);

    useEffect(() => {
        if (!uploading) return;
        const stay = (event: BeforeUnloadEvent) => event.preventDefault();
        window.addEventListener('beforeunload', stay);
        return () => window.removeEventListener('beforeunload', stay);
    }, [uploading]);

    const submit = async (event: FormEvent<HTMLFormElement>) => {
        event.preventDefault();
        const form = event.currentTarget;
        const file = new FormData(form).get('file') as File;
        setUploading(true);
        setError(undefined);
        try {
            await upload(url, file, load);
            form.reset();
        } catch (error) {
            setError((error as Error).message);
        }
        setUploading(false);
        load();
    };

    const remove = async (id: number) => {
        await send(`${url}/${id}`, 'DELETE').catch(() => undefined);
        load();
    };

    return (
        <div className="grid gap-4">
            <form onSubmit={submit} className="grid gap-3">
                <h3 className="font-medium">From Plausible, or from another Plume</h3>
                <Field
                    label="Export file"
                    name="file"
                    type="file"
                    accept=".zip,.csv"
                    hint="In Plausible, open Site settings, then Imports & Exports. Use the ZIP file here."
                    required
                    error={error}
                />
                <Button type="submit" variant="secondary" pending={uploading} className="justify-self-start">
                    {uploading ? 'Uploading…' : 'Import file'}
                </Button>
                {uploading && (
                    <p className="text-muted-foreground text-sm">
                        Keep this page open until the upload ends. Then you can close it, and the import continues.
                    </p>
                )}
            </form>
            {imports.length > 0 && (
                <ul aria-label="Imports" className="divide-y rounded-lg border">
                    {imports.map((item) => (
                        <Row key={item.id} item={item} onRemove={() => remove(item.id)} />
                    ))}
                </ul>
            )}
        </div>
    );
}

function Row({ item, onRemove }: { item: Import; onRemove: () => Promise<void> }) {
    const { status, progress, name, message } = item;
    const ended = status === 'done' || status === 'failed';

    return (
        <li className="grid gap-2 px-3 py-2.5 text-sm">
            <div className="flex items-center gap-3">
                <span className="min-w-0 flex-1 truncate font-medium" title={name}>
                    {name}
                </span>
                <span className={status === 'failed' ? 'text-destructive' : 'text-muted-foreground tabular-nums'}>
                    {LABELS[status]}
                    {!ended && status !== 'waiting' && status !== 'deleting' && ` · ${progress}%`}
                </span>
                {status === 'done' && (
                    <ConfirmButton
                        name={`the import ${name}`}
                        title={`Delete the import ${name}?`}
                        description="The reports lose the days of this import. To get them back, import the file again."
                        action="Delete the import and its data"
                        url={onRemove}
                    />
                )}
                {(status === 'failed' || status === 'waiting') && (
                    <Button variant="ghost" size="icon" aria-label={`Remove ${name} from the list`} onClick={onRemove}>
                        <Trash2 />
                    </Button>
                )}
            </div>
            {!ended && status !== 'deleting' && (
                <div
                    role="progressbar"
                    aria-label={`Import of ${name}`}
                    aria-valuenow={progress}
                    aria-valuemin={0}
                    aria-valuemax={100}
                    className="bg-muted h-1.5 overflow-hidden rounded-full"
                >
                    <div
                        className="bg-primary h-full rounded-full transition-[width] duration-500 motion-reduce:transition-none"
                        style={{ width: `${progress}%` }}
                    />
                </div>
            )}
            {ended && message && <p className="text-muted-foreground">{message}</p>}
        </li>
    );
}
