//! Words that programming languages and shells reserve.

/// Words that open a statement in many languages. Most are also everyday
/// English, so one of them at the start of a line is only a hint.
const KEYWORDS: &[&str] = &[
    "return", "if", "for", "while", "else", "elif", "switch", "case", "break", "continue", "throw",
    "raise", "await", "yield", "echo", "print", "void", "int", "float", "double", "bool", "char",
    "string", "new", "delete", "try", "catch", "do", "match", "loop", "with", "pass", "del",
    "assert", "lambda", "local", "typedef", "def", "class", "except", "finally",
];

/// Words that stand in front of a declaration.
const MODIFIERS: &[&str] = &[
    "pub",
    "pub(crate)",
    "async",
    "export",
    "default",
    "public",
    "private",
    "protected",
    "static",
    "final",
    "abstract",
    "unsafe",
    "inline",
    "virtual",
    "override",
    "extern",
];

/// Keywords whose line ends in a colon in Python.
const BLOCK_OPENERS: &[&str] = &[
    "if", "for", "while", "with", "else", "elif", "try", "except", "finally", "def", "class",
    "match", "case",
];

/// Tools whose names are not ordinary words.
const SURE_COMMANDS: &[&str] = &[
    "git", "npm", "npx", "pnpm", "yarn", "cargo", "rustup", "rustc", "pip", "pip3", "python3",
    "docker", "kubectl", "wget", "sudo", "apt", "apt-get", "brew", "winget", "choco", "dotnet",
    "ssh", "scp", "chmod", "chown", "mkdir", "grep", "awk", "cmake", "mvn", "gradle", "javac",
    "gcc", "clang", "pwsh", "ls", "cd",
];

/// Tools whose names are also ordinary words: they count only with a flag
/// behind them, as in `make -j8`.
const WORD_COMMANDS: &[&str] = &[
    "make", "go", "cat", "echo", "tar", "sed", "curl", "python", "node", "java", "find", "sort",
    "kill", "touch", "rm", "cp", "mv",
];

/// Lines for the C preprocessor.
const DIRECTIVES: &[&str] = &[
    "#include", "#define", "#ifdef", "#ifndef", "#endif", "#pragma", "#import", "#undef",
];

const SQL_VERBS: &[&str] = &[
    "select", "insert", "update", "delete", "create", "alter", "drop",
];

/// Words that follow an SQL verb somewhere in its statement.
const SQL_WORDS: &[&str] = &[
    "from", "into", "set", "table", "where", "values", "index", "database", "view",
];

/// Words that start a later line of an SQL statement.
const SQL_CLAUSES: &[&str] = &[
    "FROM", "WHERE", "JOIN", "LEFT", "INNER", "GROUP", "ORDER", "HAVING", "LIMIT", "VALUES", "AND",
    "OR", "SET", "ON",
];

pub(super) fn is_keyword(word: &str) -> bool {
    KEYWORDS.contains(&word)
}

pub(super) fn is_modifier(word: &str) -> bool {
    MODIFIERS.contains(&word)
}

pub(super) fn is_block_opener(word: &str) -> bool {
    BLOCK_OPENERS.contains(&word)
}

pub(super) fn is_sure_command(word: &str) -> bool {
    SURE_COMMANDS.contains(&word)
}

pub(super) fn is_word_command(word: &str) -> bool {
    WORD_COMMANDS.contains(&word)
}

pub(super) fn is_directive(word: &str) -> bool {
    DIRECTIVES.contains(&word)
}

/// An SQL verb, written all in capitals or all in lower case.
pub(super) fn is_sql_verb(word: &str) -> bool {
    let shouted = word.bytes().all(|byte| byte.is_ascii_uppercase());
    let lowered = word.to_ascii_lowercase();
    (shouted || word == lowered) && SQL_VERBS.contains(&lowered.as_str())
}

pub(super) fn is_shouted_sql_verb(word: &str) -> bool {
    SQL_VERBS
        .iter()
        .any(|verb| verb.eq_ignore_ascii_case(word) && word.bytes().all(|b| b.is_ascii_uppercase()))
}

/// Whether the rest of a statement holds a word that belongs with an SQL
/// verb.
pub(super) fn has_sql_word(rest: &str) -> bool {
    rest.split_whitespace()
        .any(|word| SQL_WORDS.contains(&word.to_ascii_lowercase().as_str()))
}

pub(super) fn is_sql_clause(word: &str) -> bool {
    SQL_CLAUSES.contains(&word)
}
