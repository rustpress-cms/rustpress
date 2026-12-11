//! `rest_validate_value_from_schema()` and `rest_sanitize_value_from_schema()` (`wp-includes/rest-api.php`) with
//! the helpers they use, on JSON values that stand for PHP values: an object is an associative array, a list a
//! numeric array, a number an `int` or `float`.
//!
//! The formats `hex-color`, `ip` and `uuid` are not checked (no schema served here uses them); `email` and
//! `date-time` are.

use rustpress_core::Site;
use serde_json::{Map, Value};

/// A `WP_Error` of the validation: its code, its message in the site's language and its data.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct SchemaError {
    pub code: &'static str,
    pub message: String,
    pub data: Value,
}

impl SchemaError {
    fn new(code: &'static str, message: String) -> Self {
        Self {
            code,
            message,
            data: Value::Null,
        }
    }
}

const ALLOWED_TYPES: &[&str] = &[
    "array", "object", "string", "number", "integer", "boolean", "null",
];

/// `sprintf()` of a translated template with `%l` lists (`wp_sprintf()`).
fn fmt(site: &Site, template: &str, args: &[&str]) -> String {
    rustpress_core::i18n::sprintf(&site.tr(template), args)
}

fn fmt_n(site: &Site, singular: &str, plural: &str, n: i64, args: &[&str]) -> String {
    rustpress_core::i18n::sprintf(&site.trn(singular, plural, n), args)
}

/// `number_format_i18n()` for the small whole numbers of schemas.
fn number_i18n(n: i64) -> String {
    n.to_string()
}

fn invalid_type(site: &Site, param: &str, type_name: &str) -> SchemaError {
    SchemaError {
        code: "rest_invalid_type",
        message: fmt(site, "%1$s is not of type %2$s.", &[param, type_name]),
        data: serde_json::json!({ "param": param }),
    }
}

/// PHP's `is_numeric()`: numbers, and strings that are numbers with optional surrounding white space.
pub(crate) fn is_numeric(value: &Value) -> bool {
    match value {
        Value::Number(_) => true,
        Value::String(s) => numeric_string(s).is_some(),
        _ => false,
    }
}

/// The number a numeric string stands for (PHP 8 rules: leading and trailing white space allowed).
fn numeric_string(s: &str) -> Option<f64> {
    let t = s.trim_matches(|c| matches!(c, ' ' | '\t' | '\n' | '\r' | '\x0b' | '\x0c'));
    if t.is_empty() {
        return None;
    }
    let b = t.as_bytes();
    let mut i = 0;
    if matches!(b[0], b'+' | b'-') {
        i += 1;
    }
    let digits_start = i;
    while i < b.len() && b[i].is_ascii_digit() {
        i += 1;
    }
    let mut digits = i - digits_start;
    if i < b.len() && b[i] == b'.' {
        i += 1;
        let frac = i;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        digits += i - frac;
    }
    if digits == 0 {
        return None;
    }
    if i < b.len() && matches!(b[i], b'e' | b'E') {
        let mut j = i + 1;
        if j < b.len() && matches!(b[j], b'+' | b'-') {
            j += 1;
        }
        let exp = j;
        while j < b.len() && b[j].is_ascii_digit() {
            j += 1;
        }
        if j > exp {
            i = j;
        }
    }
    if i != b.len() {
        return None;
    }
    t.parse::<f64>().ok()
}

/// A number as PHP compares it.
pub(crate) fn as_f64(value: &Value) -> f64 {
    match value {
        Value::Number(n) => n.as_f64().unwrap_or(0.0),
        Value::String(s) => numeric_string(s).unwrap_or(0.0),
        Value::Bool(b) => f64::from(u8::from(*b)),
        _ => 0.0,
    }
}

