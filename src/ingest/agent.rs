//! A small user agent parser. It knows the browsers that real sites see, and it uses the browser and OS names of
//! Plausible, so that imported history and new visits share one row.

/// Parts of the user agents of crawlers, link previews, monitors and HTTP libraries.
const BOTS: &[&str] = &[
    "bot",
    "crawl",
    "spider",
    "slurp",
    "headless",
    "lighthouse",
    "pagespeed",
    "phantomjs",
    "puppeteer",
    "playwright",
    "selenium",
    "preview",
    "facebookexternalhit",
    "monitor",
    "uptime",
    "pingdom",
    "scrape",
    "archiver",
    "curl/",
    "wget/",
    "python",
    "java/",
    "go-http-client",
    "okhttp",
    "axios",
    "node-fetch",
    "libwww",
    "httpclient",
    "feedfetcher",
    "google-inspectiontool",
    "googleother",
    "chatgpt-user",
    "claude-user",
    "perplexity-user",
    "dataprovider",
    "validator",
    "vercel-",
    "netlify",
    "meta-external",
    "ptst",
    "gtmetrix",
    "barkrowler",
    "google-read-aloud",
    "google-extended",
    "cohere-ai",
    "site24x7",
    "statuscake",
    "datadog",
    "whatsapp",
    "better stack",
    "siteaudit",
];

#[derive(Debug, PartialEq, Eq)]
pub struct Agent {
    pub browser: &'static str,
    pub browser_version: String,
    pub os: &'static str,
    pub os_version: String,
    pub device: &'static str,
}

pub fn is_bot(user_agent: &str) -> bool {
    // Cubot is a phone brand.
    let agent = user_agent.to_lowercase().replace("cubot", "");

    !(agent.starts_with("mozilla/") || agent.starts_with("opera/")) || BOTS.iter().any(|bot| agent.contains(bot))
}

pub fn parse(user_agent: &str) -> Agent {
    let has = |part: &str| user_agent.contains(part);
    let any = |parts: &[&str]| parts.iter().any(|part| user_agent.contains(part));

    let os = if has("Windows") {
        "Windows"
    } else if has("iPad") {
        "iPadOS"
    } else if any(&["iPhone", "iPod"]) {
        "iOS"
    } else if has("Android") {
        "Android"
    } else if has("CrOS") {
        "Chrome OS"
    } else if has("Mac OS X") {
        "Mac"
    } else if has("Linux") {
        "GNU/Linux"
    } else {
        ""
    };

    let browser = if any(&[
        "Instagram",
        "FBAN",
        "FBAV",
        "; wv)",
        "musical_ly",
        "BytedanceWebview",
        "Snapchat",
        "GSA/",
    ]) {
        "Mobile App"
    } else if any(&["Edg/", "EdgA/", "EdgiOS/", "Edge/"]) {
        "Microsoft Edge"
    } else if any(&["OPR/", "OPT/", "Opera"]) {
        "Opera"
    } else if has("SamsungBrowser/") {
        "Samsung Browser"
    } else if has("YaBrowser/") {
        "Yandex Browser"
    } else if has("Vivaldi/") {
        "Vivaldi"
    } else if any(&["DuckDuckGo/", "Ddg/"]) {
        "DuckDuckGo Privacy Browser"
    } else if any(&["Firefox/", "FxiOS/"]) {
        "Firefox"
    } else if any(&["Chrome/", "CriOS/"]) {
        "Chrome"
    } else if has("Safari/") {
        "Safari"
    } else if matches!(os, "iOS" | "iPadOS") {
        "Mobile App"
    } else {
        ""
    };

    let device = if has("iPad") || (has("Android") && !has("Mobile")) {
        "Tablet"
    } else if any(&["iPhone", "iPod", "Mobile"]) {
        "Mobile"
    } else {
        "Desktop"
    };

    Agent {
        browser,
        browser_version: browser_version(user_agent, browser),
        os,
        os_version: os_version(user_agent, os),
        device,
    }
}

