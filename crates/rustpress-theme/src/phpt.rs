//! A tiny evaluator for the PHP found in block theme pattern files.
//!
//! Patterns are HTML with `<?php ... ?>` islands that almost always only echo
//! translated strings and URLs: `esc_html_e( 'Text', 'domain' )`,
//! `echo esc_url( get_theme_file_uri( 'assets/a.png' ) )`, `printf(...)`.
//! This supports exactly that: string literals, `.` concatenation, a table of
//! known functions and `echo`/`print`/`printf` statements, plus the alternative
//! syntax `if ( … ) : … elseif ( … ) : … else : … endif;` with `!`, `&&`, `||`
//! and `===`/`!==` (Bluehost Blueprint picks the site logo or title that way).
//! Anything else is reported as an error instead of being guessed at.

use rustpress_core::formatting::{esc_attr, esc_html, esc_url};

/// Values the helper functions need from the surrounding site.
pub trait PhpHost {
    fn template_directory_uri(&self) -> String;
    fn stylesheet_directory_uri(&self) -> String;
    fn home_url(&self, path: &str) -> String;
    fn site_url(&self, path: &str) -> String;
    /// `__( $text, $domain )` and friends; the default is "no translation".
    fn translate(&self, text: &str, _context: Option<&str>, _domain: &str) -> String {
        text.to_owned()
    }
    /// `has_custom_logo()`.
    fn has_custom_logo(&self) -> bool {
        false
    }
    /// The current Unix time, for `gmdate()` and `date()`.
    fn now(&self) -> i64 {
        chrono::Utc::now().timestamp()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhpError {
    pub message: String,
    pub offset: usize,
}

impl std::fmt::Display for PhpError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} (at offset {})", self.message, self.offset)
    }
}

impl std::error::Error for PhpError {}

/// The `'content'` of a pattern file that `return`s an array (classic `register_block_pattern()` files).
pub fn pattern_array_content(source: &str, host: &dyn PhpHost) -> Result<String, PhpError> {
    let Some(ret) = source.find("return array(") else {
        return Err(PhpError {
            message: "no return array()".into(),
            offset: 0,
        });
    };
    let Some(key) = source[ret..].find("'content'") else {
        return Err(PhpError {
            message: "no content key".into(),
            offset: ret,
        });
    };
    let after_key = ret + key + "'content'".len();
    let Some(arrow) = source[after_key..].find("=>") else {
        return Err(PhpError {
            message: "no => after content".into(),
            offset: after_key,
        });
    };
    let start = after_key + arrow + 2;
    let mut vars = std::collections::HashMap::new();
    let mut branches = Vec::new();
    let mut parser = Parser {
        src: source,
        pos: start,
        base: 0,
        host,
        vars: &mut vars,
        branches: &mut branches,
    };
    parser.expression()
}

/// Renders a PHP template file to its output.
pub fn render(source: &str, host: &dyn PhpHost) -> Result<String, PhpError> {
    let mut vars = std::collections::HashMap::new();
    let mut branches = Vec::new();
    let mut out = String::with_capacity(source.len());
    let mut rest = source;
    let mut base = 0usize;
    while let Some(open) = rest.find("<?") {
        if active(&branches) {
            out.push_str(&rest[..open]);
        }
        let after = &rest[open + 2..];
        let (code_start, echo_tag) = if after.starts_with("php") {
            (open + 5, false)
        } else if after.starts_with('=') {
            (open + 3, true)
        } else {
            return Err(PhpError {
                message: "unsupported PHP open tag".into(),
                offset: base + open,
            });
        };
        let code_area = &rest[code_start..];
        let Some(close) = find_close_tag(code_area) else {
            // An unclosed trailing block runs to the end of the file.
            let code = code_area;
            run_block(
                code,
                echo_tag,
                host,
                &mut vars,
                &mut branches,
                &mut out,
                base + code_start,
            )?;
            return finish(out, &branches);
        };
        run_block(
            &code_area[..close],
            echo_tag,
            host,
            &mut vars,
            &mut branches,
            &mut out,
            base + code_start,
        )?;
        let mut consumed = code_start + close + 2;
        // A newline directly after `?>` is swallowed, like PHP does.
        if rest[consumed..].starts_with("\r\n") {
            consumed += 2;
        } else if rest[consumed..].starts_with('\n') {
            consumed += 1;
        }
        base += consumed;
        rest = &rest[consumed..];
    }
    if active(&branches) {
        out.push_str(rest);
    }
    finish(out, &branches)
}

