use super::*;
use aion_core::{
    lens::{Filter, Scope},
    Vault,
};
use egui::{pos2, vec2};
use std::fs;

fn graph() -> Scene {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::create_dir(root.join("Memories")).unwrap();
    fs::create_dir(root.join("Sessions")).unwrap();
    fs::write(root.join("Memory Index.md"), "# Shared memory").unwrap();
    for (name, scope, tag, day, body) in [
        (
            "First",
            "Atlas",
            "ui",
            "created: 2026-03-01",
            "[[Later]] [[Unknown]] [[Other]] [[Old]]",
        ),
        (
            "Later",
            "Atlas",
            "rules",
            "updated: 2026-03-06",
            "[[First]]",
        ),
        ("Unknown", "Atlas", "decision", "", ""),
        ("Other", "Beta", "rules", "created: 2026-04-07", ""),
        ("Old", "Atlas", "superseded", "created: 2026-01-01", ""),
    ] {
        fs::write(
            root.join(format!("Memories/{name}.md")),
            format!("---\nproject: {scope}\ntags: [{tag}]\n{day}\n---\n# {name}\n\n{body}"),
        )
        .unwrap();
    }
    let vault = Vault::detect(root.to_owned(), None).unwrap();
    let snapshot = vault.snapshot();
    let index = Index::load(&vault);
    let ids = index.select(&Filter {
        scope: Scope::Project("Atlas".into()),
        ..Default::default()
    });
    let threads = crate::sculpture::make_sculpture();
    let placed = crate::sculpture::place_nodes(&threads, &snapshot.nodes, &[], false);
    let mut scene = Scene {
        routes: Some(crate::nerve_routes::Network::new(&threads).bundle()),
        ..Default::default()
    };
    scene.rebuild(&index, &ids, &snapshot, &placed, None);
    scene
}

#[test]
fn timeline_hides_future_stars_from_pick_and_scope_contains_only_real_edges() {
    let mut scene = graph();
    assert_eq!(scene.dates, ["2026-03-01", "2026-03-06", "Undated"]);
    assert_eq!(scene.links.len(), 2);
    let first = "Memories/First.md";
    assert_eq!(scene.neighbors_of(first).len(), 2);
    let rect = Rect::from_min_size(pos2(0., 0.), vec2(860., 520.));
    scene.visible = Some(BTreeSet::from([first.into()]));
    for mix in [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]] {
        let camera = Projection::new(&scene.camera, rect, mix);
        let points = scene.project(&camera, rect, None);
        assert_eq!(points.iter().filter(|p| p.drawn).count(), 1);
        for (i, p) in points.iter().enumerate() {
            let expected = scene.stars[i].path == first;
            assert_eq!(p.present, expected);
            assert_eq!(Scene::pick(&points, p.pos), expected.then_some(i));
        }
    }
    assert!(scene.related(first).is_empty());
    assert_eq!(scene.neighbors_of(first).len(), 2);
    scene.visible = None;
    scene.spotlight = Some(BTreeSet::from([first.into(), "Memories/Later.md".into()]));
    assert_eq!(scene.related(first).len(), 1);
    assert!(scene.related("Memories/Unknown.md").is_empty());
    scene.spotlight = Some(BTreeSet::new());
    let camera = Projection::new(&scene.camera, rect, [1., 0., 0.]);
    let points = scene.project(&camera, rect, None);
    assert!(points
        .iter()
        .all(|p| p.drawn && Scene::pick(&points, p.pos).is_none()));
}

#[test]
fn anatomical_threads_meet_stars_and_timeline_includes_no_assumed_dates() {
    let scene = graph();
    let rect = Rect::from_min_size(pos2(0., 0.), vec2(640., 480.));
    let camera = Projection::new(&scene.camera, rect, [0., 1., 0.]);
    let routes = scene.routes.as_ref().unwrap();
    for star in &scene.stars {
        assert_eq!(
            camera.nerve(routes.point(star.branch[0])),
            camera.star(star).0
        );
    }
    let mut stars = scene.stars.iter().collect::<Vec<_>>();
    stars.sort_by_key(|s| s.layer);
    assert!(stars.windows(2).all(|s| s[0].timeline.y < s[1].timeline.y));
    assert_eq!(stars.last().unwrap().day, None);
}

