//! Turns a referrer or a `utm_source` value into the name of a traffic source.

use url::Url;

/// Exact hosts and common `utm_source` values.
const NAMES: &[(&str, &str)] = &[
    ("adwords", "Google"),
    ("googleads", "Google"),
    ("mail.google.com", "Gmail"),
    ("gemini.google.com", "Google Gemini"),
    ("news.google.com", "Google News"),
    ("duckduckgo.com", "DuckDuckGo"),
    ("ecosia.org", "Ecosia"),
    ("search.brave.com", "Brave"),
    ("kagi.com", "Kagi"),
    ("baidu.com", "Baidu"),
    ("chatgpt.com", "ChatGPT"),
    ("chat.openai.com", "ChatGPT"),
    ("claude.ai", "Claude"),
    ("perplexity.ai", "Perplexity"),
    ("copilot.microsoft.com", "Microsoft Copilot"),
    ("grok.com", "Grok"),
    ("deepseek.com", "DeepSeek"),
    ("t.co", "X (Twitter)"),
    ("x.com", "X (Twitter)"),
    ("twitter.com", "X (Twitter)"),
    ("twitter", "X (Twitter)"),
    ("x", "X (Twitter)"),
    ("bsky.app", "Bluesky"),
    ("go.bsky.app", "Bluesky"),
    ("threads.net", "Threads"),
    ("l.threads.com", "Threads"),
    ("threads.com", "Threads"),
    ("fb", "Facebook"),
    ("ig", "Instagram"),
    ("lnkd.in", "LinkedIn"),
    ("youtu.be", "Youtube"),
    ("news.ycombinator.com", "Hacker News"),
    ("github.com", "GitHub"),
    ("discord.com", "Discord"),
    ("t.me", "Telegram"),
    ("web.telegram.org", "Telegram"),
    ("wa.me", "WhatsApp"),
    ("web.whatsapp.com", "WhatsApp"),
    ("linktr.ee", "Linktree"),
    ("com.reddit.frontpage", "Reddit"),
    ("com.google.android.gm", "Gmail"),
    ("com.google.android.googlequicksearchbox", "Google"),
    ("com.linkedin.android", "LinkedIn"),
];

/// Second-level names that keep their identity across subdomains and country domains.
const FAMILIES: &[(&str, &str)] = &[
    ("google", "Google"),
    ("bing", "Bing"),
    ("yahoo", "Yahoo!"),
    ("yandex", "Yandex"),
    ("facebook", "Facebook"),
    ("instagram", "Instagram"),
    ("reddit", "Reddit"),
    ("linkedin", "LinkedIn"),
    ("pinterest", "Pinterest"),
    ("youtube", "Youtube"),
    ("tiktok", "TikTok"),
    ("wikipedia", "Wikipedia"),
    ("ebay", "eBay"),
    ("amazon", "Amazon"),
];

const SEARCH: &[&str] = &[
    "Google",
    "Bing",
    "DuckDuckGo",
    "Yahoo!",
    "Yandex",
    "Ecosia",
    "Brave",
    "Kagi",
    "Baidu",
    "qwant.com",
    "startpage.com",
    "naver.com",
];
const SOCIAL: &[&str] = &[
    "Facebook",
    "Instagram",
    "X (Twitter)",
    "Threads",
    "Bluesky",
    "LinkedIn",
    "Pinterest",
    "Reddit",
    "TikTok",
    "Hacker News",
    "Discord",
    "Telegram",
    "WhatsApp",
    "mastodon.social",
    "tumblr.com",
    "quora.com",
];
const ASSISTANTS: &[&str] = &[
    "ChatGPT",
    "Claude",
    "Perplexity",
    "Google Gemini",
    "Microsoft Copilot",
    "Grok",
    "DeepSeek",
];
const VIDEO: &[&str] = &["Youtube", "vimeo.com", "twitch.tv"];
const SHOPPING: &[&str] = &["Amazon", "eBay", "etsy.com", "walmart.com"];
const MAIL: &[&str] = &["Gmail", "mail.yahoo.com", "outlook.live.com", "newsletter", "email"];

/// The acquisition channel, with the names that Plausible and Google Analytics use.
pub fn channel(source: &str, medium: &str, campaign: &str) -> &'static str {
    let medium = medium.to_lowercase();
    let is = |list: &[&str]| list.iter().any(|name| name.eq_ignore_ascii_case(source));
    let paid = matches!(medium.as_str(), "ppc" | "retargeting" | "remarketing") || medium.starts_with("paid") || {
        medium.starts_with("cp")
    };

    if campaign.to_lowercase().contains("cross-network") {
        "Cross-network"
    } else if matches!(
        medium.as_str(),
        "display" | "banner" | "expandable" | "interstitial" | "cpm"
    ) {
        "Display"
    } else if paid && is(SHOPPING) {
        "Paid Shopping"
    } else if paid && is(SEARCH) {
        "Paid Search"
    } else if paid && is(SOCIAL) {
        "Paid Social"
    } else if paid && is(VIDEO) {
        "Paid Video"
    } else if paid {
        "Paid Other"
    } else if medium == "affiliate" {
        "Affiliates"
    } else if medium == "audio" {
        "Audio"
    } else if medium == "sms" || source.eq_ignore_ascii_case("sms") {
        "SMS"
    } else if medium == "push" || medium == "notification" {
        "Mobile Push Notifications"
    } else if is(MAIL) || matches!(medium.as_str(), "email" | "e-mail" | "newsletter") {
        "Email"
    } else if is(ASSISTANTS) {
        "AI Assistants"
    } else if is(SEARCH) || medium == "organic" {
        "Organic Search"
    } else if is(SOCIAL) || medium.starts_with("social") {
        "Organic Social"
    } else if is(VIDEO) || medium == "video" {
        "Organic Video"
    } else if is(SHOPPING) {
        "Organic Shopping"
    } else if source.is_empty() {
        "Direct"
    } else {
        "Referral"
    }
}

