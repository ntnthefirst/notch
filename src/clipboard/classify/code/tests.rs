use super::*;

const RUST: &str = r#"fn main() {
    let names = vec!["Ada", "Linus"];
    for name in &names {
        println!("Hello, {name}!");
    }
}"#;

const PYTHON: &str = r#"import os
import sys

def greet(name):
    print(f"Hello, {name}")

greet("world")"#;

const PYTHON_CLASS: &str = r#"class Greeter:
    def __init__(self, name):
        self.name = name

    def greet(self):
        return f"Hello, {self.name}!""#;

const PYTHON_WITH_COMMENTS: &str = r#"# compute the total of all items
total = sum(items)
# print it
print(total)"#;

const JAVASCRIPT: &str = r#"const items = [1, 2, 3];
const doubled = items.map((item) => item * 2);
console.log(doubled);"#;

const TYPESCRIPT: &str = r#"export interface User {
  id: number;
  name: string;
}

export const byId = (users: User[], id: number): User | undefined =>
  users.find((user) => user.id === id);"#;

const C: &str = r#"#include <stdio.h>

int main(void) {
    printf("Hello, world!\n");
    return 0;
}"#;

const JAVA: &str = r#"public class Main {
    public static void main(String[] args) {
        System.out.println("Hello");
    }
}"#;

const GO: &str = "package main\n\nimport \"fmt\"\n\nfunc main() {\n\tfmt.Println(\"Hello\")\n}";

const SQL: &str = "SELECT name, email\nFROM users\nWHERE age >= 18\nORDER BY name;";

const HTML: &str = r#"<ul class="menu">
  <li><a href="/home">Home</a></li>
  <li><a href="/about">About</a></li>
</ul>"#;

const CSS: &str = ".button {\n  color: red;\n  padding: 4px 8px;\n}";

const JSON: &str = "{\n  \"name\": \"notch\",\n  \"version\": \"0.1.0\",\n  \"private\": true\n}";

const SHELL: &str =
    "#!/bin/bash\nset -e\ncd \"$HOME/projects\"\ngit pull --rebase\ncargo build --release";

const POWERSHELL: &str =
    "$files = Get-ChildItem -Recurse\nforeach ($file in $files) {\n    Write-Output $file.Name\n}";

const UNICODE_CODE: &str = "let gr\u{fc}\u{df}e = \"Gr\u{fc}\u{df} dich\";\nlet \u{540d}\u{524d} = \"\u{592a}\u{90ce}\";\nprintln!(\"{gr\u{fc}\u{df}e}, {\u{540d}\u{524d}}\");";

const ENGLISH_MAIL: &str = "Hi Sarah,\n\nThanks for the update. I'll review the document tomorrow and get back to you by Friday; let me know if anything changes.\n\nBest,\nTom";

const DUTCH_MAIL: &str = "Hallo Jan,\n\nKan je morgen (rond 14u) even bellen? Ik heb een vraag over de offerte; het gaat om de prijs van optie B.\n\nGroeten,\nPiet";

const DUTCH_LIST: &str =
    "Boodschappen:\n- melk\n- brood (volkoren)\n- 6 eieren\n- kaas; liefst jong\n- appels;";

const INDENTED_LIST: &str = "We hebben nodig:\n    - appels;\n    - peren;\n    - bananen.";

const DUTCH_STEPS: &str =
    "1. Open Instellingen -> Privacy\n2. Klik op 'Wissen'\n3. Bevestig met OK";

const AGENDA: &str =
    "Agenda:\n09:00 - Welkom\n09:15 - Cijfers Q3 (Jan)\n10:00 - Pauze\n10:15 - Vragen";

const LOWERCASE_CHAT: &str =
    "if you can, call me\nfor now, nothing else is needed\nreturn the keys when you're done";

const ENGLISH_PARAGRAPH: &str = "The function(s) of the committee (see appendix) are: advise, review; and report.\nMembers meet twice a year, in March and in October.\nAnyone may attend; only members vote.";

const DUTCH_PARAGRAPH: &str = "De vergadering van dinsdag is verplaatst naar donderdag.\nWie niet kan komen, laat dat v\u{f3}\u{f3}r woensdag weten (per mail of telefoon).\nDe agenda volgt later; de notulen van vorige keer staan al online.";

