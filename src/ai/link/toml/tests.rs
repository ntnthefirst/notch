use super::*;

const CONFIG: &str = "model = \"gpt-5\"\napproval_policy = \"on-request\"\n\n[mcp_servers.docs]\ncommand = \"docs-server\"\n\n[profiles.fast]\nmodel = \"small\"\n";
const TOP: &str = "# Notch\nnotify = [\"notch.exe\"]\n";
const END: &str = "# Notch\n[mcp_servers.notch]\ncommand = \"notch.exe\"\n# End\n";

#[test]
fn a_key_is_seen_in_every_spelling() {
    for text in [
        "notify = [\"x\"]",
        "a = 1\nnotify=[\"x\"]\n",
        "\tnotify\t= 1",
        "\"notify\" = 1",
        "'notify' = 1",
        "notify.sound = true",
        "[tui]\n  notify = true\r\n",
    ] {
        assert!(has_key(text, "notify"), "{text}");
    }
    for text in [
        "",
        CONFIG,
        "notifications = true",
        "# notify = 1",
        "x = \"notify = 1\"",
        "args = [\n  \"notify\",\n]",
        "[notify]\nsound = true",
        "tui.notify = true",
    ] {
        assert!(!has_key(text, "notify"), "{text}");
    }
}

#[test]
fn a_table_is_seen_in_every_spelling() {
    for text in [
        "[mcp_servers.notch]",
        "a = 1\n  [mcp_servers.notch]  # mine\n",
        "[ mcp_servers . notch ]",
        "[mcp_servers.\"notch\"]",
        "['mcp_servers'.notch]",
        "[mcp_servers.notch.env]",
        "[[mcp_servers.notch]]",
        "mcp_servers = { notch = { command = \"x\" } }",
        "mcp_servers.notch.command = \"x\"",
        "mcp_servers.other.command = \"x\"",
        "\"mcp_servers\" = {}",
        "[mcp_servers]\nnotch = { command = \"x\" }",
        "[mcp_servers]\nother = {}\n\"notch\".command = \"x\"",
    ] {
        assert!(has_table(text, "mcp_servers", "notch"), "{text}");
    }
    for text in [
        "",
        CONFIG,
        "[mcp_servers.notch2]",
        "[mcp_servers.other]\nnotch = 1",
        "[other.mcp_servers.notch]",
        "[mcp_servers]\nx = 1",
        "# [mcp_servers.notch]",
        "x = \"[mcp_servers.notch]\"",
        "mcp_servers_old = {}",
    ] {
        assert!(!has_table(text, "mcp_servers", "notch"), "{text}");
    }
}

#[test]
fn a_text_that_is_still_open_at_the_end_is_noticed() {
    for text in [
        "a = \"\"\"\nstill open",
        "a = '''\nstill open \"\"\" not the end",
        "a = \"\"\"\nescaped \\\"\"\" still open",
        "x = 1\n# fine\nb = '''\n",
    ] {
        assert!(ends_inside_text(text), "{text}");
    }
    for text in [
        "",
        CONFIG,
        "a = \"\"\"\nclosed\n\"\"\"\n",
        "a = '''\nclosed\n'''\nb = 1",
        "# a comment with \"\"\" in it\nb = 1",
        "a = \"one line with ''' in it\"\n",
        "a = 'one line with \"\"\" in it'\n",
        "a = \"not closed on this line\nb = 1\n",
        "a = \"\"\nb = ''\n",
        "path = 'C:\\'\nb = 1\n",
        "a = \"caf\u{e9} \\\\\"\n",
    ] {
        assert!(!ends_inside_text(text), "{text}");
    }
}

#[test]
fn text_is_quoted_so_that_it_reads_back_the_same() {
    assert_eq!(
        quoted(r"C:\Users\Jan de Vries\notch.exe"),
        r#""C:\\Users\\Jan de Vries\\notch.exe""#
    );
    assert_eq!(
        quoted("say \"hi\"\n\t\u{7f}"),
        r#""say \"hi\"\u000A\u0009\u007F""#
    );
    assert_eq!(quoted("caf\u{e9}"), "\"caf\u{e9}\"");
    assert_eq!(quoted(""), "\"\"");
}

