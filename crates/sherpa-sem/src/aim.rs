//! Aimed runs: walks steered towards the place a mutant changes (FS-SEM-54), and the states of a
//! screen no step can end in (FS-SEM-55).

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use sherpa_ir::model::feature::{Effect, FeatureBody, Screen};

/// Where an aimed run must go: a screen, one of the states, then (when given) one event.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Goal {
    /// The screen.
    pub screen: String,
    /// The states to reach; empty means any state.
    pub states: Vec<String>,
    /// The person's event to send once there.
    pub event: Option<String>,
    /// A port operation whose every call fails, with this error, during the run.
    pub fail: Option<(String, String)>,
    /// The view-state fields the goal event's guards read, directly or through derived values:
    /// before sending it, the run first sends events that assign them.
    pub wants: Vec<String>,
}

/// The view-state fields guards read, directly or through the screen's derived values.
#[must_use]
pub fn wanted<'g>(screen: &Screen, guards: impl IntoIterator<Item = &'g str>) -> Vec<String> {
    let fields: BTreeSet<&str> = screen.fields.iter().map(|f| f.meta.id.as_str()).collect();
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut queue: VecDeque<String> = guards.into_iter().flat_map(names).collect();
    let mut out = BTreeSet::new();
    while let Some(n) = queue.pop_front() {
        if !seen.insert(n.clone()) {
            continue;
        }
        if fields.contains(n.as_str()) {
            out.insert(n.clone());
        }
        if let Some(d) = screen.derived.iter().find(|d| d.meta.id == n) {
            queue.extend(names(&d.expr));
        }
    }
    out.into_iter().collect()
}

/// The names an expression's text mentions (identifiers outside string literals).
fn names(expr: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    let mut prev = ' ';
    for ch in expr.chars() {
        if let Some(q) = quote {
            if ch == q && prev != '\\' {
                quote = None;
            }
            prev = ch;
            continue;
        }
        if ch == '"' || ch == '\'' {
            quote = Some(ch);
        } else if ch.is_alphanumeric() || ch == '_' {
            cur.push(ch);
            prev = ch;
            continue;
        }
        if !cur.is_empty() && !cur.starts_with(|c: char| c.is_ascii_digit()) && prev != '.' {
            out.push(std::mem::take(&mut cur));
        }
        cur.clear();
        prev = ch;
    }
    if !cur.is_empty() && !cur.starts_with(|c: char| c.is_ascii_digit()) {
        out.push(cur);
    }
    out
}

/// The guards of the transitions a screen takes on `event`.
#[must_use]
pub fn guards_of<'s>(screen: &'s Screen, event: &str) -> Vec<&'s str> {
    screen
        .machine
        .transitions
        .iter()
        .filter(|t| t.event == event)
        .filter_map(|t| t.guard.as_deref())
        .collect()
}

/// The outcome events a screen's effects send back to it: the events no person sends.
#[must_use]
pub fn outcome_events(screen: &Screen, body: &FeatureBody) -> BTreeSet<String> {
    let mut sent = BTreeSet::new();
    let effects = screen
        .machine
        .transitions
        .iter()
        .flat_map(|t| &t.effects)
        .chain(screen.machine.states.iter().flat_map(|s| &s.entry));
    for e in effects {
        if let Effect::Run(run) = e {
            sent.extend(run.on_success.clone());
            sent.extend(run.on_failure.clone());
        }
    }
    for r in &body.navigation.routes {
        if r.to == screen.meta.id
            && let Some(send) = &r.on_arrive
        {
            sent.insert(send.event.clone());
        }
    }
    sent
}

/// The goals that make a screen handle `event` (FS-SEM-54): the event itself when a person sends
/// it, or else the person's events whose effects end by sending it, or the opening of the screen
/// when its entry effects do.
#[must_use]
pub fn goals_for_event(screen: &Screen, body: &FeatureBody, event: &str) -> Vec<Goal> {
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    let mut queue = VecDeque::from([event.to_owned()]);
    let outcomes = outcome_events(screen, body);
    while let Some(ev) = queue.pop_front() {
        if !seen.insert(ev.clone()) {
            continue;
        }
        if !outcomes.contains(&ev) {
            let from: Vec<String> = screen
                .machine
                .transitions
                .iter()
                .filter(|t| t.event == ev)
                .flat_map(|t| t.from.clone())
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect();
            out.push(Goal {
                screen: screen.meta.id.clone(),
                states: from,
                wants: wanted(screen, guards_of(screen, &ev)),
                event: Some(ev),
                fail: None,
            });
            continue;
        }
        for t in &screen.machine.transitions {
            if runs_into(&t.effects, &ev) {
                queue.push_back(t.event.clone());
            }
        }
        if screen
            .machine
            .states
            .iter()
            .any(|s| runs_into(&s.entry, &ev))
        {
            out.push(Goal {
                screen: screen.meta.id.clone(),
                states: Vec::new(),
                event: None,
                fail: None,
                wants: Vec::new(),
            });
        }
    }
    out
}

