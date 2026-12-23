//! Cross-checks against the original Shadowlands media in `reference/shadowlands/` (not in the repository).
//! Each test is skipped when the needed files are absent.

use ll_formats::{amiga, bytekiller, ice, protracker};
use std::path::PathBuf;

fn refpath(p: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../reference/shadowlands")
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

/// A file of Shadoworlds' DOS game, from the CD image inside GOG's installer in reference/.
fn sw_dos_file(name: &str) -> Option<Vec<u8>> {
    let exe = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../reference/shadoworlds/gog/setup_shadoworlds_0.9.1_(47187).exe");
    let inst = uni_assets_extractor::Medium::open(&exe).ok()?;
    let disc = inst.open_nested("CD/SHADOW.img").ok()?;
    disc.read(name).ok()
}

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
    // frame tables run to the first handler entry (the +0x30 word is not a count); frames
    // whose bank + offset runs past the module's end have no image; a monster's direction
    // pair tables each run to their own end (the death poses in the 4th: 35 frames)
    assert_eq!(frames, 902);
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

/// The party's frames are read as the draw `$D762`–`$D78A` reads them: pixel data (+0x0A) +
/// the facing's bank (+0x0E + 2·facing) + the frame's offset, also for the action poses past
/// the eight `$500`-byte banks (docs/combat.md, Party animation scripts). The swing's frames
/// 12–27 are drawn at facing 7, so they lie just past bank 7 (`$2300`); the death frames from
/// 28 on are drawn at facing 0. Checked against the Amiga program's own copy (`$18906`).
#[test]
fn tplayer_frames_are_addressed_as_retail_draws_them() {
    use ll_formats::module;
    let (Some(adf), Some(dos)) = (load(SKR1), load("dos/TYPES/TPLAYER.OVR")) else {
        return;
    };
    let main = amiga::program_disk(&adf).unwrap().main;
    let tp = &main[0x18906 - 0x1000..];
    let be = |o: usize| u16::from_be_bytes([tp[o], tp[o + 1]]) as usize;
    let m = module::parse(&dos).unwrap();
    assert_eq!(m.facing_map, [0, 1, 2, 3, 4, 5, 6, 7]);
    // 16×h, 4 planes of one big-endian word per row
    let planar = |at: usize, h: usize| -> Vec<u8> {
        let mut px = vec![0u8; 16 * h];
        for y in 0..h {
            for p in 0..4 {
                let o = at + (y * 4 + p) * 2;
                let w = u16::from_be_bytes([tp[o], tp[o + 1]]);
                for b in 0..16 {
                    px[y * 16 + b] |= (((w >> (15 - b)) & 1) as u8) << p;
                }
            }
        }
        px
    };
    for (facing, frame) in [
        (0, 0),
        (3, 2),
        (7, 0),
        (7, 5),
        (7, 12),
        (7, 14),
        (7, 16),
        (7, 27),
        (0, 28),
        // the bow poses (script $11: 73–84, three a quarter), all drawn at facing 0
        (0, 73),
        (0, 77),
        (0, 80),
        (0, 84),
    ] {
        let fr = m.facings[facing][frame].as_ref().unwrap();
        let entry = 0x44 + 8 * frame;
        let at = be(0x0a) + be(0x0e + 2 * facing) + be(entry);
        assert_eq!(fr.height, be(entry + 6), "facing {facing} frame {frame}");
        assert_eq!(
            fr.pixels,
            planar(at, fr.height),
            "facing {facing} frame {frame}"
        );
        assert_eq!(fr.past_banks, frame >= 5, "facing {facing} frame {frame}");
    }
    // the action poses at facing 7 fill the space between bank 7 and the death frames
    assert_eq!(be(0x0e + 14) + be(0x44 + 8 * 5), 0x2800);
    assert_eq!(be(0x0e + 14) + be(0x44 + 8 * 27) + 0x100, be(0x44 + 8 * 28));
    // at facing 0 the swing's frame 12 reads bank 2's walk frame 2 instead
    assert_eq!(
        m.facings[0][12].as_ref().unwrap().pixels,
        m.facings[2][2].as_ref().unwrap().pixels
    );
}

/// Shadoworlds' party module (DOS `T.BLK` 0) has a frame table per facing (docs/shadoworlds.md,
/// Types). Its shared poses (frames 5–92, facing 0's table only: the guns, swing, death) are
/// drawn by retail only at facing 0 (the pistol's command clears the facing, `$15D50`), so
/// every image set holds facing 0's picture of them: pixel data (+0x0A) + bank 0 + the
/// offset. Read with another facing's bank, the pistol poses were garbage.
#[test]
fn shadoworlds_party_poses_are_facing_0s() {
    use ll_formats::{blk, module};
    let Some(t) = sw_dos_file("T.BLK") else {
        eprintln!("skipping: the Shadoworlds GOG installer isn't in reference/");
        return;
    };
    let d = blk::entries(&t).unwrap()[0];
    let le = |o: usize| u16::from_le_bytes([d[o], d[o + 1]]) as usize;
    let m = module::parse(d).unwrap();
    assert_eq!(m.facings.len(), 8);
    assert!(m.facings.iter().all(|f| f.len() == 93));
    for frame in [13, 14, 22, 24, 29, 35, 46, 52, 56, 92] {
        let entry = 0x44 + 0x10 + 8 * frame;
        let h = le(entry + 6) as i16;
        let (w, h) = if h < 0 {
            (32, -h as usize)
        } else {
            (16, h as usize)
        };
        let at = le(0x0a) + le(0x0e) + le(entry);
        let words = w / 16;
        let mut px = vec![0u8; w * h];
        for y in 0..h {
            for p in 0..4 {
                for k in 0..words {
                    let o = at + ((y * 4 + p) * words + k) * 2;
                    let word = u16::from_be_bytes([d[o], d[o + 1]]);
                    for b in 0..16 {
                        px[y * w + k * 16 + b] |= (((word >> (15 - b)) & 1) as u8) << p;
                    }
                }
            }
        }
        for (facing, set) in m.facings.iter().enumerate() {
            let fr = set[frame].as_ref().unwrap();
            assert_eq!(
                (fr.width, fr.height),
                (w, h),
                "facing {facing} frame {frame}"
            );
            assert_eq!(fr.pixels, px, "facing {facing} frame {frame}");
            assert!(fr.past_banks, "facing {facing} frame {frame}");
        }
    }
    // the standing and walking frames stay each facing's own
    let stand = |f: usize| &m.facings[f][0].as_ref().unwrap().pixels;
    assert_ne!(stand(0), stand(2));
}

#[test]
fn inventory_icons_amiga_and_dos() {
    use ll_formats::module::{self, IconPick, IconWhen, TYPE_NAMES};
    let Some(adf) = load(SKR2) else { return };
    let amiga = |n: &str| module::icons(&dos2_file(&adf, &format!("{n}.obj")));
    // every carryable type has icons; the rules (docs/objects.md, Inventory icons)
    let mut with = Vec::new();
    for name in &TYPE_NAMES[1..] {
        if let Some(i) = amiga(name) {
            assert!(!i.unmodelled, "{name}");
            with.push((*name, i.images.len()));
        }
    }
    assert_eq!(
        with,
        [
            ("ttorch", 3),
            ("tchest", 2),
            ("tkey", 8),
            ("tsword", 4),
            ("tbones", 1),
            ("tbook", 2),
            ("tscroll", 5),
            ("tcoin", 3),
            ("tfood", 5),
            ("tbow", 1),
            ("tflask", 6),
            ("shield", 5),
            ("taxe", 1),
            ("tdaxe", 1),
            ("thammer", 1),
            ("tdagger", 1),
            ("tstaff", 1),
            ("tstick", 1),
        ]
    );
    let torch = amiga("ttorch").unwrap();
    let whens: Vec<_> = torch.cases.iter().map(|c| (c.when, c.pick)).collect();
    assert_eq!(
        whens,
        [
            (Some(IconWhen::Lit), IconPick::Index(0)),
            (Some(IconWhen::Spent), IconPick::Index(1)),
            (None, IconPick::Index(2)),
        ]
    );
    assert_eq!(amiga("tscroll").unwrap().cases[2].pick, IconPick::Spell);
    assert_eq!(
        amiga("tkey").unwrap().cases[0].pick,
        IconPick::Frame {
            mask: Some(7),
            wrap: None
        }
    );
    assert_eq!(
        amiga("tchest").unwrap().cases[0].when,
        Some(IconWhen::Open { any: false })
    );
    // DOS: the same rules and pixels, except the sword, whose handler points at its world
    // frames (`TSWORD.OVR` +$6C `lea bx,[0x74]`, the pixel data's start)
    for name in &TYPE_NAMES[1..] {
        let Some(d) = load(&format!("dos/TYPES/{}.OVR", module::dos_stem(name))) else {
            continue;
        };
        let (a, d) = (amiga(name), module::icons(&d));
        if *name == "tsword" {
            let (a, d) = (a.unwrap(), d.unwrap());
            assert_eq!(a.cases, d.cases);
            assert_eq!(d.images.len(), 6);
            assert_eq!(a.images[..], d.images[2..]);
            continue;
        }
        assert_eq!(a, d, "{name}");
    }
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

#[test]
fn title_module_in_amiga_main() {
    let Some(adf) = load(SKR1) else { return };
    let p = amiga::program_disk(&adf).unwrap();
    let (at, m) = protracker::find(&p.main).expect("module in the main program");
    // SKR: $3AD74 at load address $1000 (docs/sound.md)
    assert_eq!(at, 0x3ad74 - 0x1000);
    assert_eq!(m.title, "roofworlds");
    assert_eq!(m.order.len(), 26);
    assert_eq!(m.patterns.len(), 23);
    assert_eq!(m.samples.iter().filter(|s| !s.data.is_empty()).count(), 10);
    assert_eq!(m.samples[3].name, "durgebass");
    assert_eq!(m.size, 80_502);
    let r = protracker::render(&m, protracker::RenderOptions::default());
    // one pass is three minutes; the song loops back near position 6
    assert_eq!(r.samples.len() / 2, 8_663_040);
    assert_eq!(r.loop_start, Some(2_211_840));
}

#[test]
fn amiga_effects_in_main() {
    let Some(adf) = load(SKR1) else { return };
    let p = amiga::program_disk(&adf).unwrap();
    let fx = amiga::effects(&p.main).unwrap();
    assert_eq!(fx.samples.len(), 21);
    assert_eq!(fx.samples.iter().map(Vec::len).sum::<usize>(), 38_568);
    assert_eq!(fx.samples[0].len(), 2810);
    assert_eq!(fx.periods[0], 700);
    assert_eq!(fx.variants[0], (13, 2));
}

const SWA1: &str = "../shadoworlds/amiga/Shadoworlds (1992)(Krisalis)(M5)(Disk 1 of 2).adf";
const SWA2: &str = "../shadoworlds/amiga/Shadoworlds (1992)(Krisalis)(M5)(Disk 2 of 2).adf";

#[test]
fn shadoworlds_amiga_sound() {
    let (Some(d1), Some(d2)) = (load(SWA1), load(SWA2)) else {
        return;
    };
    let p = amiga::program_disk(&d1).unwrap();
    assert!(amiga::is_shadoworlds(&p.main));
    let names: Vec<u8> = amiga::dos2_entries(&d2)
        .unwrap()
        .iter()
        .flat_map(|e| e.name.bytes())
        .collect();
    assert!(amiga::is_shadoworlds(&names));
    let (_, m) = protracker::find(&p.main).unwrap();
    assert_eq!(
        (m.title.as_str(), m.order.len(), m.patterns.len()),
        ("shadowworlds", 8, 7)
    );
    let fx = amiga::effects(&p.main).unwrap();
    assert_eq!(fx.samples.len(), 21);
    // Shadowlands' leftovers, masked out by the player
    assert_eq!(fx.disabled, [4, 17, 18, 20]);
    assert_eq!(fx.variants.len(), 12);
    assert_eq!(fx.samples[5], fx.samples[14]);
    // and Shadowlands' own program is not Shadoworlds
    let Some(skr) = load(SKR1) else { return };
    assert!(!amiga::is_shadoworlds(
        &amiga::program_disk(&skr).unwrap().main
    ));
}

#[test]
fn beyond_tiles() {
    let colours = |t: &[u8]| {
        t.iter()
            .copied()
            .collect::<std::collections::BTreeSet<u8>>()
    };
    if let Some(adf) = load(SKR1) {
        let t = amiga::beyond_tile(&amiga::program_disk(&adf).unwrap().main).unwrap();
        // the "dirt" speckle: black (7) and colour 15, inside the diamond
        assert_eq!(colours(&t), [0, 7, 15].into());
        assert!(
            t[..32].iter().all(|&c| c == 0),
            "row 0 lies outside the diamond"
        );
    }
    if let Some(adf) = load(SWA1) {
        let t = amiga::beyond_tile(&amiga::program_disk(&adf).unwrap().main).unwrap();
        // black with six stars
        assert_eq!(colours(&t), [0, 6, 7, 13, 14].into());
        assert_eq!(t.iter().filter(|&&c| c != 0 && c != 7).count(), 6);
    }
}

#[test]
fn shadoworlds_inventory_icons() {
    use ll_formats::blk;
    use ll_formats::module::{self, IconPick, IconWhen, SW_TYPE_NAMES};
    let Some(d2) = load(SWA2) else { return };
    let amiga = |n: &str| module::icons(&dos2_file(&d2, &format!("{n}.obj")));
    let pick = |n: &str| {
        amiga(n)
            .unwrap()
            .cases
            .iter()
            .map(|c| (c.when, c.pick))
            .collect::<Vec<_>>()
    };
    // the torch has no spent icon; chests and books open in any member's hand
    assert_eq!(
        pick("ttorch"),
        [
            (Some(IconWhen::Lit), IconPick::Index(0)),
            (None, IconPick::Index(1))
        ]
    );
    assert_eq!(
        pick("tbook")[0],
        (Some(IconWhen::Open { any: true }), IconPick::Index(1))
    );
    assert_eq!(
        pick("tkey"),
        [(
            None,
            IconPick::Frame {
                mask: None,
                wrap: Some(9)
            }
        )]
    );
    // the bow reads its frame but never adds it: always the first icon
    assert_eq!(pick("tbow"), [(None, IconPick::Index(0))]);
    assert!(amiga("tsword").unwrap().unmodelled);
    // DOS `T.BLK` entry k is type k: the same icons and rules
    let Some(t) = sw_dos_file("T.BLK") else {
        eprintln!("skipping: the Shadoworlds GOG installer isn't in reference/");
        return;
    };
    let entries = blk::entries(&t).unwrap();
    for (k, name) in SW_TYPE_NAMES.iter().enumerate().skip(1) {
        let Some(&e) = entries.get(k) else { continue };
        if e.starts_with(b"ICE!") || e.starts_with(b"Ice!") {
            continue;
        }
        assert_eq!(amiga(name), module::icons(e), "{name}");
    }
}

/// A short image whose outline only happens to fit the slope test (a dome on the wall)
/// isn't straightened into a sliver; a slanted decal is (`iso::straighten_keeps`).
#[test]
fn round_wall_images_are_not_straightened() {
    use ll_formats::iso::{Slant, straighten_keeps};
    // a 16×9 disc: straightening leaves 2 rows
    let (w, h) = (16usize, 9usize);
    let disc: Vec<u8> = (0..w * h)
        .map(|k| {
            let (x, y) = ((k % w) as f32 - 7.5, (k / w) as f32 - 4.0);
            u8::from(x * x / 64.0 + y * y / 20.0 <= 1.0)
        })
        .collect();
    assert!(!straighten_keeps(&disc, w, h, Slant::Down));
    // a slanted band 4 rows thick, stepping down every 2 columns
    let (w, h) = (16usize, 12usize);
    let band: Vec<u8> = (0..w * h)
        .map(|k| {
            let (x, y) = (k % w, k / w);
            u8::from(y >= x / 2 && y < x / 2 + 4)
        })
        .collect();
    assert!(straighten_keeps(&band, w, h, Slant::Down));
}
