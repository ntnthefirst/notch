//! Points for one line: how much it looks like code.

use super::words;

/// A mark that prose also has now and then.
const WEAK: u32 = 1;
/// A mark that prose hardly ever has.
const STRONG: u32 = 2;
/// A mark that settles a single line by itself.
const DECISIVE: u32 = 3;

const BRACKETS: &str = "{}[]();,";
const OPERATORS: [&str; 12] = [
    "==", "!=", "<=", ">=", "&&", "||", "=>", "->", "::", "+=", "-=", ":=",
];
/// Characters that code is dense with. The semicolon is left out: data
/// separated by semicolons is full of them too.
const DENSE_MARKS: &str = "{}[]()=<>|&*+";
const MIN_DENSE_MARKS: usize = 3;
/// Share of a line's characters that must be such marks, in percent.
const DENSE_SHARE: usize = 15;
/// Longest bracketed word ending that is grammar, not a call: `boek(en)`.
const MAX_WORD_ENDING: usize = 3;
/// Words that may stand left of an assignment: `let mut x`.
const MAX_TARGET_WORDS: usize = 3;

/// The points of one line. `in_block` says the line is one of several, so
/// that its indentation means something.
pub(super) fn points(line: &str, in_block: bool) -> u32 {
    let text = line.trim();
    if text.is_empty() || is_list_item(text) || is_rule(text) {
        return 0;
    }
    if text.chars().all(|c| BRACKETS.contains(c)) {
        // A closing brace on its own line is code, but no more than that
        // can be said of it.
        return STRONG;
    }
    let indented = in_block && (line.starts_with("  ") || line.starts_with('\t'));
    let hints = [
        text.ends_with(';'),
        OPERATORS.iter().any(|operator| text.contains(operator)),
        has_assignment(text),
        has_snake_case(text),
        is_dense(text),
        indented,
    ];
    let weak = hints.iter().filter(|&&found| found).count() as u32 * WEAK;
    structure(text) + declaration(text) + command(text) + call(text) + weak
}

/// A bullet or a numbered item: `- milk`, `2. eggs`, `3) flour`.
fn is_list_item(text: &str) -> bool {
    let digits = text.bytes().take_while(u8::is_ascii_digit).count();
    let numbered =
        digits > 0 && (text[digits..].starts_with(". ") || text[digits..].starts_with(") "));
    numbered
        || ["- ", "* ", "+ ", "\u{2022} ", "\u{2013} "]
            .iter()
            .any(|bullet| text.starts_with(bullet))
}

/// A line of one repeated mark, as drawn under a heading: `=====`.
fn is_rule(text: &str) -> bool {
    let mut chars = text.chars();
    let first = chars.next();
    text.len() > 1
        && first.is_some_and(|first| {
            !first.is_alphanumeric() && !BRACKETS.contains(first) && chars.all(|c| c == first)
        })
}

/// Braces, tags, comments and other marks of structure.
fn structure(text: &str) -> u32 {
    let mut points = 0;
    let closes_block = ["}", "};", "},"].iter().any(|end| text.ends_with(end));
    if text.starts_with("{\"") && text.ends_with('}') && text.contains("\":") {
        points += DECISIVE;
    } else if text.ends_with('{') || text.starts_with('}') || (text.contains('{') && closes_block) {
        points += STRONG;
    }
    let comment_start = ["//", "/*", "<!--"]
        .iter()
        .any(|start| text.starts_with(start));
    if comment_start || text.ends_with("*/") {
        points += STRONG;
    }
    if is_tag_line(text) {
        points += STRONG;
    }
    if has_closing_tag(text) {
        points += STRONG;
    }
    if is_json_member(text) {
        points += STRONG;
    }
    let first = text.split_whitespace().next().unwrap_or(text);
    if text.starts_with("#!") || words::is_directive(first) {
        points += DECISIVE;
    }
    points
}

/// `<div class="x">`, `</p>`, `<!DOCTYPE html>`: a tag from start to end.
fn is_tag_line(text: &str) -> bool {
    let Some(rest) = text.strip_prefix('<') else {
        return false;
    };
    let rest = rest.strip_prefix(['/', '!', '?']).unwrap_or(rest);
    let name = tag_name_length(rest);
    name > 0 && text.ends_with('>') && rest[name..].starts_with([' ', '>', '/'])
}

fn has_closing_tag(text: &str) -> bool {
    text.match_indices("</").any(|(at, mark)| {
        let rest = &text[at + mark.len()..];
        let name = tag_name_length(rest);
        name > 0 && rest[name..].starts_with('>')
    })
}

