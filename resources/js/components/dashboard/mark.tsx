import {
    AppWindow,
    BellRing,
    Bot,
    CircleHelp,
    Compass,
    FileText,
    Flag,
    Handshake,
    House,
    Languages,
    Link2,
    type LucideIcon,
    Mail,
    MapPin,
    Megaphone,
    MessageSquare,
    Monitor,
    MousePointerClick,
    Play,
    Search,
    Share2,
    ShoppingBag,
    Smartphone,
    Tablet,
    Target,
    Volume2,
} from 'lucide-react';
import { cn } from '@/lib/utils';

const files = import.meta.glob<string>('../../../icons/*.svg', {
    eager: true,
    query: '?url&no-inline',
    import: 'default',
});

/** The names of `src/ingest/source.rs` and `src/ingest/agent.rs` whose logo file has a different name. */
const LOGOS: Record<string, string> = {
    'x (twitter)': 'x',
    'google gemini': 'gemini',
    'google news': 'google',
    'google ads': 'google',
    'microsoft copilot': 'microsoft',
    'hacker news': 'hacker-news',
    'news.ycombinator.com': 'hacker-news',
    'mastodon.social': 'mastodon',
    'tumblr.com': 'tumblr',
    'vimeo.com': 'vimeo',
    'twitch.tv': 'twitch',
    'medium.com': 'medium',
    'producthunt.com': 'product-hunt',
    'outlook.live.com': 'microsoft',
    'microsoft edge': 'edge',
    'duckduckgo privacy browser': 'duckduckgo',
    'gnu/linux': 'linux',
    mac: 'apple',
    ios: 'apple',
    ipados: 'apple',
    'chrome os': 'chrome',
};

const ICONS: Record<string, LucideIcon> = {
    'direct / none': MousePointerClick,
    direct: MousePointerClick,
    newsletter: Mail,
    email: Mail,
    'mail.yahoo.com': Mail,
    'organic search': Search,
    'paid search': Search,
    'organic social': Share2,
    'paid social': Share2,
    'organic video': Play,
    'paid video': Play,
    'organic shopping': ShoppingBag,
    'paid shopping': ShoppingBag,
    'paid other': Megaphone,
    display: Megaphone,
    'cross-network': Megaphone,
    'ai assistants': Bot,
    referral: Link2,
    affiliates: Handshake,
    audio: Volume2,
    sms: MessageSquare,
    'mobile push notifications': BellRing,
    desktop: Monitor,
    mobile: Smartphone,
    tablet: Tablet,
    'mobile app': Smartphone,
    'samsung browser': Smartphone,
    'yandex browser': AppWindow,
};

const BY_DIMENSION: Record<string, LucideIcon> = {
    'event:goal': Target,
    'event:name': Target,
    'event:page': FileText,
    'visit:entry_page': FileText,
    'visit:exit_page': FileText,
    'visit:region': MapPin,
    'visit:city': MapPin,
    'visit:country': Flag,
    'visit:browser': AppWindow,
    'visit:os': Monitor,
    'visit:device': Monitor,
    'visit:channel': Compass,
    'visit:utm_campaign': Megaphone,
    'visit:utm_medium': Megaphone,
    'visit:utm_content': Megaphone,
    'visit:utm_term': Search,
    'visit:language': Languages,
};

const TILE = 'grid size-6 shrink-0 place-items-center rounded-md';

/** The logo or the icon of one row. The text next to it has the name, so a screen reader skips it. */
export function Mark({ dimension, value }: { dimension: string; value: string }) {
    const key = value.toLowerCase();
    // The version lists have rows such as "Chrome 140".
    const name = key.replace(/ [\d.]+$/, '');
    const logo = files[`../../../icons/${LOGOS[name] ?? name}.svg`];

    if (logo) {
        return (
            <span className={cn(TILE, 'bg-white ring-1 ring-black/10')} aria-hidden>
                <img src={logo} alt="" width={16} height={16} loading="lazy" className="size-4 object-contain" />
            </span>
        );
    }

    const ofSource = ['visit:source', 'visit:referrer', 'visit:utm_source'].includes(dimension);
    if (ofSource && !ICONS[name] && !key.startsWith('(')) return <Monogram name={value} />;
    const page = dimension.endsWith('page');
    const visit = dimension === 'event:goal' && value.startsWith('Visit ');
    const Icon =
        page && value === '/' ? House : visit ? FileText : (ICONS[name] ?? BY_DIMENSION[dimension] ?? CircleHelp);

    return (
        <span className={cn(TILE, 'bg-tint text-tint-foreground')} aria-hidden>
            <Icon className="size-3.5" />
        </span>
    );
}

/** The first letter of a site, with a color that stays the same for the name. */
export function Monogram({ name, className }: { name: string; className?: string }) {
    const host = name.replace(/^https?:\/\//, '').replace(/^www\./, '');
    const hue = Array.from(host).reduce((sum, letter) => (sum * 31 + letter.charCodeAt(0)) % 360, 7);

    return (
        <span
            className={cn(TILE, 'text-xs font-semibold uppercase', className)}
            style={{ background: `oklch(0.9 0.06 ${hue})`, color: `oklch(0.36 0.09 ${hue})` }}
            aria-hidden
        >
            {host.charAt(0)}
        </span>
    );
}
