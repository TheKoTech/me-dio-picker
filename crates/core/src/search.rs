//! Search for the gallery box: typo-tolerant over item names, strict over tags, plus the query
//! syntax (keywords, quotes, `-`, `~`); and tag suggestions for the editor and the search box.
//! Spec: docs/spec/gallery.md#search and #search-syntax, docs/spec/editor.md; why this
//! algorithm: docs/DECISIONS.md, "fuzzy search" and "search syntax".
//!
//! The query is split into terms at whitespace (quotes keep spaces). A plain word matches:
//! - by name: each of the term's words (split at anything not a letter or digit) matches some
//!   word of the file name. Matches score by kind: exact, prefix, inside the word, then a prefix
//!   with typos (see [`allowed_typos`]);
//! - or by tag: the term equals one of the item's tags, ignoring case;
//! - or, when it starts with `http://` or `https://`, by the hosting URL's start.
//!
//! Every term must match, except that `-` terms must not match (exactly, never with typos) and
//! of the `~` terms at least one must match. Any name match outranks a tag or URL match;
//! other filters (`ext:`, `type:`, `url:`, `tag:*`) don't change the order.

use crate::media::{self, Kind};
use std::ops::Range;
use std::path::Path;

/// Score of a term that matches a tag or URL; name word scores are doubled to stay above it.
const TAG_SCORE: u32 = 1;
/// Score of a quoted phrase found in the name: as much as an exact name word.
const PHRASE_SCORE: u32 = 16;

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
    let terms = parse(query);
    let mut hits: Vec<(usize, u32)> = items
        .into_iter()
        .enumerate()
        .filter_map(|(i, item)| score(&terms, &Item::new(&item)).map(|s| (i, s)))
        .collect();
    hits.sort_by_key(|&(_, s)| std::cmp::Reverse(s)); // stable: ties stay in input order
    hits.into_iter().map(|(i, _)| i).collect()
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Mode {
    Must,
    /// `-term`
    Not,
    /// `~term`
    Any,
}

#[derive(Debug, PartialEq)]
enum Field {
    /// A plain word: fuzzy name or exact tag.
    Plain,
    /// Quoted text, or `name:"…"`: substring of the file name.
    Phrase,
    /// `name:word`
    Name,
    Tag,
    /// `tag:*`
    AnyTag,
    /// `url:text`: substring of the URL.
    Url,
    /// `url:*`
    AnyUrl,
    /// A plain word starting with `http://` or `https://`.
    UrlStart,
    Ext,
    /// `type:image` or `type:video`; `None` for any other value, which matches nothing.
    Type(Option<Kind>),
}

#[derive(Debug)]
struct Term {
    mode: Mode,
    field: Field,
    /// The value, lowercase, without keyword or quotes.
    text: String,
    /// `text` split into words, for fuzzy name matching.
    words: Vec<String>,
}

/// The query as terms. Broken syntax is never an error (spec): an unclosed quote runs to the
/// end, an empty keyword is ignored, unknown keywords are plain text.
fn parse(query: &str) -> Vec<Term> {
    let mut terms = Vec::new();
    let mut rest = query.trim_start();
    while !rest.is_empty() {
        let head = rest.find(char::is_whitespace).unwrap_or(rest.len());
        let (op, keyword) = prefix(&rest[..head]);
        let at = op.len() + keyword.map_or(0, str::len);
        let (value, quoted, after) = match rest[at..].strip_prefix('"') {
            Some(inner) => {
                let (value, after) = inner.split_once('"').unwrap_or((inner, ""));
                (value, true, after)
            }
            None => (&rest[at..head], false, &rest[head..]),
        };
        terms.extend(term(op, keyword, value, quoted));
        rest = after.trim_start();
    }
    terms
}

/// `#` is short for `tag:` (spec).
const KEYWORDS: [&str; 6] = ["tag:", "#", "name:", "url:", "ext:", "type:"];

/// A token's leading `-` or `~` (or "") and its keyword, if any.
fn prefix(token: &str) -> (&str, Option<&'static str>) {
    let op = &token[..usize::from(token.starts_with(['-', '~']))];
    let lower = token[op.len()..].to_lowercase();
    (op, KEYWORDS.into_iter().find(|k| lower.starts_with(k)))
}