/// PHP's `(int)` cast.
pub(crate) fn php_int(value: &Value) -> i64 {
    match value {
        Value::Number(n) => n
            .as_i64()
            .unwrap_or_else(|| n.as_f64().map_or(0, |f| f as i64)),
        Value::String(s) => {
            // The leading number of the string, as `(int) '12abc'` is 12.
            let t =
                s.trim_start_matches(|c| matches!(c, ' ' | '\t' | '\n' | '\r' | '\x0b' | '\x0c'));
            let b = t.as_bytes();
            let mut end = 0;
            if end < b.len() && matches!(b[end], b'+' | b'-') {
                end += 1;
            }
            while end < b.len() && (b[end].is_ascii_digit() || b[end] == b'.') {
                end += 1;
            }
            if end < b.len() && matches!(b[end], b'e' | b'E') {
                let mut j = end + 1;
                if j < b.len() && matches!(b[j], b'+' | b'-') {
                    j += 1;
                }
                let exp = j;
                while j < b.len() && b[j].is_ascii_digit() {
                    j += 1;
                }
                if j > exp {
                    end = j;
                }
            }
            let head = &t[..end];
            head.parse::<i64>()
                .ok()
                .or_else(|| head.parse::<f64>().ok().map(|f| f as i64))
                .unwrap_or(0)
        }
        Value::Bool(b) => i64::from(*b),
        Value::Array(items) => i64::from(!items.is_empty()),
        Value::Object(map) => i64::from(!map.is_empty()),
        Value::Null => 0,
    }
}

/// PHP's `(string)` cast of a scalar.
pub(crate) fn php_string(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        Value::Bool(true) => "1".into(),
        Value::Bool(false) | Value::Null => String::new(),
        Value::Number(n) => match (n.as_i64(), n.as_f64()) {
            (Some(i), _) => i.to_string(),
            (None, Some(f)) if f.fract() == 0.0 && f.abs() < 1e15 => format!("{f:.0}"),
            (None, Some(f)) => f.to_string(),
            _ => n.to_string(),
        },
        _ => "Array".into(),
    }
}

fn is_scalar(value: &Value) -> bool {
    matches!(value, Value::String(_) | Value::Number(_) | Value::Bool(_))
}

/// Whether an object's key is an integer key in PHP (`"5"` is, `"05"` is not).
fn is_int_key(key: &str) -> bool {
    key == "0"
        || (!key.starts_with('0')
            && !key.starts_with("-0")
            && key
                .trim_start_matches('-')
                .bytes()
                .all(|b| b.is_ascii_digit())
            && !key.trim_start_matches('-').is_empty()
            && key.parse::<i64>().is_ok())
}

/// `wp_parse_list()`.
pub(crate) fn wp_parse_list(value: &Value) -> Value {
    match value {
        Value::Number(n) if n.is_i64() || n.is_u64() => {
            Value::Array(vec![Value::from(php_string(value))])
        }
        Value::Array(items) => {
            Value::Array(items.iter().filter(|v| is_scalar(v)).cloned().collect())
        }
        Value::Object(map) => Value::Object(
            map.iter()
                .filter(|(_, v)| is_scalar(v))
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect(),
        ),
        other => Value::Array(
            php_string(other)
                .split(|c: char| matches!(c, ' ' | '\t' | '\n' | '\r' | '\x0b' | '\x0c' | ','))
                .filter(|p| !p.is_empty())
                .map(Value::from)
                .collect(),
        ),
    }
}

/// `wp_is_numeric_array()`.
fn is_numeric_array(value: &Value) -> bool {
    match value {
        Value::Array(_) => true,
        Value::Object(map) => map.keys().all(|k| is_int_key(k)),
        _ => false,
    }
}

/// `rest_is_array()`.
pub(crate) fn rest_is_array(value: &Value) -> bool {
    if is_scalar(value) {
        return is_numeric_array(&wp_parse_list(value));
    }
    is_numeric_array(value)
}

/// `rest_sanitize_array()`: a list.
pub(crate) fn rest_sanitize_array(value: &Value) -> Vec<Value> {
    let value = if is_scalar(value) {
        wp_parse_list(value)
    } else {
        value.clone()
    };
    match value {
        Value::Array(items) => items,
        Value::Object(map) => map.into_iter().map(|(_, v)| v).collect(),
        _ => Vec::new(),
    }
}

/// `rest_is_object()`.
pub(crate) fn rest_is_object(value: &Value) -> bool {
    matches!(value, Value::Array(_) | Value::Object(_)) || value == ""
}

/// `rest_sanitize_object()`: the properties of an associative array (a list's are its indexes).
pub(crate) fn rest_sanitize_object(value: &Value) -> Map<String, Value> {
    match value {
        Value::Object(map) => map.clone(),
        Value::Array(items) => items
            .iter()
            .enumerate()
            .map(|(i, v)| (i.to_string(), v.clone()))
            .collect(),
        _ => Map::new(),
    }
}