const MARKDOWN_NOTE: &str = "# Plan voor het weekend\n\nZaterdag gaan we naar de markt.\nZondag blijven we thuis: lezen, koken en *niets* doen.\n\n## Niet vergeten\n\nParaplu meenemen!";

const QUOTED_REPLY: &str = "> Kan je de cijfers nog eens doorsturen?\n> Ik vind ze niet meer terug.\n\nNatuurlijk, ze zitten in de bijlage.";

const NOTE_WITH_ONE_COMMAND: &str = "Ik krijg het project niet gebouwd.\nAls ik dit uitvoer, loopt het vast:\ncargo build --release\nWeet jij wat er mis kan zijn?\nIk heb al opnieuw opgestart en alles opnieuw gedownload.";

const POEM: &str = "    Twee wegen splitsten in een geel bos,\n    en ik, ik kon ze niet beide gaan;\n    lang bleef ik staan.";

const SEMICOLON_DATA: &str = "naam;leeftijd;stad;\nJan;30;Leuven;\nPiet;25;Gent;\nAn;41;Brugge;";

const KEY_VALUE_NOTES: &str = "naam = Jan\nleeftijd = 30\nstad = Leuven";

const HOMEWORK: &str = "3x + 2 = 11\n3x = 9\nx = 3";

const LOG_LINES: &str = "2026-12-29 14:30:00 [INFO] Server started (port 8080)\n2026-12-29 14:30:02 [WARN] Slow request: 1200 ms\n2026-12-29 14:30:05 [INFO] Done";

const FORMAL_ENGLISH: &str = "Dear all,\n\nPlease find attached (1) the report; (2) the budget; and (3) the slides.\nComments are welcome until Friday.\n\nKind regards,\nAnna";

const DOTENV: &str = "API_URL=https://example.com\nDB_HOST=localhost\nMAX_RETRIES=3";

#[test]
fn real_snippets_are_code() {
    for (language, snippet) in [
        ("Rust", RUST),
        ("Python", PYTHON),
        ("Python class", PYTHON_CLASS),
        ("Python with comments", PYTHON_WITH_COMMENTS),
        ("JavaScript", JAVASCRIPT),
        ("TypeScript", TYPESCRIPT),
        ("C", C),
        ("Java", JAVA),
        ("Go", GO),
        ("SQL", SQL),
        ("HTML", HTML),
        ("CSS", CSS),
        ("JSON", JSON),
        ("shell", SHELL),
        ("PowerShell", POWERSHELL),
        ("names outside ASCII", UNICODE_CODE),
        ("an environment file", DOTENV),
    ] {
        assert!(is_code(snippet), "{language} should be code");
    }
}

#[test]
fn ordinary_prose_is_not_code() {
    for (kind, text) in [
        ("an English mail", ENGLISH_MAIL),
        ("a Dutch mail", DUTCH_MAIL),
        ("a shopping list", DUTCH_LIST),
        ("an indented list", INDENTED_LIST),
        ("numbered steps", DUTCH_STEPS),
        ("an agenda", AGENDA),
        ("lower-case chat", LOWERCASE_CHAT),
        ("an English paragraph", ENGLISH_PARAGRAPH),
        ("a Dutch paragraph", DUTCH_PARAGRAPH),
        ("a note with headings", MARKDOWN_NOTE),
        ("a quoted reply", QUOTED_REPLY),
        ("a note with one command", NOTE_WITH_ONE_COMMAND),
        ("a poem", POEM),
        ("data with semicolons", SEMICOLON_DATA),
        ("notes with equals signs", KEY_VALUE_NOTES),
        ("homework", HOMEWORK),
        ("log lines", LOG_LINES),
        ("a formal English mail", FORMAL_ENGLISH),
    ] {
        assert!(!is_code(text), "{kind} should not be code");
    }
}

