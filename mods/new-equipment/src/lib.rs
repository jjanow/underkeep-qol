//! `new-equipment`: new weapons, armor and rings, sold in the shops
//! (backlog.md section 10, research.md "new-equipment"; findings in
//! `docs/plan/lanes/combat-data.md`).
//!
//! Each item is a new def record copying a game item (`parent`) with its
//! own stats, in the def file of its kind, plus one line in a shop's stock
//! (`shop_*.items` in `def/def.txt`) and its name and description in the
//! seven `text/text_items_<lang>.txt` documents. The pictures are the
//! game's own (inherited, or an existing `icon`).
//!
//! Shops only (the user's rule, 2026-12-11): enemy and chest loot lands on
//! the floor as level entities (`SpawnLoot`, see `ranger-hunting`), and a
//! level entity whose def is missing makes a save fail to load once uk-qol
//! is uninstalled; a bought item lives in the party inventory, where a
//! missing def only drops the item.
//!
//! Saves keep only item names. The mod gives the runtime's item fallback
//! table (`runtime::itemmap`) each item's vanilla look-alike through
//! `Mod::item_fallbacks`, read at startup even while the mod is off (and
//! from `on_load` into `uk_qol/item_fallbacks.toml`), so with uk-qol
//! installed and this mod off a new item loads as that game item instead of
//! vanishing.

use uk_qol_runtime::host::{LoadCtx, Mod};
use uk_qol_runtime::itemmap;
use uk_qol_runtime::patchtext::PatchText;

const ID: &str = "new-equipment";

/// A field value.
#[derive(Clone, Copy)]
enum V {
    I(i64),
    L(&'static [i64]),
    S(&'static str),
}

impl V {
    fn toml(self) -> toml::Value {
        match self {
            V::I(i) => i.into(),
            V::L(l) => toml::Value::Array(l.iter().map(|&i| i.into()).collect()),
            V::S(s) => s.into(),
        }
    }
}

/// Text in the order of [`LANGS`]: (name, description).
type Texts = [(&'static str, &'static str); 7];

const LANGS: [&str; 7] = ["en", "cs", "de", "es", "fr", "pl", "ru"];

struct Item {
    name: &'static str,
    /// The def document it goes in.
    file: &'static str,
    /// Its def parent.
    parent: &'static str,
    /// The game item it becomes when its def is missing.
    fallback: &'static str,
    /// The shop that sells it, and how many.
    shop: &'static str,
    stock: i64,
    fields: &'static [(&'static str, V)],
    text: Texts,
}

const WEAPONS: &str = "def/def_item_weapon.txt";
const ARMOR: &str = "def/def_item_armor.txt";
const RINGS: &str = "def/def_item.txt";
const ARMORER: &str = "shop_village_armorer";
const BRENNA: &str = "shop_dwarf_brenna";
const BARLO: &str = "shop_village_barlo";

use V::{I, L, S};