/// `rest_is_boolean()`.
fn rest_is_boolean(value: &Value) -> bool {
    match value {
        Value::Bool(_) => true,
        Value::String(s) => matches!(s.to_lowercase().as_str(), "false" | "true" | "0" | "1"),
        Value::Number(n) => n.as_i64().is_some_and(|i| i == 0 || i == 1) && !n.is_f64(),
        _ => false,
    }
}

/// `rest_sanitize_boolean()`.
pub(crate) fn rest_sanitize_boolean(value: &Value) -> bool {
    match value {
        Value::String(s) => !matches!(s.to_lowercase().as_str(), "false" | "0" | ""),
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|f| f != 0.0),
        Value::Null => false,
        Value::Array(items) => !items.is_empty(),
        Value::Object(map) => !map.is_empty(),
    }
}

/// `rest_is_integer()`.
fn rest_is_integer(value: &Value) -> bool {
    match value {
        Value::Number(n) if !n.is_f64() => true,
        Value::String(s) => {
            let t = s.trim_matches(|c| matches!(c, ' ' | '\t' | '\n' | '\r' | '\x0b' | '\x0c'));
            let digits = t.strip_prefix(['+', '-']).unwrap_or(t);
            if !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()) {
                return true;
            }
            numeric_string(s).is_some_and(|f| f.floor() == f)
        }
        Value::Number(n) => n.as_f64().is_some_and(|f| f.floor() == f),
        _ => false,
    }
}

/// `rest_get_best_type_for_value()`.
fn best_type<'a>(value: &Value, types: &[&'a str]) -> Option<&'a str> {
    if value == "" && types.contains(&"string") {
        return Some("string");
    }
    types.iter().copied().find(|t| match *t {
        "array" => rest_is_array(value),
        "object" => rest_is_object(value),
        "integer" => rest_is_integer(value),
        "number" => is_numeric(value),
        "boolean" => rest_is_boolean(value),
        "string" => value.is_string(),
        "null" => value.is_null(),
        _ => false,
    })
}

/// `rest_stabilize_value()` and `serialize()`, as a key that tells PHP values apart.
fn stable_key(value: &Value) -> String {
    match value {
        Value::Null => "N".into(),
        Value::Bool(b) => format!("b:{}", u8::from(*b)),
        Value::Number(n) if n.is_f64() => format!("d:{}", n.as_f64().unwrap_or(0.0)),
        Value::Number(n) => format!("i:{n}"),
        Value::String(s) => format!("s:{}:{s}", s.len()),
        Value::Array(items) => {
            let parts: Vec<String> = items
                .iter()
                .enumerate()
                .map(|(i, v)| format!("i:{i};{}", stable_key(v)))
                .collect();
            format!("a:{{{}}}", parts.join(";"))
        }
        Value::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort_by(|a, b| match (is_int_key(a), is_int_key(b)) {
                (true, true) => a
                    .parse::<i64>()
                    .unwrap_or(0)
                    .cmp(&b.parse::<i64>().unwrap_or(0)),
                _ => a.cmp(b),
            });
            let parts: Vec<String> = keys
                .into_iter()
                .map(|k| format!("{k};{}", stable_key(&map[k])))
                .collect();
            format!("a:{{{}}}", parts.join(";"))
        }
    }
}

fn unique_items(items: &[Value]) -> bool {
    let mut seen = std::collections::HashSet::new();
    items.iter().all(|item| seen.insert(stable_key(item)))
}

/// `rest_are_values_equal()`.
fn values_equal(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Array(x), Value::Array(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(p, q)| values_equal(p, q))
        }
        (Value::Object(x), Value::Object(y)) => {
            x.len() == y.len()
                && x.iter()
                    .all(|(k, v)| y.get(k).is_some_and(|w| values_equal(v, w)))
        }
        (Value::Array(x), Value::Object(y)) | (Value::Object(y), Value::Array(x)) => {
            x.len() == y.len()
                && x.iter()
                    .enumerate()
                    .all(|(i, v)| y.get(&i.to_string()).is_some_and(|w| values_equal(v, w)))
        }
        (Value::Number(x), Value::Number(y)) if x.is_f64() != y.is_f64() => {
            x.as_f64() == y.as_f64()
        }
        _ => a == b,
    }
}

