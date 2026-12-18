//! The flow's interview as the files on disk show it: the links of the brief, the packets the flow
//! staged, and what a stopped write left undone (FS-BRIEF-42). A read computes the view with that
//! work done in memory; the next write ([`settle`]) writes it, with the same bytes the act that
//! stopped would have written. So the status never depends on whether a process died between two
//! writes of one act.

use std::path::Path;

use serde::Deserialize;
use sherpa_base::{Diagnostic, Hash};
use sherpa_brief::load;
use sherpa_brief::model::{Format, Link, LinkKind, LinkRecord, Said, Then, Turn, TurnBody};
use sherpa_brief::{LinkId, Phase};

use super::{Env, InterviewError};
use crate::flow::{self, Confirmed, Entry, FlowRecord};
use crate::gate::packet::packets_dir;

/// What a staged packet is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PacketKind {
    /// A phase packet (FS-BRIEF-24).
    Phase,
    /// A proposals packet (FS-BRIEF-32).
    Proposals,
}

/// A packet the flow staged, by the head of its object.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Staged {
    /// Its hash, the name of its files.
    pub hash: Hash,
    /// What it is.
    pub kind: PacketKind,
    /// The link it was staged on.
    pub link: LinkId,
    /// The link's last turn when it was staged.
    pub through: u32,
    /// The phase, for a phase packet.
    pub phase: Option<Phase>,
    /// The brief hash it shows.
    pub brief_hash: Hash,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Head {
    link: LinkId,
    through: u32,
    #[serde(default)]
    phase: Option<Phase>,
    brief_hash: Hash,
    #[serde(default)]
    proposals: Option<serde_json::Value>,
}

/// A write a stopped act left undone.
#[derive(Debug, Clone, PartialEq)]
pub enum Pending {
    /// A link to write: link 1 with the request, or the architecture link a ready opens.
    Link(Link),
    /// The flow record's confirmation to bring up to date: set by an architectural ready, cleared
    /// by an amendment link that reopens the review (FS-BRIEF-26, FS-BRIEF-38).
    Confirm(Option<Confirmed>),
}

/// The flow's interview as it stands, with what a stopped act left undone done in memory.
#[derive(Debug, Clone)]
pub struct View {
    /// The flow record, its confirmation brought up to date.
    pub record: FlowRecord,
    /// Every link of the brief, in chain order, with those not yet written.
    pub links: Vec<Link>,
    /// The flow's staged packets, in the order they were staged.
    pub packets: Vec<Staged>,
    /// What [`settle`] writes.
    pub pending: Vec<Pending>,
}

impl View {
    /// The view of `record`'s flow in the project at `root`; a read.
    ///
    /// # Errors
    ///
    /// [`InterviewError::Record`] when a link or a packet does not read; `signing/invalid` when
    /// the record, as it counts, has a person's link turn that does not verify.
    pub fn load(root: &Path, record: &FlowRecord) -> Result<Self, InterviewError> {
        // 13 FS-REL-19: a person's turn that does not count cannot be given again in an
        // append-only link; the interview stops on it.
        crate::flow::seal::refuse_uncounted(record)?;
        let mut view = Self {
            record: record.clone(),
            links: read_links(root, &record.brief)?,
            packets: read_packets(root, record)?,
            pending: Vec::new(),
        };
        view.complete();
        Ok(view)
    }

    /// The links the flow opened, in chain order.
    pub fn flow_links(&self) -> impl Iterator<Item = &Link> {
        self.links.iter().filter(|l| l.flow == self.record.id)
    }

    /// The flow's last link: the open one while the interview runs.
    #[must_use]
    pub fn open(&self) -> Option<&Link> {
        self.flow_links().last()
    }

    /// The staged packet `hash`.
    #[must_use]
    pub fn packet(&self, hash: &Hash) -> Option<&Staged> {
        self.packets.iter().find(|p| &p.hash == hash)
    }

    /// The packet of `kind` staged on `link` as it stands now, if any.
    #[must_use]
    pub fn current(&self, link: &Link, kind: PacketKind) -> Option<&Staged> {
        self.packets
            .iter()
            .rev()
            .find(|p| p.kind == kind && p.link == link.id && p.through == link.last())
    }

    fn complete(&mut self) {
        if !self.record.has_links() {
            return;
        }
        if self.flow_links().next().is_none() {
            // The request is the first turn of the flow's functional link (FS-BRIEF-10): link 1 of
            // a creation flow, the next link of the chain in a new-feature flow (FS-BRIEF-39).
            let (n, from) = match (self.record.entry, self.links.last()) {
                (Entry::Feature, Some(last)) => (last.id.n + 1, last.last() + 1),
                _ => (1, 1),
            };
            let link = Link {
                sherpa: Format::V1,
                record: LinkRecord::Marker,
                id: LinkId::new(self.record.brief.clone(), n),
                brief: self.record.brief.clone(),
                kind: LinkKind::Functional,
                flow: self.record.id,
                from,
                turns: vec![Turn {
                    n: from,
                    by: sherpa_brief::model::By::Developer,
                    body: TurnBody::Request(Said {
                        text: self.record.title.clone(),
                        author: self.record.author.clone(),
                        at: self.record.opened,
                    }),
                }],
            };
            self.links.push(link.clone());
            self.pending.push(Pending::Link(link));
        }
        let opens = self.open().and_then(|l| {
            let Some(TurnBody::Ready(ready)) = l.turns.last().map(|t| &t.body) else {
                return None;
            };
            let opens = l.kind == LinkKind::Functional
                && matches!(ready.then, Some(Then::Interview | Then::Propose));
            opens.then(|| Link {
                sherpa: Format::V1,
                record: LinkRecord::Marker,
                id: LinkId::new(l.brief.clone(), l.id.n + 1),
                brief: l.brief.clone(),
                kind: LinkKind::Architecture,
                flow: l.flow,
                from: l.last() + 1,
                turns: Vec::new(),
            })
        });
        if let Some(link) = opens {
            self.links.push(link.clone());
            self.pending.push(Pending::Link(link));
        }
        let confirmed = self.confirmation();
        let reopened = confirmed.is_none()
            && self.record.confirmed.is_some()
            && self.open().is_some_and(|l| l.kind == LinkKind::Amendment);
        // The carried items are the IR phase's (06 FS-WRITE-09): a ready that still holds keeps
        // them; a new ready starts without.
        let readied = self.record.confirmed.as_ref().map(Confirmed::readied);
        if (confirmed.is_some() && readied != confirmed) || reopened {
            self.record.confirmed.clone_from(&confirmed);
            self.pending.push(Pending::Confirm(confirmed));
        }
    }

