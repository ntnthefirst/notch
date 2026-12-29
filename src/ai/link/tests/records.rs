use super::*;

#[test]
fn a_record_that_cannot_be_read_stops_everything() {
    let fixture = Fixture::new("link-bad-record");
    fixture
        .records()
        .write("ai-links.json", b"{ damaged")
        .unwrap();
    for tool in Tool::ALL {
        assert_eq!(fixture.link(tool), Err(LinkError::Record));
        assert_eq!(fixture.unlink(tool), Err(LinkError::Record));
        assert!(!is_linked(tool, &fixture.records()));
    }
    assert_eq!(read(&fixture.servers(Tool::ClaudeCode)), CLAUDE_JSON);
    assert_eq!(
        fixture.records().read("ai-links.json").unwrap().unwrap(),
        b"{ damaged"
    );
}

#[test]
fn links_to_different_tools_do_not_touch_each_other() {
    let fixture = Fixture::new("link-several");
    for tool in Tool::ALL {
        assert_eq!(fixture.link(tool), Ok(Linked::Full), "{tool:?}");
    }
    assert_eq!(fixture.unlink(Tool::ClaudeDesktop), Ok(Unlinked::Done));
    assert!(is_linked(Tool::ClaudeCode, &fixture.records()));
    assert!(is_linked(Tool::Codex, &fixture.records()));
    assert!(
        parsed(&fixture.servers(Tool::ClaudeCode))
            .lookup("mcpServers.notch")
            .is_some()
    );
    assert_eq!(fixture.unlink(Tool::Codex), Ok(Unlinked::Done));
    assert_eq!(fixture.unlink(Tool::ClaudeCode), Ok(Unlinked::Done));
    assert_eq!(read(&fixture.servers(Tool::ClaudeCode)), CLAUDE_JSON);
}

#[test]
fn every_outcome_has_a_sentence() {
    let texts = [
        Linked::Full.text(),
        Linked::WithoutHooks.text(),
        Unlinked::Done.text(),
        Unlinked::Partly.text(),
        Unlinked::Nothing.text(),
        LinkError::Missing.text(),
        LinkError::AlreadyLinked.text(),
        LinkError::Occupied.text(),
        LinkError::Unreadable.text(),
        LinkError::Changed.text(),
        LinkError::Write.text(),
        LinkError::Record.text(),
    ];
    for (at, text) in texts.iter().enumerate() {
        assert!(!texts[..at].contains(text), "{text:?} is used twice");
    }
}