fn runs_into(effects: &[Effect], event: &str) -> bool {
    effects.iter().any(|e| {
        matches!(e, Effect::Run(r)
            if r.on_success.as_deref() == Some(event) || r.on_failure.as_deref() == Some(event))
    })
}

/// The states a step can end in after a transition enters `to`: `to` itself, or, when `to` is
/// transient, where its outcome transitions lead (FS-SEM-55).
fn settles(screen: &Screen, body: &FeatureBody, to: &str) -> BTreeSet<String> {
    let transient = transient_states(screen, body);
    let outcomes = outcome_events(screen, body);
    let mut out = BTreeSet::new();
    let mut seen = BTreeSet::new();
    let mut queue = VecDeque::from([to.to_owned()]);
    while let Some(s) = queue.pop_front() {
        if !seen.insert(s.clone()) {
            continue;
        }
        if !transient.contains(&s) {
            out.insert(s.clone());
            continue;
        }
        for t in &screen.machine.transitions {
            if outcomes.contains(&t.event) && t.from.contains(&s) {
                queue.push_back(t.to.clone());
            }
        }
    }
    out
}

/// A screen and one of its states.
pub type Place = (String, String);

/// Where a person's event sent on `screen` in `from` can leave a step, ignoring guards: the
/// states its transitions settle in and, for a transition that pushes a screen, where that
/// screen settles once opened.
#[must_use]
pub fn next_places(
    body: &FeatureBody,
    screen: &Screen,
    from: &str,
    event: &str,
) -> BTreeSet<Place> {
    let mut out = BTreeSet::new();
    for t in &screen.machine.transitions {
        if t.event != event || !t.from.iter().any(|f| f == from) {
            continue;
        }
        for st in settles(screen, body, &t.to) {
            out.insert((screen.meta.id.clone(), st));
        }
        for e in &t.effects {
            let Effect::Navigate(route) = e else { continue };
            let Some(r) = body.navigation.routes.iter().find(|r| r.meta.id == *route) else {
                continue;
            };
            if matches!(r.kind, sherpa_ir::model::feature::RouteKind::Back) {
                continue;
            }
            if let Some(to) = body.screens.iter().find(|s| s.meta.id == r.to) {
                for st in settles(to, body, &to.machine.initial) {
                    out.insert((to.meta.id.clone(), st));
                }
            }
        }
    }
    out
}

/// For each place of the feature, how many person's events at least lead to one of the goal's
/// places, ignoring guards; places that cannot reach it are absent.
#[must_use]
pub fn distances(body: &FeatureBody, goal: &Goal) -> BTreeMap<Place, usize> {
    let mut back: BTreeMap<Place, BTreeSet<Place>> = BTreeMap::new();
    for screen in &body.screens {
        let outcomes = outcome_events(screen, body);
        for st in &screen.machine.states {
            for ev in &screen.machine.events {
                if outcomes.contains(&ev.meta.id) {
                    continue;
                }
                for to in next_places(body, screen, &st.meta.id, &ev.meta.id) {
                    back.entry(to)
                        .or_default()
                        .insert((screen.meta.id.clone(), st.meta.id.clone()));
                }
            }
        }
    }
    let mut dist = BTreeMap::new();
    let mut queue = VecDeque::new();
    let targets: Vec<String> = match body.screens.iter().find(|s| s.meta.id == goal.screen) {
        Some(sc) if goal.states.is_empty() => sc
            .machine
            .states
            .iter()
            .map(|s| s.meta.id.clone())
            .collect(),
        Some(_) => goal.states.clone(),
        None => Vec::new(),
    };
    for g in targets {
        let place = (goal.screen.clone(), g);
        dist.insert(place.clone(), 0);
        queue.push_back(place);
    }
    while let Some(p) = queue.pop_front() {
        let d = dist[&p];
        for f in back.get(&p).into_iter().flatten() {
            if !dist.contains_key(f) {
                dist.insert(f.clone(), d + 1);
                queue.push_back(f.clone());
            }
        }
    }
    dist
}

/// Where a screen settles once opened.
#[must_use]
pub fn opened(body: &FeatureBody, screen: &Screen) -> BTreeSet<String> {
    settles(screen, body, &screen.machine.initial)
}

