import { Link, router, usePage } from '@inertiajs/react';
import { ChevronsUpDown, CircleHelp, CircleUser, Globe, LogOut, Search, Settings, Users } from 'lucide-react';
import { type ReactNode, lazy, Suspense, useEffect, useState } from 'react';
import { toast } from 'sonner';
import { Button } from '@/components/ui/button';
import {
    DropdownMenu,
    DropdownMenuContent,
    DropdownMenuItem,
    DropdownMenuSeparator,
    DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import { Toaster } from '@/components/ui/sonner';
import { endSession, rememberSession } from '@/lib/session';
import { cn } from '@/lib/utils';

export function Logo() {
    return (
        <span className="flex items-center gap-2 font-semibold tracking-tight">
            <img src="/favicon.svg" alt="" className="size-6" />
            Plume
        </span>
    );
}

const CommandMenu = lazy(() => import('@/components/command-menu'));

interface Props {
    children: ReactNode;
    /** It replaces the main links of the side bar. */
    rail?: ReactNode;
    /** Show no menus. A page in a frame of another site is only a report. */
    bare?: boolean;
}

export default function AppLayout({ children, rail, bare }: Props) {
    const page = usePage<{ user: string | null; admin: boolean }>();
    const { user, admin } = page.props;
    const message = page.flash.toast;

    useEffect(() => rememberSession(user), [user]);

    useEffect(() => {
        if (typeof message === 'string') toast.success(message);
    }, [message]);

    const [command, setCommand] = useState(false);

    useEffect(() => {
        if (!user || bare) return;
        function press(event: KeyboardEvent) {
            if (event.key.toLowerCase() !== 'k' || !(event.metaKey || event.ctrlKey)) return;
            event.preventDefault();
            setCommand((open) => !open);
        }
        window.addEventListener('keydown', press);
        return () => window.removeEventListener('keydown', press);
    }, [user, bare]);

    const home = (
        <Link
            href="/"
            className="focus-visible:ring-ring flex min-h-11 items-center rounded-md outline-hidden focus-visible:ring-2"
        >
            <Logo />
        </Link>
    );

    if (bare) {
        return (
            <div className="mx-auto w-full max-w-[82rem] px-4 pb-6 sm:px-6 lg:px-8">
                <main id="content">{children}</main>
                <a
                    href="https://plume.amedina.me"
                    target="_blank"
                    rel="noreferrer"
                    className="text-muted-foreground hover:text-foreground mt-6 inline-flex min-h-11 items-center text-xs"
                >
                    Measured with Plume, with no cookies
                </a>
            </div>
        );
    }

    return (
        <div className="min-h-screen lg:grid lg:grid-cols-[15rem_minmax(0,1fr)]">
            <a
                href="#content"
                className="bg-primary text-primary-foreground sr-only z-50 rounded-md px-4 py-2 text-sm font-medium focus:not-sr-only focus:absolute focus:top-3 focus:left-3"
            >
                Skip to the content
            </a>
            <aside className="sticky top-0 hidden h-screen flex-col gap-6 border-r px-4 pt-3 pb-4 lg:flex">
                {home}
                {user && (
                    <button
                        type="button"
                        aria-keyshortcuts="Control+K Meta+K"
                        onClick={() => setCommand(true)}
                        className="text-muted-foreground hover:text-foreground focus-visible:ring-ring bg-card flex h-9 items-center gap-2 rounded-md border px-2.5 text-sm outline-hidden focus-visible:ring-2"
                    >
                        <Search className="size-4" aria-hidden /> Go to…
                        <kbd className="ml-auto font-sans text-xs">
                            {navigator.platform.startsWith('Mac') ? '⌘' : 'Ctrl'} K
                        </kbd>
                    </button>
                )}
                <div className="-mx-1 min-h-0 flex-1 overflow-y-auto px-1">
                    {rail ??
                        (user && (
                            <nav aria-label="Main">
                                <ul className="grid gap-0.5">
                                    <RailLink href="/" current={page.url === '/'}>
                                        <Globe /> Sites
                                    </RailLink>
                                    {admin && (
                                        <RailLink href="/people" current={page.url.startsWith('/people')}>
                                            <Users /> People
                                        </RailLink>
                                    )}
                                    <RailLink href="/account" current={page.url.startsWith('/account')}>
                                        <Settings /> Account
                                    </RailLink>
                                </ul>
                            </nav>
                        ))}
                </div>
                {user ? <UserMenu user={user} admin={admin} className="w-full justify-start border" /> : <LogIn />}
            </aside>
            <div className="mx-auto w-full max-w-[82rem] px-4 pb-16 sm:px-6 lg:px-8 lg:pt-1">
                <header className="flex h-16 items-center justify-between lg:hidden">
                    {home}
                    {user ? <UserMenu user={user} admin={admin} className="-mr-3 max-w-56" /> : <LogIn />}
                </header>
                <main id="content" tabIndex={-1} className="outline-hidden">
                    {children}
                </main>
            </div>
            {command && (
                <Suspense>
                    <CommandMenu onClose={() => setCommand(false)} />
                </Suspense>
            )}
            <Toaster />
        </div>
    );
}

export function RailLink({ href, current, children }: { href: string; current?: boolean; children: ReactNode }) {
    const className = cn(
        'hover:bg-accent focus-visible:ring-ring flex min-h-8 items-center gap-2 rounded-md px-2 py-1 text-sm outline-hidden focus-visible:ring-2 [&_svg]:size-4 [&_svg]:shrink-0',
        current ? 'bg-accent font-medium' : 'text-muted-foreground hover:text-foreground',
    );

    return (
        <li>
            {href.startsWith('#') ? (
                <a href={href} className={className}>
                    {children}
                </a>
            ) : (
                <Link href={href} aria-current={current ? 'page' : undefined} className={className}>
                    {children}
                </Link>
            )}
        </li>
    );
}

function LogIn() {
    return (
        <Button variant="ghost" size="sm" asChild>
            <Link href="/login">Log in</Link>
        </Button>
    );
}

function UserMenu({ user, admin, className }: { user: string; admin: boolean; className?: string }) {
    return (
        <DropdownMenu>
            <DropdownMenuTrigger asChild>
                <Button variant="ghost" size="sm" className={className}>
                    <CircleUser aria-hidden />
                    <span className="truncate">{user}</span>
                    <ChevronsUpDown className="ml-auto" aria-hidden />
                </Button>
            </DropdownMenuTrigger>
            <DropdownMenuContent align="end">
                <DropdownMenuItem asChild>
                    <Link href="/account">
                        <Settings /> Account
                    </Link>
                </DropdownMenuItem>
                {admin && (
                    <DropdownMenuItem asChild>
                        <Link href="/people">
                            <Users /> People
                        </Link>
                    </DropdownMenuItem>
                )}
                <DropdownMenuItem asChild>
                    <a href="https://plume.amedina.me/docs" target="_blank" rel="noreferrer">
                        <CircleHelp /> Help
                    </a>
                </DropdownMenuItem>
                <DropdownMenuSeparator />
                <DropdownMenuItem onSelect={() => router.post('/logout', {}, { onStart: endSession })}>
                    <LogOut /> Log out
                </DropdownMenuItem>
            </DropdownMenuContent>
        </DropdownMenu>
    );
}
