//! The event log (FS-PROTO-25, FS-PROTO-27) and each connection's outbound queue with its
//! back-pressure (FS-PROTO-28).

use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};

use serde_json::{Value, json};
use sherpa_protocol::event::{Event, Numbered};

/// Events kept for replay (Q-PROTO-6).
pub const KEPT: usize = 10_000;
/// Waiting events past which `progress` and `log` are merged for a connection.
pub const MERGE_AT: usize = 256;
/// Waiting events past which a connection is closed.
pub const CLOSE_AT: usize = 10_000;

pub(crate) fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// One message waiting to be written to a connection.
#[derive(Debug, Clone)]
pub enum Out {
    /// An answer or a batch of answers.
    Answer(Value),
    /// An event.
    Event(Numbered),
}

/// What waits to be written to one connection.
#[derive(Debug, Default)]
pub struct Queue {
    /// The messages, in order.
    pub waiting: VecDeque<Out>,
    /// The connection is to be closed (too far behind, or its input ended).
    pub closed: bool,
    /// The highest seq written to the connection.
    pub written: u64,
}

/// A connection's outbound side: its queue, its subscription and its condition.
#[derive(Debug, Default)]
pub struct Outbound {
    /// The queue.
    pub queue: Mutex<Queue>,
    /// Signalled when the queue changes.
    pub ready: Condvar,
    /// The event types it receives; `None` before `rpc.hello`.
    pub types: Mutex<Option<Vec<String>>>,
    /// The first seq it received live.
    pub first_live: Mutex<Option<u64>>,
}

impl Outbound {
    /// Queues an answer.
    pub fn answer(&self, v: Value) {
        let mut q = lock(&self.queue);
        q.waiting.push_back(Out::Answer(v));
        self.ready.notify_all();
    }

    /// Queues an event, merging `progress` and `log` past [`MERGE_AT`] and closing past
    /// [`CLOSE_AT`] (FS-PROTO-28).
    pub fn event(&self, e: &Numbered) {
        let wanted = lock(&self.types)
            .as_ref()
            .is_some_and(|t| t.contains(&e.event.kind));
        if !wanted {
            return;
        }
        {
            let mut first = lock(&self.first_live);
            if first.is_none() {
                *first = Some(e.seq);
            }
        }
        let mut q = lock(&self.queue);
        if q.closed {
            return;
        }
        if q.waiting.len() > MERGE_AT && merge(&mut q.waiting, e) {
            self.ready.notify_all();
            return;
        }
        q.waiting.push_back(Out::Event(e.clone()));
        if q.waiting.len() > CLOSE_AT {
            q.closed = true;
            q.waiting.clear();
        }
        self.ready.notify_all();
    }

    /// Ends the connection once what waits is written.
    pub fn close(&self) {
        lock(&self.queue).closed = true;
        self.ready.notify_all();
    }
}

/// Merges `e` with the waiting event of its kind: a `progress` replaces the waiting `progress` of
/// the same call, a `log` replaces the waiting `log` and carries the count merged. The merged event
/// goes to the end of the queue with `e`'s seq, so seqs stay increasing (FS-PROTO-28).
fn merge(waiting: &mut VecDeque<Out>, e: &Numbered) -> bool {
    let kind = e.event.kind.as_str();
    if kind != "progress" && kind != "log" {
        return false;
    }
    let found = waiting.iter().rposition(|o| match o {
        Out::Event(w) => {
            w.event.kind == kind && (kind == "log" || w.event.get("call") == e.event.get("call"))
        }
        Out::Answer(_) => false,
    });
    let Some(at) = found else {
        return false;
    };
    let Some(Out::Event(old)) = waiting.remove(at) else {
        return false;
    };
    let mut next = e.clone();
    if kind == "log" {
        let count = |n: &Numbered| n.event.get("merged").and_then(Value::as_u64).unwrap_or(1);
        next.event
            .members
            .insert("merged".to_owned(), json!(count(&old) + count(e)));
    }
    waiting.push_back(Out::Event(next));
    true
}

/// The server's events: the seq, the epoch, the kept events and the connections.
#[derive(Debug)]
pub struct Log {
    /// The epoch.
    pub epoch: String,
    /// The last seq sent.
    pub seq: u64,
    /// The last [`KEPT`] events.
    pub kept: VecDeque<Numbered>,
    /// The connections.
    pub connections: Vec<Arc<Outbound>>,
}

impl Log {
    /// A new log for `epoch`.
    #[must_use]
    pub fn new(epoch: String) -> Self {
        Self {
            epoch,
            seq: 0,
            kept: VecDeque::new(),
            connections: Vec::new(),
        }
    }

    /// Numbers `event`, keeps it and sends it to every connection.
    pub fn emit(&mut self, event: Event) -> Numbered {
        self.seq += 1;
        let numbered = Numbered {
            seq: self.seq,
            epoch: self.epoch.clone(),
            event,
        };
        self.kept.push_back(numbered.clone());
        while self.kept.len() > KEPT {
            self.kept.pop_front();
        }
        self.connections
            .retain(|c| !lock(&c.queue).closed || Arc::strong_count(c) > 1);
        for c in &self.connections {
            c.event(&numbered);
        }
        numbered
    }

    /// `rpc.since` (FS-PROTO-27) for `conn`: `gap` when the epoch differs or `seq` is older than
    /// the oldest kept; otherwise the kept events after `seq` are queued in order, before any
    /// live event not yet written.
    pub fn since(&self, conn: &Outbound, epoch: &str, seq: u64) -> Value {
        let oldest = self.kept.front().map_or(self.seq + 1, |e| e.seq);
        if epoch != self.epoch || seq > self.seq || (seq + 1 < oldest && seq < self.seq) {
            return json!({"gap": true, "epoch": self.epoch, "seq": self.seq});
        }
        let first_live = lock(&conn.first_live).unwrap_or(self.seq + 1);
        let mut q = lock(&conn.queue);
        let written = q.written;
        // Pending live events are queued again in seq order with the replay.
        let mut rest: VecDeque<Out> = VecDeque::new();
        for o in q.waiting.drain(..) {
            if !matches!(o, Out::Event(_)) {
                rest.push_back(o);
            }
        }
        q.waiting = rest;
        let types = lock(&conn.types).clone().unwrap_or_default();
        for e in &self.kept {
            let replay = e.seq > seq && (e.seq < first_live || e.seq > written);
            if replay && types.contains(&e.event.kind) {
                q.waiting.push_back(Out::Event(e.clone()));
            }
        }
        conn.ready.notify_all();
        json!({"gap": false, "epoch": self.epoch, "seq": self.seq})
    }
}
