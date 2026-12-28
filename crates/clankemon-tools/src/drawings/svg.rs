//! A drawing as a tree that can be changed.

use std::{
    borrow::Cow,
    collections::{HashMap, HashSet},
    fs,
    path::Path,
};

use anyhow::{Context as _, Result};
use indexmap::IndexMap;
use roxmltree::NodeType;

use super::rig::{Axis, Form, Poses, of};
use crate::text::{pattern, short};

#[derive(Debug, Clone)]
pub struct Element {
    pub name: String,
    pub attributes: Vec<(String, String)>,
    inside: Vec<Inside>,
}

#[derive(Debug, Clone)]
enum Inside {
    Element(Element),
    Text(String),
}

impl Element {
    pub fn new(name: &str) -> Self {
        Self { name: name.into(), attributes: vec![], inside: vec![] }
    }

    /// `sheet.svg`, with all three forms in it.
    pub fn sheet(folder: &Path) -> Result<Self> {
        let file = folder.join("sheet.svg");
        let text = fs::read_to_string(&file).with_context(|| format!("{}", file.display()))?;
        Self::parse(&text).with_context(|| format!("{}", file.display()))
    }

    pub fn parse(text: &str) -> Result<Self> {
        let all = roxmltree::Document::parse(text)?;
        Ok(Self::from(all.root_element()))
    }

    fn from(node: roxmltree::Node) -> Self {
        let name = |namespace: Option<&str>, name: &str| match namespace {
            Some("http://www.w3.org/1999/xlink") => format!("xlink:{name}"),
            Some("http://www.w3.org/XML/1998/namespace") => format!("xml:{name}"),
            _ => name.to_owned(),
        };
        let inside = |it: roxmltree::Node| match it.node_type() {
            NodeType::Element => Some(Inside::Element(Self::from(it))),
            // Spaces between shapes mean nothing.
            NodeType::Text => {
                it.text().filter(|text| !text.trim().is_empty()).map(|text| Inside::Text(text.into()))
            }
            _ => None,
        };
        Self {
            name: node.tag_name().name().into(),
            attributes: node
                .attributes()
                .map(|it| (name(it.namespace(), it.name()), it.value().into()))
                .collect(),
            inside: node.children().filter_map(inside).collect(),
        }
    }

    pub fn get(&self, name: &str) -> Option<&str> {
        self.attributes.iter().find(|(key, _)| key == name).map(|(_, value)| value.as_str())
    }

    pub fn set(&mut self, name: &str, value: String) {
        match self.attributes.iter_mut().find(|(key, _)| key == name) {
            Some((_, old)) => *old = value,
            None => self.attributes.push((name.into(), value)),
        }
    }

    pub fn push(&mut self, child: Self) {
        self.inside.push(Inside::Element(child));
    }

    pub fn children(&self) -> impl Iterator<Item = &Self> {
        self.inside.iter().filter_map(|it| match it {
            Inside::Element(it) => Some(it),
            Inside::Text(_) => None,
        })
    }

    /// Puts everything that's inside into one group.
    pub fn grouped(mut self, transform: String) -> Self {
        let mut group = Self::new("g");
        group.set("transform", transform);
        group.inside = std::mem::take(&mut self.inside);
        self.push(group);
        self
    }

    /// This one and all inside it that have an id, from the first to the last.
    pub fn ids(&self) -> IndexMap<&str, &Self> {
        let mut all = IndexMap::new();
        self.collect(&mut all);
        all
    }

    fn collect<'a>(&'a self, all: &mut IndexMap<&'a str, &'a Self>) {
        if let Some(id) = self.get("id").filter(|id| !id.is_empty()) {
            all.insert(id, self);
        }
        self.children().for_each(|it| it.collect(all));
    }

    fn change(&mut self, does: &mut impl FnMut(&mut Self)) {
        does(self);
        for it in &mut self.inside {
            if let Inside::Element(it) = it {
                it.change(does);
            }
        }
    }

    pub fn text(&self) -> String {
        let mut out = String::new();
        self.write(&mut out, true);
        out
    }

    fn write(&self, out: &mut String, is_root: bool) {
        *out += &format!("<{}", self.name);
        if is_root {
            *out += r#" xmlns="http://www.w3.org/2000/svg""#;
            if self.uses_xlink() {
                *out += r#" xmlns:xlink="http://www.w3.org/1999/xlink""#;
            }
        }
        for (name, value) in &self.attributes {
            *out += &format!(" {name}=\"{}\"", escaped(value).replace('"', "&quot;"));
        }
        if self.inside.is_empty() {
            *out += " />";
            return;
        }
        *out += ">";
        for it in &self.inside {
            match it {
                Inside::Element(it) => it.write(out, false),
                Inside::Text(text) => *out += &escaped(text),
            }
        }
        *out += &format!("</{}>", self.name);
    }

    fn uses_xlink(&self) -> bool {
        self.attributes.iter().any(|(name, _)| name.starts_with("xlink:"))
            || self.children().any(Self::uses_xlink)
    }

    /// The names of what it uses: gradients, and shapes that are drawn again.
    fn uses(&self, all: &mut Vec<String>) {
        for (_, value) in &self.attributes {
            let link = pattern!(r"url\(#([\w-]+)|^#([\w-]+)$").captures_iter(value);
            all.extend(link.filter_map(|it| Some(it.get(1).or(it.get(2))?.as_str().to_owned())));
        }
        self.children().for_each(|it| it.uses(all));
    }
}

