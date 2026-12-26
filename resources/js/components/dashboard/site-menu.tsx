import { Link } from '@inertiajs/react';
import { Check, ChevronsUpDown } from 'lucide-react';
import {
    DropdownMenu,
    DropdownMenuContent,
    DropdownMenuItem,
    DropdownMenuSeparator,
    DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';

/** The name of the site. With more than one site, it opens a menu that changes the site. */
export function SiteMenu({ domain, sites }: { domain: string; sites: string[] }) {
    if (sites.length < 2) return <h1 className="truncate text-lg font-semibold tracking-tight">{domain}</h1>;

    return (
        <h1 className="-ml-2 min-w-0 text-lg font-semibold tracking-tight">
            <DropdownMenu>
                <DropdownMenuTrigger className="hover:bg-accent focus-visible:ring-ring flex max-w-full pointer-coarse:min-h-11 items-center gap-1.5 rounded-md px-2 py-1 outline-hidden focus-visible:ring-2">
                    <span className="truncate">{domain}</span>
                    <ChevronsUpDown className="text-muted-foreground size-4 shrink-0" aria-hidden />
                    <span className="sr-only">Change the site</span>
                </DropdownMenuTrigger>
                <DropdownMenuContent align="start" className="max-h-96 max-w-[calc(100vw-2rem)] min-w-56">
                    <DropdownMenuItem asChild>
                        <Link href="/all">All sites {domain === 'All sites' && <Check className="ml-auto" />}</Link>
                    </DropdownMenuItem>
                    {sites.map((name) => (
                        <DropdownMenuItem key={name} asChild>
                            <Link href={`/sites/${name}`}>
                                <span className="truncate">{name}</span>
                                {name === domain && <Check className="ml-auto" />}
                            </Link>
                        </DropdownMenuItem>
                    ))}
                    <DropdownMenuSeparator />
                    <DropdownMenuItem asChild>
                        <Link href="/">Sites</Link>
                    </DropdownMenuItem>
                </DropdownMenuContent>
            </DropdownMenu>
        </h1>
    );
}