fn type_list(schema: &Value) -> Option<Vec<&str>> {
    schema
        .get("type")
        .and_then(Value::as_array)
        .map(|t| t.iter().filter_map(Value::as_str).collect())
}

/// `rest_handle_multi_type_schema()`; `None` when no type fits.
fn multi_type<'a>(value: &Value, types: &[&'a str]) -> Option<&'a str> {
    if let Some(found) = best_type(value, types) {
        return Some(found);
    }
    // Backward compatibility: an unknown type lets the value through.
    types.iter().copied().find(|t| !ALLOWED_TYPES.contains(t))
}

struct Failure {
    error: SchemaError,
    schema: Value,
    index: usize,
}

/// `rest_format_combining_operation_error()`.
fn combining_error(site: &Site, param: &str, failure: &Failure) -> SchemaError {
    let reason = failure.error.message.as_str();
    let message = match failure.schema.get("title").and_then(Value::as_str) {
        Some(title) => fmt(
            site,
            "%1$s is not a valid %2$s. Reason: %3$s",
            &[param, title, reason],
        ),
        None => fmt(
            site,
            "%1$s does not match the expected format. Reason: %2$s",
            &[param, reason],
        ),
    };
    SchemaError {
        code: "rest_no_matching_schema",
        message,
        data: serde_json::json!({ "position": failure.index }),
    }
}

/// `rest_get_combining_operation_error()`.
fn combining_operation_error(
    site: &Site,
    value: &Value,
    param: &str,
    errors: &[Failure],
) -> SchemaError {
    if errors.len() == 1 {
        return combining_error(site, param, &errors[0]);
    }
    let filtered: Vec<&Failure> = errors
        .iter()
        .filter(|f| {
            f.error.code != "rest_invalid_type"
                || f.error
                    .data
                    .get("param")
                    .and_then(Value::as_str)
                    .is_some_and(|p| p != param)
        })
        .collect();
    if filtered.len() == 1 {
        return combining_error(site, param, filtered[0]);
    }
    if filtered.len() > 1
        && filtered[0].schema.get("type").and_then(Value::as_str) == Some("object")
    {
        let keys = rest_sanitize_object(value);
        let mut best: Option<&Failure> = None;
        let mut number = 0;
        for failure in &filtered {
            if let Some(properties) = failure.schema.get("properties").and_then(Value::as_object) {
                let n = properties.keys().filter(|k| keys.contains_key(*k)).count();
                if n > number {
                    best = Some(failure);
                    number = n;
                }
            }
        }
        if let Some(best) = best {
            return combining_error(site, param, best);
        }
    }
    let titles: Vec<String> = errors
        .iter()
        .filter_map(|f| {
            f.schema
                .get("title")
                .and_then(Value::as_str)
                .map(str::to_owned)
        })
        .collect();
    if titles.len() == errors.len() {
        let list = crate::error::list_and(site, &titles);
        return SchemaError::new(
            "rest_no_matching_schema",
            fmt(site, "%1$s is not a valid %2$s.", &[param, &list]),
        );
    }
    SchemaError::new(
        "rest_no_matching_schema",
        fmt(
            site,
            "%s does not match any of the expected formats.",
            &[param],
        ),
    )
}

fn with_parent_type(schema: &Value, parent: &Value) -> Value {
    let mut schema = schema.clone();
    if let (Value::Object(map), Some(t)) = (&mut schema, parent.get("type"))
        && !map.contains_key("type")
    {
        map.insert("type".into(), t.clone());
    }
    schema
}

/// `rest_find_any_matching_schema()`.
fn find_any(site: &Site, value: &Value, args: &Value, param: &str) -> Result<Value, SchemaError> {
    let mut errors = Vec::new();
    for (index, schema) in args["anyOf"].as_array().into_iter().flatten().enumerate() {
        let schema = with_parent_type(schema, args);
        match validate(site, value, &schema, param) {
            Ok(()) => return Ok(schema),
            Err(error) => errors.push(Failure {
                error,
                schema,
                index,
            }),
        }
    }
    Err(combining_operation_error(site, value, param, &errors))
}

