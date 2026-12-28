use clankemon_svg::Drawing;

use super::*;

const PLAIN: Egg = Egg {
    shape: Shape::Egg,
    size: Size::Medium,
    colors: [Color([0x94, 0x9a, 0xba]), Color([0x70, 0x74, 0x96]), Color([0xfd, 0xc2, 0x24])],
    pattern: Pattern::Bands,
    surface: Surface::Shell,
    extra: Extra::Ears,
    effect: Effect::Sparkles,
    is_special: false,
};

/// Our player draws it without a warning, and nothing is cut off at any of these moments.
fn check(svg: &str, moments: &[f32], what: &str) {
    let drawing = Drawing::parse(svg).unwrap_or_else(|e| panic!("{what}: {e:#}"));
    assert!(drawing.warnings().is_empty(), "{what}: {:?}", drawing.warnings());
    assert_eq!(drawing.size(), (200.0, 260.0));
    let mut player = drawing.player(100);
    for at in moments {
        let [l, t, r, b] = player.outline(*at).unwrap_or([100.0; 4]);
        assert!(l >= 0.0 && t >= 0.0 && r <= 200.0 && b <= 260.0, "{what} at {at} s: {l} {t} {r} {b}");
        player.draw(*at);
    }
}

#[test]
fn everything_fits_on_every_shape() {
    for shape in Shape::ALL {
        for extra in Extra::ALL {
            for size in [Size::Tiny, Size::Huge] {
                let egg = Egg { shape: *shape, extra: *extra, size, ..PLAIN };
                check(&egg.draw(1.0), &[0.0], &format!("{shape:?} {extra:?} {size:?}"));
            }
        }
    }
}

#[test]
fn every_pattern_surface_and_effect_can_be_drawn() {
    let all = Pattern::ALL.iter().map(|pattern| Egg { pattern: *pattern, ..PLAIN });
    let all = all.chain(Surface::ALL.iter().map(|surface| Egg { surface: *surface, ..PLAIN }));
    let all = all.chain(Effect::ALL.iter().map(|effect| Egg { effect: *effect, ..PLAIN }));
    for egg in all {
        for (shape, size) in [(Shape::Low, Size::Huge), (Shape::Tall, Size::Huge), (Shape::Gem, Size::Tiny)] {
            let egg = Egg { shape, size, ..egg };
            for progress in [0.5, 1.0] {
                check(&egg.draw(progress), &[0.0], &format!("{egg:?}"));
            }
        }
    }
}

#[test]
fn a_moving_egg_stays_in_the_picture() {
    for (i, extra) in Extra::ALL.iter().enumerate() {
        let shape = Shape::ALL[i % Shape::ALL.len()];
        let egg = Egg { shape, extra: *extra, size: Size::Big, surface: Surface::Fur, ..PLAIN };
        for motion in Motion::ALL {
            let moments: Vec<f32> = (0..24).map(|i| motion.seconds() * i as f32 / 24.0).collect();
            check(&egg.moving(1.0, motion), &moments, &format!("{shape:?} {extra:?} {motion:?}"));
        }
    }
}

#[test]
fn a_special_egg_floats_until_it_hatches_and_says_nothing_about_who_is_inside() {
    let plan = Hatching::PLAIN;
    let end = plan.ends - 0.01;
    for (id, egg) in Egg::all() {
        let special = Egg { is_special: true, ..*egg };
        check(&special.draw(1.0), &[0.0], id);
        check(&special.light().unwrap(), &[0.0], id);
        let lowest = |motion: Motion, at: f32| {
            let player = Drawing::parse(&special.moving(0.0, motion)).unwrap().player(100);
            player.outline(at).map_or(0.0, |[.., bottom]| bottom)
        };
        for at in [0.0, 3.5] {
            assert!((210.0..229.0).contains(&lowest(Motion::Wobble, at)), "{id} doesn't float");
        }
        assert!(lowest(Motion::Hatch(plan), 0.0) < 229.0);
        assert!(lowest(Motion::Hatch(plan), plan.opens + 0.02) > 234.0, "{id} hatches in the air");
        check(&special.moving(1.0, Motion::Hatch(plan)), &[0.5, 2.0, 3.0, 3.8, 4.2, 4.6], id);
        let player = Drawing::parse(&special.moving(1.0, Motion::Hatch(plan))).unwrap().player(60);
        assert_eq!(player.outline(end), None, "{id}");
        let new = |egg: Egg| Egg { shape: PLAIN.shape, size: PLAIN.size, is_special: true, ..egg }.draw(0.0);
        assert_eq!(new(*egg), new(PLAIN));
    }
    assert_eq!(PLAIN.light(), None);
}

#[test]
fn a_hatched_egg_leaves_nothing_behind() {
    for (id, egg) in Egg::all() {
        let mut player = Drawing::parse(&egg.moving(1.0, Motion::Hatch(Hatching::PLAIN))).unwrap().player(60);
        let end = Hatching::PLAIN.ends - 0.01;
        assert_eq!(player.outline(end), None, "{id}");
        let mut before = Drawing::parse(&egg.draw(1.0)).unwrap().player(60);
        let seen = |p: &clankemon_svg::Pixmap| p.pixels().iter().filter(|p| p.alpha() > 128).count();
        let (whole, first) = (seen(before.draw(0.0)), seen(player.draw(0.0)));
        assert!(whole.abs_diff(first) < 12, "{id} looks different when it starts to hatch");
    }
}

