//! Short notices a tool sends with `notify`, such as "the build is done".
//! They live in memory, a few at a time, and go away by themselves.

use std::collections::VecDeque;

use super::Client;
use crate::ai::{Tool, text};
use crate::theme::ai as limits;

/// A notice as the panel shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NoticeView {
    pub id: u64,
    pub tool: Option<Tool>,
    pub project: String,
    pub title: String,
    /// May be empty.
    pub body: String,
    pub age_ms: u64,
}

#[derive(Clone, Debug)]
struct Notice {
    id: u64,
    client: String,
    tool: Option<Tool>,
    project: String,
    title: String,
    body: String,
    at_ms: u64,
}

impl Notice {
    const fn is_fresh(&self, now_ms: u64) -> bool {
        now_ms < self.at_ms.saturating_add(limits::NOTICE_EXPIRY_MS)
    }
}

#[derive(Clone, Debug, Default)]
pub(super) struct Notices {
    list: VecDeque<Notice>,
    last_id: u64,
}

impl Notices {
    /// Keeps a notice and gives back its number. A notice without a title
    /// says nothing and is not kept.
    pub(super) fn add(
        &mut self,
        client: &Client,
        title: &str,
        body: &str,
        now_ms: u64,
    ) -> Option<u64> {
        let client_id = text::id(&client.id)?;
        let title = text::clip(title, limits::NOTICE_TITLE_MAX_CHARS);
        if title.is_empty() {
            return None;
        }
        if self.list.len() >= limits::NOTICES_MAX {
            self.list.pop_front();
        }
        self.last_id += 1;
        self.list.push_back(Notice {
            id: self.last_id,
            client: client_id.to_owned(),
            tool: client.tool,
            project: text::project_name(&client.cwd),
            title,
            body: text::clip(body, limits::NOTICE_BODY_MAX_CHARS),
            at_ms: now_ms,
        });
        Some(self.last_id)
    }

    /// Takes a notice away. Gives back the client that sent it.
    pub(super) fn dismiss(&mut self, id: u64) -> Option<String> {
        let index = self.list.iter().position(|notice| notice.id == id)?;
        self.list.remove(index).map(|notice| notice.client)
    }

    pub(super) fn expire(&mut self, now_ms: u64) {
        self.list.retain(|notice| notice.is_fresh(now_ms));
    }

    /// The notices that still count, newest first.
    pub(super) fn views(&self, now_ms: u64) -> Vec<NoticeView> {
        self.list
            .iter()
            .rev()
            .filter(|notice| notice.is_fresh(now_ms))
            .map(|notice| NoticeView {
                id: notice.id,
                tool: notice.tool,
                project: notice.project.clone(),
                title: notice.title.clone(),
                body: notice.body.clone(),
                age_ms: now_ms.saturating_sub(notice.at_ms),
            })
            .collect()
    }
}