/// `rest_find_one_matching_schema()`.
fn find_one(site: &Site, value: &Value, args: &Value, param: &str) -> Result<Value, SchemaError> {
    let mut matching: Vec<(Value, usize)> = Vec::new();
    let mut errors = Vec::new();
    for (index, schema) in args["oneOf"].as_array().into_iter().flatten().enumerate() {
        let schema = with_parent_type(schema, args);
        match validate(site, value, &schema, param) {
            Ok(()) => matching.push((schema, index)),
            Err(error) => errors.push(Failure {
                error,
                schema,
                index,
            }),
        }
    }
    if matching.is_empty() {
        return Err(combining_operation_error(site, value, param, &errors));
    }
    if matching.len() > 1 {
        let positions: Vec<usize> = matching.iter().map(|(_, i)| *i).collect();
        let titles: Vec<String> = matching
            .iter()
            .filter_map(|(s, _)| s.get("title").and_then(Value::as_str).map(str::to_owned))
            .collect();
        let message = if titles.len() == matching.len() {
            let list = crate::error::list_and(site, &titles);
            fmt(
                site,
                "%1$s matches %2$s, but should match only one.",
                &[param, &list],
            )
        } else {
            fmt(
                site,
                "%s matches more than one of the expected formats.",
                &[param],
            )
        };
        return Err(SchemaError {
            code: "rest_one_of_multiple_matches",
            message,
            data: serde_json::json!({ "positions": positions }),
        });
    }
    Ok(matching.swap_remove(0).0)
}

/// `rest_validate_enum()`.
fn validate_enum(site: &Site, value: &Value, args: &Value, param: &str) -> Result<(), SchemaError> {
    let sanitized = sanitize(site, value, args, param)?;
    let options = args["enum"].as_array().cloned().unwrap_or_default();
    if options.iter().any(|o| values_equal(&sanitized, o)) {
        return Ok(());
    }
    let encoded: Vec<String> = options
        .iter()
        .map(|o| {
            if is_scalar(o) {
                php_string(o)
            } else {
                o.to_string()
            }
        })
        .collect();
    let message = if encoded.len() == 1 {
        fmt(site, "%1$s is not %2$s.", &[param, &encoded[0]])
    } else {
        let list = crate::error::list_and(site, &encoded);
        fmt(site, "%1$s is not one of %2$s.", &[param, &list])
    };
    Err(SchemaError::new("rest_not_in_enum", message))
}

/// `rest_validate_value_from_schema()`.
pub(crate) fn validate(
    site: &Site,
    value: &Value,
    args: &Value,
    param: &str,
) -> Result<(), SchemaError> {
    let mut args = args.clone();
    for keyword in ["anyOf", "oneOf"] {
        if args.get(keyword).is_none() {
            continue;
        }
        let matching = if keyword == "anyOf" {
            find_any(site, value, &args, param)?
        } else {
            find_one(site, value, &args, param)?
        };
        if args.get("type").is_none()
            && let (Some(t), Value::Object(map)) = (matching.get("type").cloned(), &mut args)
        {
            map.insert("type".into(), t);
        }
    }
    if let Some(types) = type_list(&args) {
        let Some(best) = multi_type(value, &types) else {
            let joined = types.join(",");
            return Err(invalid_type(site, param, &joined));
        };
        let best = best.to_owned();
        if let Value::Object(map) = &mut args {
            map.insert("type".into(), Value::from(best));
        }
    }
    let kind = args
        .get("type")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    match kind.as_str() {
        "null" if !value.is_null() => return Err(invalid_type(site, param, "null")),
        "boolean" if !rest_is_boolean(value) => return Err(invalid_type(site, param, "boolean")),
        "object" => validate_object(site, value, &args, param)?,
        "array" => validate_array(site, value, &args, param)?,
        "number" => validate_number(site, value, &args, param)?,
        "string" => validate_string(site, value, &args, param)?,
        "integer" => {
            validate_number(site, value, &args, param)?;
            if !rest_is_integer(value) {
                return Err(invalid_type(site, param, "integer"));
            }
        }
        _ => {}
    }
    if args
        .get("enum")
        .is_some_and(|e| e.as_array().is_some_and(|a| !a.is_empty()))
    {
        validate_enum(site, value, &args, param)?;
    }
    let plain = kind.is_empty() || kind == "string" || !ALLOWED_TYPES.contains(&kind.as_str());
    if plain && let Some(format) = args.get("format").and_then(Value::as_str) {
        let text = php_string(value);
        match format {
            "date-time" if !crate::Rest::valid_date(&text) => {
                return Err(SchemaError::new(
                    "rest_invalid_date",
                    site.tr("Invalid date."),
                ));
            }
            "email" if !rustpress_content::sanitize::is_email(&text) => {
                return Err(SchemaError::new(
                    "rest_invalid_email",
                    site.tr("Invalid email address."),
                ));
            }
            _ => {}
        }
    }
    Ok(())
}

