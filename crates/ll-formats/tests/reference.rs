//! Cross-checks against the original media in `reference/` (not in the repository).
//! Each test is skipped when the needed files are absent.

use ll_formats::{amiga, bytekiller, ice};
use std::path::PathBuf;

fn refpath(p: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../reference")
        .join(p)
}

fn load(p: &str) -> Option<Vec<u8>> {
    let r = std::fs::read(refpath(p)).ok();
    if r.is_none() {
        eprintln!("skipping: {p} not present");
    }
    r
}

const SKR1: &str = "amiga/Shadowlands (1992)(Domark)[cr SKR](Disk 1 of 2).adf";
const SKR2: &str = "amiga/Shadowlands (1992)(Domark)[cr SKR](Disk 2 of 2).adf";

fn dos2_file(adf: &[u8], name: &str) -> Vec<u8> {
    let e = amiga::dos2_entries(adf)
        .unwrap()
        .into_iter()
        .find(|e| e.name == name)
        .unwrap();
    e.data(adf).unwrap().to_vec()
}

#[test]
fn ice_title_matches_amiga_title() {
    let (Some(cru), Some(adf)) = (load("dos/TITLE.CRU"), load(SKR1)) else {
        return;
    };
    let p = amiga::program_disk(&adf).unwrap();
    assert_eq!(
        ice::decode(&cru).unwrap(),
        p.title,
        "picture-mode Ice must reproduce the Amiga title"
    );
}

#[test]
fn ice_pfaces_matches_amiga_faces() {
    let (Some(cru), Some(adf)) = (load("dos/GRA/PFACES.CRU"), load(SKR2)) else {
        return;
    };
    assert_eq!(ice::decode(&cru).unwrap(), dos2_file(&adf, "faces.dat"));
}

#[test]
fn all_maps_identical_dos_vs_amiga_skr() {
    let Some(adf) = load(SKR2) else { return };
    for n in 1..=14 {
        let Some(cru) = load(&format!("dos/GRA/MMAP{n:03}.CRU")) else {
            return;
        };
        let pak = dos2_file(&adf, &format!("mmap{n:03}.pak"));
        assert_eq!(
            bytekiller::decode(&pak).unwrap(),
            ice::decode(&cru).unwrap(),
            "map {n}"
        );
    }
}

#[test]
fn program_disk_layout() {
    let Some(adf) = load(SKR1) else { return };
    assert_eq!(amiga::identify(&adf), Some(amiga::DiskKind::Program));
    let p = amiga::program_disk(&adf).unwrap();
    assert_eq!(p.main_load.block, 107);
    assert_eq!(p.main.len(), amiga::MAIN_LEN as usize);
}

#[test]
fn levels_maps_and_objects_parse() {
    use ll_formats::{huf::HufArchive, level};
    let (Some(ll), Some(spr), Some(fl), Some(wl)) = (
        load("dos/GRA/LLIST.OBJ"),
        load("dos/GRA/SPRITES.PAK"),
        load("dos/GRA/FLOORSC.HUF"),
        load("dos/GRA/WALLSC.HUF"),
    ) else {
        return;
    };
    let levels = level::level_table(&ll).unwrap();
    assert_eq!(levels.len(), 14);
    for (i, l) in levels.iter().enumerate() {
        let Some(cru) = load(&format!("dos/GRA/MMAP{:03}.CRU", i + 1)) else {
            return;
        };
        let m = level::Map::parse(
            &ice::decode(&cru).unwrap(),
            l.width as usize,
            l.height as usize,
        )
        .unwrap();
        assert_eq!(m.cells.len(), 64 * l.height as usize);
    }
    let counts: Vec<usize> = level::object_lists(&spr)
        .unwrap()
        .iter()
        .map(|v| v.len())
        .collect();
    assert_eq!(
        counts,
        [115, 130, 186, 180, 181, 155, 103, 236, 182, 186, 76, 15, 89]
    );
    for (data, sizes) in [(&fl, &[256usize][..]), (&wl, &[320, 432][..])] {
        let a = HufArchive::parse(data).unwrap();
        assert_eq!(a.len(), 64);
        for i in 0..a.len() {
            let d = a.decode(i).unwrap();
            assert!(sizes.contains(&d.len()));
        }
    }
}