fn tag_name_length(text: &str) -> usize {
    if !text.starts_with(|c: char| c.is_ascii_alphabetic()) {
        return 0;
    }
    text.bytes()
        .take_while(|byte| byte.is_ascii_alphanumeric() || *byte == b'-')
        .count()
}

/// `"name": "value"`, a member of a JSON object on its own line.
fn is_json_member(text: &str) -> bool {
    text.strip_prefix('"')
        .and_then(|rest| rest.split_once('"'))
        .is_some_and(|(key, after)| !key.is_empty() && after.trim_start().starts_with(':'))
}

fn split_word(text: &str) -> (&str, &str) {
    match text.split_once(char::is_whitespace) {
        Some((head, rest)) => (head, rest.trim_start()),
        None => (text, ""),
    }
}

/// How many bytes at the start of `text` form a name.
fn name_length(text: &str) -> usize {
    if !text.starts_with(|c: char| c.is_alphabetic() || c == '_') {
        return 0;
    }
    text.char_indices()
        .find(|&(_, c)| !c.is_alphanumeric() && c != '_')
        .map_or(text.len(), |(at, _)| at)
}

/// Declarations, imports and other statements that start with a keyword.
fn declaration(text: &str) -> u32 {
    let (mut head, mut rest) = split_word(text);
    let mut modified = false;
    while words::is_modifier(head) && !rest.is_empty() {
        (head, rest) = split_word(rest);
        modified = true;
    }
    let named = name_length(rest);
    let after_name = rest[named..].trim_start();
    let points = match head {
        "fn" | "def" | "func" | "function" | "sub"
            if named > 0 && after_name.starts_with(['(', '<']) =>
        {
            STRONG
        }
        "class" | "struct" | "enum" | "interface" | "trait" | "impl" | "namespace"
            if named > 0 && is_type_header(after_name) =>
        {
            STRONG
        }
        "let" | "const" | "var" | "val" if is_binding(rest) => STRONG,
        "import" => import(rest),
        "from" if rest.contains(" import ") => DECISIVE,
        "use" | "using" if rest.contains("::") || is_path_statement(rest) => STRONG,
        "else:" | "try:" | "finally:" | "except:" if rest.is_empty() => STRONG,
        "elif" | "except" if text.ends_with(':') => STRONG,
        _ if words::is_sql_verb(head) && words::has_sql_word(rest) => {
            // Capitals are how SQL is written; lower case is how people
            // say "select one from the list".
            if head.starts_with(|c: char| c.is_ascii_uppercase()) {
                DECISIVE
            } else {
                STRONG
            }
        }
        _ if words::is_sql_clause(head) || words::is_shouted_sql_verb(head) => WEAK,
        _ => 0,
    };
    let keyword = &head[..name_length(head)];
    let opens_block = words::is_block_opener(keyword) && text.ends_with(':');
    let hinted = points == 0 && (modified || words::is_keyword(keyword));
    points + u32::from(hinted) * WEAK + u32::from(opens_block) * WEAK
}

/// What may follow the name of a type: nothing, or the start of a body,
/// a parameter list or a parent.
fn is_type_header(after_name: &str) -> bool {
    after_name.is_empty()
        || after_name.starts_with(['{', ':', '(', '<'])
        || ["extends ", "implements ", "for ", "where "]
            .iter()
            .any(|word| after_name.starts_with(word))
}

/// `x = 1`, `x: i32 = 1`, `mut x = 1`, `{ a, b } = pair`.
fn is_binding(rest: &str) -> bool {
    let rest = rest.strip_prefix("mut ").unwrap_or(rest);
    let named = name_length(rest);
    let follows = rest[named..].trim_start();
    (named > 0 && follows.starts_with(['=', ':', ';']))
        || (rest.starts_with(['{', '(', '[']) && rest.contains('='))
}

fn import(rest: &str) -> u32 {
    let quoted = rest.contains('"') || rest.contains('\'');
    let (path, alias) = match rest.trim_end_matches(';').split_once(" as ") {
        Some((path, alias)) => (path, Some(alias)),
        None => (rest.trim_end_matches(';'), None),
    };
    let alias_fits = alias.is_none_or(|alias| name_length(alias) == alias.len());
    if rest.contains(" from ") && quoted {
        DECISIVE
    } else if rest.starts_with(['{', '*', '"', '\'', '<']) || (is_path(path) && alias_fits) {
        STRONG
    } else {
        0
    }
}

/// A path with a semicolon behind it: `std::io;`, `System.Text;`.
fn is_path_statement(rest: &str) -> bool {
    rest.strip_suffix(';').is_some_and(is_path)
}

