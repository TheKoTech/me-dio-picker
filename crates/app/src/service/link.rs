//! `mdp://` links (docs/spec/integrations.md#mdp-links): `mdp --link <uri>` turns
//! `mdp://open?…` and `mdp://save?…` into the same [`Request`] a launch or the endpoint sends.
//! Design: Concept 6 in docs/background-service/DESIGN.md.

use super::Request;
use crate::Launch;
use percent_encoding::percent_decode_str;

/// The request `uri` stands for. Query values are form-encoded (`+` is a space, as
/// `URLSearchParams` writes them); empty values count as missing; unknown keys are ignored.
pub fn parse(uri: &str) -> Result<Request, String> {
    let bad = || format!("Not an mdp link: {uri}");
    let rest = uri.strip_prefix("mdp://").ok_or_else(bad)?;
    let (action, query) = rest.split_once('?').unwrap_or((rest, ""));
    let mut params = Vec::new();
    for pair in query.split('&').filter(|p| !p.is_empty()) {
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        let value = percent_decode_str(&value.replace('+', " "))
            .decode_utf8()
            .map_err(|_| bad())?
            .into_owned();
        params.push((key, value));
    }
    let get = |key: &str| {
        params
            .iter()
            .find(|(k, v)| *k == key && !v.is_empty())
            .map(|(_, v)| v.clone())
    };
    // Browsers may add a slash after the host.
    match action.trim_end_matches('/') {
        "open" => Ok(Request::Launch {
            gallery: get("gallery"),
            launch: Launch::Gallery,
            token: None,
        }),
        "save" => Ok(Request::Save {
            url: get("url").ok_or_else(|| format!("The link has no url: {uri}"))?,
            media: get("media"),
            name: get("name"),
            tags: None,
            folder: get("folder"),
            gallery: get("gallery"),
        }),
        _ => Err(bad()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn json(request: Request) -> serde_json::Value {
        serde_json::to_value(request).unwrap()
    }

    #[test]
    fn links_become_the_requests_they_name() {
        let open = parse("mdp://open?gallery=My%20Memes").unwrap();
        assert_eq!(
            json(open),
            serde_json::json!({"op": "launch", "gallery": "My Memes", "launch": "gallery", "token": null})
        );
        assert!(matches!(
            parse("mdp://open/").unwrap(),
            Request::Launch { gallery: None, .. }
        ));

        let save = parse(
            "mdp://save?url=https%3A%2F%2Fexample.com%2Fview%2Fa%3Fb%3D1%26c&name=Cat+jump%2B&media=&folder=pets%2Fcats&x=1",
        )
        .unwrap();
        assert_eq!(
            json(save),
            serde_json::json!({
                "op": "save", "url": "https://example.com/view/a?b=1&c", "media": null,
                "name": "Cat jump+", "tags": null, "folder": "pets/cats", "gallery": null
            })
        );
    }

    #[test]
    fn other_links_are_refused() {
        for uri in [
            "mdp://delete?url=x",
            "https://open?gallery=x",
            "mdp://save?name=x",
            "mdp://open?gallery=%FF",
        ] {
            assert!(parse(uri).is_err(), "{uri}");
        }
    }
}