#[test]
fn type_modules_parse_and_match_across_platforms() {
    use ll_formats::module::{self, TYPE_NAMES};
    let Some(adf) = load(SKR2) else { return };
    let mut frames = 0;
    for name in &TYPE_NAMES[1..] {
        let a = module::parse(&dos2_file(&adf, &format!("{name}.obj"))).unwrap();
        frames += a.facings.iter().flatten().flatten().count();
        // DOS stores the same pixels with byte-swapped header words.
        let Some(d) = load(&format!("dos/TYPES/{}.OVR", module::dos_stem(name))) else {
            continue;
        };
        let d = module::parse(&d).unwrap();
        // Known port divergences (docs/objects.md): broken facing banks on DOS, one redrawn frame.
        if ["tnonmat", "tunlock"].contains(name) {
            continue;
        }
        for (f, (fa, fd)) in a.facings.iter().zip(&d.facings).enumerate() {
            for (i, (x, y)) in fa.iter().zip(fd).enumerate() {
                if (*name, f, i) == ("monster1", 2, 8) {
                    continue;
                }
                let px = |o: &Option<module::Frame>| o.as_ref().map(|f| f.pixels.clone());
                assert_eq!(px(x), px(y), "{name} facing {f} frame {i}");
            }
        }
    }
    // frame tables run to the first handler entry (the +0x30 word is not a count)
    assert_eq!(frames, 1023);
    let tree = module::parse(&dos2_file(&adf, "ttree.obj")).unwrap();
    assert_eq!(tree.facings.len(), 1);
    assert_eq!(
        tree.facings[0]
            .iter()
            .flatten()
            .map(|f| f.height)
            .collect::<Vec<_>>(),
        [16, 21, 43, 43, 43]
    );
}

#[test]
fn logic_gates_resolve_to_objects() {
    use ll_formats::{level, logic};
    let (Some(ex), Some(spr)) = (load("dos/GRA/EXPRESS.PAK"), load("dos/GRA/SPRITES.PAK")) else {
        return;
    };
    let tables = logic::gate_tables(&ex).unwrap();
    let counts: Vec<usize> = tables.iter().map(Vec::len).collect();
    assert_eq!(counts, [2, 32, 49, 42, 54, 26, 6, 48, 33, 63, 15, 0, 2, 0]);
    for (gates, recs) in tables.iter().zip(level::object_lists(&spr).unwrap()) {
        let objs: Vec<_> = recs.iter().map(level::object_record).collect();
        let by_id = |id: u16| objs.iter().find(|o| o.id == id);
        for g in gates {
            assert!(by_id(g.target).is_some(), "target {}", g.target);
            for inp in &g.inputs {
                // every input object lists this gate among its outputs
                assert!(by_id(inp.source).unwrap().outputs.contains(&g.offset));
            }
        }
    }
}

#[test]
fn monster_params() {
    use ll_formats::level::{self, Params};
    let Some(spr) = load("dos/GRA/SPRITES.PAK") else {
        return;
    };
    let lists = level::object_lists(&spr).unwrap();
    // The Lyncher (level 13): 999 HP, damage class 15, roams the whole level, carries an item.
    let lyncher = lists[12]
        .iter()
        .map(level::object_record)
        .find(|o| o.kind == 61)
        .unwrap();
    let Params::Monster(m) = lyncher.params else {
        panic!()
    };
    assert_eq!((m.hp, m.damage_class, m.range), (999, 15, (62, 63)));
    let carried = m.carries.unwrap();
    assert!(
        lists[12]
            .iter()
            .map(level::object_record)
            .any(|o| o.id == carried)
    );
}
