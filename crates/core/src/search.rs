//! Search for the gallery box: typo-tolerant over item names, strict over tags; and tag
//! suggestions for the editor. Spec: docs/spec/gallery.md#search, docs/spec/editor.md;
//! why this algorithm: docs/DECISIONS.md, "fuzzy search".
//!
//! The query is split into terms at whitespace. Every term must match the item, in any order:
//! - by name: each of the term's words (split at anything not a letter or digit) matches some
//!   word of the file name. Matches score by kind: exact, prefix, inside the word, then a prefix
//!   with typos (see [`allowed_typos`]);
//! - or by tag: the term equals one of the item's tags, ignoring case.
//!
//! A term starting with `http://` or `https://` instead matches items whose hosting URL starts
//! with it, ignoring case: `https://tenor.com` keeps Tenor items, `https://` every linked one.
//! Any name match outranks a tag or URL match.

/// Score of a term that matches a tag or URL; name word scores are doubled to stay above it.
const TAG_SCORE: u32 = 1;

/// What the search looks at in one item.
pub struct Target<'a> {
    /// File name with extension.
    pub name: &'a str,
    pub tags: &'a [String],
    pub url: Option<&'a str>,
}

/// Indices of `items` that match `query`, best match first; ties keep their input order.
/// An empty query matches everything.
pub fn rank<'a>(query: &str, items: impl IntoIterator<Item = Target<'a>>) -> Vec<usize> {
    let terms: Vec<(String, Vec<String>)> = query
        .split_whitespace()
        .map(|t| (t.to_lowercase(), words(t)))
        .collect();
    let mut hits: Vec<(usize, u32)> = items
        .into_iter()
        .enumerate()
        .filter_map(|(i, item)| score(&terms, &item).map(|s| (i, s)))
        .collect();
    hits.sort_by_key(|&(_, s)| std::cmp::Reverse(s)); // stable: ties stay in input order
    hits.into_iter().map(|(i, _)| i).collect()
}

/// Up to `max` of the library's `tags` (with their use counts) that match `query` with typos,
/// most used first, leaving out `skip`. Nothing for an empty query.
pub fn suggest(query: &str, tags: &[(String, usize)], skip: &[String], max: usize) -> Vec<String> {
    let query = words(query);
    if query.is_empty() {
        return Vec::new();
    }
    let mut hits: Vec<&(String, usize)> = tags
        .iter()
        .filter(|(tag, _)| !skip.contains(tag) && name_score(&query, &words(tag)).is_some())
        .collect();
    hits.sort_by_key(|(_, uses)| std::cmp::Reverse(*uses));
    hits.into_iter()
        .take(max)
        .map(|(tag, _)| tag.clone())
        .collect()
}

/// Total score of an item, or `None` when a term matches none of name, tags and URL.
fn score(terms: &[(String, Vec<String>)], item: &Target) -> Option<u32> {
    let name = words(item.name);
    let url = item.url.map(str::to_lowercase);
    terms
        .iter()
        .map(|(term, term_words)| {
            if term.starts_with("https://") || term.starts_with("http://") {
                let linked = url.as_ref().is_some_and(|u| u.starts_with(term.as_str()));
                return linked.then_some(TAG_SCORE);
            }
            let by_name = if term_words.is_empty() {
                Some(0) // punctuation only: matches everything
            } else {
                name_score(term_words, &name).map(|s| 2 * s)
            };
            let by_tag = item.tags.iter().any(|t| t == term).then_some(TAG_SCORE);
            by_name.max(by_tag)
        })
        .sum()
}

/// Every query word must match some word of the name.
fn name_score(query: &[String], name: &[String]) -> Option<u32> {
    query
        .iter()
        .map(|q| name.iter().filter_map(|w| word_score(q, w)).max())
        .sum()
}

fn word_score(query: &str, word: &str) -> Option<u32> {
    if word == query {
        return Some(8);
    }
    if word.starts_with(query) {
        return Some(6);
    }
    if word.contains(query) {
        return Some(4);
    }
    let len = query.chars().count();
    let allowed = allowed_typos(len);
    // Compare against the word's prefixes around the query's length, so `dnace` finds `dance`
    // and `dancx` still finds `dancing`.
    let lengths = len.saturating_sub(allowed).max(1)..=len + allowed;
    let prefix_ends = word
        .char_indices()
        .map(|(at, _)| at)
        .skip(1)
        .chain([word.len()]);
    let typos = prefix_ends
        .zip(1..)
        .filter(|(_, n)| lengths.contains(n))
        .map(|(end, _)| strsim::osa_distance(query, &word[..end]))
        .min()?;
    (typos <= allowed).then(|| 3 - typos as u32)
}

/// Typos (insert, delete, substitute, swap neighbours) allowed for a query word of `len` characters.
fn allowed_typos(len: usize) -> usize {
    match len {
        0..=2 => 0,
        3..=5 => 1,
        _ => 2,
    }
}

