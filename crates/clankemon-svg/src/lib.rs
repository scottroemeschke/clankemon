//! Plays a clankemon's drawing: an SVG with named parts, moved by CSS.
//!
//! resvg only draws still pictures. So we read the file once ([`Drawing`]), let resvg draw each piece
//! that never changes, and then only move the pieces ([`Player`]).

mod attach;
mod css;
mod skin;
mod sprite;

use std::{cell::Cell, collections::HashMap, sync::Arc};

use anyhow::{Context as _, Result, bail};
pub use resvg::tiny_skia::{self as skia, Pixmap};
use resvg::{
    tiny_skia::{self, Transform},
    usvg,
};

pub use attach::{attach, cover};
pub use css::{Animation, Pose};
pub use skin::Skin;
use skin::{Pass, Role, Wearing};
use sprite::Sprite;
pub use sprite::{fade, put};

/// How much higher than wide a picture can be, or the other way round. A file from a stranger could
/// ask for a window as high as a house.
const NARROWEST: f32 = 8.0;
/// The biggest picture that can be inside a drawing, in pixels. A tiny file can unpack to a huge one.
const BIGGEST_IMAGE: usize = 4096;

pub struct Drawing {
    parts: Vec<Part>,
    size: (f32, f32),
    warnings: Vec<String>,
    moving: usize,
    /// The parts that end somewhere else than they start, and when that happens.
    restarts: Vec<(String, f32)>,
    seconds: f32,
    /// What it was made from, for [`Drawing::after`].
    source: String,
    animations: Animations,
    skin: Option<Arc<dyn Skin>>,
}

type Animations = HashMap<String, Animation>;

enum Part {
    /// Nothing in it moves by itself, so resvg draws all of it.
    Still(usvg::Node),
    Moving(Box<Group>, Vec<Part>),
}

#[derive(Clone)]
struct Group {
    animation: Option<Animation>,
    /// How it moved before, if it comes from another movement.
    before: Option<Animation>,
    transform: Transform,
    opacity: f32,
    clip: Option<Clip>,
    /// How far it can go when it looks somewhere, if it's a pupil. In its own units.
    looks: Option<(f32, f32)>,
    /// Only for a drawing with a skin.
    id: String,
    role: Role,
    is_watched: bool,
    /// It never turns, like the flame of a candle. Its id ends with `.upright`.
    is_upright: bool,
}

impl Drawing {
    pub fn parse(svg: &str) -> Result<Self> {
        Self::with_skin(svg, None)
    }

    pub fn with_skin(svg: &str, skin: Option<Arc<dyn Skin>>) -> Result<Self> {
        for (tag, why) in [("<script", "scripts"), ("<foreignObject", "HTML"), ("<animate", "SMIL")] {
            if svg.contains(tag) {
                bail!("a drawing can't contain {why} (`{tag}`)");
            }
        }
        let (svg, style) = take_styles(svg);
        let mut warnings = Vec::new();
        if svg.contains("<text") {
            warnings.push("text isn't drawn, because we have no fonts. Draw the letters as paths".into());
        }
        let is_outside = |link: &str| !link.starts_with(['#', '"', '\'']) && !link.starts_with("data:");
        if svg.split("href=").skip(1).any(|link| is_outside(link.trim_start_matches(['"', '\'']))) {
            warnings.push("links to other files are ignored. Put everything into the drawing itself".into());
        }
        let animations = css::parse(&style, &mut warnings);
        Self::read(svg, animations, HashMap::new(), warnings, skin)
    }

    /// The same drawing, but it can start in a pose of `old`, which is another movement of it. Play it
    /// with [`Player::draw_from`].
    pub fn after(&self, old: &Self) -> Result<Self> {
        let (source, skin) = (self.source.clone(), self.skin.clone());
        Self::read(source, self.animations.clone(), old.animations.clone(), Vec::new(), skin)
    }

