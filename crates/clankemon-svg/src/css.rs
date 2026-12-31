//! The small part of CSS that a clankemon's drawing may use: `@keyframes` that move, turn, scale or
//! fade a part. Everything else is skipped, with a warning.

use std::collections::HashMap;

use resvg::tiny_skia::Transform;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
    Translate(f32, f32),
    Rotate(f32),
    Scale(f32, f32),
}

#[derive(Clone, Debug, Default)]
struct Keyframe {
    at: f32,
    transform: Option<Vec<Step>>,
    opacity: Option<f32>,
    /// How it goes on from here to the next one, if that's different from the rest.
    easing: Option<Easing>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Easing {
    Linear,
    Bezier(f32, f32, f32, f32),
}

/// How one part of a drawing moves.
#[derive(Clone, Debug)]
pub struct Animation {
    frames: Vec<Keyframe>,
    seconds: f32,
    delay: f32,
    easing: Easing,
    origin: (f32, f32),
}

/// Where a part is at one moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub transform: Transform,
    /// Only if the animation sets one. It then replaces the drawing's own, as in a browser.
    pub opacity: Option<f32>,
}

impl Animation {
    /// How long it takes, until it starts again.
    pub fn seconds(&self) -> f32 {
        self.seconds
    }

    pub fn pose(&self, time: f32) -> Pose {
        Pose { transform: around(self.origin, &self.steps(time)), opacity: self.opacity(time) }
    }

    fn part(&self, time: f32) -> f32 {
        ((time - self.delay) / self.seconds).rem_euclid(1.0)
    }

    fn steps(&self, time: f32) -> Vec<Step> {
        self.between(self.part(time), |k| k.transform.as_ref())
            .map(|(a, b, u)| a.iter().zip(b).map(|(a, b)| mix_step(*a, *b, u)).collect())
            .unwrap_or_default()
    }

    fn opacity(&self, time: f32) -> Option<f32> {
        self.between(self.part(time), |k| k.opacity.as_ref()).map(|(a, b, u)| mix(*a, *b, u).clamp(0.0, 1.0))
    }

    /// The pose on the way from one movement to another: `left` is how much of the old one is still there.
    /// Below 0, it goes a bit too far, like an arm that swings up. `own` is how solid the part is when
    /// nothing else says it. Without a movement, a part is in its normal pose.
    pub fn change(
        (old, before): (Option<&Self>, f32),
        (new, now): (Option<&Self>, f32),
        left: f32,
        own: f32,
    ) -> Pose {
        let steps = |it: Option<&Self>, time| it.map(|a| a.steps(time)).unwrap_or_default();
        let (mut a, mut b) = (steps(old, before), steps(new, now));
        let still = |steps: &[Step]| steps.iter().map(|s| s.normal()).collect();
        if a.is_empty() {
            a = still(&b);
        } else if b.is_empty() {
            b = still(&a);
        }
        let kinds = |steps: &[Step]| steps.iter().map(std::mem::discriminant).collect::<Vec<_>>();
        // Eyes and mouths don't fade, they open.
        let (it, time) = if left > 0.5 { (old, before) } else { (new, now) };
        let opacity = Some(it.and_then(|a| a.opacity(time)).unwrap_or(own));
        let has_steps = |it: &&Self| it.frames.iter().any(|f| f.transform.is_some());
        let origin = new.filter(has_steps).or(old.filter(has_steps)).map_or((0.0, 0.0), |it| it.origin);
        if kinds(&a) != kinds(&b) {
            let steps = if left > 0.5 { a } else { b };
            return Pose { transform: around(origin, &steps), opacity };
        }
        let steps: Vec<_> = a.iter().zip(&b).map(|(a, b)| mix_step(*b, *a, left)).collect();
        Pose { transform: around(origin, &steps), opacity }
    }