#[test]
fn all_eggs_are_small_files_without_warnings() {
    for (id, egg) in Egg::all() {
        for progress in [0.0, 0.3, 0.6, 1.0] {
            let svg = egg.draw(progress);
            assert!(svg.len() < 20_000, "{id}: {} bytes", svg.len());
            assert!(!svg.contains('{') && !svg.contains("NaN"), "{id}");
            check(&svg, &[0.0], id);
        }
        assert_eq!(Egg::of(id), Some(*egg));
    }
}

#[test]
fn even_the_most_complicated_child_is_a_small_file() {
    let size = |egg: &Egg| egg.draw(1.0).len();
    let shape = Shape::ALL.iter().map(|shape| Egg { shape: *shape, surface: Surface::Fur, ..PLAIN });
    let shape = shape.max_by_key(size).unwrap().shape;
    let most = |all: Vec<Egg>| all.into_iter().max_by_key(size).unwrap();
    let egg = Egg { shape, size: Size::Huge, ..PLAIN };
    let egg = most(Pattern::ALL.iter().map(|pattern| Egg { pattern: *pattern, ..egg }).collect());
    let egg = most(Surface::ALL.iter().map(|surface| Egg { surface: *surface, ..egg }).collect());
    let egg = most(Extra::ALL.iter().map(|extra| Egg { extra: *extra, ..egg }).collect());
    let egg = most(Effect::ALL.iter().map(|effect| Egg { effect: *effect, ..egg }).collect());
    assert!(size(&egg) < 20_000, "{egg:?}: {} bytes", size(&egg));
}

#[test]
fn every_kind_has_its_own_egg() {
    // The children's eggs are mixed from those of their parents.
    let pack = crate::Pack::get();
    for id in pack.ids().into_iter().filter(|id| !id.contains('+')) {
        assert!(Egg::of(id).is_some(), "{id} needs a table in eggs.toml");
    }
    for id in Egg::all().keys() {
        assert!(pack.has(id), "{id} is in eggs.toml, but it isn't drawn");
    }
}

#[test]
fn no_two_kinds_have_nearly_the_same_egg() {
    let all: Vec<_> = Egg::all().iter().collect();
    for (i, (id, a)) in all.iter().enumerate() {
        for (other, b) in &all[i + 1..] {
            let same = [
                a.shape == b.shape,
                a.pattern == b.pattern,
                a.surface == b.surface,
                a.extra == b.extra,
                a.effect == b.effect,
            ];
            assert!(same.iter().filter(|s| **s).count() < 3, "{id} and {other}");
        }
    }
}

#[test]
fn a_new_egg_doesnt_show_whose_it_is() {
    let other = Egg::of("fulgo").unwrap();
    assert_eq!(Egg { shape: PLAIN.shape, size: PLAIN.size, ..other }.draw(0.0), PLAIN.draw(0.0));
    assert_ne!(other.draw(0.5), other.draw(0.0));
    assert_eq!(other.draw(7.0), other.draw(1.0));
    assert_eq!(other.draw(f32::NAN), other.draw(0.0));
}

#[test]
fn a_child_has_at_least_two_parts_from_each_parent() {
    let (a, b) = (Egg::of("tugg").unwrap(), Egg::of("fulgo").unwrap());
    let from_a = |child: Egg| {
        let parts = [
            child.shape == a.shape,
            child.size == a.size,
            child.colors == a.colors,
            child.pattern == a.pattern,
            child.surface == a.surface,
            child.extra == a.extra,
            child.effect == a.effect,
        ];
        parts.iter().filter(|p| **p).count()
    };
    let mut seen = std::collections::HashSet::new();
    let mut seed = 1u32;
    for _ in 0..4000 {
        let child = Egg::mix(&a, &b, || {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
            seed >> 16 & 1 == 1
        });
        assert!((2..=5).contains(&from_a(child)));
        seen.insert(child);
    }
    assert_eq!(seen.len(), 112);
    assert_eq!(from_a(Egg::mix(&a, &b, || true)), 5);
    assert_eq!(from_a(Egg::mix(&a, &b, || false)), 2);
}

#[test]
fn a_kind_without_an_egg_always_gets_the_same_one() {
    let colors = PLAIN.colors;
    let egg = Egg::for_kind("newbie", "Hail", colors);
    assert_eq!(egg, Egg::for_kind("newbie", "Hail", colors));
    assert!([Effect::Snow, Effect::Hail, Effect::Fog].contains(&egg.effect));
    let all: std::collections::HashSet<_> =
        (0..50).map(|i| Egg::for_kind(&format!("kind{i}"), "Something new", colors)).collect();
    assert_eq!(all.len(), 50);
}

#[test]
fn it_finds_three_different_colors_in_a_drawing() {
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"><rect width="100" height="60" fill="#3355cc"/><rect y="60" width="100" height="25" fill="#f0e8d8"/><rect y="85" width="50" height="15" fill="#ffaa22"/><rect x="50" y="85" width="50" height="15" fill="#120a20"/></svg>"##;
    let colors = colors_of(&Drawing::parse(svg).unwrap()).map(|c| c.to_string());
    assert_eq!(colors[0], "#3355cc");
    let mut others = [colors[1].as_str(), colors[2].as_str()];
    others.sort_unstable();
    assert_eq!(others, ["#f0e8d8", "#ffaa22"]);
}

#[test]
fn eggs_are_written_with_simple_names() {
    let text = toml::to_string(&PLAIN).unwrap();
    assert!(text.contains("extra = \"ears\"") && text.contains("\"#949aba\""), "{text}");
    assert_eq!(toml::from_str::<Egg>(&text).unwrap(), PLAIN);
    assert!(toml::from_str::<Egg>(&text.replace("ears", "wheels")).is_err());
    assert!("#12345".parse::<Color>().is_err() && "#12é45".parse::<Color>().is_err());
}
