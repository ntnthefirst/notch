use super::*;

const CONFIG: &str = "model = \"gpt-5\"\napproval_policy = \"on-request\"\n\n[mcp_servers.docs]\ncommand = \"docs-server\"\n\n[profiles.fast]\nmodel = \"small\"\n";

const TOP: &str = "# Added by Notch. Unlinking in Notch removes these lines again.\nnotify = [\"C:\\\\Program Files\\\\Notch\\\\notch.exe\", \"--hook\", \"codex-notify\"]\n# End of what Notch added.\n";
const END: &str = "# Added by Notch. Unlinking in Notch removes these lines again.\n[mcp_servers.notch]\ncommand = \"C:\\\\Program Files\\\\Notch\\\\notch.exe\"\nargs = [\"--mcp\"]\ntool_timeout_sec = 960\n# End of what Notch added.\n";

fn with_config(label: &str, config: &str) -> (Fixture, PathBuf) {
    let fixture = Fixture::new(label);
    let file = fixture.servers(Tool::Codex);
    fs::write(&file, config).unwrap();
    (fixture, file)
}

#[test]
fn linking_codex_adds_two_blocks_around_the_users_own_settings() {
    let (fixture, file) = with_config("link-codex", CONFIG);
    assert_eq!(fixture.link(Tool::Codex), Ok(Linked::Full));
    assert_eq!(read(&file), format!("{TOP}\n{CONFIG}\n{END}"));
    let backup = file.with_file_name(format!("config.toml.notch-backup-{STAMP}"));
    assert_eq!(read(&backup), CONFIG);

    assert_eq!(fixture.unlink(Tool::Codex), Ok(Unlinked::Done));
    assert_eq!(read(&file), CONFIG);
    assert!(!is_linked(Tool::Codex, &fixture.records()));
}

#[test]
fn a_fresh_codex_without_settings_gets_a_file_with_only_the_blocks() {
    let fixture = Fixture::new("link-codex-fresh");
    let file = fixture.servers(Tool::Codex);
    assert!(!file.exists());
    assert_eq!(fixture.link(Tool::Codex), Ok(Linked::Full));
    assert_eq!(read(&file), format!("{TOP}{END}"));
    assert_eq!(fixture.unlink(Tool::Codex), Ok(Unlinked::Done));
    // The file was made here, but it is the tool's now: it stays.
    assert_eq!(read(&file), "");
    assert_eq!(fixture.names_beside(&file).len(), 2);
}

#[test]
fn a_notify_program_of_the_users_own_is_left_in_charge() {
    let config = format!("notify = [\"python\", \"ping.py\"]\n{CONFIG}");
    let (fixture, file) = with_config("link-codex-notify", &config);
    assert_eq!(fixture.link(Tool::Codex), Ok(Linked::WithoutHooks));
    assert_eq!(read(&file), format!("{config}\n{END}"));
    assert_eq!(fixture.unlink(Tool::Codex), Ok(Unlinked::Done));
    assert_eq!(read(&file), config);
}

#[test]
fn a_server_named_notch_that_is_not_ours_is_left_alone() {
    for theirs in [
        "[mcp_servers.notch]\ncommand = \"x\"\n",
        "[mcp_servers]\nnotch = { command = \"x\" }\n",
        "mcp_servers = { notch = { command = \"x\" } }\n",
    ] {
        let (fixture, file) = with_config("link-codex-occupied", theirs);
        assert_eq!(
            fixture.link(Tool::Codex),
            Err(LinkError::Occupied),
            "{theirs}"
        );
        assert_eq!(read(&file), theirs);
        assert_eq!(fixture.names_beside(&file), ["config.toml"]);
        assert!(!is_linked(Tool::Codex, &fixture.records()));
    }
}

#[test]
fn settings_that_end_in_the_middle_of_a_text_are_not_added_to() {
    for broken in ["banner = \"\"\"\nnever closed\n", "banner = '''\n"] {
        let (fixture, file) = with_config("link-codex-open", broken);
        assert_eq!(fixture.link(Tool::Codex), Err(LinkError::Unreadable));
        assert_eq!(read(&file), broken);
    }
    let (fixture, file) = with_config("link-codex-binary", "");
    fs::write(&file, b"model = \"\xff\"\n").unwrap();
    assert_eq!(fixture.link(Tool::Codex), Err(LinkError::Unreadable));
    assert_eq!(fs::read(&file).unwrap(), b"model = \"\xff\"\n");
}

#[test]
fn windows_line_ends_and_a_byte_order_mark_are_kept() {
    let config = format!("\u{feff}{}", CONFIG.replace('\n', "\r\n"));
    let (fixture, file) = with_config("link-codex-crlf", &config);
    assert_eq!(fixture.link(Tool::Codex), Ok(Linked::Full));
    let linked = read(&file);
    assert!(linked.starts_with("\u{feff}# Added by Notch."));
    assert!(!linked.replace("\r\n", "").contains('\n'));
    assert_eq!(fixture.unlink(Tool::Codex), Ok(Unlinked::Done));
    assert_eq!(read(&file), config);
}

#[test]
fn a_table_the_user_built_on_is_theirs_and_the_rest_still_goes() {
    let (fixture, file) = with_config("link-codex-edited", CONFIG);
    fixture.link(Tool::Codex).unwrap();
    let edited = format!("{}env = {{ DEBUG = \"1\" }}\n", read(&file));
    fs::write(&file, &edited).unwrap();
    assert_eq!(fixture.unlink(Tool::Codex), Ok(Unlinked::Partly));
    assert_eq!(
        read(&file),
        format!("{CONFIG}\n{END}env = {{ DEBUG = \"1\" }}\n")
    );
}

#[test]
fn a_path_with_quotes_in_it_cannot_break_out_of_its_string() {
    let fixture = Fixture::new("link-codex-quotes");
    let exe = Path::new("C:\\odd \"name\" [x]\\notch.exe");
    let places = fixture.places(Tool::Codex);
    assert_eq!(
        link(Tool::Codex, &places, exe, None, &fixture.records(), NOW),
        Ok(Linked::Full)
    );
    let linked = read(&places.servers);
    assert!(linked.contains(r#"command = "C:\\odd \"name\" [x]\\notch.exe""#));
    assert!(!toml::ends_inside_text(&linked));
    assert_eq!(fixture.unlink(Tool::Codex), Ok(Unlinked::Done));
    assert_eq!(read(&places.servers), "");
}