fn browser_version(user_agent: &str, browser: &str) -> String {
    let markers: &[&str] = match browser {
        "Microsoft Edge" => &["Edg/", "EdgA/", "EdgiOS/", "Edge/"],
        "Opera" => &["OPR/", "OPT/"],
        "Samsung Browser" => &["SamsungBrowser/"],
        "Yandex Browser" => &["YaBrowser/"],
        "Vivaldi" => &["Vivaldi/"],
        "Firefox" => &["Firefox/", "FxiOS/"],
        "Chrome" => &["Chrome/", "CriOS/"],
        "Safari" => &["Version/"],
        _ => return String::new(),
    };
    let version = markers.iter().find_map(|marker| version_after(user_agent, marker));

    // Safari releases features in minor versions. Other browsers use only the major version.
    match version {
        Some(version) if browser == "Safari" => version,
        Some(version) => version.split('.').next().unwrap_or_default().to_owned(),
        None => String::new(),
    }
}

fn os_version(user_agent: &str, os: &str) -> String {
    let marker = match os {
        "Windows" => "Windows NT ",
        "iOS" => "iPhone OS ",
        "iPadOS" => "CPU OS ",
        "Android" => "Android ",
        "Mac" => "Mac OS X ",
        _ => return String::new(),
    };

    version_after(user_agent, marker).unwrap_or_default()
}

/// The first two parts of the version number that comes after the marker.
fn version_after(user_agent: &str, marker: &str) -> Option<String> {
    let (_, rest) = user_agent.split_once(marker)?;
    let digits: String = rest
        .chars()
        .take_while(|char| char.is_ascii_digit() || matches!(char, '.' | '_'))
        .map(|char| if char == '_' { '.' } else { char })
        .collect();
    let version: Vec<&str> = digits.split('.').filter(|part| !part.is_empty()).take(2).collect();

    (!version.is_empty()).then(|| version.join("."))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_reads_common_browsers() {
        let cases = [
            (
                "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0.0.0 Safari/537.36 Edg/140.0.0.0",
                "Microsoft Edge",
                "Windows",
                "Desktop",
            ),
            (
                "Mozilla/5.0 (iPhone; CPU iPhone OS 18_5 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.5 Mobile/15E148 Safari/604.1",
                "Safari",
                "iOS",
                "Mobile",
            ),
            (
                "Mozilla/5.0 (iPhone; CPU iPhone OS 18_5 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Mobile/22F76 Instagram 380.0",
                "Mobile App",
                "iOS",
                "Mobile",
            ),
            (
                "Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0.0.0 Mobile Safari/537.36",
                "Chrome",
                "Android",
                "Mobile",
            ),
            (
                "Mozilla/5.0 (X11; Linux x86_64; rv:140.0) Gecko/20100101 Firefox/140.0",
                "Firefox",
                "GNU/Linux",
                "Desktop",
            ),
            (
                "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.5 Safari/605.1.15",
                "Safari",
                "Mac",
                "Desktop",
            ),
        ];

        for (user_agent, browser, os, device) in cases {
            let agent = parse(user_agent);
            assert_eq!(
                (agent.browser, agent.os, agent.device),
                (browser, os, device),
                "{user_agent}"
            );
            assert!(!is_bot(user_agent), "{user_agent}");
        }
    }

    #[test]
    fn it_reads_versions() {
        let agent = parse(
            "Mozilla/5.0 (iPhone; CPU iPhone OS 18_5_1 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.5 Mobile/15E148 Safari/604.1",
        );
        assert_eq!(
            (agent.browser_version.as_str(), agent.os_version.as_str()),
            ("18.5", "18.5")
        );

        let agent = parse(
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0.0.0 Safari/537.36",
        );
        assert_eq!(
            (agent.browser_version.as_str(), agent.os_version.as_str()),
            ("140", "10.0")
        );
    }

    #[test]
    fn it_finds_bots() {
        for user_agent in [
            "",
            "curl/8.10.1",
            "Mozilla/5.0 (compatible; Googlebot/2.1; +http://www.google.com/bot.html)",
            "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) HeadlessChrome/140.0.0.0 Safari/537.36",
        ] {
            assert!(is_bot(user_agent), "{user_agent}");
        }
        assert!(!is_bot(
            "Mozilla/5.0 (Linux; Android 13; CUBOT P80) AppleWebKit/537.36 Chrome/140.0.0.0 Mobile Safari/537.36"
        ));
    }
}