fn term(op: &str, keyword: Option<&str>, value: &str, quoted: bool) -> Option<Term> {
    let mode = match op {
        // Spec: `~-x` is plain text.
        "~" if !quoted && keyword.is_none() && value.starts_with('-') => {
            return term("", None, &format!("~{value}"), false);
        }
        "~" => Mode::Any,
        "-" => Mode::Not,
        _ => Mode::Must,
    };
    let value = value.to_lowercase();
    if value.is_empty() {
        return None; // spec: an empty keyword, `-` or `~` is ignored
    }
    let field = match (keyword, quoted) {
        (Some("tag:" | "#"), false) if value == "*" => Field::AnyTag,
        (Some("tag:" | "#"), _) => Field::Tag,
        (Some("url:"), false) if value == "*" => Field::AnyUrl,
        (Some("url:"), _) => Field::Url,
        (Some("ext:"), _) => Field::Ext,
        (Some("type:"), _) => Field::Type(match value.as_str() {
            "image" => Some(Kind::Image),
            "video" => Some(Kind::Video),
            _ => None,
        }),
        (_, true) => Field::Phrase,
        (Some(_), false) => Field::Name,
        (None, false) if value.starts_with("https://") || value.starts_with("http://") => {
            Field::UrlStart
        }
        (None, false) => Field::Plain,
    };
    let text = match field {
        Field::Ext => same_ext(value.strip_prefix('.').unwrap_or(&value)).to_owned(),
        _ => value,
    };
    Some(Term {
        mode,
        field,
        words: words(&text),
        text,
    })
}

/// `jpeg` and `jpg` are the same extension (spec).
fn same_ext(ext: &str) -> &str {
    if ext == "jpeg" { "jpg" } else { ext }
}

/// One item, prepared once for all terms.
struct Item<'a> {
    /// Lowercase file name with extension.
    name: String,
    words: Vec<String>,
    /// Lowercase extension, `jpeg` as `jpg`; empty without one.
    ext: String,
    kind: Option<Kind>,
    tags: &'a [String],
    url: Option<String>,
}

impl<'a> Item<'a> {
    fn new(target: &Target<'a>) -> Self {
        let name = target.name.to_lowercase();
        let ext = name.rsplit_once('.').map_or("", |(_, e)| e);
        Item {
            words: words(&name),
            ext: same_ext(ext).to_owned(),
            kind: media::kind(Path::new(target.name)),
            tags: target.tags,
            url: target.url.map(str::to_lowercase),
            name,
        }
    }
}

/// Total score of an item, or `None` when it fails a term.
fn score(terms: &[Term], item: &Item) -> Option<u32> {
    let mut total = 0;
    let mut any = None; // best `~` score; `Some(None)` while no `~` term matched yet
    for term in terms {
        match term.mode {
            Mode::Must => total += matches(term, item)?,
            Mode::Not if matches_exactly(term, item) => return None,
            Mode::Not => {}
            Mode::Any => any = Some(any.flatten().max(matches(term, item))),
        }
    }
    match any {
        Some(best) => best.map(|s| total + s),
        None => Some(total),
    }
}

/// Score of a matching term, or `None`.
fn matches(term: &Term, item: &Item) -> Option<u32> {
    let filter = |hit: bool| hit.then_some(0);
    match term.field {
        Field::Plain => {
            let by_name = if term.words.is_empty() {
                Some(0) // punctuation only: matches everything
            } else {
                name_score(&term.words, &item.words).map(|s| 2 * s)
            };
            let by_tag = item.tags.contains(&term.text).then_some(TAG_SCORE);
            by_name.max(by_tag)
        }
        Field::Phrase => item.name.contains(&term.text).then_some(PHRASE_SCORE),
        Field::Name if term.words.is_empty() => Some(0),
        Field::Name => name_score(&term.words, &item.words).map(|s| 2 * s),
        Field::Tag => item.tags.contains(&term.text).then_some(TAG_SCORE),
        Field::UrlStart => item
            .url
            .as_ref()
            .is_some_and(|u| u.starts_with(&term.text))
            .then_some(TAG_SCORE),
        _ => filter(matches_exactly(term, item)),
    }
}

/// Whether the term matches without typos: how `-` terms and the filters match.
fn matches_exactly(term: &Term, item: &Item) -> bool {
    let url = item.url.as_deref();
    match term.field {
        Field::Plain => item.tags.contains(&term.text) || item.name.contains(&term.text),
        Field::Phrase | Field::Name => item.name.contains(&term.text),
        Field::Tag => item.tags.contains(&term.text),
        Field::AnyTag => !item.tags.is_empty(),
        Field::Url => url.is_some_and(|u| u.contains(&term.text)),
        Field::AnyUrl => url.is_some(),
        Field::UrlStart => url.is_some_and(|u| u.starts_with(&term.text)),
        Field::Ext => item.ext == term.text,
        Field::Type(kind) => kind.is_some() && item.kind == kind,
    }
}