#[test]
fn narrowing_a_range_moves_earlier_notes_to_their_first_in_range_event() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    for folder in ["Memories", "Sessions"] {
        fs::create_dir(root.join(folder)).unwrap();
    }
    fs::write(root.join("Memory Index.md"), "# Shared memory").unwrap();
    for (title, fields) in [
        ("Earlier", "created: 2026-11-01\nupdated: 2026-11-06"),
        ("New", "created: 2026-11-05"),
        ("Future", "created: 2026-11-10"),
        ("Undated", "created: unknown"),
    ] {
        fs::write(
            root.join(format!("Memories/{title}.md")),
            format!("---\nproject: Atlas\n{fields}\n---\n# {title}\n\nTest note."),
        )
        .unwrap();
    }
    let vault = Vault::detect(root.to_owned(), None).unwrap();
    let ix = Index::load(&vault);
    let ids = ix.select(&Filter::default());
    let mut scene = Scene::default();
    scene.rebuild(&ix, &ids, &vault.snapshot(), &[], None);
    let mut travel = super::super::travel::Travel::default();
    travel.rebuild(&vault, &ix, &ids);
    travel.set_range(1, 2);
    scene.sync_history(&travel, true);
    assert_eq!(scene.dates, ["2026-11-05", "2026-11-06"]);
    let earlier = scene
        .stars
        .iter()
        .find(|s| s.path == "Memories/Earlier.md")
        .unwrap();
    assert_eq!(earlier.layer, 1);
    assert!(earlier.timeline.y > 0.5);
    assert!(travel.visible().contains(&earlier.path));
    travel.seek(1);
    assert!(!travel.visible().contains(&earlier.path));
    scene.sync_history(&travel, false);
    assert_eq!(
        scene.dates,
        ["2026-11-01", "2026-11-05", "2026-11-10", "Undated"]
    );
}
#[test]
fn brain_is_default_and_every_drawn_endpoint_is_an_active_memory() {
    let mut scene = graph();
    assert_eq!(scene.form, Form::Brain);
    assert_eq!(scene.stars.len(), 3);
    let paths: BTreeSet<_> = scene.stars.iter().map(|star| star.path.clone()).collect();
    let expected = BTreeSet::from([
        "Memories/First.md".to_owned(),
        "Memories/Later.md".to_owned(),
        "Memories/Unknown.md".to_owned(),
    ]);
    assert_eq!(paths, expected);
    let routes = scene.routes.as_ref().unwrap();
    assert_eq!(scene.links.len(), 2);
    for &(a, b) in &scene.links {
        assert!(routes
            .route(&scene.stars[a].branch, &scene.stars[b].branch)
            .next()
            .is_some());
    }
    for size in [vec2(760., 560.), vec2(1024., 576.), vec2(1280., 688.)] {
        let view = Rect::from_min_size(Pos2::ZERO, size);
        for form in [Form::Brain, Form::Galaxy, Form::Timeline] {
            let mix = scene.morph.tick(1., form, false);
            let mut camera = Projection::new(&scene.camera, view, mix);
            camera.clear_controls(view);
            let points = scene.project(&camera, view, None);
            for (i, point) in points.iter().enumerate() {
                assert!(point.drawn);
                assert_eq!(Scene::pick(&points, point.pos), Some(i));
                assert!(!Rect::from_center_size(
                    view.right_center() - vec2(97., 0.),
                    vec2(144., 146.)
                )
                .contains(point.pos));
            }
        }
    }
}

#[test]
fn growth_preserves_sites_and_has_a_finite_end() {
    let scene = graph();
    let view = Rect::from_min_size(Pos2::ZERO, vec2(760., 560.));
    let mut projection = Projection::new(&scene.camera, view, [0., 1., 0.]);
    let star = &scene.stars[0];
    let end = projection.star(star).0;
    for t in [0., 0.25, 0.5, 0.75, 1.] {
        projection.growth = t;
        let pos = projection.star(star).0;
        assert!(pos.is_finite());
        assert_eq!(
            pos,
            projection.nerve(scene.routes.as_ref().unwrap().point(star.branch[0]))
        );
        if t == 0. {
            assert!(pos.distance(view.center()) < end.distance(view.center()));
        }
        if t == 1. {
            assert_eq!(pos, end);
        }
    }
}

#[test]
fn inner_shadow_blocks_far_side_picks_at_every_heading() {
    let view = Rect::from_min_size(Pos2::ZERO, vec2(1280., 688.));
    let mut cam = Camera::default();
    for _ in 0..16 {
        let p = Projection::new(&cam, view, [1., 0., 0.]);
        assert!(!p.visible(p.center, -0.8));
        assert!(p.visible(p.center, 0.8));
        assert!(p.visible(p.center + vec2(270., 0.), -0.8));
        cam.rotate_step(0.37);
    }
}

