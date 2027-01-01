//! The clients that said hello, each with the state of its protocol.

use crate::ipc::Request;
use crate::mcp::rpc::Id;
use crate::mcp::server::{Server, Step};
use crate::theme::mcp_http::SESSIONS_MAX;

struct Session {
    name: String,
    server: Server,
    /// The questions that are with the user: our number for the wait, and
    /// the client's for the request.
    open: Vec<(u64, Id)>,
    used: u64,
}

#[derive(Default)]
pub(super) struct Sessions {
    list: Vec<Session>,
    /// Counts up with every use, to know who was quiet longest.
    uses: u64,
    last_wait: u64,
}

impl Sessions {
    /// Lets a client in under `name`. Gives the goodbye of the client that
    /// had to make room, when one had to.
    pub(super) fn open(&mut self, name: String, server: Server) -> Option<Request> {
        let goodbye = if self.list.len() >= SESSIONS_MAX {
            self.make_room()
        } else {
            None
        };
        self.uses += 1;
        self.list.push(Session {
            name,
            server,
            open: Vec::new(),
            used: self.uses,
        });
        goodbye
    }

    /// The quietest client leaves, one that waits for the user last of all.
    fn make_room(&mut self) -> Option<Request> {
        let at = (0..self.list.len()).min_by_key(|&at| {
            let session = &self.list[at];
            (!session.open.is_empty(), session.used)
        })?;
        self.list.remove(at).server.goodbye()
    }

    /// Hands a message to the client's side of the protocol. Nothing when
    /// no such client is known.
    pub(super) fn hear(&mut self, name: &str, message: &str) -> Option<Step> {
        self.uses += 1;
        let used = self.uses;
        let session = self.find(name)?;
        session.used = used;
        Some(match session.server.handle_line(message) {
            // Whoever waits for this answer notices that it is gone.
            Step::Cancelled(id) => {
                session.open.retain(|(_, open)| *open != id);
                Step::Silent
            }
            step => step,
        })
    }

    /// A question of this client is with the user now.
    pub(super) fn wait(&mut self, name: &str, id: Id) -> Option<u64> {
        self.last_wait += 1;
        let number = self.last_wait;
        self.find(name)?.open.push((number, id));
        Some(number)
    }

    /// Whether the client still wants the answer of this wait.
    pub(super) fn is_wanted(&self, wait: u64) -> bool {
        self.list
            .iter()
            .any(|session| session.open.iter().any(|(number, _)| *number == wait))
    }

    pub(super) fn end_wait(&mut self, wait: u64) {
        for session in &mut self.list {
            session.open.retain(|(number, _)| *number != wait);
        }
    }

    /// The client is done. Nothing when it is not known; otherwise what to
    /// tell the panel, if anything.
    pub(super) fn close(&mut self, name: &str) -> Option<Option<Request>> {
        let at = self.list.iter().position(|session| session.name == name)?;
        Some(self.list.remove(at).server.goodbye())
    }

    /// Everybody leaves. Gives what to tell the panel.
    pub(super) fn close_all(&mut self) -> Vec<Request> {
        self.list
            .drain(..)
            .filter_map(|session| session.server.goodbye())
            .collect()
    }

    fn find(&mut self, name: &str) -> Option<&mut Session> {
        self.list.iter_mut().find(|session| session.name == name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::json::Value;

    const HELLO: &str = r#"{"jsonrpc":"2.0","id":1,"method":"initialize",
        "params":{"protocolVersion":"2025-11-25","clientInfo":{"name":"claude-code"}}}"#;

    fn client(number: usize) -> Server {
        let mut server = Server::new(format!("http-{number}"), String::new());
        assert!(matches!(server.handle_line(HELLO), Step::Reply(_)));
        server
    }

    fn id(number: i64) -> Id {
        let text = format!(r#"{{"jsonrpc":"2.0","id":{number},"method":"ping"}}"#);
        match crate::mcp::rpc::read(&text) {
            crate::mcp::rpc::Incoming::Request { id, .. } => id,
            other => panic!("{other:?}"),
        }
    }

    fn leaving(request: Option<Request>) -> String {
        match request {
            Some(Request::Bye { client }) => client.id,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_client_is_heard_under_its_own_name_only() {
        let mut sessions = Sessions::default();
        assert!(sessions.open("a".to_owned(), client(1)).is_none());
        let ping = r#"{"jsonrpc":"2.0","id":7,"method":"ping"}"#;
        let Some(Step::Reply(line)) = sessions.hear("a", ping) else {
            panic!("a ping is answered");
        };
        let answer = crate::json::parse(&line).unwrap();
        assert_eq!(answer.get("id").and_then(Value::as_i64), Some(7));
        assert!(sessions.hear("b", ping).is_none());
        assert_eq!(leaving(sessions.close("a").unwrap()), "http-1");
        assert!(sessions.close("a").is_none());
        assert!(sessions.hear("a", ping).is_none());
    }

    #[test]
    fn a_cancelled_or_ended_wait_is_no_longer_wanted() {
        let mut sessions = Sessions::default();
        sessions.open("a".to_owned(), client(1));
        let (first, second) = (
            sessions.wait("a", id(4)).unwrap(),
            sessions.wait("a", id(5)).unwrap(),
        );
        let cancel = r#"{"jsonrpc":"2.0","method":"notifications/cancelled",
            "params":{"requestId":4}}"#;
        assert!(matches!(sessions.hear("a", cancel), Some(Step::Silent)));
        assert!(!sessions.is_wanted(first));
        assert!(sessions.is_wanted(second));
        sessions.end_wait(second);
        assert!(!sessions.is_wanted(second));
        assert!(sessions.wait("gone", id(6)).is_none());
    }

    #[test]
    fn the_quietest_client_makes_room_but_not_one_that_waits() {
        let mut sessions = Sessions::default();
        for number in 0..SESSIONS_MAX {
            assert!(sessions.open(number.to_string(), client(number)).is_none());
        }
        sessions.wait("0", id(1));
        let ping = r#"{"jsonrpc":"2.0","id":7,"method":"ping"}"#;
        sessions.hear("1", ping);
        let left = sessions.open("new".to_owned(), client(99));
        assert_eq!(leaving(left), "http-2");
        assert_eq!(sessions.close_all().len(), SESSIONS_MAX);
        assert!(sessions.close_all().is_empty());
    }
}