/// One unbroken path of names: `std::io`, `os.path`, `App\Models\User`.
fn is_path(text: &str) -> bool {
    name_length(text) > 0
        && text
            .chars()
            .all(|c| c.is_alphanumeric() || "_.:/\\*{}-".contains(c))
}

/// A shell command: a known tool, a flag, or a prompt in front.
fn command(text: &str) -> u32 {
    let (prompted, text) = match text.strip_prefix("$ ") {
        Some(rest) => (true, rest.trim_start()),
        None => (false, text),
    };
    let mut words = text.split_whitespace();
    let Some(first) = words.next() else {
        return 0;
    };
    let flagged = words.any(|word| {
        let name = word.trim_start_matches('-');
        name.len() < word.len() && name.starts_with(|c: char| c.is_ascii_alphabetic())
    });
    let known = words::is_sure_command(first)
        || (flagged && (words::is_word_command(first) || is_cmdlet(first)));
    let prompted = prompted && first.starts_with(|c: char| c.is_ascii_lowercase());
    u32::from(prompted) * STRONG + u32::from(known) * STRONG + u32::from(known && flagged) * WEAK
}

/// A PowerShell command: `Get-ChildItem`, a verb and a noun in capitals.
fn is_cmdlet(word: &str) -> bool {
    word.split_once('-').is_some_and(|(verb, noun)| {
        let capitalised = |part: &str| {
            part.starts_with(|c: char| c.is_ascii_uppercase())
                && part.len() > 1
                && part.bytes().all(|byte| byte.is_ascii_alphabetic())
        };
        capitalised(verb) && capitalised(noun)
    })
}

/// A call such as `print("hi")`: a name with a bracket right behind it.
/// More points when the name is reached through a dot, when the argument
/// is a string, and when the call is all the line holds.
fn call(text: &str) -> u32 {
    for (open, _) in text.match_indices('(') {
        let before = &text[..open];
        let name_start = before
            .char_indices()
            .rev()
            .take_while(|&(_, c)| c.is_alphanumeric() || c == '_')
            .last()
            .map_or(open, |(at, _)| at);
        let name = &before[name_start..];
        let Some(close) = text[open..].find(')') else {
            continue;
        };
        let inside = &text[open + 1..open + close];
        let word_ending = !inside.is_empty()
            && inside.chars().count() <= MAX_WORD_ENDING
            && inside.chars().all(char::is_lowercase);
        let dotted = before[..name_start].ends_with(['.', ':']);
        if name.chars().count() < 2 || name_length(name) == 0 || (word_ending && !dotted) {
            continue;
        }
        let string_argument = inside.starts_with(['"', '\'']) || inside.starts_with("f\"");
        let whole_line =
            !before.contains(char::is_whitespace) && (text.ends_with(')') || text.ends_with(");"));
        return WEAK
            + u32::from(dotted) * WEAK
            + u32::from(string_argument) * WEAK
            + u32::from(whole_line) * WEAK;
    }
    0
}

/// `total = 5`, `self.name = name`, `count += 1`: one `=` with a target on
/// its left that is a name, not a sum.
fn has_assignment(text: &str) -> bool {
    let Some((left, right)) = text.split_once('=') else {
        return false;
    };
    if right.starts_with(['=', '>']) || left.ends_with(['<', '>', '!']) || right.trim().is_empty() {
        return false;
    }
    let left = left
        .trim_end()
        .trim_end_matches(['+', '-', '*', '/', ':', '|', '&'])
        .trim_end();
    let words: Vec<&str> = left.split_whitespace().collect();
    let is_target = |word: &&str| {
        word.chars()
            .all(|c| c.is_alphanumeric() || "_.[]\"'():*&<>$".contains(c))
    };
    let named = words
        .last()
        .is_some_and(|last| last.chars().any(|c| c.is_alphabetic() || c == '_'));
    named && words.len() <= MAX_TARGET_WORDS && words.iter().all(is_target)
}

/// A name with an underscore inside, such as `max_size`.
fn has_snake_case(text: &str) -> bool {
    let chars: Vec<char> = text.chars().collect();
    chars.windows(3).any(|window| {
        window[1] == '_' && window[0].is_alphanumeric() && window[2].is_alphanumeric()
    })
}

fn is_dense(text: &str) -> bool {
    let solid = text.chars().filter(|c| !c.is_whitespace()).count();
    let marks = text.chars().filter(|&c| DENSE_MARKS.contains(c)).count();
    marks >= MIN_DENSE_MARKS && marks * 100 >= solid * DENSE_SHARE
}
