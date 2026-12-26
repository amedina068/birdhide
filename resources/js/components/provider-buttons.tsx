import { Button } from '@/components/ui/button';

export interface Provider {
    id: string;
    name: string;
}

/** The login with the account of an organization. The browser goes to another site, so these are plain links. */
export function ProviderButtons({ providers }: { providers: Provider[] }) {
    return (
        <div className="grid gap-2">
            {providers.map(({ id, name }) => (
                <Button key={id} asChild variant="outline">
                    <a href={`/auth/${id}/redirect`}>Continue with {name}</a>
                </Button>
            ))}
        </div>
    );
}
