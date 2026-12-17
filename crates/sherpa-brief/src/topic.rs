//! The closed lists of the interview: phases, topics (FS-BRIEF-13), the labels of what an answer
//! settled (FS-BRIEF-12) and the option kinds of the architecture topics (FS-BRIEF-33).

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// A phase of an interview, each held in its own link.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "camelCase")]
pub enum Phase {
    /// What the app does.
    Functional,
    /// How it is built, in terms a person decides.
    Architecture,
}

impl Phase {
    /// The phase's topics, in the list's order.
    #[must_use]
    pub const fn topics(self) -> &'static [Topic] {
        match self {
            Self::Functional => &FUNCTIONAL,
            Self::Architecture => &ARCHITECTURE,
        }
    }

    /// The topics that must be settled or open before sherpa proposes moving on (FS-BRIEF-20):
    /// every functional topic; every architecture topic but `team-rule`.
    pub fn required(self) -> impl Iterator<Item = Topic> {
        self.topics()
            .iter()
            .copied()
            .filter(|t| *t != Topic::TeamRule)
    }
}

/// A topic of one of the two closed lists (FS-BRIEF-13).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "kebab-case")]
pub enum Topic {
    /// The words of the domain.
    Terms,
    /// What the person does, step by step.
    Steps,
    /// What happens when something fails.
    Failures,
    /// Rules the app keeps.
    Rules,
    /// Limits of values.
    Limits,
    /// What the app does not do.
    OutOfScope,
    /// Qualities: speed, languages, accessibility.
    NonFunctional,
    /// Where data is kept.
    Data,
    /// Who provides each outside capability.
    Port,
    /// Sign-in.
    Auth,
    /// Personal data the app reads.
    PersonalData,
    /// What works without a network.
    Offline,
    /// Sync between devices.
    Sync,
    /// How the app is split into parts.
    Modules,
    /// What is delivered: an app or a library.
    Delivery,
    /// Third-party code.
    Dependency,
    /// A rule of the team.
    TeamRule,
}

const FUNCTIONAL: [Topic; 7] = [
    Topic::Terms,
    Topic::Steps,
    Topic::Failures,
    Topic::Rules,
    Topic::Limits,
    Topic::OutOfScope,
    Topic::NonFunctional,
];

const ARCHITECTURE: [Topic; 10] = [
    Topic::Data,
    Topic::Port,
    Topic::Auth,
    Topic::PersonalData,
    Topic::Offline,
    Topic::Sync,
    Topic::Modules,
    Topic::Delivery,
    Topic::Dependency,
    Topic::TeamRule,
];

impl Topic {
    /// The phase whose list holds it.
    #[must_use]
    pub const fn phase(self) -> Phase {
        match self {
            Self::Terms
            | Self::Steps
            | Self::Failures
            | Self::Rules
            | Self::Limits
            | Self::OutOfScope
            | Self::NonFunctional => Phase::Functional,
            _ => Phase::Architecture,
        }
    }

    /// The topic as written.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Terms => "terms",
            Self::Steps => "steps",
            Self::Failures => "failures",
            Self::Rules => "rules",
            Self::Limits => "limits",
            Self::OutOfScope => "out-of-scope",
            Self::NonFunctional => "non-functional",
            Self::Data => "data",
            Self::Port => "port",
            Self::Auth => "auth",
            Self::PersonalData => "personal-data",
            Self::Offline => "offline",
            Self::Sync => "sync",
            Self::Modules => "modules",
            Self::Delivery => "delivery",
            Self::Dependency => "dependency",
            Self::TeamRule => "team-rule",
        }
    }

    /// The option kinds of an architecture topic in canonical order (FS-BRIEF-33); empty for a
    /// functional topic and for `team-rule`, which take no proposal.
    #[must_use]
    pub const fn option_kinds(self) -> &'static [OptionKind] {
        use OptionKind as K;
        match self {
            Self::Data => &[K::Device, K::DeviceBackup, K::OurServer, K::ThirdParty],
            Self::PersonalData => &[K::PickOne, K::ReadAll, K::None],
            Self::Auth => &[K::None, K::PlatformAccount, K::OwnAccounts, K::ThirdParty],
            Self::Sync => &[K::None, K::PlatformCloud, K::OurServer, K::ThirdParty],
            Self::Offline => &[K::Full, K::ReadOnly, K::Online],
            Self::Port => &[K::Local, K::OurServer, K::ThirdParty],
            Self::Modules => &[K::SharedStore, K::OneFeature, K::SeparateStores],
            Self::Delivery => &[K::App, K::Library],
            Self::Dependency => &[K::None, K::Library],
            _ => &[],
        }
    }

    /// Whether offering `kind` on this topic needs something of every target's pack (FS-BRIEF-33's
    /// third column): such a kind is offered only when the packs say they can express it.
    #[must_use]
    pub fn kind_needs_packs(self, kind: OptionKind) -> bool {
        use OptionKind as K;
        matches!(
            (self, kind),
            (Self::PersonalData, K::PickOne | K::ReadAll)
                | (Self::Auth, K::PlatformAccount)
                | (Self::Sync, K::PlatformCloud)
                | (Self::Delivery, K::App | K::Library)
        )
    }
}

/// What the person's last answer added to a topic, as the interviewer labels it (FS-BRIEF-12).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "camelCase")]
pub enum Settled {
    /// Something new.
    New,
    /// A refinement of something said.
    Refined,
    /// Something said again.
    Restated,
    /// Nothing for this topic.
    None,
    /// The person said the topic has nothing.
    Empty,
    /// The person did not know.
    Unknown,
}

impl Settled {
    /// Whether the label counts as novelty for the shallow-question rule (FS-BRIEF-20).
    #[must_use]
    pub const fn is_novel(self) -> bool {
        matches!(self, Self::New | Self::Refined)
    }
}

/// The kind of an option of a proposal (FS-BRIEF-33). Each architecture topic has its own list.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "kebab-case")]
pub enum OptionKind {
    /// Data on this device only.
    Device,
    /// This device and the platform's backup.
    DeviceBackup,
    /// Our own server.
    OurServer,
    /// A third party.
    ThirdParty,
    /// Pick one item of personal data when needed.
    PickOne,
    /// Read all of it.
    ReadAll,
    /// None at all.
    None,
    /// The platform's own account service.
    PlatformAccount,
    /// Accounts of our own.
    OwnAccounts,
    /// The platform's own cloud.
    PlatformCloud,
    /// Everything works offline.
    Full,
    /// Reading works offline.
    ReadOnly,
    /// Nothing works offline.
    Online,
    /// Written by us for each platform.
    Local,
    /// One store shared by features.
    SharedStore,
    /// One feature.
    OneFeature,
    /// A store per feature.
    SeparateStores,
    /// An app to publish.
    App,
    /// A library.
    Library,
}

impl OptionKind {
    /// The kind as written.
    #[must_use]
    pub fn name(self) -> String {
        serde_json::to_value(self)
            .ok()
            .and_then(|v| v.as_str().map(str::to_owned))
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn topic_names_match_serde() {
        for phase in [Phase::Functional, Phase::Architecture] {
            for t in phase.topics() {
                assert_eq!(serde_json::to_value(t).unwrap(), t.name());
                assert_eq!(t.phase(), phase);
            }
        }
        assert_eq!(Phase::Architecture.required().count(), 9);
    }
}
