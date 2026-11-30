//! The formatting functions against the answers of WordPress, recorded by `dev/formatting-golden.php` into
//! `data/formatting.json`: the inputs of that script, the content of the theme's patterns and random line edits for
//! `wp_text_diff()`. Needs neither the database nor the WordPress files.

use rustpress_core::formatting::{
    capital_p_dangit, convert_chars, ent2ncr, esc_attr, esc_html, esc_js, esc_url, esc_url_raw,
    sanitize_html_class, strip_tags, wp_strip_all_tags, wp_trim_words, wpautop, wptexturize,
};
use rustpress_core::shortcodes::shortcode_unautop;
use rustpress_core::slug::{remove_accents, sanitize_title, sanitize_title_save};
use rustpress_core::text_diff::{DiffArgs, wp_text_diff};
use serde_json::Value;

fn golden() -> Value {
    serde_json::from_str(include_str!("data/formatting.json")).expect("the golden file is JSON")
}

type Function = (&'static str, fn(&str) -> String);

/// Each WordPress function with the port that stands for it, called as `dev/formatting-golden.php` calls it.
const FUNCTIONS: &[Function] = &[
    ("wptexturize", wptexturize),
    ("wpautop", wpautop),
    ("convert_chars", convert_chars),
    ("capital_P_dangit", |s| capital_p_dangit(s, false)),
    ("shortcode_unautop", shortcode_unautop),
    ("wp_strip_all_tags", wp_strip_all_tags),
    ("strip_tags", strip_tags),
    ("esc_html", esc_html),
    ("esc_attr", esc_attr),
    ("esc_url", esc_url),
    ("esc_url_raw", esc_url_raw),
    ("esc_js", esc_js),
    ("ent2ncr", ent2ncr),
    ("sanitize_html_class", sanitize_html_class),
    ("sanitize_title_with_dashes", sanitize_title),
    ("sanitize_title", |s| sanitize_title_save(s, "en_US")),
    ("remove_accents", |s| remove_accents(s, "en_US")),
    ("wp_trim_words", |s| wp_trim_words(s, 10, "&hellip;")),
];

fn compare(section: &str, failures: &mut Vec<String>) -> usize {
    let golden = golden();
    let cases = golden[section].as_array().expect("a list of cases");
    let mut compared = 0;
    for case in cases {
        let input = case["in"].as_str().expect("an input");
        for (name, function) in FUNCTIONS {
            let Some(expected) = case[*name].as_str() else {
                continue;
            };
            compared += 1;
            let got = function(input);
            if got != expected {
                failures.push(format!(
                    "{name}({input:?})\n    wp:   {expected:?}\n    ours: {got:?}"
                ));
            }
        }
    }
    compared
}

#[test]
fn formatting_matches_wordpress() {
    let mut failures = Vec::new();
    let compared = compare("cases", &mut failures);
    assert!(compared > 1000, "the golden file looks truncated");
    assert!(
        failures.is_empty(),
        "{} of {compared} differ:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
fn pattern_content_is_formatted_like_wordpress() {
    let mut failures = Vec::new();
    let compared = compare("content", &mut failures);
    assert!(compared > 100, "the golden file looks truncated");
    assert!(
        failures.is_empty(),
        "{} of {compared} differ:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
fn text_diff_matches_wordpress() {
    let golden = golden();
    let cases = golden["text_diff"].as_array().expect("a list of cases");
    let args = DiffArgs {
        title_left: "Removed".into(),
        title_right: "Added".into(),
        ..Default::default()
    };
    let mut failures = Vec::new();
    for case in cases {
        let (left, right) = (
            case["left"].as_str().expect("left"),
            case["right"].as_str().expect("right"),
        );
        let expected = case["out"].as_str().expect("the answer");
        let got = wp_text_diff(left, right, &args);
        if got != expected {
            failures.push(format!(
                "{left:?} -> {right:?}\n--- wp\n{expected}\n--- ours\n{got}"
            ));
        }
    }
    assert!(cases.len() >= 50, "the golden file looks truncated");
    assert!(
        failures.is_empty(),
        "{} of {} differ:\n{}",
        failures.len(),
        cases.len(),
        failures.join("\n")
    );
}

/// `parse_url()` and `wp_parse_url()` as PHP's JSON shows them: `false`, or an object of the parts that are set.
fn url_parts(parsed: Option<rustpress_core::urls::ParsedUrl>) -> Value {
    let Some(p) = parsed else {
        return Value::Bool(false);
    };
    let mut map = serde_json::Map::new();
    for (key, value) in [
        ("scheme", p.scheme),
        ("host", p.host),
        ("port", p.port.map(|port| port.to_string())),
        ("user", p.user),
        ("pass", p.pass),
        ("path", p.path),
        ("query", p.query),
        ("fragment", p.fragment),
    ] {
        if let Some(value) = value {
            map.insert(
                key.into(),
                if key == "port" {
                    Value::from(value.parse::<u64>().unwrap_or_default())
                } else {
                    Value::String(value)
                },
            );
        }
    }
    Value::Object(map)
}

#[test]
fn urls_are_parsed_like_php() {
    let golden = golden();
    let cases = golden["parse_url"].as_array().expect("a list of cases");
    let mut failures = Vec::new();
    for case in cases {
        let input = case["in"].as_str().expect("an input");
        for (name, got) in [
            (
                "parse_url",
                url_parts(rustpress_core::urls::parse_url(input)),
            ),
            (
                "wp_parse_url",
                url_parts(rustpress_core::urls::wp_parse_url(input)),
            ),
        ] {
            // PHP's JSON has the parts in its own order; compare them as sets.
            let mut expected = case[name].clone();
            if let Value::Object(map) = &mut expected {
                map.sort_keys();
            }
            let mut got = got;
            if let Value::Object(map) = &mut got {
                map.sort_keys();
            }
            if got != expected {
                failures.push(format!(
                    "{name}({input:?})\n    php:  {expected}\n    ours: {got}"
                ));
            }
        }
    }
    assert!(cases.len() > 40, "the golden file looks truncated");
    assert!(
        failures.is_empty(),
        "{} differ:\n{}",
        failures.len(),
        failures.join("\n")
    );
}
