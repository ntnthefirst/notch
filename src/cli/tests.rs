use super::*;

fn parse_strs(args: &[&str]) -> Result<Invocation, CliError> {
    parse(args.iter().map(OsString::from))
}

#[test]
fn no_arguments_runs_the_panel() {
    let invocation = parse_strs(&[]).unwrap();
    assert_eq!(invocation.command, Command::Run);
}

#[test]
fn unknown_options_are_reported_by_name() {
    let error = parse_strs(&["--nope"]).unwrap_err();
    assert_eq!(error, CliError::UnknownOption("--nope".into()));
    assert_eq!(error.sentence(Lang::Nl), "Onbekende optie: --nope");
    assert_eq!(error.sentence(Lang::En), "Unknown option: --nope");
}

#[test]
fn mcp_starts_the_server_for_ai_tools() {
    assert_eq!(parse_strs(&["--mcp"]).unwrap().command, Command::Mcp);
    assert!(!is_hook(&[OsString::from("--mcp")]));
}

#[test]
fn hook_takes_the_event_it_reports() {
    for event in HookEvent::ALL {
        let invocation = parse_strs(&["--hook", event.code()]).unwrap();
        let expected = Command::Hook {
            event,
            payload: None,
        };
        assert_eq!(invocation.command, expected);
    }
    assert_eq!(
        parse_strs(&["--hook"]).unwrap_err(),
        CliError::MissingValue("--hook".into())
    );
    assert_eq!(
        parse_strs(&["--hook", "coffee-break"]).unwrap_err(),
        CliError::UnknownOption("--hook coffee-break".into())
    );
}

#[test]
fn only_the_hook_of_codex_takes_its_payload_as_an_argument() {
    let payload = r#"{"type":"agent-turn-complete"}"#;
    let invocation = parse_strs(&["--hook", "codex-notify", payload]).unwrap();
    assert_eq!(
        invocation.command,
        Command::Hook {
            event: HookEvent::CodexNotify,
            payload: Some(payload.to_owned()),
        }
    );
    assert_eq!(
        parse_strs(&["--hook", "stop", payload]).unwrap_err(),
        CliError::UnknownOption(payload.into())
    );
}

#[test]
fn a_hook_is_recognised_before_anything_is_parsed() {
    let args = |words: &[&str]| words.iter().map(OsString::from).collect::<Vec<_>>();
    assert!(is_hook(&args(&["--hook", "stop"])));
    assert!(is_hook(&args(&["--nonsense", "--hook"])));
    assert!(!is_hook(&args(&[])));
    assert!(!is_hook(&args(&["--hooks", "hook", "-hook"])));
}

#[cfg(not(feature = "dev"))]
#[test]
fn release_builds_do_not_know_the_test_profile() {
    let error = parse_strs(&["--test-profile", "x"]).unwrap_err();
    assert_eq!(error, CliError::UnknownOption("--test-profile".into()));
}

#[cfg(feature = "dev")]
mod dev {
    use super::*;

    #[test]
    fn test_profile_takes_a_folder() {
        let invocation = parse_strs(&["--test-profile", "some dir"]).unwrap();
        assert_eq!(invocation.command, Command::Run);
        assert_eq!(invocation.test_profile, Some(PathBuf::from("some dir")));
    }

    #[test]
    fn render_takes_the_folder_for_the_images() {
        let invocation = parse_strs(&["--render", "target/scenes"]).unwrap();
        assert_eq!(
            invocation.command,
            Command::Dev(DevCommand::Render(PathBuf::from("target/scenes")))
        );
        assert_eq!(
            parse_strs(&["--render"]).unwrap_err(),
            CliError::MissingValue("--render".into())
        );
    }

    #[test]
    fn logo_takes_the_folder_to_write() {
        let invocation = parse_strs(&["--logo", "assets/logo"]).unwrap();
        assert_eq!(
            invocation.command,
            Command::Dev(DevCommand::Logo(PathBuf::from("assets/logo")))
        );
        assert_eq!(
            parse_strs(&["--logo"]).unwrap_err(),
            CliError::MissingValue("--logo".into())
        );
    }

    #[test]
    fn compare_takes_the_folder_to_read_and_the_folder_to_write() {
        let invocation = parse_strs(&["--compare", "drawings", "target/sheets"]).unwrap();
        assert_eq!(
            invocation.command,
            Command::Dev(DevCommand::Compare {
                from: PathBuf::from("drawings"),
                to: PathBuf::from("target/sheets"),
            })
        );
        assert_eq!(
            parse_strs(&["--compare", "drawings"]).unwrap_err(),
            CliError::MissingValue("--compare".into())
        );
    }

    #[test]
    fn report_takes_a_file_and_keeps_the_test_profile() {
        let invocation = parse_strs(&["--test-profile", "p", "--report", "r.txt"]).unwrap();
        assert_eq!(
            invocation.command,
            Command::Dev(DevCommand::Report(PathBuf::from("r.txt")))
        );
        assert_eq!(invocation.test_profile, Some(PathBuf::from("p")));
    }

    #[test]
    fn the_measuring_commands_take_the_file_for_their_numbers() {
        let stress = parse_strs(&["--stress", "target/stress.txt"]).unwrap();
        assert_eq!(
            stress.command,
            Command::Dev(DevCommand::Stress(PathBuf::from("target/stress.txt")))
        );
        let idle = parse_strs(&["--idle-cost", "target/idle.txt"]).unwrap();
        assert_eq!(
            idle.command,
            Command::Dev(DevCommand::IdleCost(PathBuf::from("target/idle.txt")))
        );
        for option in ["--stress", "--idle-cost"] {
            assert_eq!(
                parse_strs(&[option]).unwrap_err(),
                CliError::MissingValue(option.into())
            );
        }
    }

    #[test]
    fn idle_is_a_command_without_a_value() {
        let invocation = parse_strs(&["--idle"]).unwrap();
        assert_eq!(invocation.command, Command::Dev(DevCommand::Idle));
    }

    #[test]
    fn a_test_profile_stays_hidden_unless_asked_otherwise() {
        let hidden = parse_strs(&["--test-profile", "p"]).unwrap();
        assert!(!hidden.allow_visible);
        let visible = parse_strs(&["--test-profile", "p", "--allow-visible"]).unwrap();
        assert!(visible.allow_visible);
        assert_eq!(visible.command, Command::Run);
    }

    #[test]
    fn the_last_command_wins() {
        let invocation = parse_strs(&["--idle", "--render", "out"]).unwrap();
        assert_eq!(
            invocation.command,
            Command::Dev(DevCommand::Render(PathBuf::from("out")))
        );
    }

    #[test]
    fn an_option_without_its_value_is_an_error() {
        let error = parse_strs(&["--test-profile"]).unwrap_err();
        assert_eq!(error, CliError::MissingValue("--test-profile".into()));
        assert_eq!(
            error.sentence(Lang::Nl),
            "Deze optie mist een waarde: --test-profile"
        );
    }
}
