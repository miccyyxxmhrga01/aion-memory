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