    /// The first moment when it starts again, if the end doesn't fit the start.
    pub fn restarts(&self) -> Option<f32> {
        let at = self.delay.rem_euclid(self.seconds) + self.seconds;
        let [end, start] = [at - 1e-3, at + 1e-3].map(|t| self.pose(t));
        let [a, b] = [end.transform, start.transform];
        let turns = [a.sx - b.sx, a.kx - b.kx, a.ky - b.ky, a.sy - b.sy].iter().any(|d| d.abs() > 0.03);
        let moves = (a.tx - b.tx).abs().max((a.ty - b.ty).abs()) > 1.5;
        let fades = end.opacity.zip(start.opacity).is_some_and(|(a, b)| (a - b).abs() > 0.1);
        (turns || moves || fades).then_some(at)
    }

    /// The two keyframes around `t` that set a value, and how far we are between them.
    fn between<'a, T>(
        &'a self,
        t: f32,
        get: impl Fn(&'a Keyframe) -> Option<&'a T>,
    ) -> Option<(&'a T, &'a T, f32)> {
        let mut before = None;
        for k in &self.frames {
            let Some(value) = get(k) else { continue };
            if k.at <= t {
                before = Some((k.at, value, k.easing));
                continue;
            }
            let (from, a, easing) = before.unwrap_or((k.at, value, None));
            let u = if k.at > from { (t - from) / (k.at - from) } else { 0.0 };
            return Some((a, value, easing.unwrap_or(self.easing).at(u.clamp(0.0, 1.0))));
        }
        before.map(|(_, v, _)| (v, v, 0.0))
    }
}

impl Easing {
    fn at(self, x: f32) -> f32 {
        let Easing::Bezier(x1, y1, x2, y2) = self else { return x };
        let curve = |t: f32, p: f32, q: f32| {
            3.0 * (1.0 - t).powi(2) * t * p + 3.0 * (1.0 - t) * t * t * q + t.powi(3)
        };
        let (mut low, mut high) = (0.0f32, 1.0f32);
        for _ in 0..16 {
            let mid = (low + high) / 2.0;
            if curve(mid, x1, x2) < x { low = mid } else { high = mid }
        }
        curve((low + high) / 2.0, y1, y2)
    }
}

fn mix(a: f32, b: f32, u: f32) -> f32 {
    a + (b - a) * u
}

fn mix_step(a: Step, b: Step, u: f32) -> Step {
    match (a, b) {
        (Step::Translate(ax, ay), Step::Translate(bx, by)) => Step::Translate(mix(ax, bx, u), mix(ay, by, u)),
        (Step::Rotate(a), Step::Rotate(b)) => Step::Rotate(mix(a, b, u)),
        (Step::Scale(ax, ay), Step::Scale(bx, by)) => Step::Scale(mix(ax, bx, u), mix(ay, by, u)),
        // `parse` made sure that they have the same shape.
        _ => a.normal(),
    }
}

impl Step {
    /// The same step when it does nothing.
    fn normal(self) -> Self {
        match self {
            Self::Translate(..) => Self::Translate(0.0, 0.0),
            Self::Rotate(_) => Self::Rotate(0.0),
            Self::Scale(..) => Self::Scale(1.0, 1.0),
        }
    }
}

fn around((x, y): (f32, f32), steps: &[Step]) -> Transform {
    if steps.is_empty() {
        return Transform::identity();
    }
    let moved = steps.iter().fold(Transform::from_translate(x, y), |m, step| {
        m.pre_concat(match *step {
            Step::Translate(x, y) => Transform::from_translate(x, y),
            Step::Rotate(a) => Transform::from_rotate(a),
            Step::Scale(x, y) => Transform::from_scale(x, y),
        })
    });
    moved.pre_translate(-x, -y)
}

