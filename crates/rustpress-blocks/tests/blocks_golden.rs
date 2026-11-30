//! `parse_blocks()`, `serialize_blocks()` and `wp_style_engine_get_styles()` against the answers of WordPress, recorded
//! by `dev/blocks-golden.php` into `data/blocks.json`: hand-made documents, the templates and parts of the default themes
//! and the patterns of Twenty Twenty-Five, and every `style` attribute in them. Needs neither the database nor the
//! WordPress files.

use rustpress_blocks::parser::{Block, Content, parse_blocks};
use rustpress_blocks::serializer::serialize_blocks;
use rustpress_blocks::style_engine::get_styles;
use serde_json::{Value, json};

fn golden() -> Value {
    serde_json::from_str(include_str!("data/blocks.json")).expect("the golden file is JSON")
}

/// A block as the generator writes it.
fn block_json(block: &Block) -> Value {
    json!({
        "blockName": block.name,
        "attrs": Value::Object(block.attrs.clone()),
        "innerBlocks": block.inner_blocks.iter().map(block_json).collect::<Vec<_>>(),
        "innerHTML": block.inner_html,
        "innerContent": block
            .inner_content
            .iter()
            .map(|piece| match piece {
                Content::Html(html) => Value::String(html.clone()),
                Content::InnerBlock => Value::Null,
            })
            .collect::<Vec<_>>(),
    })
}

/// What PHP's JSON loses compares equal: `{}` is decoded to an empty array, written as `[]`, and the float `1000.0` is
/// written as `1000` (the serialized documents show that the floats stay floats).
fn php_json_view(value: &mut Value) {
    match value {
        Value::Object(map) if map.is_empty() => *value = Value::Array(Vec::new()),
        Value::Object(map) => map.values_mut().for_each(php_json_view),
        Value::Array(list) => list.iter_mut().for_each(php_json_view),
        Value::Number(n) => {
            if let Some(f) = n.as_f64().and_then(serde_json::Number::from_f64) {
                *n = f;
            }
        }
        _ => {}
    }
}

fn excerpt(text: &str) -> String {
    text.chars().take(160).collect()
}

#[test]
fn documents_are_parsed_and_serialized_like_wordpress() {
    let golden = golden();
    let documents = golden["documents"].as_array().expect("a list of documents");
    let mut failures = Vec::new();
    for case in documents {
        let input = case["in"].as_str().expect("a document");
        let blocks = parse_blocks(input);
        let mut got = Value::Array(blocks.iter().map(block_json).collect());
        let mut expected = case["parse"].clone();
        php_json_view(&mut got);
        php_json_view(&mut expected);
        if got != expected {
            failures.push(format!(
                "parse_blocks({:?})\n    wp:   {}\n    ours: {}",
                excerpt(input),
                excerpt(&expected.to_string()),
                excerpt(&got.to_string())
            ));
        }
        let serialized = serialize_blocks(&blocks);
        let expected = case["serialize"].as_str().expect("the serialized document");
        if serialized != expected {
            failures.push(format!(
                "serialize_blocks({:?})\n    wp:   {:?}\n    ours: {:?}",
                excerpt(input),
                expected,
                serialized
            ));
        }
    }
    assert!(documents.len() > 100, "the golden file looks truncated");
    assert!(
        failures.is_empty(),
        "{} of {} differ:\n{}",
        failures.len(),
        documents.len() * 2,
        failures.join("\n")
    );
}

#[test]
fn styles_match_the_style_engine_of_wordpress() {
    let golden = golden();
    let cases = golden["styles"].as_array().expect("a list of styles");
    let mut failures = Vec::new();
    for case in cases {
        let input = &case["in"];
        for (key, convert) in [("inline", false), ("classnames", true)] {
            let styles = get_styles(input, convert);
            let got = json!({
                "css": styles.css,
                "classnames": styles.classnames,
                "declarations": styles
                    .declarations
                    .iter()
                    .map(|(property, value)| json!([property, value]))
                    .collect::<Vec<_>>(),
            });
            if got != case[key] {
                failures.push(format!(
                    "wp_style_engine_get_styles({input}, convert_vars_to_classnames: {convert})\n    wp:   {}\n    ours: {got}",
                    case[key]
                ));
            }
        }
    }
    assert!(cases.len() > 50, "the golden file looks truncated");
    assert!(
        failures.is_empty(),
        "{} of {} differ:\n{}",
        failures.len(),
        cases.len() * 2,
        failures.join("\n")
    );
}