/// The items. Stats sit between the game's shop tiers: compare the parent
/// and the items of the same shop (`docs/plan/lanes/combat-data.md`).
const ITEMS: [Item; 11] = [
    Item {
        name: "item_qol_knights_sword",
        file: WEAPONS,
        parent: "item_sword",
        fallback: "item_sword",
        shop: ARMORER,
        stock: 1,
        fields: &[
            ("damage", L(&[5, 8])),
            ("req_str", I(6)),
            ("extra_damage", I(3)),
            ("armor_pierce", I(1)),
            ("evasion", I(2)),
            ("price", I(16)),
            ("buy_price", I(45)),
        ],
        text: [
            (
                "Knight's Sword",
                "A well-balanced blade of good steel, made for those who fight in the front rank.",
            ),
            (
                "Rytířský meč",
                "Dobře vyvážená čepel z kvalitní oceli, určená těm, kdo bojují v první řadě.",
            ),
            (
                "Ritterschwert",
                "Eine gut ausbalancierte Klinge aus gutem Stahl, gemacht für jene, die in vorderster Reihe kämpfen.",
            ),
            (
                "Espada de caballero",
                "Una hoja bien equilibrada de buen acero, hecha para quienes luchan en primera fila.",
            ),
            (
                "Épée de chevalier",
                "Une lame bien équilibrée en bon acier, faite pour ceux qui combattent en première ligne.",
            ),
            (
                "Miecz rycerski",
                "Dobrze wyważone ostrze z dobrej stali, stworzone dla tych, którzy walczą w pierwszym szeregu.",
            ),
            (
                "Рыцарский меч",
                "Хорошо сбалансированный клинок из добротной стали для тех, кто сражается в первом ряду.",
            ),
        ],
    },
    Item {
        name: "item_qol_hunters_spear",
        file: WEAPONS,
        parent: "item_spear",
        fallback: "item_spear",
        shop: ARMORER,
        stock: 1,
        fields: &[
            ("damage", L(&[4, 7])),
            ("req_dex", I(5)),
            ("evasion", I(2)),
            ("armor_pierce", I(1)),
            ("damage_up_to_animals", I(2)),
            ("price", I(14)),
            ("buy_price", I(40)),
        ],
        text: [
            (
                "Hunter's Spear",
                "A long ash shaft with a broad head. Beasts learn to keep their distance.",
            ),
            (
                "Lovecké kopí",
                "Dlouhé jasanové ratiště se širokým hrotem. Šelmy se naučí držet si odstup.",
            ),
            (
                "Jagdspeer",
                "Ein langer Eschenschaft mit breiter Spitze. Bestien lernen, Abstand zu halten.",
            ),
            (
                "Lanza de cazador",
                "Un largo astil de fresno con una punta ancha. Las bestias aprenden a guardar las distancias.",
            ),
            (
                "Lance de chasseur",
                "Une longue hampe de frêne à large pointe. Les bêtes apprennent à garder leurs distances.",
            ),
            (
                "Włócznia łowcy",
                "Długie jesionowe drzewce z szerokim grotem. Bestie uczą się trzymać dystans.",
            ),
            (
                "Охотничье копьё",
                "Длинное ясеневое древко с широким наконечником. Звери быстро учатся держаться подальше.",
            ),
        ],
    },
    Item {
        name: "item_qol_war_pick",
        file: WEAPONS,
        parent: "item_flail",
        fallback: "item_flail",
        shop: BRENNA,
        stock: 1,
        fields: &[
            ("damage", L(&[7, 7])),
            ("req_str", I(7)),
            ("armor_pierce", I(4)),
            ("price", I(16)),
            ("buy_price", I(45)),
        ],
        text: [
            (
                "War Pick",
                "A miner's tool reforged for war. Its spike finds the gaps in any armor.",
            ),
            (
                "Válečný krumpáč",
                "Hornický nástroj překovaný pro válku. Jeho hrot najde mezeru v každém brnění.",
            ),
            (
                "Kriegspicke",
                "Ein Bergmannswerkzeug, für den Krieg neu geschmiedet. Sein Dorn findet die Lücke in jeder Rüstung.",
            ),
            (
                "Pico de guerra",
                "Una herramienta de minero forjada de nuevo para la guerra. Su punta encuentra el hueco en cualquier armadura.",
            ),
            (
                "Pic de guerre",
                "Un outil de mineur reforgé pour la guerre. Sa pointe trouve la faille de toute armure.",
            ),
            (
                "Nadziak bojowy",
                "Górnicze narzędzie przekute do walki. Jego szpikulec znajdzie lukę w każdym pancerzu.",
            ),
            (
                "Боевая кирка",
                "Шахтёрский инструмент, перекованный для войны. Её шип найдёт щель в любой броне.",
            ),
        ],
    },
    Item {
        name: "item_qol_recurve_bow",
        file: WEAPONS,
        parent: "item_longbow",
        fallback: "item_longbow",
        shop: ARMORER,
        stock: 1,
        fields: &[
            ("damage", L(&[3, 9])),
            ("req_dex", I(6)),
            ("armor_pierce", I(2)),
            ("ranged_critical_chance", I(3)),
            ("price", I(14)),
            ("buy_price", I(40)),
        ],
        text: [
            (
                "Recurve Bow",
                "Its curved limbs store more force than a straight bow of the same length.",
            ),
            (
                "Reflexní luk",
                "Jeho zahnutá ramena pojmou více síly než rovný luk stejné délky.",
            ),
            (
                "Recurvebogen",
                "Seine geschwungenen Wurfarme speichern mehr Kraft als ein gerader Bogen gleicher Länge.",
            ),
            (
                "Arco recurvo",
                "Sus palas curvadas acumulan más fuerza que un arco recto de la misma longitud.",
            ),
            (
                "Arc recourbé",
                "Ses branches incurvées emmagasinent plus de force qu'un arc droit de même longueur.",
            ),
            (
                "Łuk refleksyjny",
                "Jego wygięte ramiona gromadzą więcej siły niż prosty łuk tej samej długości.",
            ),
            (
                "Рекурсивный лук",
                "Изогнутые плечи этого лука запасают больше силы, чем прямой лук той же длины.",
            ),
        ],
    },
    Item {
        name: "item_qol_brigandine",
        file: ARMOR,
        parent: "item_scale_armor",
        fallback: "item_scale_armor",
        shop: ARMORER,
        stock: 1,
        fields: &[
            ("armor", I(3)),
            ("evasion", I(-3)),
            ("req_str", I(4)),
            ("blunt_protection", I(2)),
            ("ranged_protection", I(1)),
            ("price", I(24)),
            ("buy_price", I(55)),
        ],
        text: [
            (
                "Brigandine",
                "Steel plates riveted inside a sturdy coat. Lighter than scale, and it turns arrows too.",
            ),
            (
                "Brigantina",
                "Ocelové pláty přinýtované uvnitř pevného kabátce. Lehčí než šupinové brnění a odrazí i šípy.",
            ),
            (
                "Brigantine",
                "Stahlplatten, in einen festen Rock genietet. Leichter als Schuppen, und sie hält auch Pfeile ab.",
            ),
            (
                "Brigantina",
                "Placas de acero remachadas dentro de un recio jubón. Más ligera que las escamas, y también desvía flechas.",
            ),
            (
                "Brigandine",
                "Des plaques d'acier rivetées dans un solide pourpoint. Plus légère que les écailles, elle arrête aussi les flèches.",
            ),
            (
                "Brygantyna",
                "Stalowe płytki przynitowane pod mocnym kaftanem. Lżejsza od łuskowej i zatrzymuje też strzały.",
            ),
            (
                "Бригантина",
                "Стальные пластины, приклёпанные под прочным кафтаном. Легче чешуи и к тому же держит стрелы.",
            ),
        ],
    },
    Item {
        name: "item_qol_studded_gloves",
        file: ARMOR,
        parent: "item_miners_gloves",
        fallback: "item_miners_gloves",
        shop: ARMORER,
        stock: 1,
        fields: &[
            ("armor", I(1)),
            ("evasion", I(-1)),
            ("req_str", I(3)),
            ("blunt_protection", I(1)),
            ("price", I(12)),
            ("buy_price", I(28)),
        ],
        text: [
            (
                "Studded Gloves",
                "Leather gloves set with iron studs. They spare the knuckles more than they weigh.",
            ),
            (
                "Okované rukavice",
                "Kožené rukavice pobité železnými cvočky. Chrání klouby víc, než váží.",
            ),
            (
                "Beschlagene Handschuhe",
                "Lederhandschuhe mit Eisennieten. Sie schützen die Knöchel mehr, als sie wiegen.",
            ),
            (
                "Guantes tachonados",
                "Guantes de cuero con tachuelas de hierro. Protegen los nudillos más de lo que pesan.",
            ),
            (
                "Gants cloutés",
                "Des gants de cuir garnis de clous de fer. Ils protègent les phalanges plus qu'ils ne pèsent.",
            ),
            (
                "Nabijane rękawice",
                "Skórzane rękawice nabijane żelaznymi ćwiekami. Chronią kostki bardziej, niż ważą.",
            ),
            (
                "Клёпаные перчатки",
                "Кожаные перчатки с железными заклёпками. Берегут костяшки лучше, чем можно ждать от их веса.",
            ),
        ],
    },
    Item {
        name: "item_qol_scout_helmet",
        file: ARMOR,
        parent: "item_chain_helmet",
        fallback: "item_chain_helmet",
        shop: ARMORER,
        stock: 1,
        fields: &[
            ("armor", I(1)),
            ("evasion", I(-1)),
            ("req_str", I(3)),
            ("ranged_protection", I(1)),
            ("price", I(14)),
            ("buy_price", I(32)),
        ],
        text: [
            (
                "Scout's Helmet",
                "A light open helm. It keeps the eyes clear and the worst of the arrows off.",
            ),
            (
                "Zvědova přilba",
                "Lehká otevřená přilba. Nebrání ve výhledu a zadrží to nejhorší ze šípů.",
            ),
            (
                "Späherhelm",
                "Ein leichter, offener Helm. Er lässt die Sicht frei und hält das Schlimmste der Pfeile ab.",
            ),
            (
                "Yelmo de explorador",
                "Un yelmo ligero y abierto. Deja la vista libre y detiene lo peor de las flechas.",
            ),
            (
                "Casque d'éclaireur",
                "Un casque léger et ouvert. Il laisse la vue dégagée et arrête le pire des flèches.",
            ),
            (
                "Hełm zwiadowcy",
                "Lekki, otwarty hełm. Nie zasłania widoku i zatrzymuje najgroźniejsze strzały.",
            ),
            (
                "Шлем разведчика",
                "Лёгкий открытый шлем. Не мешает обзору и защищает от худших стрел.",
            ),
        ],
    },
    Item {
        name: "item_qol_tower_shield",
        file: ARMOR,
        parent: "item_iron_shield",
        fallback: "item_iron_shield",
        shop: BRENNA,
        stock: 1,
        fields: &[
            ("armor", I(4)),
            ("evasion", I(-8)),
            ("req_str", I(6)),
            ("ranged_protection", I(4)),
            ("price", I(28)),
            ("buy_price", I(70)),
        ],
        text: [
            (
                "Tower Shield",
                "A wall of oak and iron. Hard to carry, harder to get past.",
            ),
            (
                "Pavéza",
                "Stěna z dubu a železa. Těžko se nosí, ještě hůř se obchází.",
            ),
            (
                "Turmschild",
                "Eine Wand aus Eiche und Eisen. Schwer zu tragen, noch schwerer zu überwinden.",
            ),
            (
                "Escudo torre",
                "Un muro de roble y hierro. Difícil de llevar, más difícil de superar.",
            ),
            (
                "Pavois",
                "Un mur de chêne et de fer. Difficile à porter, plus difficile encore à contourner.",
            ),
            (
                "Pawęż",
                "Ściana z dębu i żelaza. Trudno ją nosić, jeszcze trudniej obejść.",
            ),
            (
                "Башенный щит",
                "Стена из дуба и железа. Носить тяжело, обойти ещё тяжелее.",
            ),
        ],
    },
    Item {
        name: "item_qol_ring_of_the_bear",
        file: RINGS,
        parent: "template_item_ring",
        fallback: "item_ring_of_bull",
        shop: BRENNA,
        stock: 1,
        fields: &[
            ("icon", S("item_ring_of_bull")),
            ("sprite", S("object_ring")),
            ("str_up", I(1)),
            ("hp_up", I(3)),
            ("req_str", I(5)),
            ("price", I(35)),
            ("buy_price", I(75)),
        ],
        text: [
            (
                "Ring of the Bear",
                "A heavy band stamped with a bear's paw. Its wearer stands stronger and falls later.",
            ),
            (
                "Prsten medvěda",
                "Těžký prsten s vyraženou medvědí tlapou. Jeho nositel je silnější a padne později.",
            ),
            (
                "Ring des Bären",
                "Ein schwerer Reif mit eingeprägter Bärentatze. Sein Träger steht stärker und fällt später.",
            ),
            (
                "Anillo del oso",
                "Un aro pesado con una zarpa de oso grabada. Quien lo lleva es más fuerte y cae más tarde.",
            ),
            (
                "Anneau de l'ours",
                "Un lourd anneau frappé d'une patte d'ours. Son porteur est plus fort et tombe plus tard.",
            ),
            (
                "Pierścień niedźwiedzia",
                "Ciężka obrączka z odciśniętą łapą niedźwiedzia. Jej właściciel jest silniejszy i pada później.",
            ),
            (
                "Кольцо медведя",
                "Тяжёлое кольцо с оттиском медвежьей лапы. Его владелец сильнее и падает позже.",
            ),
        ],
    },
    Item {
        name: "item_qol_ring_of_the_fox",
        file: RINGS,
        parent: "template_item_ring",
        fallback: "item_ring_of_whisper",
        shop: BARLO,
        stock: 1,
        fields: &[
            ("icon", S("item_ring_of_wind")),
            ("sprite", S("object_ring")),
            ("dex_up", I(1)),
            ("critical_chance", I(2)),
            ("req_dex", I(5)),
            ("price", I(35)),
            ("buy_price", I(75)),
        ],
        text: [
            (
                "Ring of the Fox",
                "A slim silver ring with a fox's head. Quick hands find the weak spot.",
            ),
            (
                "Prsten lišky",
                "Tenký stříbrný prsten s liščí hlavou. Rychlé ruce najdou slabé místo.",
            ),
            (
                "Ring des Fuchses",
                "Ein schmaler Silberring mit Fuchskopf. Flinke Hände finden die schwache Stelle.",
            ),
            (
                "Anillo del zorro",
                "Un fino anillo de plata con cabeza de zorro. Las manos rápidas encuentran el punto débil.",
            ),
            (
                "Anneau du renard",
                "Un fin anneau d'argent orné d'une tête de renard. Les mains vives trouvent le point faible.",
            ),
            (
                "Pierścień lisa",
                "Smukły srebrny pierścień z lisią głową. Zwinne dłonie znajdują słaby punkt.",
            ),
            (
                "Кольцо лисы",
                "Тонкое серебряное кольцо с лисьей головой. Ловкие руки находят слабое место.",
            ),
        ],
    },
    Item {
        name: "item_qol_ring_of_the_owl",
        file: RINGS,
        parent: "template_item_ring",
        fallback: "item_ring_of_wisdom",
        shop: BARLO,
        stock: 1,
        fields: &[
            ("icon", S("item_ring_of_seeing")),
            ("sprite", S("object_ring")),
            ("wis_up", I(1)),
            ("mana_up", I(3)),
            ("req_wis", I(5)),
            ("price", I(35)),
            ("buy_price", I(75)),
        ],
        text: [
            (
                "Ring of the Owl",
                "An owl's eyes watch from the stone. Its wearer thinks clearly and keeps more power in reserve.",
            ),
            (
                "Prsten sovy",
                "Z kamene hledí oči sovy. Jeho nositel myslí jasně a uchová si víc síly v záloze.",
            ),
            (
                "Ring der Eule",
                "Die Augen einer Eule blicken aus dem Stein. Sein Träger denkt klar und hält mehr Kraft in Reserve.",
            ),
            (
                "Anillo del búho",
                "Los ojos de un búho miran desde la piedra. Quien lo lleva piensa con claridad y guarda más poder.",
            ),
            (
                "Anneau du hibou",
                "Les yeux d'un hibou regardent depuis la pierre. Son porteur pense clairement et garde plus de puissance en réserve.",
            ),
            (
                "Pierścień sowy",
                "Z kamienia patrzą oczy sowy. Jego właściciel myśli jasno i zachowuje więcej mocy w zapasie.",
            ),
            (
                "Кольцо совы",
                "Из камня смотрят совиные глаза. Его владелец мыслит ясно и хранит больше силы про запас.",
            ),
        ],
    },
];