/// Reads the text of a drawing's `<style>`. Gives the animation for each part's id.
pub fn parse(css: &str, warnings: &mut Vec<String>) -> HashMap<String, Animation> {
    let mut keyframes = HashMap::new();
    let mut rules = Vec::new();
    for (head, body) in blocks(&strip_comments(css)) {
        if let Some(name) = head.strip_prefix("@keyframes") {
            let name = name.trim().to_string();
            keyframes.insert(name.clone(), parse_keyframes(&name, &body, warnings));
        } else if head.starts_with('@') {
            warnings.push(format!("`{head}` is ignored. Only `@keyframes` works here"));
        } else {
            rules.push((head, body));
        }
    }

    let mut found = HashMap::new();
    for (head, body) in rules {
        for selector in head.split(',').map(str::trim) {
            let Some(id) = selector.strip_prefix('#').filter(|id| is_name(id)) else {
                warnings.push(format!(
                    "`{selector}` is ignored. Only `#name` works here, and colors belong on the shapes, such as \
                     fill=\"#ffffff\""
                ));
                continue;
            };
            if let Some(animation) = parse_rule(id, &body, &keyframes, warnings) {
                found.insert(id.to_string(), animation);
            }
        }
    }
    found
}

fn parse_rule(
    id: &str,
    body: &str,
    keyframes: &HashMap<String, Vec<Keyframe>>,
    warnings: &mut Vec<String>,
) -> Option<Animation> {
    let mut origin = (0.0, 0.0);
    let mut animation = None;
    for (name, value) in declarations(body) {
        match name {
            "transform-origin" => match numbers(value).as_slice() {
                [x, y] => origin = (*x, *y),
                _ => warnings.push(format!("#{id}: `transform-origin: {value}` needs two px values, such as `120px 200px`")),
            },
            "animation" => animation = Some(value),
            _ => warnings.push(format!(
                "#{id}: `{name}` is ignored. Only `animation` and `transform-origin` work in the style, and the \
                 rest belongs on the shape"
            )),
        }
    }

    let value = animation?;
    let (mut frames, mut times, mut easing) = (None, Vec::new(), Easing::Bezier(0.25, 0.1, 0.25, 1.0));
    for word in words(value) {
        if let Some(seconds) = seconds(word) {
            times.push(seconds);
        } else if let Some(e) = parse_easing(word) {
            easing = e;
        } else if let Some(k) = keyframes.get(word) {
            frames = Some(k.clone());
        } else if word != "infinite" {
            warnings.push(format!(
                "#{id}: `{word}` in `animation` is ignored. It takes a @keyframes name, a time, a delay, an \
                 easing and `infinite`"
            ));
        }
    }
    let Some(frames) = frames.filter(|f| !f.is_empty()) else {
        warnings.push(format!("#{id}: `animation: {value}` names no keyframes in this file"));
        return None;
    };
    let seconds = times.first().copied().unwrap_or(0.0);
    if seconds <= 0.0 {
        warnings.push(format!("#{id}: `animation: {value}` needs a time, such as `2s`"));
        return None;
    }
    Some(Animation { frames, seconds, delay: times.get(1).copied().unwrap_or(0.0), easing, origin })
}

fn parse_keyframes(name: &str, body: &str, warnings: &mut Vec<String>) -> Vec<Keyframe> {
    let mut frames = Vec::new();
    for (head, body) in blocks(body) {
        let mut frame = Keyframe::default();
        for (property, value) in declarations(&body) {
            match property {
                "opacity" => frame.opacity = value.parse().ok(),
                "animation-timing-function" => frame.easing = parse_easing(value),
                "transform" => match parse_transform(value) {
                    Some(steps) => frame.transform = Some(steps),
                    None => warnings.push(format!(
                        "@keyframes {name}: `{value}` is ignored. Use `translate(…px, …px)`, `rotate(…deg)` or \
                         `scale(…)`"
                    )),
                },
                _ => warnings.push(format!(
                    "@keyframes {name}: `{property}` is ignored. Only `transform`, `opacity` and `animation-timing-function` work"
                )),
            }
        }
        for at in head.split(',').map(str::trim) {
            let at = match at {
                "from" => Some(0.0),
                "to" => Some(1.0),
                _ => at.strip_suffix('%').and_then(|n| n.parse::<f32>().ok()).map(|n| n / 100.0),
            };
            match at {
                Some(at) => frames.push(Keyframe { at, ..frame.clone() }),
                None => warnings.push(format!("@keyframes {name}: `{head}` isn't a percentage")),
            }
        }
    }
    frames.sort_by(|a, b| a.at.total_cmp(&b.at));

    let shape = |steps: &[Step]| steps.iter().map(std::mem::discriminant).collect::<Vec<_>>();
    let mut shapes = frames.iter().filter_map(|f| f.transform.as_deref()).map(shape);
    let first = shapes.next();
    if shapes.any(|s| Some(s) != first) {
        warnings.push(format!(
            "@keyframes {name}: every step needs the same transforms in the same order, so it doesn't move"
        ));
        for frame in &mut frames {
            frame.transform = None;
        }
    }
    frames
}

