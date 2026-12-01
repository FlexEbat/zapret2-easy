//! Domain lists: cleaning, format checks, duplicate removal, limits.

pub const LIMIT: usize = 100;

/// A broad check set: several categories of services, not one or two sites.
pub const DEFAULT_SWEEP: &str = "youtube.com\ninstagram.com\nfacebook.com\nx.com\ndiscord.com\ntelegram.org\ngithub.com\nwikipedia.org\nreddit.com\ntwitch.tv\nlinkedin.com\nsoundcloud.com\nspotify.com\nnetflix.com\nbbc.com\ndw.com\ntheguardian.com\nmedium.com\nopenai.com\nclaude.ai\ngoogle.com\ncloudflare.com\ndocker.com\nnpmjs.com\nstackoverflow.com\narchive.org\nrutracker.org\nsignal.org\nwhatsapp.com\nviber.com\ntiktok.com\npinterest.com\nvimeo.com\ndropbox.com\nmega.nz\nproton.me\ntorproject.org\nspeedtest.net\nquora.com\ntumblr.com\nflickr.com\npatreon.com\nchange.org\nreuters.com\nnytimes.com\naljazeera.com\nnotion.so\nfigma.com";

#[derive(Default, Clone, Debug, PartialEq, Eq)]
pub struct Report {
    pub kept: usize,
    pub dupes: usize,
    pub invalid: usize,
    pub trimmed: usize,
}

/// Turns a string into a domain, or returns None when it is not one.
pub fn normalize_domain(raw: &str) -> Option<String> {
    let mut s = raw
        .trim()
        .trim_matches(|c| c == '"' || c == '\'' || c == ',' || c == ';')
        .to_lowercase();
    if s.is_empty() || s.starts_with('#') {
        return None;
    }
    if let Some(i) = s.find("://") {
        s = s[i + 3..].to_string();
    }
    if let Some(i) = s.find(['/', '?', '#']) {
        s.truncate(i);
    }
    if let Some(i) = s.rfind('@') {
        s = s[i + 1..].to_string();
    }
    if let Some(i) = s.rfind(':') {
        if s[i + 1..].chars().all(|c| c.is_ascii_digit()) {
            s.truncate(i);
        }
    }
    let s = s.trim_matches('.').trim_start_matches("*.").to_string();
    if s.is_empty() || s.len() > 253 {
        return None;
    }
    let labels: Vec<&str> = s.split('.').collect();
    if labels.len() < 2 {
        return None;
    }
    for l in &labels {
        let ok = !l.is_empty()
            && l.len() <= 63
            && !l.starts_with('-')
            && !l.ends_with('-')
            && l.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
        if !ok {
            return None;
        }
    }
    // the last label must contain a letter, otherwise it is an IP address
    if !labels.last()?.chars().any(|c| c.is_ascii_alphabetic()) {
        return None;
    }
    Some(s)
}

/// Cleans list text: removes duplicates and junk, applies the limit. Order is kept.
pub fn clean(text: &str, limit: usize) -> (String, Report) {
    let mut rep = Report::default();
    let mut out: Vec<String> = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        for tok in line.split(|c: char| c.is_whitespace() || c == ',') {
            if tok.is_empty() {
                continue;
            }
            match normalize_domain(tok) {
                None => rep.invalid += 1,
                Some(d) => {
                    if out.contains(&d) {
                        rep.dupes += 1;
                    } else if out.len() >= limit {
                        rep.trimmed += 1;
                    } else {
                        out.push(d);
                    }
                }
            }
        }
    }
    rep.kept = out.len();
    (out.join("\n"), rep)
}

/// An even sample of the list: up to `n` domains spread over the whole list.
pub fn sample(text: &str, n: usize) -> Vec<String> {
    let (clean_text, _) = clean(text, 1000);
    let all: Vec<&str> = clean_text.lines().collect();
    if all.len() <= n || n == 0 {
        return all.iter().map(|x| x.to_string()).collect();
    }
    (0..n).map(|i| all[i * all.len() / n].to_string()).collect()
}