    fn read(
        svg: String,
        mut animations: Animations,
        mut before: Animations,
        mut warnings: Vec<String>,
        skin: Option<Arc<dyn Skin>>,
    ) -> Result<Self> {
        let all = animations.clone();
        // Links to other files aren't allowed, so nothing is ever loaded from them.
        let options = usvg::Options::default();
        let resolvers = usvg::Resolvers {
            image_href: usvg::ImageHrefResolver {
                resolve_data: Box::new(|kind, data, options, resolvers| {
                    let size = imagesize::blob_size(&data).ok()?;
                    let fits = size.width.max(size.height) <= BIGGEST_IMAGE;
                    fits.then(|| {
                        usvg::ImageHrefResolver::default_data_resolver()(kind, data, options, resolvers)
                    })?
                }),
                resolve_string: Box::new(|_, _, _| None),
            },
        };
        let tree = usvg::Tree::from_str(&svg, &options, &resolvers).context("this isn't a valid SVG")?;

        let total = animations.len();
        let seconds = animations.values().map(Animation::seconds).fold(0.0, f32::max);
        let restarts = animations.iter().filter_map(|(id, a)| Some((id.clone(), a.restarts()?))).collect();
        let parts = tree
            .root()
            .children()
            .iter()
            .map(|n| build(n, &mut animations, &mut before, &mut warnings, skin.as_deref()))
            .collect();
        for id in animations.keys() {
            warnings.push(format!(
                "#{id} is animated, but no part has that name, or it's empty. Write id=\"{id}\" on the <g> that \
                 should move"
            ));
        }
        let (width, height) = (tree.size().width(), tree.size().height());
        Ok(Self {
            parts,
            size: (width, height.clamp(width / NARROWEST, width * NARROWEST)),
            warnings,
            moving: total - animations.len(),
            restarts,
            seconds,
            source: svg,
            animations: all,
            skin,
        })
    }

    pub fn size(&self) -> (f32, f32) {
        self.size
    }

    /// How long its slowest movement takes. For one that plays once, that's all of it.
    pub fn seconds(&self) -> f32 {
        self.seconds
    }

    /// How many parts move.
    pub fn moving(&self) -> usize {
        self.moving
    }

    pub fn warnings(&self) -> &[String] {
        &self.warnings
    }

    /// The parts that visibly jump each time their movement starts again. When one is faded out just then,
    /// also by a part around it, nobody sees it.
    pub fn jumps(&self) -> Vec<&str> {
        if self.restarts.is_empty() {
            return Vec::new();
        }
        let mut player = self.player(120);
        let mut is_seen = |at: f32| {
            let [early, before, after] = [-6e-3, -2e-3, 2e-3].map(|t| player.draw(at + t).clone());
            let differs = |(a, b): &(&[u8; 4], &[u8; 4])| (0..4).any(|i| a[i].abs_diff(b[i]) > 40);
            let changed = |a: &Pixmap, b: &Pixmap| {
                a.data().as_chunks().0.iter().zip(b.data().as_chunks().0).filter(differs).count()
            };
            // Something else can move quickly at the same time, such as an eyelid.
            changed(&before, &after) > 10 + 3 * changed(&early, &before)
        };
        self.restarts.iter().filter(|(_, at)| is_seen(*at)).map(|(id, _)| id.as_str()).collect()
    }

    /// Gets the drawing ready to be played, `width` pixels wide.
    pub fn player(&self, width: u32) -> Player {
        let width = width.max(1);
        let scale = width as f32 / self.size.0;
        let height = ((self.size.1 * scale).round() as u32).max(1);
        let canvas = Pixmap::new(width, height).expect("the size isn't zero");
        // With squares, it's drawn small, and each pixel is enlarged. Squares that you couldn't see don't matter.
        let small = self.skin.as_ref().and_then(|s| s.squares()).filter(|wide| wide * scale >= 1.5);
        let small = small.and_then(|wide| {
            let side = |all: f32| ((all / wide).round() as u32).max(1);
            Pixmap::new(side(self.size.0), side(self.size.1))
        });
        let scale = small.as_ref().map_or(scale, |s| s.width() as f32 / self.size.0);
        let mut pieces = prepare(&self.parts, scale);
        if let Some(skin) = &self.skin {
            let mut jobs = Vec::new();
            to_paint(&mut pieces, &mut Vec::new(), None, &mut jobs);
            paint(jobs, skin.as_ref());
        }
        Player { pieces, scale, looks_at: (0.0, 0.0), canvas, small, skin: self.skin.clone() }
    }

    /// Each piece on a picture of its own, as it's drawn, with the names of all groups around it. From the back to the
    /// front. For measuring.
    pub fn pieces(&self, width: u32) -> Vec<(Vec<String>, Pixmap)> {
        let player = self.player(width);
        let mut found = Vec::new();
        let at = Transform::from_scale(player.scale, player.scale);
        collect_pieces(&player.pieces, at, (1.0, &mut Vec::new()), &player.canvas, &mut found);
        found
    }
}

/// A drawing at one size, ready to be shown.
pub struct Player {
    pieces: Vec<Piece>,
    scale: f32,
    canvas: Pixmap,
    /// Where its eyes look: -1 is far left or up, 1 is far right or down, and 0 is as it's drawn.
    pub looks_at: (f32, f32),
    skin: Option<Arc<dyn Skin>>,
    /// Where it's drawn first, if you should see its pixels.
    small: Option<Pixmap>,
}

