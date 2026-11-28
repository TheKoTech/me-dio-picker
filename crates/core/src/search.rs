//! Typo-tolerant search over item names, for the gallery search box.
//! Spec: docs/spec/gallery.md#search; why this algorithm: docs/DECISIONS.md, "fuzzy search".
//!
//! The query and each name are split into lowercase words. Every query word must match some
//! word of the name, in any order. Matches score by kind: exact, prefix, inside the word, then
//! a prefix with typos (see [`allowed_typos`]).

/// Indices of the `names` that match `query`, best match first; ties keep their input order.
/// An empty query matches everything.
pub fn rank<S: AsRef<str>>(query: &str, names: &[S]) -> Vec<usize> {
    let query = words(query);
    let mut hits: Vec<(usize, u32)> = names
        .iter()
        .enumerate()
        .filter_map(|(i, name)| score(&query, &words(name.as_ref())).map(|s| (i, s)))
        .collect();
    hits.sort_by_key(|&(_, s)| std::cmp::Reverse(s)); // stable: ties stay in input order
    hits.into_iter().map(|(i, _)| i).collect()
}

/// Total score of `name` for `query`, or `None` when a query word matches nothing.
fn score(query: &[String], name: &[String]) -> Option<u32> {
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
        rank(query, names).into_iter().map(|i| names[i]).collect()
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