pub struct Referral {
    pub source: String,
    pub referrer: String,
}

/// `tag` is the `utm_source`, `source` or `ref` parameter. It has priority over the referrer.
pub fn resolve(tag: Option<&str>, referrer: Option<&str>, page_host: &str) -> Referral {
    let external = referrer
        .and_then(|referrer| Url::parse(referrer).ok())
        .filter(|url| matches!(url.scheme(), "http" | "https" | "android-app"))
        .and_then(|url| {
            let host = strip_www(url.host_str()?).to_lowercase();
            (!host.is_empty() && host != "localhost" && host != page_host).then(|| (host, url.path().to_owned()))
        });

    let source = match (tag, &external) {
        (Some(tag), _) => known(&tag.to_lowercase()).map_or_else(|| tag.to_owned(), str::to_owned),
        (None, Some((host, _))) => from_host(host),
        (None, None) => String::new(),
    };
    let referrer = external.map_or_else(String::new, |(host, path)| {
        format!("{host}{}", path.trim_end_matches('/'))
    });

    Referral { source, referrer }
}

pub fn strip_www(host: &str) -> &str {
    host.strip_prefix("www.").unwrap_or(host)
}

fn from_host(host: &str) -> String {
    if let Some(name) = known(host) {
        return name.to_owned();
    }

    // Look only at the registrable part: `google.com.mx` and `l.facebook.com` match, `google.example.com` does not.
    let labels: Vec<&str> = host.split('.').collect();
    let suffix = match labels.as_slice() {
        [.., second, last] if last.len() == 2 && matches!(*second, "com" | "co" | "org" | "net") => 2,
        _ => 1,
    };
    let name = labels.len().checked_sub(suffix + 1).map(|index| labels[index]);

    FAMILIES
        .iter()
        .find(|(family, _)| Some(*family) == name)
        .map_or_else(|| host.to_owned(), |(_, name)| (*name).to_owned())
}

fn known(value: &str) -> Option<&'static str> {
    NAMES
        .iter()
        .chain(FAMILIES)
        .find(|(key, name)| *key == value || name.eq_ignore_ascii_case(value))
        .map(|(_, name)| *name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn source(tag: Option<&str>, referrer: &str) -> String {
        resolve(tag, Some(referrer), "example.com").source
    }

    #[test]
    fn it_groups_referrers_into_sources() {
        assert_eq!(source(None, "https://www.google.com.mx/"), "Google");
        assert_eq!(source(None, "https://l.facebook.com/l.php"), "Facebook");
        assert_eq!(source(None, "https://t.co/abc"), "X (Twitter)");
        assert_eq!(source(None, "https://gemini.google.com/app"), "Google Gemini");
        assert_eq!(source(None, "https://blog.friend.dev/post/"), "blog.friend.dev");
        assert_eq!(source(None, "https://google.evil.dev/"), "google.evil.dev");
        assert_eq!(source(None, "android-app://com.reddit.frontpage/"), "Reddit");
    }

    #[test]
    fn a_tag_wins_over_the_referrer() {
        assert_eq!(source(Some("ig"), "https://www.google.com/"), "Instagram");
        assert_eq!(source(Some("Spring-Mail"), "https://www.google.com/"), "Spring-Mail");
    }

    #[test]
    fn it_names_the_channel() {
        assert_eq!(channel("Google", "", ""), "Organic Search");
        assert_eq!(channel("Google", "cpc", ""), "Paid Search");
        assert_eq!(channel("Instagram", "", ""), "Organic Social");
        assert_eq!(channel("Facebook", "paid_social", ""), "Paid Social");
        assert_eq!(channel("ChatGPT", "", ""), "AI Assistants");
        assert_eq!(channel("byomailer", "email", "launch"), "Email");
        assert_eq!(channel("blog.friend.dev", "", ""), "Referral");
        assert_eq!(channel("", "", ""), "Direct");
    }

    #[test]
    fn the_site_is_not_its_own_source() {
        let referral = resolve(None, Some("https://www.example.com/a"), "example.com");
        assert_eq!((referral.source.as_str(), referral.referrer.as_str()), ("", ""));
    }

    #[test]
    fn the_referrer_keeps_its_path_but_not_its_query() {
        assert_eq!(
            resolve(None, Some("https://www.a.dev/b/?token=1"), "example.com").referrer,
            "a.dev/b"
        );
    }
}