enum Piece {
    Still(Sprite),
    /// The pieces inside a part that moves.
    Moving(Group, Vec<Piece>),
}

impl Player {
    pub fn width(&self) -> u32 {
        self.canvas.width()
    }

    /// How solid the last drawn moment is at a pixel: 0 is empty, 255 is solid.
    pub fn opacity_at(&self, x: i32, y: i32) -> u8 {
        let inside =
            (0..self.canvas.width() as i32).contains(&x) && (0..self.canvas.height() as i32).contains(&y);
        if inside {
            self.canvas.data()[(y as usize * self.canvas.width() as usize + x as usize) * 4 + 3]
        } else {
            0
        }
    }

    /// Like `draw`, but `old` is still partly there.
    pub fn draw_after(&mut self, old: &mut Player, part: f32, seconds: f32) -> &Pixmap {
        self.draw(seconds);
        fade(old.draw(seconds), &mut self.canvas, part);
        &self.canvas
    }

    /// For one from [`Drawing::after`]: on the way from the old movement, at `before` seconds, to this one.
    /// `left` is how much of the old pose is still there.
    pub fn draw_from(&mut self, before: f32, left: f32, seconds: f32) -> &Pixmap {
        self.paint(When { change: Some((before, left)), ..When::at(seconds) })
    }

    /// Where something can be seen at one moment: left, top, right and bottom, in the drawing's own units.
    /// It also sees what's outside of the picture, so what is cut off.
    pub fn outline(&self, seconds: f32) -> Option<[f32; 4]> {
        let canvas = self.with_room(seconds)?;
        let (width, left, top) = (canvas.width(), canvas.width() as f32 / 4.0, canvas.height() as f32 / 4.0);
        let mut found: Option<[u32; 4]> = None;
        for (i, _) in canvas.pixels().iter().enumerate().filter(|(_, p)| p.alpha() > 40) {
            let (x, y) = (i as u32 % width, i as u32 / width);
            let [l, t, r, b] = found.unwrap_or([x, y, x, y]);
            found = Some([l.min(x), t.min(y), r.max(x), b.max(y)]);
        }
        let [l, t, r, b] = found?.map(|n| n as f32);
        Some([l - left, t - top, r + 1.0 - left, b + 1.0 - top].map(|n| n / self.scale))
    }

    /// How much of its width is on the ground, from 0 to 1. That's where its lower edge is close to its lowest point.
    /// `close` is a share of its height.
    pub fn touches_ground(&self, seconds: f32, close: f32) -> f32 {
        let Some(canvas) = self.with_room(seconds) else { return 0.0 };
        let (width, height) = (canvas.width() as usize, canvas.height() as usize);
        let is_there = |x: usize, y: usize| canvas.pixels()[y * width + x].alpha() > 100;
        let ends = |x: usize| {
            let low = (0..height).rev().find(|y| is_there(x, *y))?;
            Some(((0..height).find(|y| is_there(x, *y))?, low))
        };
        let columns: Vec<_> = (0..width).filter_map(ends).collect();
        let (Some(top), Some(low)) = (columns.iter().map(|c| c.0).min(), columns.iter().map(|c| c.1).max())
        else {
            return 0.0;
        };
        let near = low as f32 - (low - top) as f32 * close;
        columns.iter().filter(|c| c.1 as f32 >= near).count() as f32 / columns.len() as f32
    }

    /// Half of its size more on each side, for what leaves the picture.
    fn with_room(&self, seconds: f32) -> Option<Pixmap> {
        let canvas = self.small.as_ref().unwrap_or(&self.canvas);
        let (width, height) = (canvas.width(), canvas.height());
        let mut canvas = Pixmap::new(width * 2, height * 2)?;
        let at = Transform::from_translate(width as f32 / 2.0, height as f32 / 2.0)
            .pre_scale(self.scale, self.scale);
        draw_pieces(&self.pieces, When::at(seconds), at, &mut canvas);
        Some(canvas)
    }

    /// Draws one moment, in seconds since the start.
    pub fn draw(&mut self, seconds: f32) -> &Pixmap {
        self.paint(When::at(seconds))
    }

    fn paint(&mut self, when: When) -> &Pixmap {
        let part = Cell::new(None);
        let wearing = self.skin.as_deref().filter(|s| s.finishes());
        let when =
            When { look: self.looks_at, wearing: wearing.map(|skin| Wearing { skin, part: &part }), ..when };
        let canvas = self.small.as_mut().unwrap_or(&mut self.canvas);
        canvas.fill(tiny_skia::Color::TRANSPARENT);
        draw_pieces(&self.pieces, when, Transform::from_scale(self.scale, self.scale), canvas);
        if let Some(small) = &self.small {
            skin::enlarge(small, &mut self.canvas);
        }
        &self.canvas
    }
}