/// The patches: (file name, TOML text). Each item's def is one file (its
/// parent must exist; the record is added field by field so `parent` comes
/// first, as in the game's files), the shop lines one file per shop, the
/// texts one file per language.
fn patches() -> Vec<(String, String)> {
    let mut out = Vec::new();
    for it in &ITEMS {
        let mut p = PatchText::new(it.file);
        p.exists(&format!("{}.parent", it.parent));
        let mut rec = toml::Table::new();
        rec.insert("parent".into(), it.parent.into());
        p.add(it.name, rec);
        for (k, v) in it.fields {
            p.add(&format!("{}.{k}", it.name), v.toml());
        }
        out.push((format!("def_{}.toml", it.name), p.text()));
    }
    let mut shops: Vec<&str> = ITEMS.iter().map(|i| i.shop).collect();
    shops.sort_unstable();
    shops.dedup();
    for shop in shops {
        let mut p = PatchText::new("def/def.txt");
        p.exists(&format!("{shop}.items"));
        for it in ITEMS.iter().filter(|i| i.shop == shop) {
            p.add(
                &format!("{shop}.items[]"),
                format!("{}:{}", it.name, it.stock),
            );
        }
        out.push((format!("def_{shop}.toml"), p.text()));
    }
    for (i, lang) in LANGS.iter().enumerate() {
        let root = format!("text_items_{lang}");
        let mut p = PatchText::new(&format!("text/text_items_{lang}.txt"));
        for it in &ITEMS {
            let (name, desc) = it.text[i];
            p.add(&format!("{root}.{}", it.name), name)
                .add(&format!("{root}.{}_desc", it.name), desc);
        }
        out.push((format!("text_items_{lang}.toml"), p.text()));
    }
    out
}