/// One `if` of the alternative syntax: whether the enclosing code runs, whether a branch was taken already and whether
/// the current branch runs.
struct Branch {
    outer: bool,
    taken: bool,
    on: bool,
}

fn active(branches: &[Branch]) -> bool {
    branches.last().is_none_or(|b| b.on)
}

fn finish(out: String, branches: &[Branch]) -> Result<String, PhpError> {
    if branches.is_empty() {
        Ok(out)
    } else {
        Err(PhpError {
            message: "missing endif".into(),
            offset: 0,
        })
    }
}

/// Finds `?>` that is not inside a string or comment.
fn find_close_tag(code: &str) -> Option<usize> {
    let bytes = code.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'\'' | b'"' => {
                let quote = bytes[i];
                i += 1;
                while i < bytes.len() && bytes[i] != quote {
                    if bytes[i] == b'\\' {
                        i += 1;
                    }
                    i += 1;
                }
            }
            b'/' if bytes.get(i + 1) == Some(&b'*') => {
                i += 2;
                while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                    i += 1;
                }
                i += 1;
            }
            b'/' if bytes.get(i + 1) == Some(&b'/') => {
                while i < bytes.len() && bytes[i] != b'\n' {
                    if bytes[i] == b'?' && bytes.get(i + 1) == Some(&b'>') {
                        return Some(i);
                    }
                    i += 1;
                }
            }
            b'?' if bytes.get(i + 1) == Some(&b'>') => return Some(i),
            _ => {}
        }
        i += 1;
    }
    None
}

fn run_block(
    code: &str,
    echo_tag: bool,
    host: &dyn PhpHost,
    vars: &mut std::collections::HashMap<String, String>,
    branches: &mut Vec<Branch>,
    out: &mut String,
    offset: usize,
) -> Result<(), PhpError> {
    let mut parser = Parser {
        src: code,
        pos: 0,
        base: offset,
        host,
        vars,
        branches,
    };
    parser.skip_ws();
    if !active(parser.branches) {
        // Code of a branch that does not run is only scanned for the statements that end the branch.
        return parser.skip_inactive(out);
    }
    if echo_tag {
        let value = parser.expression()?;
        out.push_str(&value);
        parser.skip_ws();
        parser.eat(';');
        return Ok(());
    }
    while parser.pos < parser.src.len() {
        parser.skip_ws();
        if parser.pos >= parser.src.len() {
            break;
        }
        parser.statement(out)?;
        if !active(parser.branches) {
            return parser.skip_inactive(out);
        }
    }
    Ok(())
}

struct Parser<'a> {
    src: &'a str,
    pos: usize,
    base: usize,
    host: &'a dyn PhpHost,
    /// String variables, which live on from one `<?php ?>` island to the next.
    vars: &'a mut std::collections::HashMap<String, String>,
    /// The open `if` blocks, innermost last.
    branches: &'a mut Vec<Branch>,
}