/// The states of a screen no step can end in (FS-SEM-55): every way into the state runs a use
/// case whose outcome events each have, from that state, a transition with no guard to another
/// state. The initial state counts as entered by opening the screen, through its entry effects.
#[must_use]
pub fn transient_states(screen: &Screen, body: &FeatureBody) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for state in &screen.machine.states {
        let id = &state.meta.id;
        if state.terminal {
            continue;
        }
        let leaves = |event: &str| {
            screen.machine.transitions.iter().any(|t| {
                t.event == event && t.guard.is_none() && t.to != *id && t.from.contains(id)
            })
        };
        let settles_out = |effects: &[Effect]| {
            effects.iter().any(|e| match e {
                Effect::Run(r) => {
                    r.on_success.as_deref().is_some_and(leaves)
                        && r.on_failure.as_deref().is_none_or(leaves)
                        && use_case_errors_handled(body, &r.use_case, r.on_failure.is_some())
                }
                Effect::Navigate(_) | Effect::Exit(_) => false,
            })
        };
        let by_entry = settles_out(&state.entry);
        let ways_in: Vec<_> = screen
            .machine
            .transitions
            .iter()
            .filter(|t| t.to == *id && !t.from.iter().all(|f| f == id))
            .collect();
        let entered = ways_in.iter().all(|t| by_entry || settles_out(&t.effects));
        let opened = screen.machine.initial != *id || by_entry;
        let some_way = !ways_in.is_empty() || screen.machine.initial == *id;
        if entered && opened && some_way {
            out.insert(id.clone());
        }
    }
    out
}

/// A use case with errors must send a failure event for its run to always leave.
fn use_case_errors_handled(body: &FeatureBody, use_case: &str, has_failure: bool) -> bool {
    body.use_cases
        .iter()
        .find(|u| u.meta.id == use_case)
        .is_some_and(|u| has_failure || u.errors.is_empty())
}

/// Why a mutant cannot be told apart from the file, when the rules of FS-SEM-55 prove it:
///
/// - `dropAssign` on a transition into a state no step ends in, when nothing reads the field
///   before every way out of that state assigns it again or ends the screen;
/// - `dropVisible` on a node whose condition reads only `state` and holds in every state a step
///   can end in.
#[must_use]
pub fn proven(body: &FeatureBody, operator: &str, mutant_id: &str) -> Option<String> {
    let place = mutant_id.split_once(':')?.1;
    match operator {
        "dropAssign" => {
            let mut parts = place.splitn(3, '.');
            let (sid, tid, field) = (parts.next()?, parts.next()?, parts.next()?);
            assignment_unobserved(body, sid, tid, field)
        }
        "dropVisible" => {
            let (sid, nid) = place.split_once('.')?;
            visible_wherever_resting(body, sid, nid)
        }
        _ => None,
    }
}

fn assignment_unobserved(body: &FeatureBody, sid: &str, tid: &str, field: &str) -> Option<String> {
    let screen = body.screens.iter().find(|s| s.meta.id == sid)?;
    let t = screen
        .machine
        .transitions
        .iter()
        .find(|t| t.meta.id == tid)?;
    let passing = transient_states(screen, body);
    if !passing.contains(&t.to) {
        return None;
    }
    let state = screen.machine.states.iter().find(|s| s.meta.id == t.to)?;
    let reads = |text: &str| names(text).iter().any(|n| n == field);
    let effects_read = |effects: &[Effect]| {
        effects.iter().any(|e| match e {
            Effect::Run(r) => r.with.values().any(|v| reads(v)),
            Effect::Navigate(route) => body
                .navigation
                .routes
                .iter()
                .find(|r| r.meta.id == *route)
                .is_some_and(|r| r.params.values().any(|v| reads(v))),
            Effect::Exit(x) => x.with.values().any(|v| reads(v)),
        })
    };
    if effects_read(&t.effects) || effects_read(&state.entry) {
        return None;
    }
    let terminal = |id: &str| {
        screen
            .machine
            .states
            .iter()
            .any(|s| s.meta.id == id && s.terminal)
    };
    let leaving = |effects: &[Effect]| {
        effects.iter().any(|e| {
            matches!(e, Effect::Navigate(route) if body.navigation.routes.iter().any(|r| {
                r.meta.id == *route && matches!(r.kind, sherpa_ir::model::feature::RouteKind::Back)
            }))
        })
    };
    for out in screen
        .machine
        .transitions
        .iter()
        .filter(|o| o.from.contains(&t.to))
    {
        if out.guard.as_deref().is_some_and(reads)
            || out.assign.values().any(|v| reads(v))
            || effects_read(&out.effects)
        {
            return None;
        }
        let overwritten = out.assign.contains_key(field);
        let ended = terminal(&out.to) || leaving(&out.effects);
        if !overwritten && !ended {
            return None;
        }
    }
    Some(format!(
        "{sid} is in {} only within the step that enters it, and every way out assigns {field} again or ends the screen, so {tid}'s value of {field} is never seen.",
        t.to
    ))
}