/// (item, fallback) for the runtime's table.
const FALLBACKS: [(&str, &str); ITEMS.len()] = {
    let mut a = [("", ""); ITEMS.len()];
    let mut i = 0;
    while i < ITEMS.len() {
        a[i] = (ITEMS[i].name, ITEMS[i].fallback);
        i += 1;
    }
    a
};

fn fallbacks() -> Vec<(&'static str, &'static str)> {
    FALLBACKS.to_vec()
}

pub struct NewEquipment;

impl Mod for NewEquipment {
    fn id(&self) -> &'static str {
        ID
    }

    fn manifest(&self) -> &'static str {
        include_str!("../mod.toml")
    }

    fn patterns(&self) -> &'static str {
        include_str!("../patterns.toml")
    }

    fn settings_patches(&self, _settings: &toml::Table) -> Vec<(String, String)> {
        patches()
    }

    fn item_fallbacks(&self) -> &'static [(&'static str, &'static str)] {
        &FALLBACKS
    }

    fn on_load(&mut self, _cx: &mut LoadCtx) -> Result<(), String> {
        itemmap::remember(&fallbacks());
        Ok(())
    }
}

/// Constructor passed to `uk_qol_runtime::start`.
pub fn new() -> Box<dyn Mod> {
    Box::new(NewEquipment)
}

