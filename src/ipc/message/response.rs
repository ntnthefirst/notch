//! Responses as JSON.

use super::Response;
use super::fields::{self, KIND, envelope};
use crate::ai::hub::{Batch, Event, EventKind, NoAnswer, Outcome};
use crate::json::{Object, Value};

const QUESTION: &str = "question";
const NOTICE: &str = "notice";
const STATE: &str = "state";
const INDEX: &str = "index";
const OPTION: &str = "option";
const REASON: &str = "reason";
const TYPE: &str = "type";
const FILES: &str = "files";

pub(super) fn encode(response: &Response) -> Object {
    match response {
        Response::Done => envelope("done"),
        Response::Shown { notice } => {
            let mut message = envelope("shown");
            message.insert(NOTICE, *notice);
            message
        }
        Response::Asked { question } => {
            let mut message = envelope("asked");
            message.insert(QUESTION, *question);
            message
        }
        Response::Outcome(outcome) => {
            let mut message = envelope("outcome");
            put_outcome(&mut message, outcome);
            message
        }
        Response::Widgets(names) => {
            let mut message = envelope("widgets");
            message.insert("ids", fields::list(names));
            message
        }
        Response::Events(batch) => {
            let mut message = envelope("events");
            message.insert("missed", batch.missed);
            let events: Vec<Value> = batch.events.iter().map(event_to_json).collect();
            message.insert("events", events);
            message
        }
        Response::Taken { files } => {
            let mut message = envelope("taken");
            message.insert(FILES, *files);
            message
        }
        Response::Refused(why) => {
            let mut message = envelope("refused");
            message.insert("why", why.as_str());
            message
        }
    }
}

fn put_outcome(message: &mut Object, outcome: &Outcome) {
    match outcome {
        Outcome::Pending => {
            message.insert(STATE, "pending");
        }
        Outcome::Answered { index, option } => {
            message.insert(STATE, "answered");
            message.insert(INDEX, *index as u64);
            message.insert(OPTION, option.as_str());
        }
        Outcome::NoAnswer(reason) => {
            message.insert(STATE, "none");
            message.insert(REASON, reason.code());
        }
    }
}

fn outcome(message: &Object) -> Option<Outcome> {
    Some(match message.get(STATE)?.as_str()? {
        "pending" => Outcome::Pending,
        "answered" => Outcome::Answered {
            index: usize::try_from(fields::whole(message, INDEX)?).ok()?,
            option: fields::text(message, OPTION)?,
        },
        "none" => Outcome::NoAnswer(reason(message)?),
        _ => return None,
    })
}

fn reason(message: &Object) -> Option<NoAnswer> {
    NoAnswer::from_code(message.get(REASON)?.as_str()?)
}

fn event_to_json(event: &Event) -> Value {
    let mut entry = Object::new();
    entry.insert("seq", event.seq);
    entry.insert("age_ms", event.age_ms);
    match &event.kind {
        EventKind::Answered {
            question,
            index,
            option,
        } => {
            entry.insert(TYPE, "answered");
            entry.insert(QUESTION, *question);
            entry.insert(INDEX, *index as u64);
            entry.insert(OPTION, option.as_str());
        }
        EventKind::Unanswered { question, reason } => {
            entry.insert(TYPE, "unanswered");
            entry.insert(QUESTION, *question);
            entry.insert(REASON, reason.code());
        }
        EventKind::Action { widget, action } => {
            entry.insert(TYPE, "action");
            entry.insert("widget", widget.as_str());
            entry.insert("action", action.as_str());
        }
        EventKind::Dismissed { notice } => {
            entry.insert(TYPE, "dismissed");
            entry.insert(NOTICE, *notice);
        }
    }
    Value::Object(entry)
}

fn event(value: &Value) -> Option<Event> {
    let entry = value.as_object()?;
    let kind = match entry.get(TYPE)?.as_str()? {
        "answered" => EventKind::Answered {
            question: fields::whole(entry, QUESTION)?,
            index: usize::try_from(fields::whole(entry, INDEX)?).ok()?,
            option: fields::text(entry, OPTION)?,
        },
        "unanswered" => EventKind::Unanswered {
            question: fields::whole(entry, QUESTION)?,
            reason: reason(entry)?,
        },
        "action" => EventKind::Action {
            widget: fields::text(entry, "widget")?,
            action: fields::text(entry, "action")?,
        },
        "dismissed" => EventKind::Dismissed {
            notice: fields::whole(entry, NOTICE)?,
        },
        _ => return None,
    };
    Some(Event {
        seq: fields::whole(entry, "seq")?,
        age_ms: fields::whole(entry, "age_ms")?,
        kind,
    })
}

pub(super) fn decode(message: &Object) -> Option<Response> {
    Some(match message.get(KIND)?.as_str()? {
        "done" => Response::Done,
        "shown" => Response::Shown {
            notice: fields::whole(message, NOTICE)?,
        },
        "asked" => Response::Asked {
            question: fields::whole(message, QUESTION)?,
        },
        "outcome" => Response::Outcome(outcome(message)?),
        "widgets" => Response::Widgets(fields::texts(message, "ids")?),
        "events" => Response::Events(Batch {
            events: message
                .get("events")?
                .as_array()?
                .iter()
                .map(event)
                .collect::<Option<_>>()?,
            missed: fields::whole(message, "missed")?,
        }),
        "taken" => Response::Taken {
            files: fields::whole(message, FILES)?,
        },
        "refused" => Response::Refused(fields::text(message, "why")?),
        _ => return None,
    })
}