    /// The confirmation the last ready of the flow gives, when it confirms (FS-BRIEF-26): an
    /// architecture ready (on an architecture or amendment link), or a functional ready with
    /// `then: unchanged`, that is the last turn of the flow's last link that is not a clarify
    /// link (the IR phase's clarify links follow a confirmation, 06 FS-WRITE-06).
    #[must_use]
    pub fn confirmation(&self) -> Option<Confirmed> {
        let link = self
            .flow_links()
            .filter(|l| l.kind != LinkKind::Clarify)
            .last()?;
        if self
            .flow_links()
            .any(|l| l.id.n > link.id.n && l.kind != LinkKind::Clarify)
        {
            return None;
        }
        let turn = link.turns.last()?;
        let TurnBody::Ready(ready) = &turn.body else {
            return None;
        };
        let confirms = ready.phase == Phase::Architecture || ready.then == Some(Then::Unchanged);
        let packet = self.packet(&ready.packet)?;
        confirms.then(|| Confirmed {
            brief: packet.brief_hash,
            packet: ready.packet,
            turn: turn.n,
            link: link.id.clone(),
            carried: Vec::new(),
        })
    }
}

fn read_links(root: &Path, brief: &str) -> Result<Vec<Link>, InterviewError> {
    let files = load::link_files(root, brief)?;
    let mut out = Vec::new();
    for (id, kind) in files {
        let path = sherpa_brief::write::link_path(&id, kind);
        let text = std::fs::read_to_string(root.join(&path)).map_err(|e| {
            InterviewError::Record(Box::new(
                Diagnostic::error(load::UNREADABLE)
                    .at(path.clone(), None)
                    .with("reason", e.to_string()),
            ))
        })?;
        let read = load::read_link(&text, &path);
        if let Some(d) = read.diagnostics.into_iter().next() {
            return Err(InterviewError::Record(Box::new(d)));
        }
        if let Some(link) = read.value {
            out.push(link);
        }
    }
    Ok(out)
}

fn read_packets(root: &Path, record: &FlowRecord) -> Result<Vec<Staged>, InterviewError> {
    let dir = root.join(packets_dir(&record.id));
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    for entry in entries.filter_map(Result::ok) {
        let name = entry.file_name().to_string_lossy().into_owned();
        let Some(stem) = name.strip_suffix(".json") else {
            continue;
        };
        let unreadable = |reason: String| {
            InterviewError::Record(Box::new(
                Diagnostic::error(load::UNREADABLE)
                    .at(format!("{}/{name}", packets_dir(&record.id)), None)
                    .with("reason", reason),
            ))
        };
        let hash: Hash = format!("sha256:{stem}")
            .parse()
            .map_err(|_| unreadable("not a packet hash".into()))?;
        let text = std::fs::read_to_string(entry.path()).map_err(|e| unreadable(e.to_string()))?;
        let value: serde_json::Value =
            serde_json::from_str(&text).map_err(|e| unreadable(e.to_string()))?;
        // A green-light packet is the flow's, not the brief's (08 FS-FLOW-29).
        if value.get("freezes").is_some() || value.get("link").is_none() {
            continue;
        }
        let head: Head = serde_json::from_value(value).map_err(|e| unreadable(e.to_string()))?;
        out.push(Staged {
            hash,
            kind: if head.proposals.is_some() {
                PacketKind::Proposals
            } else {
                PacketKind::Phase
            },
            link: head.link,
            through: head.through,
            phase: head.phase,
            brief_hash: head.brief_hash,
        });
    }
    out.sort_by(|a, b| {
        (a.link.n, a.through, a.kind == PacketKind::Phase).cmp(&(
            b.link.n,
            b.through,
            b.kind == PacketKind::Phase,
        ))
    });
    Ok(out)
}

/// Writes what a stopped act left undone (FS-BRIEF-42); every write of a step or act starts here.
///
/// # Errors
///
/// [`InterviewError`] when a link or a packet does not read, or a file cannot be written.
pub fn settle(env: &Env<'_>, record: &FlowRecord) -> Result<View, InterviewError> {
    let mut view = View::load(env.root, record)?;
    for pending in std::mem::take(&mut view.pending) {
        match pending {
            Pending::Link(link) => {
                sherpa_brief::write::write_link(env.root, &link)?;
                env.fail("settle.link")?;
            }
            Pending::Confirm(_) => flow::write(env.root, &view.record)?,
        }
    }
    Ok(view)
}