#[test]
fn clear_single_lines_are_code() {
    let lines = [
        "const x = 5;",
        "let x = 5",
        "int count = 0;",
        "x += 1;",
        "print(\"Hello, world!\")",
        "console.log(x);",
        "print(total)",
        "arr.map(x => x * 2)",
        "x = [i**2 for i in range(10)]",
        "def foo():",
        "class Foo:",
        "fn main() {",
        "function add(a, b) { return a + b; }",
        "if (x > 0) { return 1; }",
        "for (int i = 0; i < n; i++) {",
        "import React from 'react';",
        "from os import path",
        "use std::collections::HashMap;",
        "#include <stdio.h>",
        "#!/usr/bin/env python3",
        "std::vector<int> v = {1, 2, 3};",
        "SELECT * FROM users WHERE id = 5;",
        "SELECT COUNT(*) FROM orders",
        "select * from users;",
        "<div class=\"x\">Hello</div>",
        "{\"name\": \"Jan\", \"age\": 30}",
        "git commit -m \"fix typo\"",
        "cargo build --release",
        "ls -la",
        "pip install -r requirements.txt",
        "docker run -it --rm ubuntu bash",
        "curl -L https://example.com/install.sh",
        "$ npm install",
        "Get-ChildItem -Recurse | Where-Object { $_.Length -gt 1MB }",
        "document.getElementById(\"app\").innerHTML = \"x\";",
        "let \u{540d}\u{524d} = \"\u{592a}\u{90ce}\";",
    ];
    let missed: Vec<&str> = lines.into_iter().filter(|line| !is_code(line)).collect();
    assert!(missed.is_empty(), "not seen as code: {missed:#?}");
}

#[test]
fn single_lines_with_one_code_like_mark_stay_text() {
    let lines = [
        "",
        "Hello, world!",
        "Let me know if x = 5 works for you",
        "for example (see below);",
        "I think foo(bar) is wrong",
        "Meeting @ 14:00 -> room B",
        "a + b = c",
        "x = 5",
        "a == b",
        "2 * (3 + 4) = 14",
        "Prijs: \u{20ac}12,50 (incl. btw)",
        "Beste {naam},",
        "{naam}",
        "<naam>",
        "<jan@example.com>",
        "<3 you",
        "key: value",
        "TODO: buy milk; call mom;",
        "C:\\Users\\jan\\my_file.txt",
        "git is geweldig",
        "select one from the list",
        "update the table before lunch",
        "make it work",
        "go home",
        "import taxes",
        "class dismissed",
        "use it wisely",
        "let me know",
        "return to sender",
        "print this page",
        "naam(optioneel)",
        "de functie(s) van het comit\u{e9}",
        "f(x) = 2x + 1",
        "+32 (0)470 12 34 56",
        "=====",
        "-----",
        "}",
        "();",
        ":-)",
        "#hashtag",
        "# Heading",
        "@jan kan je dit bekijken?",
        "100% zeker; 0% twijfel",
        "len(s)",
        "git status",
        "npm install react",
    ];
    let wrong: Vec<&str> = lines.into_iter().filter(|line| is_code(line)).collect();
    assert!(wrong.is_empty(), "wrongly seen as code: {wrong:#?}");
}

#[test]
fn text_from_other_scripts_is_not_code() {
    for text in [
        "\u{3053}\u{3093}\u{306b}\u{3061}\u{306f}\u{4e16}\u{754c}",
        "\u{41f}\u{440}\u{438}\u{432}\u{435}\u{442}, \u{43c}\u{438}\u{440}!\n\u{41a}\u{430}\u{43a} \u{434}\u{435}\u{43b}\u{430}?",
        "\u{645}\u{631}\u{62d}\u{628}\u{627} \u{628}\u{627}\u{644}\u{639}\u{627}\u{644}\u{645}",
        "caf\u{e9} cr\u{e8}me; \u{e7}a va?\nna\u{ef}ve r\u{e9}sum\u{e9}; d\u{e9}j\u{e0} vu.",
        "\u{1f600} \u{1f44d}\u{1f3fd} (\u{1f389})",
        "e\u{301}te\u{301} = \u{e9}t\u{e9}",
    ] {
        assert!(!is_code(text), "{text}");
    }
}

#[test]
fn only_the_first_lines_of_a_long_text_are_read() {
    let prose_then_code = format!(
        "{}{}",
        "Dit is een gewone zin over niets.\n".repeat(CODE_SCAN_LINES),
        "let x = 1;\n".repeat(CODE_SCAN_LINES * 10)
    );
    assert!(!is_code(&prose_then_code));
    let code = "let x = 1;\n".repeat(CODE_SCAN_LINES * 10);
    assert!(is_code(&code));
}

#[test]
fn blank_lines_and_line_endings_do_not_matter() {
    let windows = RUST.replace('\n', "\r\n\r\n");
    assert!(is_code(&windows));
    assert!(!is_code("\r\n\r\n   \r\n"));
}