fn build(
    node: &usvg::Node,
    animations: &mut Animations,
    before: &mut Animations,
    warnings: &mut Vec<String>,
    skin: Option<&dyn Skin>,
) -> Part {
    let (animation, before_it) = (animations.remove(node.id()), before.remove(node.id()));
    let looks = looks(node);
    let id = skin.map_or("", |_| node.id());
    let role = match skin {
        Some(skin) if id == skin.root() => Role::Root,
        Some(skin) if skin.is_extra(id) => Role::Extra,
        _ => Role::Plain,
    };
    let is_watched = !id.is_empty() && skin.is_some_and(|s| s.watches() == Some(id));
    let is_upright = node.id().ends_with(".upright");
    let is_apart = is_upright
        || role != Role::Plain
        || is_watched
        || (!id.is_empty() && skin.is_some_and(|s| s.is_apart(id)));
    let moves = animation.is_some() || before_it.is_some() || looks.is_some() || is_apart;
    let id = id.to_string();
    let usvg::Node::Group(group) = node else {
        if straight_line(node).is_some_and(|(_, s)| !matches!(s.paint(), usvg::Paint::Color(_))) {
            warnings.push(format!(
                "#{}: a perfectly straight line can only have a plain color. Bend it a little, or use a <rect>",
                node.id()
            ));
        }
        if !moves {
            return Part::Still(node.clone());
        }
        let (transform, opacity) = (Transform::identity(), 1.0);
        let group = Group {
            animation,
            before: before_it,
            transform,
            opacity,
            clip: None,
            looks,
            id,
            role,
            is_watched,
            is_upright,
        };
        return Part::Moving(Box::new(group), vec![Part::Still(node.clone())]);
    };
    let parts: Vec<_> =
        group.children().iter().map(|n| build(n, animations, before, warnings, skin)).collect();
    if !moves && parts.iter().all(|p| matches!(p, Part::Still(_))) {
        return Part::Still(node.clone());
    }
    if group.mask().is_some() || !group.filters().is_empty() {
        warnings.push(format!(
            "#{}: a mask or filter around a moving part is ignored. Put it on something inside that doesn't \
             move by itself, or use a clip-path",
            group.id()
        ));
    }
    let own = Group {
        animation,
        before: before_it,
        transform: group.transform(),
        opacity: group.opacity().get(),
        clip: group.clip_path().map(Clip::new),
        looks,
        id,
        role,
        is_watched,
        is_upright,
    };
    Part::Moving(Box::new(own), parts)
}

/// Our drawings have their pupils in groups such as `grown-pupil-far` or `iris`.
fn looks(node: &usvg::Node) -> Option<(f32, f32)> {
    let usvg::Node::Group(group) = node else { return None };
    let is_pupil = group.id().split('-').any(|word| matches!(word, "pupil" | "pupils" | "iris" | "irises"));
    if !is_pupil || group.mask().is_some() || !group.filters().is_empty() {
        return None;
    }
    let b = group.bounding_box()?;
    // Both together are wide, but each one is as high as it's wide.
    let size = b.width().min(b.height());
    Some((size * 0.2, size * 0.13))
}

/// Neighbors that don't move by themselves become one sprite.
fn prepare(parts: &[Part], size: f32) -> Vec<Piece> {
    let mut pieces = Vec::new();
    let mut still = Vec::new();
    for part in parts {
        match part {
            Part::Still(node) => still.push(node.clone()),
            Part::Moving(group, parts) => {
                pieces.extend(Sprite::new(&std::mem::take(&mut still), size).map(Piece::Still));
                let (x, y) = group.transform.get_scale();
                pieces.push(Piece::Moving(group.as_ref().clone(), prepare(parts, size * x.max(y))));
            }
        }
    }
    pieces.extend(Sprite::new(&still, size).map(Piece::Still));
    pieces
}

/// A piece that gets a skin, the groups around it, and where its pixels are in the drawing.
type Job<'a> = (&'a mut Pixmap, Vec<String>, Transform);