impl Parser<'_> {
    fn err<T>(&self, message: impl Into<String>) -> Result<T, PhpError> {
        Err(PhpError {
            message: message.into(),
            offset: self.base + self.pos,
        })
    }

    fn rest(&self) -> &str {
        &self.src[self.pos..]
    }

    fn skip_ws(&mut self) {
        loop {
            let rest = self.rest();
            let trimmed = rest.trim_start();
            self.pos += rest.len() - trimmed.len();
            let rest = self.rest();
            if rest.starts_with("/*") {
                match rest.find("*/") {
                    Some(end) => self.pos += end + 2,
                    None => self.pos = self.src.len(),
                }
            } else if rest.starts_with("//") || rest.starts_with('#') {
                match rest.find('\n') {
                    Some(end) => self.pos += end + 1,
                    None => self.pos = self.src.len(),
                }
            } else {
                return;
            }
        }
    }

    fn eat(&mut self, c: char) -> bool {
        self.skip_ws();
        if self.rest().starts_with(c) {
            self.pos += c.len_utf8();
            true
        } else {
            false
        }
    }

    fn identifier(&mut self) -> Option<String> {
        self.skip_ws();
        let rest = self.rest();
        let end = rest
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '\\'))
            .unwrap_or(rest.len());
        if end == 0 || rest.as_bytes()[0].is_ascii_digit() {
            return None;
        }
        let name = rest[..end].trim_start_matches('\\').to_owned();
        self.pos += end;
        Some(name)
    }

    /// `$name`, without the dollar sign.
    fn variable_name(&mut self) -> Option<String> {
        self.skip_ws();
        let rest = self.rest().strip_prefix('$')?;
        let end = rest
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .unwrap_or(rest.len());
        if end == 0 {
            return None;
        }
        let name = rest[..end].to_owned();
        self.pos += 1 + end;
        Some(name)
    }

    fn statement(&mut self, out: &mut String) -> Result<(), PhpError> {
        self.skip_ws();
        let start = self.pos;
        if self.rest().starts_with('$') {
            let Some(name) = self.variable_name() else {
                return self.err("unsupported variable");
            };
            if !self.eat('=') {
                return self.err("only assignments are supported for variables");
            }
            let value = self.expression()?;
            self.eat(';');
            self.vars.insert(name, value);
            return Ok(());
        }
        let Some(name) = self.identifier() else {
            if self.eat(';') {
                return Ok(());
            }
            return self.err(format!(
                "unsupported PHP statement: {}",
                self.rest().chars().take(30).collect::<String>()
            ));
        };
        match name.as_str() {
            "if" => {
                let outer = active(self.branches);
                let on = self.condition()?;
                self.branch_colon()?;
                self.branches.push(Branch {
                    outer,
                    taken: on,
                    on,
                });
                Ok(())
            }
            "elseif" | "else" | "endif" => self.branch_keyword(&name),
            "echo" | "print" => {
                loop {
                    let v = self.expression()?;
                    out.push_str(&v);
                    if !self.eat(',') {
                        break;
                    }
                }
                self.eat(';');
                Ok(())
            }
            _ => {
                self.pos = start;
                // A function call statement: `esc_html_e( ... );`, `printf( ... );`
                let call = self.call_or_literal()?;
                if let Value::Printed(text) = call {
                    out.push_str(&text);
                }
                self.eat(';');
                Ok(())
            }
        }
    }

    /// `elseif ( … ) :`, `else :` and `endif;` of the innermost `if`.
    fn branch_keyword(&mut self, keyword: &str) -> Result<(), PhpError> {
        let Some(branch) = self.branches.last() else {
            return self.err(format!("{keyword} without if"));
        };
        let (outer, taken) = (branch.outer, branch.taken);
        match keyword {
            "elseif" => {
                // The condition is only evaluated when no earlier branch ran.
                let on = if outer && !taken {
                    self.condition()?
                } else {
                    self.skip_condition()?
                };
                self.branch_colon()?;
                let branch = self.branches.last_mut().expect("checked above");
                branch.on = outer && !taken && on;
                branch.taken |= branch.on;
            }
            "else" => {
                self.branch_colon()?;
                let branch = self.branches.last_mut().expect("checked above");
                branch.on = outer && !taken;
                branch.taken = true;
            }
            _ => {
                self.eat(';');
                self.branches.pop();
            }
        }
        Ok(())
    }

    fn branch_colon(&mut self) -> Result<(), PhpError> {
        if self.eat(':') {
            Ok(())
        } else {
            self.err("only the alternative syntax of if is supported")
        }
    }

    /// The rest of an island inside a branch that does not run: only `if`/`elseif`/`else`/`endif` count.
    fn skip_inactive(&mut self, out: &mut String) -> Result<(), PhpError> {
        loop {
            self.skip_ws();
            if self.pos >= self.src.len() {
                return Ok(());
            }
            let start = self.pos;
            match self.identifier().as_deref() {
                Some("if") => {
                    self.skip_condition()?;
                    self.branch_colon()?;
                    self.branches.push(Branch {
                        outer: false,
                        taken: false,
                        on: false,
                    });
                }
                Some(keyword @ ("elseif" | "else" | "endif")) => {
                    let keyword = keyword.to_owned();
                    self.branch_keyword(&keyword)?;
                    // The branch that starts here runs the rest of the island.
                    while active(self.branches) {
                        self.skip_ws();
                        if self.pos >= self.src.len() {
                            return Ok(());
                        }
                        self.statement(out)?;
                    }
                }
                _ => {
                    // Skip to the end of the statement.
                    self.pos = start;
                    self.skip_statement();
                }
            }
        }
    }

    /// Moves past the next `;` outside strings and parentheses (or to the end of the island).
    fn skip_statement(&mut self) {
        let bytes = self.src.as_bytes();
        let mut depth = 0i32;
        while self.pos < bytes.len() {
            match bytes[self.pos] {
                b'\'' | b'"' => {
                    let quote = bytes[self.pos];
                    self.pos += 1;
                    while self.pos < bytes.len() && bytes[self.pos] != quote {
                        if bytes[self.pos] == b'\\' {
                            self.pos += 1;
                        }
                        self.pos += 1;
                    }
                }
                b'(' => depth += 1,
                b')' => depth -= 1,
                b';' if depth <= 0 => {
                    self.pos += 1;
                    return;
                }
                _ => {}
            }
            self.pos += 1;
        }
    }

    /// `( … )` of an `if` that is not evaluated.
    fn skip_condition(&mut self) -> Result<bool, PhpError> {
        if !self.eat('(') {
            return self.err("missing ( after if");
        }
        self.skip_operand(true);
        if !self.eat(')') {
            return self.err("missing ) after condition");
        }
        Ok(false)
    }

    /// `( … )` of an `if`: its truth value.
    fn condition(&mut self) -> Result<bool, PhpError> {
        if !self.eat('(') {
            return self.err("missing ( after if");
        }
        let value = self.or_condition()?;
        if !self.eat(')') {
            return self.err("missing ) after condition");
        }
        Ok(value)
    }

    fn or_condition(&mut self) -> Result<bool, PhpError> {
        let mut value = self.and_condition()?;
        while self.eat_operator("||") {
            if value {
                // Short-circuit: the rest of the group is not evaluated.
                self.skip_operand(true);
                return Ok(true);
            }
            value = self.and_condition()?;
        }
        Ok(value)
    }

    fn and_condition(&mut self) -> Result<bool, PhpError> {
        let mut value = self.unary_condition()?;
        while self.eat_operator("&&") {
            if value {
                value = self.unary_condition()?;
            } else {
                self.skip_operand(false);
            }
        }
        Ok(value)
    }

    fn unary_condition(&mut self) -> Result<bool, PhpError> {
        if self.eat_operator("!") {
            return Ok(!self.unary_condition()?);
        }
        self.skip_ws();
        if self.rest().starts_with('(') {
            self.pos += 1;
            let value = self.or_condition()?;
            if !self.eat(')') {
                return self.err("missing ) in condition");
            }
            return Ok(value);
        }
        let left = self.expression()?;
        if self.eat_operator("===") {
            return Ok(left == self.expression()?);
        }
        if self.eat_operator("!==") {
            return Ok(left != self.expression()?);
        }
        // `(bool)` of a string.
        Ok(!(left.is_empty() || left == "0"))
    }

    fn eat_operator(&mut self, operator: &str) -> bool {
        self.skip_ws();
        if self.rest().starts_with(operator) && !(operator == "!" && self.rest().starts_with("!="))
        {
            self.pos += operator.len();
            true
        } else {
            false
        }
    }

    /// Skips an operand that short-circuiting leaves unevaluated: up to the next `&&`/`||` of the same level
    /// (`whole_group`: up to the closing parenthesis of the group).
    fn skip_operand(&mut self, whole_group: bool) {
        let bytes = self.src.as_bytes();
        let mut depth = 0i32;
        while self.pos < bytes.len() {
            match bytes[self.pos] {
                b'\'' | b'"' => {
                    let quote = bytes[self.pos];
                    self.pos += 1;
                    while self.pos < bytes.len() && bytes[self.pos] != quote {
                        if bytes[self.pos] == b'\\' {
                            self.pos += 1;
                        }
                        self.pos += 1;
                    }
                }
                b'(' | b'[' => depth += 1,
                b')' | b']' if depth == 0 => return,
                b')' | b']' => depth -= 1,
                b'&' | b'|'
                    if depth == 0
                        && !whole_group
                        && bytes.get(self.pos + 1) == Some(&bytes[self.pos]) =>
                {
                    return;
                }
                b':' | b';' if depth == 0 => return,
                _ => {}
            }
            self.pos += 1;
        }
    }

    fn expression(&mut self) -> Result<String, PhpError> {
        let mut text = self.term()?;
        while {
            self.skip_ws();
            self.rest().starts_with('.') && !self.rest().starts_with("..")
        } {
            self.pos += 1;
            text.push_str(&self.term()?);
        }
        Ok(text)
    }

    fn term(&mut self) -> Result<String, PhpError> {
        match self.call_or_literal()? {
            Value::Str(s) => Ok(s),
            Value::Printed(_) => Ok(String::new()),
        }
    }

    fn call_or_literal(&mut self) -> Result<Value, PhpError> {
        self.skip_ws();
        let rest = self.rest();
        if rest.starts_with('\'') || rest.starts_with('"') {
            return self.string_literal().map(Value::Str);
        }
        if rest.starts_with('$') {
            let Some(name) = self.variable_name() else {
                return self.err("unsupported variable");
            };
            return match self.vars.get(&name) {
                Some(value) => Ok(Value::Str(value.clone())),
                None => self.err(format!("undefined variable ${name}")),
            };
        }
        if rest.starts_with('(') {
            self.pos += 1;
            let v = self.expression()?;
            if !self.eat(')') {
                return self.err("missing ) in expression");
            }
            return Ok(Value::Str(v));
        }
        let Some(name) = self.identifier() else {
            return self.err(format!(
                "unsupported PHP expression: {}",
                self.rest().chars().take(30).collect::<String>()
            ));
        };
        if !self.eat('(') {
            return match name.as_str() {
                "true" | "TRUE" => Ok(Value::Str("1".into())),
                "false" | "FALSE" | "null" | "NULL" => Ok(Value::Str(String::new())),
                _ => self.err(format!("unsupported constant {name}")),
            };
        }
        let mut args = Vec::new();
        if !self.eat(')') {
            loop {
                args.push(self.expression()?);
                if self.eat(',') {
                    // trailing comma
                    if self.eat(')') {
                        break;
                    }
                    continue;
                }
                if !self.eat(')') {
                    return self.err("missing ) in function call");
                }
                break;
            }
        }
        self.apply(&name, &args)
    }

    fn string_literal(&mut self) -> Result<String, PhpError> {
        let quote = self.rest().chars().next().expect("quote");
        self.pos += 1;
        let mut out = String::new();
        let mut chars = self.rest().char_indices();
        let mut end = None;
        while let Some((i, c)) = chars.next() {
            if c == '\\' {
                let Some((_, next)) = chars.next() else { break };
                if quote == '\'' {
                    match next {
                        '\'' | '\\' => out.push(next),
                        other => {
                            out.push('\\');
                            out.push(other);
                        }
                    }
                } else {
                    match next {
                        'n' => out.push('\n'),
                        't' => out.push('\t'),
                        'r' => out.push('\r'),
                        '"' | '\\' | '$' => out.push(next),
                        other => {
                            out.push('\\');
                            out.push(other);
                        }
                    }
                }
            } else if c == quote {
                end = Some(i);
                break;
            } else if c == '$' && quote == '"' {
                return self.err("variable interpolation is not supported");
            } else {
                out.push(c);
            }
        }
        match end {
            Some(i) => {
                self.pos += i + 1;
                Ok(out)
            }
            None => self.err("unterminated string"),
        }
    }

    fn apply(&mut self, name: &str, args: &[String]) -> Result<Value, PhpError> {
        let arg = |i: usize| args.get(i).map(String::as_str).unwrap_or("");
        let host = self.host;
        let string = |s: String| Ok(Value::Str(s));
        match name {
            "__" | "_e" | "esc_html__" | "esc_html_e" | "esc_attr__" | "esc_attr_e" => {
                let text = host.translate(arg(0), None, arg(1));
                let value = match name {
                    "esc_html__" | "esc_html_e" => esc_html(&text),
                    "esc_attr__" | "esc_attr_e" => esc_attr(&text),
                    _ => text,
                };
                if name.ends_with("_e") {
                    Ok(Value::Printed(value))
                } else {
                    string(value)
                }
            }
            "_x" | "_ex" | "esc_html_x" | "esc_attr_x" => {
                let text = host.translate(arg(0), Some(arg(1)), arg(2));
                let value = match name {
                    "esc_html_x" => esc_html(&text),
                    "esc_attr_x" => esc_attr(&text),
                    _ => text,
                };
                if name == "_ex" {
                    Ok(Value::Printed(value))
                } else {
                    string(value)
                }
            }
            "esc_url" | "esc_url_raw" => string(esc_url(arg(0))),
            "esc_html" => string(esc_html(arg(0))),
            "esc_attr" => string(esc_attr(arg(0))),
            "wp_kses_post" => string(rustpress_core::kses::kses_post(arg(0))),
            "wp_kses_data" => string(rustpress_core::kses::kses_data(arg(0))),
            "trim" | "strval" => string(arg(0).to_owned()),
            "strtolower" => string(arg(0).to_lowercase()),
            "strtoupper" => string(arg(0).to_uppercase()),
            "get_template_directory_uri" | "get_parent_theme_file_uri_base" => {
                string(host.template_directory_uri())
            }
            "get_stylesheet_directory_uri" => string(host.stylesheet_directory_uri()),
            "get_theme_file_uri" | "get_parent_theme_file_uri" => {
                let base = if name == "get_parent_theme_file_uri" {
                    host.template_directory_uri()
                } else {
                    host.stylesheet_directory_uri()
                };
                let path = arg(0);
                string(if path.is_empty() {
                    base
                } else {
                    format!("{base}/{}", path.trim_start_matches('/'))
                })
            }
            "has_custom_logo" => string(if host.has_custom_logo() {
                "1".into()
            } else {
                String::new()
            }),
            // Patterns are rendered for the website (the REST API does not render them for the editor here).
            "is_admin" => string(String::new()),
            "defined" if arg(0) == "REST_REQUEST" => string(String::new()),
            "home_url" => string(host.home_url(arg(0))),
            "site_url" => string(host.site_url(arg(0))),
            // WordPress sets PHP's default time zone to UTC, so `date()` is `gmdate()` (frost/footer-default uses
            // `gmdate( 'Y' )`).
            "gmdate" | "date" => {
                let timestamp = args
                    .get(1)
                    .and_then(|t| t.trim().parse().ok())
                    .unwrap_or_else(|| host.now());
                let moment = chrono::DateTime::from_timestamp(timestamp, 0)
                    .unwrap_or_default()
                    .fixed_offset();
                string(rustpress_core::datetime::php_date(
                    arg(0),
                    &moment,
                    "UTC",
                    "UTC",
                    false,
                ))
            }
            "sprintf" | "printf" => {
                let formatted = php_sprintf(arg(0), &args[1.min(args.len())..]);
                if name == "printf" {
                    Ok(Value::Printed(formatted))
                } else {
                    string(formatted)
                }
            }
            other => self.err(format!("unsupported PHP function {other}()")),
        }
    }
}

