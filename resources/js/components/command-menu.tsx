import { router, usePage } from '@inertiajs/react';
import { Command, useCommandState } from 'cmdk';
import { Calendar, Globe, Layers, Settings, Users } from 'lucide-react';
import { type ReactNode, useEffect, useState } from 'react';
import { Dialog, DialogContent, DialogDescription, DialogTitle } from '@/components/ui/dialog';
import { PERIODS } from '@/lib/dashboard';

const item =
    'aria-selected:bg-accent flex min-h-10 cursor-pointer items-center gap-3 rounded-md px-3 text-sm select-none [&_svg]:text-muted-foreground [&_svg]:size-4 [&_svg]:shrink-0';
const group =
    '[&_[cmdk-group-heading]]:text-muted-foreground p-2 pb-0 last:pb-2 [&_[cmdk-group-heading]]:px-3 [&_[cmdk-group-heading]]:py-1.5 [&_[cmdk-group-heading]]:text-xs [&_[cmdk-group-heading]]:font-medium';

/** A screen reader says a text only if its live region was there before the text. */
function NoResults() {
    const empty = useCommandState((state) => state.search !== '' && state.filtered.count === 0);

    return (
        <p role="status" className="sr-only">
            {empty && 'Nothing has this name.'}
        </p>
    );
}

/** Ctrl+K or Cmd+K opens this menu. It goes to each site, period and page from the keyboard. */
export default function CommandMenu({ onClose }: { onClose: () => void }) {
    const { admin, site, can_edit } = usePage<{
        admin: boolean;
        site?: { domain: string; base?: string };
        can_edit?: boolean;
    }>().props;
    const [sites, setSites] = useState<string[]>([]);
    const dashboard = site ? (site.base ?? `/sites/${site.domain}`) : null;

    useEffect(() => {
        const controller = new AbortController();
        fetch('/sites', { headers: { Accept: 'application/json' }, signal: controller.signal })
            .then((response) => (response.ok ? (response.json() as Promise<string[]>) : []))
            .then(setSites)
            .catch(() => undefined);
        return () => controller.abort();
    }, []);

    function go(url: string) {
        onClose();
        router.visit(url);
    }

    function link(url: string, icon: ReactNode, name: string, keywords?: string[]) {
        return (
            <Command.Item
                key={url}
                value={`${name} ${url}`}
                keywords={keywords}
                onSelect={() => go(url)}
                className={item}
            >
                {icon} <span className="truncate">{name}</span>
            </Command.Item>
        );
    }

    return (
        <Dialog open onOpenChange={(open) => !open && onClose()}>
            <DialogContent
                showCloseButton={false}
                className="top-[12vh] translate-y-0 gap-0 overflow-hidden p-0 sm:p-0"
            >
                <DialogTitle className="sr-only">Go to</DialogTitle>
                <DialogDescription className="sr-only">Type the name of a site, a period or a page.</DialogDescription>
                <Command loop label="Go to">
                    <Command.Input
                        placeholder="Go to a site, a period or a page…"
                        className="placeholder:text-muted-foreground h-12 w-full border-b bg-transparent px-5 text-base outline-hidden sm:text-sm"
                    />
                    <NoResults />
                    <Command.List className="max-h-[min(24rem,60vh)] overflow-y-auto">
                        <Command.Empty className="text-muted-foreground py-10 text-center text-sm">
                            Nothing has this name.
                        </Command.Empty>
                        {dashboard && (
                            <Command.Group heading="Period" className={group}>
                                {PERIODS.map(([key, name]) => link(`${dashboard}?period=${key}`, <Calendar />, name))}
                            </Command.Group>
                        )}
                        <Command.Group heading="Sites" className={group}>
                            {sites.map((domain) => link(`/sites/${domain}`, <Globe />, domain))}
                            {sites.length > 1 && link('/all', <Layers />, 'All sites')}
                            {link('/', <Globe />, 'Sites')}
                        </Command.Group>
                        <Command.Group heading="Pages" className={group}>
                            {/* The settings page has no `can_edit`, and only a person with this access can open it. */}
                            {dashboard &&
                                can_edit !== false &&
                                link(`${dashboard}/settings`, <Settings />, `Settings of ${site?.domain}`)}
                            {admin && link('/people', <Users />, 'People', ['team', 'users', 'invite'])}
                            {link('/account', <Settings />, 'Account', [
                                'password',
                                'two-step login',
                                'API keys',
                                'Google',
                                'Search Console',
                            ])}
                        </Command.Group>
                    </Command.List>
                </Command>
            </DialogContent>
        </Dialog>
    );
}