#[cfg(test)]
mod tests {
    use super::*;
    use uk_qol_runtime::host::Manifest;
    use uk_qol_runtime::patchtext::{assert_value, on_install, rfile_name};

    #[test]
    fn manifest_parses_and_is_off() {
        let m = new();
        let manifest = Manifest::parse(m.manifest()).unwrap();
        assert_eq!(manifest.id, m.id());
        assert!(!manifest.enabled, "changes the shops: off by default");
        for (name, text) in patches() {
            dft::patch::Patch::parse(&text).unwrap_or_else(|e| panic!("{name}: {e}"));
        }
    }

    #[test]
    fn names_are_unique_and_prefixed() {
        let mut names: Vec<&str> = ITEMS.iter().map(|i| i.name).collect();
        assert!(names.iter().all(|n| n.starts_with("item_qol_")));
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), ITEMS.len());
        assert!(fallbacks().iter().all(|(n, f)| n != f));
    }

    #[test]
    fn applies_to_the_install() {
        let Some(docs) = on_install(&patches()) else {
            return;
        };
        let doc = |f: &str| &docs.iter().find(|(d, _)| d == f).unwrap().1;
        for it in &ITEMS {
            assert_value(
                doc(it.file),
                &format!("{}.parent", it.name),
                Some(it.parent.into()),
            );
            assert_value(
                doc("def/def.txt"),
                &format!("{}.items[{}]", it.shop, 0),
                None,
            );
            for lang in LANGS {
                assert_value(
                    doc(&format!("text/text_items_{lang}.txt")),
                    &format!("text_items_{lang}.{}_desc", it.name),
                    None,
                );
            }
        }
        // The fallbacks are real game items.
        let dir = std::env::var_os("UNDERKEEP_DIR").unwrap();
        for it in &ITEMS {
            let found = [WEAPONS, ARMOR, RINGS].iter().any(|f| {
                let p = std::path::Path::new(&dir).join("base").join(rfile_name(f));
                let d = dft::Doc::parse(&std::fs::read(p).unwrap()).unwrap();
                let mut t = PatchText::new(f);
                t.exists(&format!("{}.price", it.fallback));
                dft::patch::Patch::parse(&t.text())
                    .unwrap()
                    .apply(&mut d.clone())
                    .is_ok()
            });
            assert!(found, "{} falls back to a missing item", it.name);
        }
    }
}
