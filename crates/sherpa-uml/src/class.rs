//! D1, the class diagram of a file's types, errors and events, and D2, a port as an interface.

use serde::Serialize;
use sherpa_ir::IrFile;
use sherpa_ir::link::Links;
use sherpa_ir::model::common::{Field, Fielded};
use sherpa_ir::model::domain::TypeDef;
use sherpa_ir::model::port::PortBody;
use sherpa_ir::project::Entry;
use sherpa_ir::report::join;

use crate::build::{Builder, element_id, member, source};
use crate::model::{
    CompartmentKind, Diagram, DiagramKind, EdgeEnd, EdgeKind, Member, Multiplicity, NodeKind,
    Param, Stereotype,
};

/// A value's serde word: `"user-content"` gives `user-content`.
pub fn word<T: Serialize>(value: &T) -> String {
    match serde_json::to_value(value) {
        Ok(serde_json::Value::String(s)) => s,
        Ok(other) => other.to_string(),
        Err(_) => String::new(),
    }
}

/// A field type taken apart: the named type, how many, and a map's key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shape<'t> {
    /// The innermost named type.
    pub inner: &'t str,
    /// How many.
    pub multiplicity: Multiplicity,
    /// A map's key type.
    pub key: Option<&'t str>,
}

fn unwrap<'t>(ty: &'t str, outer: &str) -> Option<&'t str> {
    ty.strip_prefix(outer)?
        .strip_prefix('<')?
        .strip_suffix('>')
        .map(str::trim)
}

/// The shape of a type written in the IR.
#[must_use]
pub fn shape(ty: &str) -> Shape<'_> {
    let one = Multiplicity {
        lower: 1,
        upper: Some(1),
    };
    let base = |t| {
        let mut t = t;
        loop {
            if let Some(i) = unwrap(t, "list").or_else(|| unwrap(t, "optional")) {
                t = i;
            } else if let Some(i) = unwrap(t, "map") {
                t = i.split_once(',').map_or(i, |(_, v)| v.trim());
            } else {
                return t;
            }
        }
    };
    if let Some(i) = unwrap(ty, "list") {
        Shape {
            inner: base(i),
            multiplicity: Multiplicity {
                lower: 0,
                upper: None,
            },
            key: None,
        }
    } else if let Some(i) = unwrap(ty, "optional") {
        Shape {
            inner: base(i),
            multiplicity: Multiplicity {
                lower: 0,
                upper: Some(1),
            },
            key: None,
        }
    } else if let Some(i) = unwrap(ty, "map") {
        let (k, v) = i
            .split_once(',')
            .map_or((i, i), |(k, v)| (k.trim(), v.trim()));
        Shape {
            inner: base(v),
            multiplicity: Multiplicity {
                lower: 0,
                upper: None,
            },
            key: Some(k),
        }
    } else {
        Shape {
            inner: ty,
            multiplicity: one,
            key: None,
        }
    }
}

/// The class kind of a type definition.
const fn type_stereotype(def: &TypeDef) -> Stereotype {
    match def {
        TypeDef::Entity(_) => Stereotype::Entity,
        TypeDef::Value(_) => Stereotype::Value,
        TypeDef::Enum(_) => Stereotype::Enumeration,
    }
}

/// The pointer of a type definition at `index` under `list`.
fn type_pointer(list: &str, index: usize, def: &TypeDef) -> String {
    let tag = match def {
        TypeDef::Entity(_) => "entity",
        TypeDef::Value(_) => "value",
        TypeDef::Enum(_) => "enum",
    };
    join(&join(list, index), tag)
}

/// The attributes of fields.
fn attributes(
    entry: &Entry,
    node: &str,
    base: &str,
    fields: &[Field],
    identity: Option<&str>,
) -> Vec<Member> {
    fields
        .iter()
        .enumerate()
        .map(|(i, f)| {
            let p = join(&join(base, "fields"), i);
            let mut m = member(node, &p, &f.meta.id, Some(&f.ty), Some(source(entry, &p)));
            if identity == Some(f.meta.id.as_str()) {
                m.text = Some("{id}".to_owned());
            }
            m
        })
        .collect()
}