fn validate_object(
    site: &Site,
    value: &Value,
    args: &Value,
    param: &str,
) -> Result<(), SchemaError> {
    if !rest_is_object(value) {
        return Err(invalid_type(site, param, "object"));
    }
    let map = rest_sanitize_object(value);
    let required = |name: &str| {
        SchemaError::new(
            "rest_property_required",
            fmt(site, "%1$s is a required property of %2$s.", &[name, param]),
        )
    };
    if let Some(list) = args.get("required").and_then(Value::as_array) {
        for name in list.iter().filter_map(Value::as_str) {
            if !map.contains_key(name) {
                return Err(required(name));
            }
        }
    } else if let Some(properties) = args.get("properties").and_then(Value::as_object) {
        for (name, property) in properties {
            if property.get("required") == Some(&Value::Bool(true)) && !map.contains_key(name) {
                return Err(required(name));
            }
        }
    }
    for (property, v) in &map {
        let child = format!("{param}[{property}]");
        if let Some(schema) = args.get("properties").and_then(|p| p.get(property)) {
            validate(site, v, schema, &child)?;
            continue;
        }
        match args.get("additionalProperties") {
            Some(Value::Bool(false)) => {
                return Err(SchemaError::new(
                    "rest_additional_properties_forbidden",
                    fmt(site, "%1$s is not a valid property of Object.", &[property]),
                ));
            }
            Some(schema @ Value::Object(_)) => validate(site, v, schema, &child)?,
            _ => {}
        }
    }
    let count = map.len() as i64;
    if let Some(min) = args.get("minProperties").map(php_int)
        && count < min
    {
        return Err(SchemaError::new(
            "rest_too_few_properties",
            fmt_n(
                site,
                "%1$s must contain at least %2$s property.",
                "%1$s must contain at least %2$s properties.",
                min,
                &[param, &number_i18n(min)],
            ),
        ));
    }
    if let Some(max) = args.get("maxProperties").map(php_int)
        && count > max
    {
        return Err(SchemaError::new(
            "rest_too_many_properties",
            fmt_n(
                site,
                "%1$s must contain at most %2$s property.",
                "%1$s must contain at most %2$s properties.",
                max,
                &[param, &number_i18n(max)],
            ),
        ));
    }
    Ok(())
}

fn validate_array(
    site: &Site,
    value: &Value,
    args: &Value,
    param: &str,
) -> Result<(), SchemaError> {
    if !rest_is_array(value) {
        return Err(invalid_type(site, param, "array"));
    }
    let items = rest_sanitize_array(value);
    if let Some(schema) = args.get("items") {
        for (index, v) in items.iter().enumerate() {
            validate(site, v, schema, &format!("{param}[{index}]"))?;
        }
    }
    let count = items.len() as i64;
    if let Some(min) = args.get("minItems").map(php_int)
        && count < min
    {
        return Err(SchemaError::new(
            "rest_too_few_items",
            fmt_n(
                site,
                "%1$s must contain at least %2$s item.",
                "%1$s must contain at least %2$s items.",
                min,
                &[param, &number_i18n(min)],
            ),
        ));
    }
    if let Some(max) = args.get("maxItems").map(php_int)
        && count > max
    {
        return Err(SchemaError::new(
            "rest_too_many_items",
            fmt_n(
                site,
                "%1$s must contain at most %2$s item.",
                "%1$s must contain at most %2$s items.",
                max,
                &[param, &number_i18n(max)],
            ),
        ));
    }
    if args.get("uniqueItems").is_some_and(rest_sanitize_boolean) && !unique_items(&items) {
        return Err(SchemaError::new(
            "rest_duplicate_items",
            fmt(site, "%s has duplicate items.", &[param]),
        ));
    }
    Ok(())
}

