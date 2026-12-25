import { Head, Link } from '@inertiajs/react';
import { Button } from '@/components/ui/button';

export default function ErrorPage({ error }: { error: { status: number; message: string } }) {
    return (
        <main className="flex min-h-screen flex-col items-center justify-center gap-4 p-6 text-center">
            <Head title={error.message} />
            <p className="text-muted-foreground text-sm tabular-nums">Error {error.status}</p>
            <h1 className="text-xl font-semibold">{error.message}</h1>
            {error.status === 404 && (
                <p className="text-muted-foreground max-w-sm text-sm">
                    This page does not exist, or you have no access to it. For access, ask your administrator.
                </p>
            )}
            <Button asChild variant="outline">
                <Link href="/">Go to your sites</Link>
            </Button>
        </main>
    );
}