fn visible_wherever_resting(body: &FeatureBody, sid: &str, nid: &str) -> Option<String> {
    let screen = body.screens.iter().find(|s| s.meta.id == sid)?;
    let cond = find_condition(&screen.view.nodes, nid)?;
    if names(cond)
        .iter()
        .any(|n| n != "state" && n != "true" && n != "false")
    {
        return None;
    }
    let passing = transient_states(screen, body);
    let resting: Vec<&str> = screen
        .machine
        .states
        .iter()
        .filter(|s| !s.terminal && !passing.contains(&s.meta.id))
        .map(|s| s.meta.id.as_str())
        .collect();
    for st in &resting {
        if !StateCondition::new(cond, st).eval()? {
            return None;
        }
    }
    Some(format!(
        "{nid}'s condition reads only the state and holds in every state of {sid} a step can end in ({}), so showing it always changes no record.",
        resting.join(", ")
    ))
}

fn find_condition<'n>(nodes: &'n [sherpa_ir::model::feature::Node], nid: &str) -> Option<&'n str> {
    for n in nodes {
        if n.meta().id == nid {
            return n.visible_when().map(String::as_str);
        }
        if let Some(c) = find_condition(n.children(), nid) {
            return Some(c);
        }
    }
    None
}

/// A condition on `state` alone: `state == "x"`, `state != "x"`, `!`, `&&`, `||`, parentheses,
/// `true` and `false`. Anything else is not evaluated.
struct StateCondition<'c> {
    tokens: Vec<String>,
    at: usize,
    state: &'c str,
}

impl<'c> StateCondition<'c> {
    fn new(text: &str, state: &'c str) -> Self {
        let mut tokens = Vec::new();
        let chars: Vec<char> = text.chars().collect();
        let mut i = 0;
        while i < chars.len() {
            let c = chars[i];
            if c.is_whitespace() {
                i += 1;
            } else if c == '"' || c == '\'' {
                let mut j = i + 1;
                while j < chars.len() && chars[j] != c {
                    j += 1;
                }
                tokens.push(chars[i..=j.min(chars.len() - 1)].iter().collect());
                i = j + 1;
            } else if c.is_alphanumeric() || c == '_' {
                let mut j = i;
                while j < chars.len() && (chars[j].is_alphanumeric() || chars[j] == '_') {
                    j += 1;
                }
                tokens.push(chars[i..j].iter().collect());
                i = j;
            } else {
                let two: String = chars[i..(i + 2).min(chars.len())].iter().collect();
                if ["==", "!=", "&&", "||"].contains(&two.as_str()) {
                    tokens.push(two);
                    i += 2;
                } else {
                    tokens.push(c.to_string());
                    i += 1;
                }
            }
        }
        Self {
            tokens,
            at: 0,
            state,
        }
    }

    fn eval(mut self) -> Option<bool> {
        let v = self.or()?;
        (self.at == self.tokens.len()).then_some(v)
    }

    fn peek(&self) -> Option<&str> {
        self.tokens.get(self.at).map(String::as_str)
    }

    fn next(&mut self) -> Option<String> {
        let t = self.tokens.get(self.at).cloned();
        self.at += 1;
        t
    }

    fn or(&mut self) -> Option<bool> {
        let mut v = self.and()?;
        while self.peek() == Some("||") {
            self.at += 1;
            v = self.and()? || v;
        }
        Some(v)
    }

    fn and(&mut self) -> Option<bool> {
        let mut v = self.unary()?;
        while self.peek() == Some("&&") {
            self.at += 1;
            v = self.unary()? && v;
        }
        Some(v)
    }

    fn unary(&mut self) -> Option<bool> {
        match self.peek()? {
            "!" => {
                self.at += 1;
                Some(!self.unary()?)
            }
            "(" => {
                self.at += 1;
                let v = self.or()?;
                (self.next()? == ")").then_some(v)
            }
            "true" => {
                self.at += 1;
                Some(true)
            }
            "false" => {
                self.at += 1;
                Some(false)
            }
            _ => self.compare(),
        }
    }

    fn compare(&mut self) -> Option<bool> {
        let left = self.next()?;
        let op = self.next()?;
        let right = self.next()?;
        let literal = |t: &str| {
            (t.len() >= 2 && (t.starts_with('"') || t.starts_with('\'')))
                .then(|| t[1..t.len() - 1].to_owned())
        };
        let (("state", _, _, Some(value)) | (_, Some(value), "state", _)) = (
            left.as_str(),
            literal(&left),
            right.as_str(),
            literal(&right),
        ) else {
            return None;
        };
        match op.as_str() {
            "==" => Some(self.state == value),
            "!=" => Some(self.state != value),
            _ => None,
        }
    }
}