fn parse_transform(value: &str) -> Option<Vec<Step>> {
    if value == "none" {
        return Some(Vec::new());
    }
    words(value)
        .map(|word| {
            let (name, args) = word.strip_suffix(')')?.split_once('(')?;
            let n = numbers(args);
            Some(match (name, n.as_slice()) {
                ("translate", [x]) => Step::Translate(*x, 0.0),
                ("translate", [x, y]) => Step::Translate(*x, *y),
                ("translateX", [x]) => Step::Translate(*x, 0.0),
                ("translateY", [y]) => Step::Translate(0.0, *y),
                ("rotate", [a]) => Step::Rotate(*a),
                ("scale", [s]) => Step::Scale(*s, *s),
                ("scale", [x, y]) => Step::Scale(*x, *y),
                ("scaleX", [x]) => Step::Scale(*x, 1.0),
                ("scaleY", [y]) => Step::Scale(1.0, *y),
                _ => return None,
            })
        })
        .collect()
}

fn parse_easing(word: &str) -> Option<Easing> {
    Some(match word {
        "linear" => Easing::Linear,
        "ease" => Easing::Bezier(0.25, 0.1, 0.25, 1.0),
        "ease-in" => Easing::Bezier(0.42, 0.0, 1.0, 1.0),
        "ease-out" => Easing::Bezier(0.0, 0.0, 0.58, 1.0),
        "ease-in-out" => Easing::Bezier(0.42, 0.0, 0.58, 1.0),
        _ => {
            let args = word.strip_prefix("cubic-bezier(")?.strip_suffix(')')?;
            let [x1, y1, x2, y2] = numbers(args).try_into().ok()?;
            Easing::Bezier(x1, y1, x2, y2)
        }
    })
}

fn is_name(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

fn seconds(word: &str) -> Option<f32> {
    match word.strip_suffix("ms") {
        Some(n) => n.parse::<f32>().ok().map(|n| n / 1000.0),
        None => word.strip_suffix('s')?.parse().ok(),
    }
}

/// Numbers with `px`, `deg` or no unit. Another unit gives an empty list, so the caller warns.
fn numbers(s: &str) -> Vec<f32> {
    s.split([',', ' '])
        .filter(|w| !w.is_empty())
        .map(|w| w.trim_end_matches("px").trim_end_matches("deg").parse().ok())
        .collect::<Option<_>>()
        .unwrap_or_default()
}

/// Splits at spaces, but not inside brackets.
fn words(s: &str) -> impl Iterator<Item = &str> {
    let mut depth = 0;
    s.split(move |c: char| {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            _ => {}
        }
        c.is_whitespace() && depth == 0
    })
    .filter(|w| !w.is_empty())
}

fn declarations(body: &str) -> impl Iterator<Item = (&str, &str)> {
    body.split(';').filter_map(|d| d.split_once(':')).map(|(a, b)| (a.trim(), b.trim()))
}

fn strip_comments(css: &str) -> String {
    let mut out = String::new();
    let mut rest = css;
    while let Some((before, after)) = rest.split_once("/*") {
        out.push_str(before);
        rest = after.split_once("*/").map_or("", |(_, r)| r);
    }
    out + rest
}