/// Finds everything that belongs to the body. `at` goes from here to the drawing, once we're inside of it.
fn to_paint<'a>(
    pieces: &'a mut [Piece],
    names: &mut Vec<String>,
    at: Option<Transform>,
    jobs: &mut Vec<Job<'a>>,
) {
    for piece in pieces {
        match piece {
            Piece::Still(sprite) => {
                if let Some(at) = at {
                    jobs.push((&mut sprite.pixels, names.clone(), at.pre_concat(sprite.place)));
                }
            }
            Piece::Moving(group, inside) if group.role != Role::Extra => {
                let at = match group.role {
                    Role::Root => Some(Transform::identity()),
                    _ => at.map(|at| at.pre_concat(group.transform)),
                };
                let has_name = !group.id.is_empty();
                if has_name {
                    names.push(group.id.clone());
                }
                to_paint(inside, names, at, jobs);
                if has_name {
                    names.pop();
                }
            }
            Piece::Moving(..) => {}
        }
    }
}

/// Several at once, because somebody waits for it.
fn paint(mut jobs: Vec<Job>, skin: &dyn Skin) {
    let size = |job: &Job| job.0.data().len();
    jobs.sort_by_key(|job| std::cmp::Reverse(size(job)));
    let threads = if jobs.iter().map(size).sum::<usize>() < 400_000 { 1 } else { 4 };
    // The largest ones are spread out first.
    let mut shares: Vec<Vec<Job>> = (0..threads).map(|_| Vec::new()).collect();
    for job in jobs {
        let least = shares.iter_mut().min_by_key(|s| s.iter().map(size).sum::<usize>());
        least.expect("there's at least one").push(job);
    }
    let work = |share: Vec<Job>| {
        for (pixels, names, at) in share {
            skin.paint(pixels, &names, at);
        }
    };
    std::thread::scope(|scope| {
        let mine = shares.pop();
        for share in shares {
            scope.spawn(|| work(share));
        }
        mine.map(work);
    });
}

fn collect_pieces(
    pieces: &[Piece],
    at: Transform,
    (solid, names): (f32, &mut Vec<String>),
    canvas: &Pixmap,
    found: &mut Vec<(Vec<String>, Pixmap)>,
) {
    for piece in pieces {
        match piece {
            Piece::Still(sprite) => {
                let mut picture = Pixmap::new(canvas.width(), canvas.height()).expect("the size isn't zero");
                sprite.draw(at, &mut picture);
                if solid < 1.0 {
                    picture.data_mut().iter_mut().for_each(|x| *x = (*x as f32 * solid) as u8);
                }
                found.push((names.clone(), picture));
            }
            Piece::Moving(group, _) if group.opacity * solid < 0.05 => {}
            Piece::Moving(group, inside) => {
                names.push(group.id.clone());
                let first = found.len();
                let at = at.pre_concat(group.transform);
                collect_pieces(inside, at, (solid * group.opacity, names), canvas, found);
                if let Some(clip) = &group.clip {
                    for (_, picture) in &mut found[first..] {
                        clip.apply(at, picture);
                    }
                }
                names.pop();
            }
        }
    }
}

fn draw_node(node: &usvg::Node, at: Transform, canvas: &mut Pixmap) {
    // `render_node` moves the part to the corner. We want it where it belongs.
    if let Some(b) = node.abs_layer_bounding_box() {
        resvg::render_node(node, at.pre_translate(b.x(), b.y()), &mut canvas.as_mut());
    } else if let Some((path, stroke)) = straight_line(node)
        && let usvg::Paint::Color(c) = stroke.paint()
    {
        let mut paint = tiny_skia::Paint::default();
        paint.set_color_rgba8(c.red, c.green, c.blue, stroke.opacity().to_u8());
        canvas.stroke_path(path.data(), &paint, &stroke.to_tiny_skia(), at, None);
    }
}

/// resvg measures a line without its thickness. A perfectly horizontal or vertical one then has no
/// size, and isn't drawn, so we draw it ourselves.
fn straight_line(node: &usvg::Node) -> Option<(&usvg::Path, &usvg::Stroke)> {
    let usvg::Node::Path(path) = node else { return None };
    let stroke = path.stroke().filter(|_| path.is_visible())?;
    node.abs_layer_bounding_box().is_none().then_some((path, stroke))
}

/// A moment in seconds, and maybe how much is left from a moment of the movement before it.
#[derive(Clone, Copy)]
struct When<'a> {
    now: f32,
    change: Option<(f32, f32)>,
    look: (f32, f32),
    /// Only if the skin has to finish each picture.
    wearing: Option<Wearing<'a>>,
    pass: Pass,
}

impl When<'_> {
    fn at(now: f32) -> Self {
        Self { now, change: None, look: (0.0, 0.0), wearing: None, pass: Pass::All }
    }
}

fn draw_pieces(pieces: &[Piece], time: When, at: Transform, canvas: &mut Pixmap) {
    for piece in pieces {
        match piece {
            Piece::Still(_) if time.pass == Pass::OnlyExtras => {}
            Piece::Still(sprite) => sprite.draw(at, canvas),
            Piece::Moving(group, pieces) => draw_moving(group, pieces, time, at, canvas),
        }
    }
}