#[test]
fn blocks_go_before_and_after_everything_and_nothing_else_changes() {
    let (text, pieces) = add(CONFIG, Some(TOP), Some(END));
    assert_eq!(text, format!("{TOP}\n{CONFIG}\n{END}"));
    assert_eq!(pieces, [format!("{TOP}\n"), format!("\n{END}")]);

    let (text, pieces) = add("", Some(TOP), Some(END));
    assert_eq!(text, format!("{TOP}{END}"));
    assert_eq!(pieces, [TOP, END]);

    let (text, pieces) = add("a = 1", None, Some(END));
    assert_eq!(text, format!("a = 1\n\n{END}"));
    assert_eq!(pieces, [format!("\n\n{END}")]);

    let (text, pieces) = add(CONFIG, Some(TOP), None);
    assert_eq!(text, format!("{TOP}\n{CONFIG}"));
    assert_eq!(pieces.len(), 1);
}

#[test]
fn a_byte_order_mark_stays_first_and_line_ends_follow_the_file() {
    let config = format!("\u{feff}{}", CONFIG.replace('\n', "\r\n"));
    assert_eq!(line_end(&config), "\r\n");
    assert_eq!(line_end(CONFIG), "\n");
    let top = TOP.replace('\n', "\r\n");
    let (text, pieces) = add(&config, Some(&top), None);
    assert!(text.starts_with("\u{feff}# Notch\r\nnotify"));
    assert!(!text.replace("\r\n", "").contains('\n'));
    assert_eq!(remove(&text, &pieces).text, config);
}

#[test]
fn what_was_added_comes_out_again_and_leaves_the_file_as_it_was() {
    for original in [CONFIG, "", "a = 1", "a = 1\n", "\n\n# only comments\n\n"] {
        for (top, end) in [(Some(TOP), Some(END)), (None, Some(END)), (Some(TOP), None)] {
            let (text, pieces) = add(original, top, end);
            let removed = remove(&text, &pieces);
            assert_eq!(removed.text, original);
            assert_eq!(removed.removed, pieces.len());
            assert_eq!(removed.kept, 0);
        }
    }
}

#[test]
fn edits_around_the_blocks_survive_the_removal() {
    let (text, pieces) = add(CONFIG, Some(TOP), Some(END));
    let edited = text.replace("gpt-5", "gpt-6") + "\n[later]\nx = 1\n";
    let removed = remove(&edited, &pieces);
    assert_eq!(
        removed.text,
        CONFIG.replace("gpt-5", "gpt-6") + "\n[later]\nx = 1\n"
    );
    assert_eq!((removed.removed, removed.kept), (2, 0));
}

#[test]
fn a_block_the_owner_changed_stays() {
    let (text, pieces) = add(CONFIG, Some(TOP), Some(END));
    let edited = text.replace("command = \"notch.exe\"", "command = \"other.exe\"");
    let removed = remove(&edited, &pieces);
    assert!(removed.text.contains("[mcp_servers.notch]"));
    assert!(!removed.text.contains("notify"));
    assert_eq!((removed.removed, removed.kept), (1, 0));

    // Gone already: nothing to do, nothing kept.
    let removed = remove(CONFIG, &pieces);
    assert_eq!(removed.text, CONFIG);
    assert_eq!((removed.removed, removed.kept), (0, 0));

    // There twice: no telling which one is ours.
    let twice = format!("{text}{}", pieces[1]);
    let removed = remove(&twice, &pieces[1..]);
    assert_eq!(removed.text, twice);
    assert_eq!((removed.removed, removed.kept), (0, 1));
}

#[test]
fn a_table_the_owner_built_on_stays_whole() {
    let (text, pieces) = add(CONFIG, None, Some(END));
    for added in [
        "env = { A = \"1\" }\n",
        "\n# mine\nstartup_timeout_sec = 20\n",
    ] {
        let edited = format!("{text}{added}");
        let removed = remove(&edited, &pieces);
        assert_eq!(removed.text, edited);
        assert_eq!((removed.removed, removed.kept), (0, 1));
    }
    // A new table after it stands on its own.
    for added in [
        "[next]\nx = 1\n",
        "\n# note\n\n[[items]]\n",
        "# only a comment\n",
    ] {
        let edited = format!("{text}{added}");
        let removed = remove(&edited, &pieces);
        assert_eq!(removed.text, format!("{CONFIG}{added}"));
    }
}