/// Up to `max` of the library's `tags` (with their use counts) that match `query` with typos,
/// best match first (exact, then starts with, inside, typos; spec: docs/spec/editor.md), most
/// used first among equals, leaving out `skip`. Nothing for an empty query.
pub fn suggest(query: &str, tags: &[(String, usize)], skip: &[String], max: usize) -> Vec<String> {
    let query = words(query);
    if query.is_empty() {
        return Vec::new();
    }
    let mut hits: Vec<(u32, &(String, usize))> = tags
        .iter()
        .filter(|(tag, _)| !skip.contains(tag))
        .filter_map(|t| name_score(&query, &words(&t.0)).map(|s| (s, t)))
        .collect();
    hits.sort_by_key(|&(score, (_, uses))| std::cmp::Reverse((score, *uses)));
    hits.into_iter()
        .take(max)
        .map(|(_, (tag, _))| tag.clone())
        .collect()
}

/// Suggestions for the gallery search box (docs/spec/gallery.md#tag-suggestions): when byte
/// `cursor` of `query` is in the value of a `tag:` or `#` term (also after `-` or `~`), that
/// value's byte range and [`suggest`]ions for it, leaving out the tags of the other tag terms.
pub fn suggest_in_query(
    query: &str,
    cursor: usize,
    tags: &[(String, usize)],
    max: usize,
) -> Option<(Range<usize>, Vec<String>)> {
    let start = query[..cursor]
        .trim_end_matches(|c: char| !c.is_whitespace())
        .len();
    let end = query[cursor..]
        .find(char::is_whitespace)
        .map_or(query.len(), |i| cursor + i);
    let (op, keyword) = prefix(&query[start..end]);
    let at = start + op.len() + keyword.filter(|k| matches!(*k, "tag:" | "#"))?.len();
    if cursor < at || query[at..end].starts_with('"') {
        return None;
    }
    let typed = query[at..end].to_lowercase();
    let mut skip: Vec<String> = parse(query)
        .into_iter()
        .filter(|t| t.field == Field::Tag)
        .map(|t| t.text)
        .collect();
    // The term being typed may complete to itself.
    if let Some(i) = skip.iter().position(|t| *t == typed) {
        skip.remove(i);
    }
    Some((at..end, suggest(&typed, tags, &skip, max)))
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

    /// Names of the items matching `query`, for items given as (name, tags, url).
    fn find_full<'a>(query: &str, items: &[(&'a str, Vec<String>, Option<&str>)]) -> Vec<&'a str> {
        let input = items.iter().map(|(name, tags, url)| Target {
            name,
            tags,
            url: *url,
        });
        rank(query, input).into_iter().map(|i| items[i].0).collect()
    }

    fn library() -> Vec<(&'static str, Vec<String>, Option<&'static str>)> {
        vec![
            (
                "happy dance.gif",
                tags(&["cat", "funny"]),
                Some("https://tenor.com/view/a"),
            ),
            ("cat nap.MP4", tags(&["cat"]), None),
            (
                "dog.jpeg",
                tags(&["meme"]),
                Some("https://cdn.discordapp.com/d"),
            ),
            ("main.c", tags(&[]), None),
            ("main.cpp", tags(&["none"]), None),
            ("re zero.png", tags(&[]), None),
        ]
    }

    #[test]
    fn keywords_quotes_and_wildcards_filter_by_one_field() {
        let items = library();
        let find = |q| find_full(q, &items);
        assert_eq!(find("tag:cat"), ["happy dance.gif", "cat nap.MP4"]);
        assert_eq!(find("TAG:CAT"), ["happy dance.gif", "cat nap.MP4"], "case");
        assert!(find("tag:ca").is_empty(), "tags match whole");
        assert_eq!(
            find("tag:*"),
            ["happy dance.gif", "cat nap.MP4", "dog.jpeg", "main.cpp"]
        );
        assert_eq!(find("name:cat"), ["cat nap.MP4"], "the tag cat is ignored");
        assert_eq!(find("name:cta"), ["cat nap.MP4"], "names keep typos");
        assert_eq!(find(r#""py da""#), ["happy dance.gif"]);
        assert_eq!(find(r#"name:"py da""#), ["happy dance.gif"]);
        assert!(find(r#""pyda""#).is_empty(), "quotes are exact");
        assert_eq!(
            find(r#""e.gif""#),
            ["happy dance.gif"],
            "with the extension"
        );
        assert!(find(r#""funny""#).is_empty(), "quotes skip tags");
        assert!(
            find(r#""tag:cat""#).is_empty(),
            "keywords inside quotes are text"
        );
        assert_eq!(find(r#""py da"#), ["happy dance.gif"], "unclosed quote");
        assert_eq!(find("url:discord"), ["dog.jpeg"]);
        assert_eq!(find("url:*"), ["happy dance.gif", "dog.jpeg"]);
        assert_eq!(find("ext:c"), ["main.c"], "the whole extension");
        assert_eq!(find("ext:.mp4"), ["cat nap.MP4"], "dot and case");
        assert_eq!(find("ext:jpg"), ["dog.jpeg"], "jpg is jpeg");
        assert_eq!(find("type:video"), ["cat nap.MP4"]);
        assert_eq!(find("type:image").len(), 3);
        assert!(find("type:gifs").is_empty(), "unknown value finds nothing");
    }

    #[test]
    fn minus_excludes_exactly_and_tilde_needs_one_of_its_group() {
        let items = library();
        let find = |q| find_full(q, &items);
        assert_eq!(find("-tag:*"), ["main.c", "re zero.png"]);
        assert_eq!(find("tag:cat -nap"), ["happy dance.gif"], "name substring");
        assert_eq!(find("tag:cat -funny"), ["cat nap.MP4"], "whole tag");
        assert_eq!(
            find("tag:cat -fun"),
            ["happy dance.gif", "cat nap.MP4"],
            "no prefixes"
        );
        assert_eq!(
            find("tag:cat -cta"),
            ["happy dance.gif", "cat nap.MP4"],
            "no typos"
        );
        assert_eq!(find("tag:* -https://"), ["cat nap.MP4", "main.cpp"]);
        assert_eq!(
            find(r#"-"py da" -ext:c tag:*"#),
            ["cat nap.MP4", "dog.jpeg", "main.cpp"]
        );
        assert_eq!(
            find("~ext:gif ~ext:mp4"),
            ["happy dance.gif", "cat nap.MP4"]
        );
        assert_eq!(find("~ext:gif ~ext:mp4 -tag:funny"), ["cat nap.MP4"]);
        assert_eq!(find("~tag:meme ~tag:funny tag:cat"), ["happy dance.gif"]);
        assert_eq!(find("#CAT"), find("tag:cat"), "# is short for tag:");
        assert_eq!(find("#*"), find("tag:*"));
        assert_eq!(find("-#*"), find("-tag:*"));
        assert_eq!(find("~#meme ~#funny #cat"), ["happy dance.gif"]);
        assert_eq!(
            find("~dgo"),
            ["dog.jpeg"],
            "one ~ term is required; typos kept"
        );
    }

    #[test]
    fn broken_or_unknown_syntax_is_plain_text() {
        let items = library();
        let find = |q| find_full(q, &items);
        let all = find("");
        assert_eq!(find("tag: # - ~ \"\""), all, "empty keywords are ignored");
        assert_eq!(find("tag: dog"), ["dog.jpeg"], "space after the colon");
        assert_eq!(find("re:zero"), ["re zero.png"], "unknown keyword");
        assert_eq!(find("+dog"), ["dog.jpeg"], "+ is text");
        assert!(
            find("folder:dog").is_empty(),
            "folder: is text, so \"folder\" must match"
        );
        assert_eq!(find("~-dog"), ["dog.jpeg"], "~- is text");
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
    fn suggestions_starting_with_the_text_come_first() {
        let library = [
            ("homework".to_string(), 9),
            ("meme".to_string(), 2),
            ("mine".to_string(), 1),
        ];
        assert_eq!(suggest("m", &library, &[], 8), ["meme", "mine", "homework"]);
    }

    #[test]
    fn search_box_suggests_for_the_tag_term_at_the_cursor() {
        let library = [
            ("meme".to_string(), 2),
            ("mine".to_string(), 1),
            ("cat".to_string(), 1),
        ];
        let at = |query: &str, cursor| suggest_in_query(query, cursor, &library, 8);
        assert_eq!(
            at("#m", 2),
            Some((1..2, vec!["meme".into(), "mine".into()]))
        );
        // In the middle of the query, after `-`, with the keyword spelled out.
        assert_eq!(
            at("x -TAG:m cat", 8),
            Some((7..8, vec!["meme".into(), "mine".into()]))
        );
        assert_eq!(at("~#me y", 3).map(|s| s.0), Some(2..4));
        // Tags of other tag terms aren't suggested; the one being typed may complete.
        assert_eq!(at("#mine #m", 8).unwrap().1, ["meme"]);
        assert_eq!(at("#meme", 5).unwrap().1, ["meme"]);
        // Not a tag term, or the cursor before the tag text.
        assert_eq!(at("m", 1), None);
        assert_eq!(at("ext:m", 5), None);
        assert_eq!(at("#m", 0), None);
        assert_eq!(at("#m x", 4), None);
        assert_eq!(at("#\"m", 3), None);
        assert_eq!(at("#", 1).unwrap().1, Vec::<String>::new());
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