fn draw_moving(group: &Group, pieces: &[Piece], mut time: When, at: Transform, canvas: &mut Pixmap) {
    match (group.role, time.pass) {
        (Role::Extra, Pass::WithoutExtras) => return,
        (Role::Extra, Pass::OnlyExtras) => time.pass = Pass::All,
        _ => {}
    }
    let (new, old) = (group.animation.as_ref(), group.before.as_ref());
    let pose = match time.change {
        Some((before, left)) if new.is_some() || old.is_some() => {
            Some(Animation::change((old, before), (new, time.now), left, group.opacity))
        }
        _ => new.map(|a| a.pose(time.now)),
    };
    let moved = pose.map_or(at, |p| at.pre_concat(p.transform));
    let mut at = moved.pre_concat(group.transform);
    if let Some((x, y)) = group.looks {
        at = at.pre_translate(x * time.look.0, y * time.look.1);
        // What's inside of it goes along.
        time.look = (0.0, 0.0);
    }
    if group.is_upright {
        let size = (at.sx * at.sy - at.kx * at.ky).abs().sqrt();
        at = Transform::from_row(size, 0.0, 0.0, size, at.tx, at.ty);
    }
    let opacity = pose.and_then(|p| p.opacity).unwrap_or(group.opacity);
    if opacity <= 0.0 {
        return;
    }
    if let Some(wearing) = time.wearing {
        if group.is_watched {
            wearing.part.set(Some(at));
        }
        if group.role == Role::Root {
            let Some(mut body) = Pixmap::new(canvas.width(), canvas.height()) else { return };
            // It's only once in there, but a copy of it could be inside.
            draw_pieces(pieces, When { pass: Pass::WithoutExtras, ..time }, at, &mut body);
            let (x, y) = at.get_scale();
            wearing.skin.finish(&mut body, (x * y).sqrt(), wearing.part.get());
            sprite::put(&body, 0, 0, opacity, canvas);
            return draw_pieces(pieces, When { pass: Pass::OnlyExtras, ..time }, at, canvas);
        }
    }
    if opacity >= 1.0 && group.clip.is_none() {
        return draw_pieces(pieces, time, at, canvas);
    }

    // Draw it on its own first, but only the area that can be seen.
    let area = match &group.clip {
        Some(clip) => clip.area(at, canvas),
        None => Some((0, 0, canvas.width() as i32, canvas.height() as i32)),
    };
    let Some((left, top, right, bottom)) = area else { return };
    let Some(mut layer) = Pixmap::new((right - left) as u32, (bottom - top) as u32) else { return };
    let inside = at.post_translate(-left as f32, -top as f32);
    draw_pieces(pieces, time, inside, &mut layer);
    if let Some(clip) = &group.clip {
        clip.apply(inside, &mut layer);
    }
    sprite::put(&layer, left, top, opacity, canvas);
}

/// The shapes that a moving part is cut out with, such as the eyes around the pupils.
#[derive(Clone)]
struct Clip {
    shapes: Vec<(tiny_skia::Path, tiny_skia::FillRule, Transform)>,
    outer: Option<Box<Clip>>,
}

impl Clip {
    fn new(clip: &usvg::ClipPath) -> Self {
        let mut shapes = Vec::new();
        collect_shapes(clip.root(), clip.transform(), &mut shapes);
        Self { shapes, outer: clip.clip_path().map(|c| Box::new(Self::new(c))) }
    }

    fn area(&self, at: Transform, canvas: &Pixmap) -> Option<(i32, i32, i32, i32)> {
        let corners = self.shapes.iter().flat_map(|(path, _, own)| {
            let b = path.bounds();
            [(b.left(), b.top()), (b.right(), b.top()), (b.left(), b.bottom()), (b.right(), b.bottom())].map(
                |(x, y)| {
                    let mut p = tiny_skia::Point::from_xy(x, y);
                    own.map_point(&mut p);
                    (p.x, p.y)
                },
            )
        });
        sprite::area(at, corners, canvas)
    }

    fn apply(&self, at: Transform, layer: &mut Pixmap) {
        let Some(mut mask) = tiny_skia::Mask::new(layer.width(), layer.height()) else { return };
        for (path, rule, own) in &self.shapes {
            mask.fill_path(path, *rule, true, at.pre_concat(*own));
        }
        layer.apply_mask(&mask);
        if let Some(outer) = &self.outer {
            outer.apply(at, layer);
        }
    }
}