/// Draws the types of a file (`list` is the pointer of their list).
fn draw_types(b: &mut Builder<'_>, links: &Links<'_>, list: &str, types: &[TypeDef]) {
    let entry = b.entry();
    for (i, def) in types.iter().enumerate() {
        let p = type_pointer(list, i, def);
        let id = element_id(entry, &p);
        let attrs = attributes(
            entry,
            &id,
            &p,
            def.fields(),
            match def {
                TypeDef::Entity(e) => Some(e.identity.as_str()),
                _ => None,
            },
        );
        let constraints: Vec<Member> = def
            .invariants()
            .iter()
            .enumerate()
            .map(|(j, c)| {
                let cp = join(&join(&p, "invariants"), j);
                let mut m = member(&id, &cp, &c.meta.id, None, Some(source(entry, &cp)));
                m.text = Some(c.expr.clone());
                m
            })
            .collect();
        let literals: Vec<Member> = match def {
            TypeDef::Enum(e) => e
                .values
                .iter()
                .enumerate()
                .map(|(j, v)| {
                    let vp = join(&join(&p, "values"), j);
                    member(&id, &vp, &v.id, None, Some(source(entry, &vp)))
                })
                .collect(),
            _ => Vec::new(),
        };
        b.element(
            entry,
            &p,
            NodeKind::Class,
            &def.meta().id,
            &def.meta().title,
        )
        .stereotypes(&[type_stereotype(def)])
        .compartment(CompartmentKind::Attributes, attrs)
        .compartment(CompartmentKind::Literals, literals)
        .compartment(CompartmentKind::Constraints, constraints);
    }
    for (i, def) in types.iter().enumerate() {
        let p = type_pointer(list, i, def);
        for (j, f) in def.fields().iter().enumerate() {
            let fp = join(&join(&p, "fields"), j);
            relate(b, links, list, types, &element_id(entry, &p), &fp, f);
        }
    }
}

/// The edge a field draws to the type it names, if that type is a class of this file or another.
fn relate(
    b: &mut Builder<'_>,
    links: &Links<'_>,
    list: &str,
    types: &[TypeDef],
    from: &str,
    fp: &str,
    f: &Field,
) {
    let entry = b.entry();
    let s = shape(&f.ty);
    let target = if let Some(k) = types.iter().position(|t| t.meta().id == s.inner) {
        Some((
            element_id(entry, &type_pointer(list, k, &types[k])),
            &types[k],
        ))
    } else if let Some((alias, name)) = s.inner.split_once('.') {
        imported(b, links, alias, name)
    } else {
        None
    };
    let Some((to, def)) = target else {
        return;
    };
    let kind = match def {
        TypeDef::Entity(_) => EdgeKind::Association,
        TypeDef::Value(_) => EdgeKind::Composition,
        TypeDef::Enum(_) => EdgeKind::Dependency,
    };
    let mut end = EdgeEnd::at(to);
    end.role = Some(f.meta.id.clone());
    end.multiplicity = Some(s.multiplicity);
    let mut from_end = EdgeEnd::at(from);
    from_end.member = Some(format!("{from}{fp}"));
    from_end.navigable = false;
    let src = source(entry, fp);
    let mut e = b.edge(element_id(entry, fp), kind, from_end, end);
    e.source(src);
    if let Some(k) = s.key {
        e.tag("qualifier", k);
    }
}

/// The node of a type another file declares, in that file's package frame.
fn imported<'s>(
    b: &mut Builder<'_>,
    links: &Links<'s>,
    alias: &str,
    name: &str,
) -> Option<(String, &'s TypeDef)> {
    let entry = b.entry();
    let provider = links.of(&entry.ir.header().id)?.get(alias)?.provider;
    let (list, types): (&str, &[TypeDef]) = match &provider.ir {
        IrFile::Domain(d) => ("/types", &d.body.types),
        IrFile::Port(p) => ("/types", &p.body.types),
        _ => return None,
    };
    let k = types.iter().position(|t| t.meta().id == name)?;
    let def = &types[k];
    let id = element_id(provider, &type_pointer(list, k, def));
    if !b.has(&id) {
        let group = b.synthetic(&format!("package/{alias}"));
        b.group(
            &group,
            &format!("{alias} ({})", provider.ir.header().id),
            Vec::new(),
            None,
        );
        let src = source(provider, &type_pointer(list, k, def));
        b.uses(provider);
        b.node(id.clone(), NodeKind::Class, &format!("{alias}.{name}"))
            .stereotypes(&[type_stereotype(def), Stereotype::Imported])
            .title(&def.meta().title)
            .group(&group)
            .source(src);
    }
    Some((id, def))
}

/// Draws errors or events as classes.
fn draw_fielded(b: &mut Builder<'_>, list: &str, items: &[Fielded], stereotype: Stereotype) {
    let entry = b.entry();
    for (i, item) in items.iter().enumerate() {
        let p = join(list, i);
        let id = element_id(entry, &p);
        let attrs = attributes(entry, &id, &p, &item.fields, None);
        b.element(entry, &p, NodeKind::Class, &item.meta.id, &item.meta.title)
            .stereotypes(&[stereotype])
            .compartment(CompartmentKind::Attributes, attrs);
    }
}

