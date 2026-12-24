import { Form } from '@inertiajs/react';
import { Field } from '@/components/field';
import { Button } from '@/components/ui/button';

/** The forms that import old reports, and the export link. */
export function Transfers({ url }: { url: string }) {
    return (
        <>
            <Form action={`${url}/import`} method="post" resetOnSuccess options={{ preserveScroll: true }}>
                {({ errors, processing }) => (
                    <div className="grid gap-3">
                        <h3 className="font-medium">From Plausible, or from another Birdhide</h3>
                        <Field
                            label="Export file"
                            name="file"
                            type="file"
                            accept=".zip,.csv"
                            hint="In Plausible, open Site settings, then Imports & Exports. Use the ZIP file here."
                            required
                            error={errors.file}
                        />
                        <Button type="submit" variant="secondary" pending={processing} className="justify-self-start">
                            {processing ? 'Importing…' : 'Import file'}
                        </Button>
                    </div>
                )}
            </Form>
            <Form
                action={`${url}/import/google`}
                method="post"
                resetOnSuccess
                options={{ preserveScroll: true }}
                className="border-t pt-4"
            >
                {({ errors, processing }) => (
                    <div className="grid gap-3">
                        <h3 className="font-medium">From Google Analytics 4</h3>
                        <ol className="text-muted-foreground list-decimal space-y-1 pl-5 text-sm">
                            <li>In Google Cloud, enable the Google Analytics Data API.</li>
                            <li>Create a service account. Then download its JSON key.</li>
                            <li>In Google Analytics, give the email of the service account the role Viewer.</li>
                        </ol>
                        <Field
                            label="Property ID"
                            name="property"
                            inputMode="numeric"
                            placeholder="123456789"
                            required
                            error={errors.property}
                        />
                        <Field
                            label="JSON key"
                            name="key"
                            type="file"
                            accept=".json"
                            hint="Birdhide uses the key one time and does not store it."
                            required
                            error={errors.key}
                        />
                        <Button type="submit" variant="secondary" pending={processing} className="justify-self-start">
                            {processing ? 'Importing…' : 'Import from Google Analytics'}
                        </Button>
                    </div>
                )}
            </Form>
            <div className="grid gap-3 border-t pt-4">
                <h3 className="font-medium">Export</h3>
                <p className="text-muted-foreground text-sm">
                    The CSV file has the totals of each day, with no visitor IDs. You can import it again.
                </p>
                <Button variant="secondary" asChild className="justify-self-start">
                    <a href={`${url}/export`} download>
                        Download CSV
                    </a>
                </Button>
            </div>
        </>
    );
}