/// Merges two lists and cleans the result.
pub fn merge(a: &str, b: &str, limit: usize) -> (String, Report) {
    clean(&format!("{a}\n{b}"), limit)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_cases() {
        assert_eq!(
            normalize_domain("https://YouTube.com/watch?v=1").as_deref(),
            Some("youtube.com")
        );
        assert_eq!(
            normalize_domain("*.discord.com").as_deref(),
            Some("discord.com")
        );
        assert_eq!(
            normalize_domain("example.org:8443").as_deref(),
            Some("example.org")
        );
        assert_eq!(normalize_domain("1.2.3.4"), None);
        assert_eq!(normalize_domain("localhost"), None);
        assert_eq!(normalize_domain("bad_domain.com"), None);
        assert_eq!(normalize_domain("# comment"), None);
    }

    #[test]
    fn clean_dedupe_limit() {
        let (out, r) = clean("a.com\nA.com, b.com\n# x\nbad\nc.com", 2);
        assert_eq!(out, "a.com\nb.com");
        assert_eq!(
            r,
            Report {
                kept: 2,
                dupes: 1,
                invalid: 1,
                trimmed: 1
            }
        );
    }

    #[test]
    fn s2_2_the_default_set_has_at_least_40_valid_unique_domains() {
        let all: Vec<&str> = DEFAULT_SWEEP.lines().collect();
        assert!(all.len() >= 40, "{}", all.len());
        let mut unique = all.clone();
        unique.sort();
        unique.dedup();
        assert_eq!(unique.len(), all.len());
        for d in &all {
            assert_eq!(normalize_domain(d).as_deref(), Some(*d), "{d}");
        }
        let (_, r) = clean(DEFAULT_SWEEP, 1000);
        assert_eq!((r.invalid, r.dupes, r.kept), (0, 0, all.len()));
    }

    #[test]
    fn s2_2_the_default_set_covers_many_categories_not_two_sites() {
        let categories: [(&str, &[&str]); 9] = [
            ("video", &["youtube.com", "twitch.tv", "vimeo.com"]),
            (
                "social",
                &["instagram.com", "facebook.com", "x.com", "reddit.com"],
            ),
            (
                "messengers",
                &["discord.com", "telegram.org", "signal.org", "whatsapp.com"],
            ),
            ("code", &["github.com", "stackoverflow.com", "npmjs.com"]),
            ("news", &["bbc.com", "reuters.com", "nytimes.com"]),
            ("music", &["spotify.com", "soundcloud.com"]),
            (
                "cloud and files",
                &["dropbox.com", "mega.nz", "cloudflare.com"],
            ),
            ("privacy", &["proton.me", "torproject.org"]),
            (
                "ai and tools",
                &["openai.com", "claude.ai", "notion.so", "figma.com"],
            ),
        ];
        let all: Vec<&str> = DEFAULT_SWEEP.lines().collect();
        for (name, sites) in categories {
            assert!(
                sites.iter().any(|s| all.contains(s)),
                "no site of the category {name}"
            );
        }
        let tlds: std::collections::HashSet<&str> =
            all.iter().filter_map(|d| d.rsplit('.').next()).collect();
        assert!(tlds.len() >= 6, "{tlds:?}");
    }

    #[test]
    fn s2_2_the_sample_spreads_over_the_whole_list() {
        let list = (0..50)
            .map(|i| format!("d{i}.com"))
            .collect::<Vec<_>>()
            .join("\n");
        assert_eq!(
            sample(&list, 5),
            vec!["d0.com", "d10.com", "d20.com", "d30.com", "d40.com"]
        );
        assert_eq!(sample("a.com\nb.com", 5).len(), 2);
        assert_eq!(sample("a.com\nb.com", 0).len(), 2);
    }

    #[test]
    fn s2_2_a_sample_of_the_default_set_reaches_both_ends_of_the_list() {
        let all: Vec<&str> = DEFAULT_SWEEP.lines().collect();
        let picked = sample(DEFAULT_SWEEP, 10);
        assert_eq!(picked.len(), 10);
        assert_eq!(picked[0], all[0]);
        let last_index = all.iter().position(|d| *d == picked[9]).unwrap();
        assert!(
            last_index >= all.len() * 8 / 10,
            "{last_index} of {}",
            all.len()
        );
        let mut unique = picked.clone();
        unique.dedup();
        assert_eq!(unique.len(), picked.len());
    }

    #[test]
    fn merge_lists() {
        let (out, r) = merge("a.com", "a.com\nb.com", 100);
        assert_eq!(out, "a.com\nb.com");
        assert_eq!(r.dupes, 1);
    }
}