#[test]
fn viewed_sectors_have_thickness_and_perspective() {
    let view = Rect::from_min_size(Pos2::ZERO, vec2(1200., 700.));
    let mut scene = graph();
    let p = Projection::new(&scene.camera, view, [1., 0., 0.]);
    let star = &mut scene.stars[0];
    let (s, c) = 0.255_f32.sin_cos();
    star.galaxy = Vec3::new(0.55, -s, c);
    let (near, nz) = p.star(star);
    star.galaxy = Vec3::new(0.55, s, -c);
    let (far, fz) = p.star(star);
    assert!(nz > fz && near.distance(view.center()) > far.distance(view.center()) * 1.4);
    let sites: Vec<_> = (0..24)
        .map(|i| geometry::orbit(0, 1, i, 24, i as u32 * 19))
        .collect();
    assert!(sites.iter().any(|p| p.y.abs() > 0.06));
    assert!(sites.iter().any(|p| p.z < -0.5) && sites.iter().any(|p| p.z > 0.5));
}

#[test]
fn selected_galaxy_note_survives_orbit_and_links_avoid_luminous_annulus() {
    let mut scene = graph();
    let rect = Rect::from_min_size(Pos2::ZERO, vec2(1280., 688.));
    let path = scene.stars[0].path.clone();
    let mut count = 0;
    for _ in 0..20 {
        let proj = Projection::new(&scene.camera, rect, [1., 0., 0.]);
        let points = scene.project(&proj, rect, None);
        if points[0].drawn {
            let id = Scene::pick(&points, points[0].pos).unwrap();
            assert_eq!(scene.stars[id].path, path);
            count += 1;
        }
        for &(a, b) in &scene.links {
            for i in 0..=36 {
                if let Some(pos) =
                    proj.orbital_arc(scene.stars[a].galaxy, scene.stars[b].galaxy, i as f32 / 36.)
                {
                    let d = (pos - proj.center) / proj.disk.frame[2];
                    let (s, c) = 0.683_f32.sin_cos();
                    let major = d.x * c + d.y * s;
                    let minor = d.y * c - d.x * s;
                    assert!((major / 0.65).powi(2) + (minor / 0.24).powi(2) > 1.);
                }
            }
        }
        scene.turn(std::f32::consts::TAU / 20.);
    }
    assert!(count > 10);
}

#[test]
fn original_cortex_drag_wheel_and_reset_work_through_the_home_scene() {
    let mut scene = graph();
    scene.home = true;
    scene.reduced = true;
    let ctx = egui::Context::default();
    let pal = crate::theme::AppTheme::Night.palette();
    let rect = Rect::from_min_size(Pos2::ZERO, vec2(1280., 688.));
    let draw = |scene: &mut Scene, events| {
        let input = egui::RawInput {
            screen_rect: Some(rect),
            events,
            focused: true,
            ..Default::default()
        };
        ctx.run(input, |ctx| {
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ctx, |ui| {
                    scene.draw(ui, rect, None, false, &pal);
                });
        })
    };
    let a = pos2(427., 320.);
    let b = pos2(533., 365.);
    let initial = scene.brain.yaw;
    let frame = draw(&mut scene, vec![]);
    let full = |frame: &egui::FullOutput| {
        frame.shapes.iter().any(|s|matches!(&s.shape,egui::Shape::Callback(cb) if cb.rect==rect && s.clip_rect.contains_rect(rect)))
    };
    assert!(full(&frame));
    let button = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    };
    let _ = draw(
        &mut scene,
        vec![
            egui::Event::PointerMoved(a),
            button(a, true),
            egui::Event::PointerMoved(b),
            button(b, false),
        ],
    );
    assert!((scene.brain.yaw - initial).abs() > 0.6);
    let _ = draw(
        &mut scene,
        vec![
            egui::Event::PointerMoved(a),
            egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: vec2(0., 120.),
                modifiers: Default::default(),
            },
        ],
    );
    assert!(scene.brain.zoom > 1.);
    scene.zoom(2.5);
    assert!(full(&draw(&mut scene, vec![])));
    scene.reset();
    assert_eq!(scene.brain.yaw, initial);
    assert_eq!(scene.brain.zoom, 1.);
    assert_eq!(scene.brain_sites.len(), scene.stars.len());
    assert!(scene
        .brain_sites
        .iter()
        .all(|n| scene.stars.iter().any(|s| s.path == n.path)));
}
