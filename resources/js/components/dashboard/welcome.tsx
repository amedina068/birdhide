import { Link } from '@inertiajs/react';
import { CopyBox } from '@/components/copy-box';

interface Props {
    domain: string;
    host: string;
    canEdit: boolean;
}

export function FrameworkHelp() {
    return (
        <p className="text-muted-foreground text-sm">
            <a
                href="https://plume.amedina.me/docs/frameworks"
                target="_blank"
                rel="noreferrer"
                className="text-foreground font-medium underline underline-offset-4"
            >
                Steps for WordPress, Shopify, Next.js and more
            </a>
        </p>
    );
}

/** The dashboard of a site before its first event. The page changes to the reports without a reload. */
export function Welcome({ domain, host, canEdit }: Props) {
    if (!canEdit) {
        return (
            <p className="bg-card text-muted-foreground rounded-xl border px-6 py-16 text-center text-sm">
                This site has no data yet.
            </p>
        );
    }

    return (
        <section className="bg-card mx-auto mt-6 grid max-w-2xl grid-cols-1 gap-6 rounded-xl border p-6 sm:p-8">
            <div>
                <h2 className="text-lg font-semibold tracking-tight">Install the script</h2>
                <p className="text-muted-foreground mt-1 text-sm">
                    Put this tag in the <code>&lt;head&gt;</code> of each page of {domain}. Then publish the site. If
                    another person manages the website, send them this line.
                </p>
            </div>
            <CopyBox text={`<script defer src="${host}/js/plume.js"></script>`} />
            <FrameworkHelp />
            <div className="bg-muted flex items-center gap-3 rounded-md px-4 py-3 text-sm" role="status">
                <span className="relative flex size-2.5" aria-hidden>
                    <span className="bg-chart absolute inline-flex size-full animate-ping rounded-full opacity-60" />
                    <span className="bg-chart relative inline-flex size-2.5 rounded-full" />
                </span>
                <p>
                    <strong className="font-medium">Plume waits for the first visit.</strong>{' '}
                    <a
                        href={`https://${domain}`}
                        target="_blank"
                        rel="noreferrer"
                        className="text-primary underline underline-offset-4"
                    >
                        Open {domain}
                    </a>
                </p>
            </div>
            <p className="text-muted-foreground border-t pt-6 text-sm">
                Do you have old data?{' '}
                <Link
                    href={`/sites/${domain}/settings#data`}
                    className="text-foreground font-medium underline underline-offset-4"
                >
                    Import it from Plausible or Google Analytics
                </Link>
            </p>
        </section>
    );
}