/// D1: the class diagram of a domain file.
#[must_use]
pub fn domain(entry: &Entry, links: &Links<'_>) -> Option<Diagram> {
    let IrFile::Domain(d) = &entry.ir else {
        return None;
    };
    let mut b = Builder::new(
        entry,
        DiagramKind::Class,
        None,
        format!("{}: types", d.header.title),
    );
    draw_types(&mut b, links, "/types", &d.body.types);
    draw_fielded(&mut b, "/errors", &d.body.errors, Stereotype::Error);
    draw_fielded(&mut b, "/events", &d.body.events, Stereotype::Signal);
    Some(b.finish())
}

/// The port's notes: capabilities and data use.
fn notes(entry: &Entry, node: &str, body: &PortBody) -> Vec<Member> {
    let caps = body.capabilities.iter().enumerate().map(|(i, c)| {
        let p = join("/capabilities", i);
        let mut m = member(
            node,
            &p,
            &word(&c.capability),
            None,
            Some(source(entry, &p)),
        );
        m.text = c
            .purpose
            .get("en")
            .or_else(|| c.purpose.values().next())
            .cloned();
        m
    });
    let data = body.data.iter().enumerate().map(|(i, d)| {
        let p = join("/data", i);
        member(node, &p, &word(&d.kind), None, Some(source(entry, &p)))
    });
    caps.chain(data).collect()
}

/// D2: a port as an interface, with its types, errors and events.
#[must_use]
pub fn port(entry: &Entry, links: &Links<'_>) -> Option<Diagram> {
    let IrFile::Port(d) = &entry.ir else {
        return None;
    };
    let body = &d.body;
    let mut b = Builder::new(
        entry,
        DiagramKind::Class,
        None,
        format!("{}: interface", d.header.title),
    );
    let port_id = element_id(entry, "");
    let ops: Vec<Member> = body
        .operations
        .iter()
        .enumerate()
        .map(|(i, op)| {
            let p = join("/operations", i);
            let mut m = member(
                &port_id,
                &p,
                &op.meta.id,
                Some(&op.output),
                Some(source(entry, &p)),
            );
            m.params = op
                .input
                .iter()
                .map(|f| Param {
                    name: f.meta.id.clone(),
                    type_ref: f.ty.clone(),
                })
                .collect();
            m
        })
        .collect();
    let port_notes = notes(entry, &port_id, body);
    {
        let mut n = b.node(port_id.clone(), NodeKind::Class, &d.header.id);
        n.stereotypes(&[Stereotype::Interface])
            .title(&d.header.title)
            .source(source(entry, ""))
            .compartment(CompartmentKind::Operations, ops)
            .compartment(CompartmentKind::Notes, port_notes)
            .tag(
                "owner",
                format!("{}: {}", word(&body.owner.party), body.owner.name),
            );
        if body.optional {
            n.tag("optional", "true");
        }
    }
    draw_types(&mut b, links, "/types", &body.types);
    draw_fielded(&mut b, "/errors", &body.errors, Stereotype::Error);
    draw_fielded(&mut b, "/events", &body.events, Stereotype::Signal);
    for (i, op) in body.operations.iter().enumerate() {
        for (j, r) in op.raises.iter().enumerate() {
            let Some(k) = body.errors.iter().position(|e| e.meta.id == r.error) else {
                continue;
            };
            let rp = join(&join(&join("/operations", i), "raises"), j);
            let mut from = EdgeEnd::at(&port_id);
            from.member = Some(format!("{port_id}{}", join("/operations", i)));
            let src = source(entry, &rp);
            b.edge(
                element_id(entry, &rp),
                EdgeKind::Dependency,
                from,
                EdgeEnd::at(element_id(entry, &join("/errors", k))),
            )
            .stereotypes(&[Stereotype::Raises])
            .tag("effect", word(&r.effect))
            .source(src);
        }
    }
    Some(b.finish())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shapes() {
        assert_eq!(shape("list<domain.Loan>").inner, "domain.Loan");
        assert_eq!(shape("list<domain.Loan>").multiplicity.render(), "0..*");
        assert_eq!(shape("optional<string>").multiplicity.render(), "0..1");
        assert_eq!(shape("Friend").multiplicity.render(), "1");
        let m = shape("map<string, list<Friend>>");
        assert_eq!((m.inner, m.key), ("Friend", Some("string")));
    }
}