fn validate_number(
    site: &Site,
    value: &Value,
    args: &Value,
    param: &str,
) -> Result<(), SchemaError> {
    if !is_numeric(value) {
        let kind = args.get("type").and_then(Value::as_str).unwrap_or("number");
        return Err(invalid_type(site, param, kind));
    }
    let v = as_f64(value);
    if let Some(multiple) = args.get("multipleOf").map(as_f64)
        && v % multiple != 0.0
    {
        return Err(SchemaError::new(
            "rest_invalid_multiple",
            fmt(
                site,
                "%1$s must be a multiple of %2$s.",
                &[param, &php_string(&args["multipleOf"])],
            ),
        ));
    }
    let flag = |key: &str| args.get(key).is_some_and(rest_sanitize_boolean);
    let (ex_min, ex_max) = (flag("exclusiveMinimum"), flag("exclusiveMaximum"));
    let min = args.get("minimum");
    let max = args.get("maximum");
    let bound = |b: &Value| php_int(b).to_string();
    let out = |template: &str, args: &[&str]| {
        Err(SchemaError::new(
            "rest_out_of_bounds",
            fmt(site, template, args),
        ))
    };
    match (min, max) {
        (Some(min), None) => {
            let m = as_f64(min);
            if ex_min && v <= m {
                return out("%1$s must be greater than %2$d", &[param, &bound(min)]);
            }
            if !ex_min && v < m {
                return out(
                    "%1$s must be greater than or equal to %2$d",
                    &[param, &bound(min)],
                );
            }
        }
        (None, Some(max)) => {
            let m = as_f64(max);
            if ex_max && v >= m {
                return out("%1$s must be less than %2$d", &[param, &bound(max)]);
            }
            if !ex_max && v > m {
                return out(
                    "%1$s must be less than or equal to %2$d",
                    &[param, &bound(max)],
                );
            }
        }
        (Some(min), Some(max)) => {
            let (lo, hi) = (as_f64(min), as_f64(max));
            let (a, b) = (bound(min), bound(max));
            let template = match (ex_min, ex_max) {
                (true, true) if v >= hi || v <= lo => {
                    Some("%1$s must be between %2$d (exclusive) and %3$d (exclusive)")
                }
                (true, false) if v > hi || v <= lo => {
                    Some("%1$s must be between %2$d (exclusive) and %3$d (inclusive)")
                }
                (false, true) if v >= hi || v < lo => {
                    Some("%1$s must be between %2$d (inclusive) and %3$d (exclusive)")
                }
                (false, false) if v > hi || v < lo => {
                    Some("%1$s must be between %2$d (inclusive) and %3$d (inclusive)")
                }
                _ => None,
            };
            if let Some(template) = template {
                return out(template, &[param, &a, &b]);
            }
        }
        (None, None) => {}
    }
    Ok(())
}

fn validate_string(
    site: &Site,
    value: &Value,
    args: &Value,
    param: &str,
) -> Result<(), SchemaError> {
    let Value::String(text) = value else {
        return Err(invalid_type(site, param, "string"));
    };
    let length = text.chars().count() as i64;
    if let Some(min) = args.get("minLength").map(php_int)
        && length < min
    {
        return Err(SchemaError::new(
            "rest_too_short",
            fmt_n(
                site,
                "%1$s must be at least %2$s character long.",
                "%1$s must be at least %2$s characters long.",
                min,
                &[param, &number_i18n(min)],
            ),
        ));
    }
    if let Some(max) = args.get("maxLength").map(php_int)
        && length > max
    {
        return Err(SchemaError::new(
            "rest_too_long",
            fmt_n(
                site,
                "%1$s must be at most %2$s character long.",
                "%1$s must be at most %2$s characters long.",
                max,
                &[param, &number_i18n(max)],
            ),
        ));
    }
    if let Some(pattern) = args.get("pattern").and_then(Value::as_str) {
        // PCRE with `u`; patterns the `regex` crate cannot read count as not matching.
        let matches = regex::Regex::new(pattern).is_ok_and(|re| re.is_match(text));
        if !matches {
            return Err(SchemaError::new(
                "rest_invalid_pattern",
                fmt(site, "%1$s does not match pattern %2$s.", &[param, pattern]),
            ));
        }
    }
    Ok(())
}