fn escaped(text: &str) -> Cow<'_, str> {
    if !text.contains(['&', '<', '>']) {
        return text.into();
    }
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").into()
}

/// The drawing of one form, with only the definitions that it uses.
pub fn alone(sheet: &Element, form: &Form, name: &str) -> Result<Element> {
    let found = sheet.ids();
    let part = *found.get(name).with_context(|| format!("there's no {name} in sheet.svg"))?;
    let (mut wanted, mut todo) = (HashSet::new(), vec![part]);
    while let Some(it) = todo.pop() {
        let mut uses = Vec::new();
        it.uses(&mut uses);
        for name in uses {
            if let Some((name, it)) = found.get_key_value(name.as_str())
                && wanted.insert(*name)
            {
                todo.push(it);
            }
        }
    }
    let inside = part.ids();
    let mut svg = Element::new("svg");
    svg.set("viewBox", form.frame.map(|x| short(x, 6)).join(" "));
    let mut defs = Element::new("defs");
    for (id, it) in &found {
        if wanted.contains(id) && !inside.contains_key(id) {
            defs.push((*it).clone());
        }
    }
    if defs.children().next().is_some() {
        svg.push(defs);
    }
    svg.push(part.clone());
    Ok(svg)
}

/// As text, with one decimal in its coordinates. That's precise enough.
pub fn slim(svg: &Element) -> String {
    let text = svg.text();
    let text = pattern!(r#" (?:d|points)="[^"]*""#).replace_all(&text, |it: &regex::Captures| {
        let shorter = |number: &regex::Captures| {
            let text = format!("{:.1}", number[0].parse::<f64>().expect("the pattern only finds numbers"));
            text.strip_suffix(".0").map(String::from).unwrap_or(text)
        };
        pattern!(r"-?\d*\.\d+").replace_all(&it[0], shorter).into_owned()
    });
    pattern!(r">\s+<").replace_all(&text, "><").into_owned()
}

/// The drawing with its joints like this, and with these switches on.
pub fn posed(svg: &Element, form: &Form, poses: &Poses, on: &[&str]) -> Element {
    let (mut transforms, mut seen) = (HashMap::new(), HashMap::new());
    for (name, pose) in &form.with_followers(poses) {
        let ([x, y], [dx, dy, deg, sx, sy]) = (form.joints[name].at, Axis::ALL.map(|axis| of(pose, axis)));
        let transform = format!(
            "translate({dx} {dy}) rotate({deg} {x} {y}) translate({x} {y}) scale({sx} {sy}) translate({} {})",
            -x, -y
        );
        transforms.extend(form.groups(name).into_iter().map(|id| (id.to_owned(), transform.clone())));
    }
    for switch in on.iter().filter_map(|name| form.switches.get(*name)) {
        seen.extend(switch.show.iter().map(|id| (id.as_str(), "1")));
        seen.extend(switch.hide.iter().map(|id| (id.as_str(), "0")));
    }
    let mut svg = svg.clone();
    svg.change(&mut |it| {
        let Some(id) = it.get("id").map(String::from) else { return };
        if let Some(transform) = transforms.get(&id) {
            it.set("transform", transform.clone());
        }
        if let Some(opacity) = seen.get(id.as_str()) {
            it.set("opacity", (*opacity).into());
        }
    });
    svg
}

/// The drawing with this movement.
pub fn moving(svg: &str, style: &str) -> String {
    svg.replacen("</svg>", &format!("<style>{style}</style></svg>"), 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHEET: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 9 9">
        <defs><linearGradient id="a"/><linearGradient id="b" href="#c"/><linearGradient id="c"/></defs>
        <g id="baby"><path id="it" fill="url(#b)" d="M0.04 1.26 L-2.96,3"/></g><g id="grown"/></svg>"##;

    fn form() -> Form {
        serde_json::from_str(
            r#"{"about": "", "box": [0, 0.5, 10, 10], "joints": {"it": {"at": [1, 2]}},
                "switches": {"on": {"show": ["it"]}}}"#,
        )
        .unwrap()
    }

    #[test]
    fn a_form_only_takes_what_it_uses() {
        let svg = alone(&Element::parse(SHEET).unwrap(), &form(), "baby").unwrap();
        assert_eq!(
            slim(&svg),
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0.5 10 10"><defs><linearGradient id="b" href="#c" /><linearGradient id="c" /></defs><g id="baby"><path id="it" fill="url(#b)" d="M0 1.3 L-3,3" /></g></svg>"##
        );
    }

    #[test]
    fn a_pose_moves_and_shows() {
        let poses = Poses::from([("it".into(), [(Axis::Deg, 9.0)].into())]);
        let svg = posed(&Element::parse(SHEET).unwrap(), &form(), &poses, &["on"]);
        let ids = svg.ids();
        assert_eq!(ids["it"].get("opacity"), Some("1"));
        let transform = "translate(0 0) rotate(9 1 2) translate(1 2) scale(1 1) translate(-1 -2)";
        assert_eq!(ids["it"].get("transform"), Some(transform));
    }
}