/// `head { body }` pairs at the outermost level.
fn blocks(css: &str) -> Vec<(String, String)> {
    let (mut found, mut depth, mut start, mut head) = (Vec::new(), 0, 0, String::new());
    for (i, c) in css.char_indices() {
        match c {
            '{' => {
                if depth == 0 {
                    head = css[start..i].trim().to_string();
                    start = i + 1;
                }
                depth += 1;
            }
            '}' if depth > 0 => {
                depth -= 1;
                if depth == 0 {
                    found.push((std::mem::take(&mut head), css[start..i].to_string()));
                    start = i + 1;
                }
            }
            _ => {}
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(css: &str) -> (Animation, Vec<String>) {
        let mut warnings = Vec::new();
        let mut all = parse(css, &mut warnings);
        (all.remove("a").expect("an animation for #a"), warnings)
    }

    #[test]
    fn moves_between_keyframes_and_starts_again() {
        let (a, w) = one(
            "#a { animation: m 2s linear infinite; }
             @keyframes m { 0% { transform: translate(0px, 0px); } 100% { transform: translate(10px, -4px); } }",
        );
        assert!(w.is_empty(), "{w:?}");
        assert_eq!(a.pose(1.0).transform, Transform::from_translate(5.0, -2.0));
        assert_eq!(a.pose(3.0).transform, a.pose(1.0).transform);
    }

    #[test]
    fn turns_around_its_origin() {
        let (a, _) = one("#a { transform-origin: 10px 20px; animation: r 1s linear infinite; }
             @keyframes r { from { transform: rotate(0deg); } to { transform: rotate(180deg); } }");
        let mut p = resvg::tiny_skia::Point::from_xy(10.0, 20.0);
        a.pose(0.7).transform.map_point(&mut p);
        assert!((p.x - 10.0).abs() < 1e-3 && (p.y - 20.0).abs() < 1e-3);
    }

    #[test]
    fn fades_without_moving() {
        let (a, w) = one("#a { animation: f 1s linear infinite; }
             @keyframes f { 0%, 100% { opacity: 1; } 50% { opacity: 0; } }");
        assert!(w.is_empty(), "{w:?}");
        assert_eq!(a.pose(0.25), Pose { transform: Transform::identity(), opacity: Some(0.5) });
    }

    #[test]
    fn each_step_can_have_its_own_easing() {
        let (a, w) = one("#a { animation: f 1s linear infinite; }
             @keyframes f { 0% { opacity: 0; animation-timing-function: ease-in } 50% { opacity: 1 } 100% { opacity: 0 } }");
        assert!(w.is_empty(), "{w:?}");
        assert!(a.pose(0.25).opacity.unwrap() < 0.4, "it starts slowly");
        assert!((a.pose(0.75).opacity.unwrap() - 0.5).abs() < 0.01, "the rest is even");
    }

    #[test]
    fn ease_in_out_is_slow_at_the_ends_and_even_in_the_middle() {
        let e = parse_easing("ease-in-out").unwrap();
        assert!(e.at(0.1) < 0.05 && e.at(0.9) > 0.95);
        assert!((e.at(0.5) - 0.5).abs() < 1e-3);
    }

    #[test]
    fn warns_about_what_it_ignores() {
        let (_, w) = one(".b { fill: red; } #a { fill: red; animation: m 1s; }
             @keyframes m { 0% { transform: skewX(3deg); } 100% { opacity: 0; } }");
        assert_eq!(w.len(), 3, "{w:?}");
    }

    #[test]
    fn different_transforms_in_one_animation_dont_move() {
        let (a, w) = one("#a { animation: m 1s; }
             @keyframes m { 0% { transform: rotate(3deg); } 100% { transform: scale(2); } }");
        assert_eq!(w.len(), 1);
        assert_eq!(a.pose(0.5).transform, Transform::identity());
    }
}