enum Value {
    Str(String),
    /// Output already produced by an `*_e` function or `printf`.
    Printed(String),
}

/// `sprintf` with `%s`, `%d`, `%1$s` and `%%`.
fn php_sprintf(format: &str, args: &[String]) -> String {
    let mut out = String::new();
    let mut chars = format.chars().peekable();
    let mut next_arg = 0;
    while let Some(c) = chars.next() {
        if c != '%' {
            out.push(c);
            continue;
        }
        match chars.peek() {
            Some('%') => {
                chars.next();
                out.push('%');
            }
            Some(d) if d.is_ascii_digit() => {
                let mut number = String::new();
                while let Some(d) = chars.peek().filter(|d| d.is_ascii_digit()) {
                    number.push(*d);
                    chars.next();
                }
                if chars.peek() == Some(&'$') {
                    chars.next();
                    chars.next();
                    let index: usize = number.parse().unwrap_or(1);
                    out.push_str(
                        args.get(index.saturating_sub(1))
                            .map(String::as_str)
                            .unwrap_or(""),
                    );
                }
            }
            Some(_) => {
                chars.next();
                out.push_str(args.get(next_arg).map(String::as_str).unwrap_or(""));
                next_arg += 1;
            }
            None => out.push('%'),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Host;
    impl PhpHost for Host {
        fn template_directory_uri(&self) -> String {
            "http://x/wp-content/themes/t".into()
        }
        fn stylesheet_directory_uri(&self) -> String {
            "http://x/wp-content/themes/t".into()
        }
        fn home_url(&self, path: &str) -> String {
            format!("http://x/{}", path.trim_start_matches('/'))
        }
        fn site_url(&self, path: &str) -> String {
            format!("http://x/{}", path.trim_start_matches('/'))
        }
    }

    #[test]
    fn gmdate_formats_the_current_time_in_utc() {
        struct Fixed;
        impl PhpHost for Fixed {
            fn template_directory_uri(&self) -> String {
                String::new()
            }
            fn stylesheet_directory_uri(&self) -> String {
                String::new()
            }
            fn home_url(&self, _: &str) -> String {
                String::new()
            }
            fn site_url(&self, _: &str) -> String {
                String::new()
            }
            fn now(&self) -> i64 {
                1_798_761_599 // 2026-12-31 23:59:59 UTC
            }
        }
        let src = "<p>&copy; <?php echo esc_html( gmdate( 'Y' ) ); ?> <?php echo date( 'Y-m-d H:i' ); ?></p>";
        assert_eq!(
            render(src, &Fixed).unwrap(),
            "<p>&copy; 2026 2026-12-31 23:59</p>"
        );
    }

    fn run(src: &str) -> String {
        render(src, &Host).unwrap_or_else(|e| panic!("{e}"))
    }

    #[test]
    fn html_without_php_is_unchanged() {
        assert_eq!(run("<p>hi</p>\n"), "<p>hi</p>\n");
    }

    #[test]
    fn the_file_header_block_produces_no_output() {
        let src = "<?php\n/**\n * Title: X\n * Slug: t/x\n */\n\n?>\n<!-- wp:group /-->\n";
        assert_eq!(run(src), "<!-- wp:group /-->\n");
    }

    #[test]
    fn translation_helpers_escape_correctly() {
        assert_eq!(
            run("<p><?php esc_html_e( 'Tom & \"Jerry\"', 'td' ); ?></p>"),
            "<p>Tom &amp; &quot;Jerry&quot;</p>"
        );
        assert_eq!(
            run("<i alt=\"<?php echo esc_attr__( 'a\"b', 'td' ); ?>\">"),
            "<i alt=\"a&quot;b\">"
        );
        assert_eq!(
            run("<?php echo esc_html_x( 'Search', 'Search form label.', 'td' ); ?>"),
            "Search"
        );
        assert_eq!(
            run("<?php echo esc_attr_x( 'Type here...', 'placeholder', 'td' ); ?>"),
            "Type here..."
        );
        assert_eq!(run("<?= __( 'Raw & text', 'td' ) ?>"), "Raw & text");
    }

    #[test]
    fn escaped_quotes_inside_php_strings() {
        assert_eq!(
            run("<?php echo esc_html_x( 'doesn\\'t exist', '404', 'td' ); ?>"),
            "doesn&#039;t exist"
        );
    }

    #[test]
    fn uri_helpers() {
        assert_eq!(
            run("<img src=\"<?php echo esc_url( get_template_directory_uri() ); ?>/a.webp\"/>"),
            "<img src=\"http://x/wp-content/themes/t/a.webp\"/>"
        );
        assert_eq!(
            run("<?php echo esc_url( get_theme_file_uri( 'assets/b.png' ) ); ?>"),
            "http://x/wp-content/themes/t/assets/b.png"
        );
        assert_eq!(
            run("<?php echo esc_url( home_url( '/' ) ); ?>"),
            "http://x/"
        );
    }

    #[test]
    fn printf_with_concatenation_and_comments() {
        let src = "<p>\n<?php\nprintf(\n\t/* translators: %s: link */\n\tesc_html__( 'Designed with %s', 'td' ),\n\t'<a href=\"' . esc_url( __( 'https://wordpress.org', 'td' ) ) . '\" rel=\"nofollow\">WordPress</a>'\n);\n?>\n</p>";
        assert_eq!(
            run(src),
            "<p>\nDesigned with <a href=\"https://wordpress.org\" rel=\"nofollow\">WordPress</a></p>"
        );
    }

    #[test]
    fn variables_survive_between_islands() {
        let src = "<?php $link = '<a>' . esc_html__( 'WP', 'td' ) . '</a>'; ?>x<?php echo sprintf( esc_html__( 'Designed with %1$s', 'td' ), $link ); ?>";
        assert_eq!(run(src), "xDesigned with <a>WP</a>");
    }

    #[test]
    fn alternative_if_syntax() {
        // Bluehost Blueprint's site headers: without a logo the site title.
        let src = "<div>\n<?php\n$has_logo = has_custom_logo();\nif ( is_admin() || ( defined( 'REST_REQUEST' ) && REST_REQUEST && isset( $_GET['context'] ) && 'edit' === sanitize_text_field( wp_unslash( $_GET['context'] ) ) ) ) : // phpcs:ignore WordPress.Security.NonceVerification.Recommended\n\t?>\n\t<!-- wp:site-logo /-->\n<?php elseif ( $has_logo ) : ?>\n\t<!-- wp:site-logo /-->\n<?php else : ?>\n\t<!-- wp:site-title /-->\n<?php endif; ?>\n\n<!-- wp:navigation /--></div>";
        assert_eq!(
            run(src),
            "<div>\n\t<!-- wp:site-title /-->\n\n<!-- wp:navigation /--></div>"
        );
        assert_eq!(
            run(
                "<?php if ( ! false && ( 'a' === 'a' ) ) : ?>y<?php if ( true ) : ?>z<?php endif; ?><?php else : ?>n<?php endif; ?>"
            ),
            "yz"
        );
        assert_eq!(
            run(
                "<?php if ( false ) : ?>a<?php if ( mystery() ) : ?>b<?php endif; ?><?php elseif ( '0' ) : ?>c<?php else : echo 'd'; ?>e<?php endif; ?>"
            ),
            "de"
        );
        assert!(render("<?php if ( true ) : ?>a", &Host).is_err());
    }

    #[test]
    fn sprintf_positions() {
        assert_eq!(
            php_sprintf("%2$s-%1$s %% %s", &["a".into(), "b".into()]),
            "b-a % a"
        );
    }

    #[test]
    fn unsupported_code_is_an_error() {
        assert!(render("<?php if ( $x ) : ?>a<?php endif; ?>", &Host).is_err());
        assert!(render("<?php echo $foo; ?>", &Host).is_err());
        assert!(render("<?php $a += 1; ?>", &Host).is_err());
        assert!(render("<?php echo mystery(); ?>", &Host).is_err());
    }

    #[test]
    fn close_tag_in_a_string_does_not_end_the_block() {
        assert_eq!(run("<?php echo '?>'; ?>x"), "?>x");
    }
}