fn collect_shapes(
    group: &usvg::Group,
    at: Transform,
    shapes: &mut Vec<(tiny_skia::Path, tiny_skia::FillRule, Transform)>,
) {
    for node in group.children() {
        match node {
            usvg::Node::Group(g) => collect_shapes(g, at.pre_concat(g.transform()), shapes),
            usvg::Node::Path(p) => {
                let rule = match p.fill().map(|f| f.rule()) {
                    Some(usvg::FillRule::EvenOdd) => tiny_skia::FillRule::EvenOdd,
                    _ => tiny_skia::FillRule::Winding,
                };
                shapes.push((p.data().clone(), rule, at));
            }
            _ => {}
        }
    }
}

/// Takes the `<style>` blocks out, because resvg would warn about the parts it doesn't know.
fn take_styles(svg: &str) -> (String, String) {
    let (mut rest, mut kept, mut style) = (svg, String::new(), String::new());
    while let Some(start) = rest.find("<style") {
        let Some(open) = rest[start..].find('>').map(|i| start + i + 1) else { break };
        let Some(end) = rest[open..].find("</style>").map(|i| open + i) else { break };
        kept.push_str(&rest[..start]);
        style.push_str(&rest[open..end]);
        style.push('\n');
        rest = &rest[end + "</style>".len()..];
    }
    kept.push_str(rest);
    (kept, style)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pupils_look_where_you_want_and_the_rest_stays() {
        let drawing = Drawing::parse(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 100"><rect width="20" height="100" fill="#0f0"/>
            <g id="grown-pupils"><g id="grown-pupil-l"><circle cx="80" cy="50" r="20"/></g><g id="grown-pupil-r"><circle cx="150" cy="50" r="20"/></g></g></svg>"##,
        )
        .unwrap();
        let mut player = drawing.player(200);
        let left = |p: &Pixmap| (30..200).find(|x| p.pixel(*x, 50).unwrap().alpha() > 128).unwrap();
        assert_eq!(left(player.draw(0.0)), 60);
        player.looks_at = (1.0, 0.0);
        assert_eq!(left(player.draw(0.0)), 68, "once, although they are in each other");
        assert!(player.draw(0.0).pixel(19, 50).unwrap().alpha() == 255);
    }

    #[test]
    fn perfectly_straight_lines_are_drawn() {
        let line = |d: &str, more: &str| {
            format!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" width="20" height="20"><style>#a {{ animation: x 2s infinite; }} @keyframes x {{ 0% {{ transform: translate(0px, 0px); }} 100% {{ transform: translate(0px, 0px); }} }}</style><g id="a"><path d="{d}" stroke="#ff0000" stroke-width="4" {more}/></g></svg>"##
            )
        };
        for d in ["M4 10 L16 10", "M10 4 L10 16", "M4 9 L16 11"] {
            let mut player = Drawing::parse(&line(d, "")).unwrap().player(20);
            player.draw(0.0);
            assert_eq!(player.opacity_at(10, 10), 255, "{d}");
        }
        let mut hidden = Drawing::parse(&line("M4 10 L16 10", r#"visibility="hidden""#)).unwrap().player(20);
        hidden.draw(0.0);
        assert_eq!(hidden.opacity_at(10, 10), 0);
    }

    #[test]
    fn an_animation_can_show_a_hidden_part() {
        let lid = |opacity: &str, frames: &str| {
            let style =
                format!("<style>#lid {{ animation: x 2s infinite; }} @keyframes x {{ {frames} }}</style>");
            let shape = format!(r#"<g id="lid" opacity="{opacity}"><rect width="20" height="20"/></g>"#);
            let mut player = Drawing::parse(&svg("20 20", &(style + &shape))).unwrap().player(20);
            player.draw(0.5);
            player.opacity_at(10, 10)
        };
        assert_eq!(lid("0", "0%, 100% { opacity: 1; }"), 255);
        assert_eq!(lid("1", "0%, 100% { opacity: 0; }"), 0);
        assert_eq!(lid("0", "0%, 100% { transform: translate(0px, 0px); }"), 0);
    }

    #[test]
    fn one_movement_turns_into_the_next() {
        let hand = |style: &str| {
            let part = r#"<g id="a"><rect width="10" height="20"/></g><g id="lid" opacity="0"><rect x="30" width="10" height="20"/></g>"#;
            Drawing::parse(&svg("40 20", &format!("<style>{style}</style>{part}"))).unwrap()
        };
        let still = hand("");
        let right = "0%, 100% { transform: translate(20px, 0px); }";
        let there = hand(&format!(
            "#a {{ animation: x 2s; }} @keyframes x {{ {right} }} #lid {{ animation: y 2s; }} @keyframes y {{ 0%, 100% {{ opacity: 1; }} }}"
        ));
        let solid = |player: &mut Player, left: f32| {
            player.draw_from(0.3, left, 0.0);
            [5, 15, 25, 35].map(|x| player.opacity_at(x, 10) > 0)
        };
        let mut goes = there.after(&still).unwrap().player(40);
        assert_eq!(solid(&mut goes, 1.0), [true, false, false, false]);
        assert_eq!(solid(&mut goes, 0.6), [false, true, false, false]);
        assert_eq!(solid(&mut goes, 0.0), [false, false, true, true]);
        // And back again: the part doesn't move anymore, but it still has to get there.
        let mut comes = still.after(&there).unwrap().player(40);
        assert_eq!(solid(&mut comes, 1.0), [false, false, true, true]);
        assert_eq!(solid(&mut comes, 0.0), [true, false, false, false]);
    }

    #[test]
    fn a_flame_stays_upright() {
        let flame = |id: &str| {
            let part = format!(
                r#"<g transform="rotate(90 20 20)"><g id="{id}" transform="translate(20 20)"><rect x="-2" y="-16" width="4" height="16"/></g></g>"#
            );
            let mut player = Drawing::parse(&svg("40 40", &part)).unwrap().player(40);
            player.draw(0.0);
            [player.opacity_at(20, 10) > 0, player.opacity_at(30, 20) > 0]
        };
        assert_eq!(flame("candle.upright"), [true, false]);
        assert_eq!(flame("candle"), [false, true]);
    }

    #[test]
    fn an_empty_part_doesnt_hide_its_neighbors() {
        let hand = svg("20 20", r#"<rect width="20" height="20"/><g id="hand"/>"#);
        let mut player = Drawing::parse(&hand).unwrap().player(20);
        player.draw(0.0);
        assert_eq!(player.opacity_at(10, 10), 255);
    }

    fn svg(size: &str, inside: &str) -> String {
        format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" viewBox="0 0 {size}">{inside}</svg>"#
        )
    }

    #[test]
    fn a_hostile_drawing_doesnt_need_a_lot_of_memory() {
        let high = Drawing::parse(&svg("1 1000000", r#"<rect width="1" height="1000000"/>"#)).unwrap();
        assert_eq!(high.player(240).draw(0.0).height(), 240 * 8);
        let huge = r#"<rect x="-1e7" y="-1e7" width="2e7" height="2e7" fill="red"/>"#;
        let mut player = Drawing::parse(&svg("10 10", huge)).unwrap().player(100);
        player.draw(0.0);
        assert_eq!(player.opacity_at(50, 50), 255);
    }

    #[test]
    fn it_says_what_isnt_drawn() {
        let warnings = |inside: &str| Drawing::parse(&svg("10 10", inside)).unwrap().warnings().join("\n");
        assert!(warnings("<text>hi</text>").contains("no fonts"));
        assert!(warnings(r#"<image xlink:href="C:/secret.png"/>"#).contains("other files"));
        assert_eq!(warnings(r##"<g id="a"><path d="M0 0"/></g><use xlink:href="#a"/>"##), "");
    }

    #[test]
    fn it_sees_a_jump_only_when_you_would() {
        let jumps = |from: &str, to: &str| {
            let frames = format!("0% {{ {from} }} 50% {{ opacity: 1; }} 100% {{ {to} }}");
            let style = format!("<style>#a {{ animation: m 2s; }} @keyframes m {{ {frames} }}</style>");
            let part = r#"<g id="a"><rect x="9" y="6" width="9" height="4"/></g>"#;
            Drawing::parse(&svg("20 20", &(style + part))).unwrap().jumps().len()
        };
        assert_eq!(jumps("transform: rotate(0deg);", "transform: rotate(20deg);"), 1);
        assert_eq!(jumps("transform: rotate(0deg);", "transform: rotate(-360deg);"), 0);
        let (here, there) = ("transform: translate(0px, 0px);", "transform: translate(0px, 9px);");
        assert_eq!(jumps(here, there), 1);
        assert_eq!(jumps(&format!("{here} opacity: 0;"), &format!("{there} opacity: 0;")), 0);
        assert_eq!(jumps("opacity: 1;", "opacity: 0;"), 1);
    }

    #[test]
    fn it_sees_what_is_cut_off() {
        let drawing =
            Drawing::parse(&svg("20 20", r#"<rect x="-4" y="5" width="10" height="10"/>"#)).unwrap();
        assert_eq!(drawing.player(20).outline(0.0), Some([-4.0, 5.0, 6.0, 15.0]));
        assert_eq!(Drawing::parse(&svg("20 20", "")).unwrap().player(20).outline(0.0), None);
    }
}
