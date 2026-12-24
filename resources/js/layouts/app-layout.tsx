import { Link, router, usePage } from '@inertiajs/react';
import { LogOut, Settings, Users } from 'lucide-react';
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

export function Logo() {
    return (
        <span className="flex items-center gap-2 font-semibold tracking-tight">
            <img src="/favicon.svg" alt="" className="size-6" />
            Birdhide
        </span>
    );
}

const CommandMenu = lazy(() => import('@/components/command-menu'));

export default function AppLayout({ children }: { children: ReactNode }) {
    const page = usePage<{ user: string | null; admin: boolean }>();
    const { user, admin } = page.props;
    const message = page.flash.toast;

    useEffect(() => {
        if (typeof message === 'string') toast.success(message);
    }, [message]);

    const [command, setCommand] = useState(false);

    useEffect(() => {
        if (!user) return;
        function press(event: KeyboardEvent) {
            if (event.key.toLowerCase() !== 'k' || !(event.metaKey || event.ctrlKey)) return;
            event.preventDefault();
            setCommand((open) => !open);
        }
        window.addEventListener('keydown', press);
        return () => window.removeEventListener('keydown', press);
    }, [user]);

    return (
        <div className="mx-auto min-h-screen max-w-6xl px-4 pb-16 sm:px-6">
            <a
                href="#content"
                className="bg-primary text-primary-foreground sr-only z-50 rounded-md px-4 py-2 text-sm font-medium focus:not-sr-only focus:absolute focus:top-3 focus:left-3"
            >
                Skip to the content
            </a>
            <header className="flex h-16 items-center justify-between">
                <Link
                    href="/"
                    className="focus-visible:ring-ring flex min-h-11 items-center rounded-md outline-hidden focus-visible:ring-2"
                >
                    <Logo />
                </Link>
                {user ? (
                    <div className="flex items-center gap-1">
                        <Button
                            variant="ghost"
                            size="sm"
                            className="text-muted-foreground max-sm:hidden"
                            aria-keyshortcuts="Control+K Meta+K"
                            onClick={() => setCommand(true)}
                        >
                            Go to…
                            <kbd className="bg-accent rounded-sm px-1.5 py-0.5 font-sans text-xs">
                                {navigator.platform.startsWith('Mac') ? '⌘' : 'Ctrl'} K
                            </kbd>
                        </Button>
                        <DropdownMenu>
                            <DropdownMenuTrigger asChild>
                                <Button variant="ghost" size="sm" className="-mr-3 max-w-56">
                                    <span className="truncate">{user}</span>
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
                                <DropdownMenuSeparator />
                                <DropdownMenuItem onSelect={() => router.post('/logout')}>
                                    <LogOut /> Log out
                                </DropdownMenuItem>
                            </DropdownMenuContent>
                        </DropdownMenu>
                    </div>
                ) : (
                    <Button variant="ghost" size="sm" asChild>
                        <Link href="/login">Log in</Link>
                    </Button>
                )}
            </header>
            <main id="content" tabIndex={-1} className="outline-hidden">
                {children}
            </main>
            {command && (
                <Suspense>
                    <CommandMenu onClose={() => setCommand(false)} />
                </Suspense>
            )}
            <Toaster />
        </div>
    );
}