/// Lowercase words, split at anything that is not a letter or digit.
fn words(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn find<'a>(query: &str, names: &[&'a str]) -> Vec<&'a str> {
        let items = names.iter().map(|&name| Target {
            name,
            tags: &[],
            url: None,
        });
        rank(query, items).into_iter().map(|i| names[i]).collect()
    }

    /// Item names matching `query`, for items given as (name, tags).
    fn find_tagged<'a>(query: &str, items: &[(&'a str, Vec<String>)]) -> Vec<&'a str> {
        let input = items.iter().map(|(name, tags)| Target {
            name,
            tags,
            url: None,
        });
        rank(query, input).into_iter().map(|i| items[i].0).collect()
    }

    #[test]
    fn links_filter_by_hosting_url_prefix() {
        let items = [
            ("a.gif", Some("https://tenor.com/view/a")),
            ("b.gif", Some("https://cdn.discordapp.com/b.gif")),
            ("c.gif", None),
            ("d.gif", Some("http://old.example/d")),
        ];
        let find = |query| -> Vec<&str> {
            let input = items.iter().map(|(name, url)| Target {
                name,
                tags: &[],
                url: *url,
            });
            rank(query, input).into_iter().map(|i| items[i].0).collect()
        };
        assert_eq!(find("https://TENOR.com"), ["a.gif"]);
        assert_eq!(find("https://"), ["a.gif", "b.gif"]);
        assert_eq!(find("https:// gif b"), ["b.gif"], "with other words");
        assert!(find("https://tenor.com/view/x").is_empty());
    }

    fn tags(list: &[&str]) -> Vec<String> {
        list.iter().map(|t| t.to_string()).collect()
    }

    #[test]
    fn tags_match_only_whole_and_name_matches_rank_first() {
        let items = [
            ("a.gif", tags(&["funny", "cat_dance"])),
            ("funny.gif", tags(&[])),
            ("b.gif", tags(&["meme"])),
        ];
        assert_eq!(find_tagged("funny", &items), ["funny.gif", "a.gif"]);
        assert_eq!(find_tagged("FUNNY", &items), ["funny.gif", "a.gif"], "case");
        assert_eq!(
            find_tagged("funy", &items),
            ["funny.gif"],
            "no typos in tags"
        );
        assert_eq!(find_tagged("fun", &items), ["funny.gif"], "no tag prefixes");
        assert_eq!(
            find_tagged("cat_dance", &items),
            ["a.gif"],
            "underscore tag"
        );
        assert!(
            find_tagged("cat_dance meme", &items).is_empty(),
            "every term must match"
        );
        assert_eq!(
            find_tagged("gif meme", &items),
            ["b.gif"],
            "name and tag together"
        );
    }

    #[test]
    fn suggestions_match_with_typos_most_used_first() {
        let library = [
            ("cat".to_string(), 2),
            ("cat_dance".to_string(), 5),
            ("dog".to_string(), 9),
            ("cats".to_string(), 1),
        ];
        assert_eq!(
            suggest("cta", &library, &[], 8),
            ["cat_dance", "cat", "cats"]
        );
        assert_eq!(
            suggest("cat", &library, &tags(&["cat"]), 2),
            ["cat_dance", "cats"]
        );
        assert!(suggest(" ", &library, &[], 8).is_empty());
    }

    #[test]
    fn an_empty_query_keeps_everything_in_order() {
        assert_eq!(find("", &["b.gif", "a.png"]), ["b.gif", "a.png"]);
        assert_eq!(find(" . ", &["b.gif", "a.png"]), ["b.gif", "a.png"]);
    }

    #[test]
    fn better_matches_come_first_and_ties_keep_their_order() {
        let names = [
            "concatenate.gif",
            "cats.png",
            "cat.gif",
            "dog.gif",
            "cat 2.jpg",
        ];
        assert_eq!(
            find("cat", &names),
            ["cat.gif", "cat 2.jpg", "cats.png", "concatenate.gif"]
        );
    }

    #[test]
    fn typos_are_forgiven_by_query_length() {
        let names = ["cat.gif", "dance party.gif", "ok.png"];
        assert_eq!(find("cta", &names), ["cat.gif"], "swapped letters");
        assert_eq!(
            find("dnace", &names),
            ["dance party.gif"],
            "swapped letters"
        );
        assert_eq!(find("partyy", &names), ["dance party.gif"], "extra letter");
        assert_eq!(
            find("danc partx", &names),
            ["dance party.gif"],
            "typo in a prefix"
        );
        assert!(find("ko", &names).is_empty(), "two letters allow no typos");
    }

    #[test]
    fn every_word_must_match_in_any_order_including_the_extension() {
        let names = ["cat.gif", "cat.png", "dog.gif", "Cat_Dance-2.GIF"];
        assert_eq!(find(".gif cat", &names), ["cat.gif", "Cat_Dance-2.GIF"]);
        assert_eq!(find("dance cat", &names), ["Cat_Dance-2.GIF"]);
        assert_eq!(
            find("gif", &names),
            ["cat.gif", "dog.gif", "Cat_Dance-2.GIF"]
        );
    }
}