/// `rest_sanitize_value_from_schema()`. An error of an item or a property ends the walk: the caller would find it
/// (`WP_Ability::get_input_error()`) before anything after it.
pub(crate) fn sanitize(
    site: &Site,
    value: &Value,
    args: &Value,
    param: &str,
) -> Result<Value, SchemaError> {
    let mut args = args.clone();
    let mut value = value.clone();
    for keyword in ["anyOf", "oneOf"] {
        if args.get(keyword).is_none() {
            continue;
        }
        let matching = if keyword == "anyOf" {
            find_any(site, &value, &args, param)?
        } else {
            find_one(site, &value, &args, param)?
        };
        if args.get("type").is_none()
            && let (Some(t), Value::Object(map)) = (matching.get("type").cloned(), &mut args)
        {
            map.insert("type".into(), t);
        }
        value = sanitize(site, &value, &matching, param)?;
    }
    if let Some(types) = type_list(&args) {
        let Some(best) = multi_type(&value, &types) else {
            return Ok(Value::Null);
        };
        let best = best.to_owned();
        if let Value::Object(map) = &mut args {
            map.insert("type".into(), Value::from(best));
        }
    }
    let kind = args
        .get("type")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    match kind.as_str() {
        "array" => {
            let mut items = rest_sanitize_array(&value);
            if let Some(schema) = args.get("items").filter(|s| !is_empty(s)) {
                for (index, item) in items.iter_mut().enumerate() {
                    *item = sanitize(site, item, schema, &format!("{param}[{index}]"))?;
                }
            }
            if args.get("uniqueItems").is_some_and(rest_sanitize_boolean) && !unique_items(&items) {
                return Err(SchemaError::new(
                    "rest_duplicate_items",
                    fmt(site, "%s has duplicate items.", &[param]),
                ));
            }
            return Ok(Value::Array(items));
        }
        "object" => {
            let mut map = rest_sanitize_object(&value);
            let keys: Vec<String> = map.keys().cloned().collect();
            for property in keys {
                let child = format!("{param}[{property}]");
                if let Some(schema) = args.get("properties").and_then(|p| p.get(&property)) {
                    let v = sanitize(site, &map[&property], schema, &child)?;
                    map.insert(property, v);
                    continue;
                }
                match args.get("additionalProperties") {
                    Some(Value::Bool(false)) => {
                        map.shift_remove(&property);
                    }
                    Some(schema @ Value::Object(_)) => {
                        let v = sanitize(site, &map[&property], schema, &child)?;
                        map.insert(property, v);
                    }
                    _ => {}
                }
            }
            return Ok(Value::Object(map));
        }
        "null" => return Ok(Value::Null),
        "integer" => return Ok(Value::from(php_int(&value))),
        "number" => return Ok(Value::from(as_f64(&value))),
        "boolean" => return Ok(Value::Bool(rest_sanitize_boolean(&value))),
        _ => {}
    }
    let plain = kind.is_empty() || kind == "string" || !ALLOWED_TYPES.contains(&kind.as_str());
    if plain && let Some(format) = args.get("format").and_then(Value::as_str) {
        let text = php_string(&value);
        match format {
            "date-time" | "email" | "ip" | "uuid" | "text-field" => {
                return Ok(Value::from(rustpress_content::sanitize::text_field(&text)));
            }
            "uri" => return Ok(Value::from(rustpress_core::formatting::esc_url_raw(&text))),
            _ => {}
        }
    }
    if kind == "string" {
        return Ok(Value::from(php_string(&value)));
    }
    Ok(value)
}

/// PHP's `empty()`.
pub(crate) fn php_empty(value: &Value) -> bool {
    is_empty(value)
}

/// PHP's `empty()` of a schema value.
fn is_empty(value: &Value) -> bool {
    match value {
        Value::Null => true,
        Value::Bool(b) => !b,
        Value::Array(a) => a.is_empty(),
        Value::Object(m) => m.is_empty(),
        Value::String(s) => s.is_empty() || s == "0",
        Value::Number(n) => n.as_f64() == Some(0.0),
    }
}
