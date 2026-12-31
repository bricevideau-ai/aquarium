//! Everything that can be stocked, in one list: the command line, the viewer's panel and live
//! changes all go by [`STOCK`]. A new species of a group that exists needs an entry here, besides
//! its traits; a new group also needs a [`Kind`].

use crate::coral::{StonySpecies, MAX_COLONIES};
use crate::ecology::SnailSpecies;
use crate::fish::FishSpecies;
use crate::mat_coral::MatSpecies;
use crate::seaweed::SeaweedSpecies;
use crate::settled::SettledSpecies;
use crate::shrimp::ShrimpSpecies;
use crate::snail_life::{MAX_SNAILS, MAX_TINY_SNAILS};
use crate::urchin::UrchinSpecies;
use crate::world::ReefWorld;

/// An animal or coral, and the part of the model that runs it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Snail(SnailSpecies),
    Urchin(UrchinSpecies),
    Stony(StonySpecies),
    Mat(MatSpecies),
    Settled(SettledSpecies),
    Cucumber,
    SandStar,
    Seaweed(SeaweedSpecies),
    Shrimp(ShrimpSpecies),
    Fish(FishSpecies),
}

#[derive(Clone, Copy, Debug)]
pub struct Entry {
    pub kind: Kind,
    /// Option of `reef-cli run` and of the viewer, without its dashes.
    pub arg: &'static str,
    /// What the command line says about it.
    pub help: &'static str,
    /// Name in the viewer's panel, and the hint that comes up over it.
    pub label: &'static str,
    pub tip: &'static str,
    /// The viewer puts no more than this in.
    pub most: usize,
}

/// In the order in which they are put in: corals before the shrimps that look for a home among them.
/// Snails, stony corals, mat corals, settled animals, seaweeds, shrimps and fishes are each in the order of their species' `ALL`.
pub const STOCK: [Entry; 74] = [
    Entry {
        kind: Kind::Snail(SnailSpecies::Trochus),
        arg: "trochus",
        help: "*Trochus* snails on the rock and glass (4 in a new tank)",
        label: "Trochus",
        tip: "",
        most: MAX_SNAILS,
    },
    Entry {
        kind: Kind::Snail(SnailSpecies::Cerith),
        arg: "cerith",
        help: "Cerith snails on the sand (4 in a new tank); they lay eggs",
        label: "Cerith",
        tip: "",
        most: MAX_SNAILS,
    },
    Entry {
        kind: Kind::Snail(SnailSpecies::Stomatella),
        arg: "stomatella",
        help: "*Stomatella* snails, which breed around the full moon",
        label: "Stomatella",
        tip: "Flat trochid snails with a small ear-shaped shell. They hide under the rock by day,\ngraze rock and glass at night, and spawn around the full moon.",
        most: MAX_SNAILS,
    },
    Entry {
        kind: Kind::Snail(SnailSpecies::Columbella),
        arg: "columbella",
        help: "Dove snails (*Columbella*) on rock and glass, small and fast breeding",
        label: "Dove",
        tip: "Dove snails (Columbella): small grazers of rock and glass. They glue clear egg capsules\nto both and multiply fast.",
        most: MAX_SNAILS,
    },
    Entry {
        kind: Kind::Snail(SnailSpecies::Nassarius),
        arg: "nassarius",
        help: "*Nassarius* snails, scavengers buried in the sand",
        label: "Nassarius",
        tip: "Scavengers that lie buried with only the siphon out of the sand,\nand come out when they smell food.",
        most: MAX_SNAILS,
    },
    Entry {
        kind: Kind::Snail(SnailSpecies::HermitCrab),
        arg: "hermit-crabs",
        help: "Small hermit crabs on rock and sand, which eat algae and leftovers",
        label: "Hermit crabs",
        tip: "Small crabs that live in empty snail shells. They pluck hair algae and turf from rock\nand sand, and come for leftovers and dead animals.",
        most: MAX_SNAILS,
    },
    Entry {
        kind: Kind::Snail(SnailSpecies::Collonista),
        arg: "collonista",
        help: "*Collonista*, tiny snails that come with live rock and multiply",
        label: "Collonista",
        tip: "Round snails of up to 6 mm that ride in on live rock. They hide by day, eat the films\non rock and glass at night, and multiply on their own.",
        most: MAX_TINY_SNAILS,
    },
    Entry {
        kind: Kind::Snail(SnailSpecies::Astraea),
        arg: "astraea",
        help: "*Astraea* snails (*Lithopoma tectum*) on the rock and glass",
        label: "Astraea",
        tip: "A knobbly cone 2 to 3 cm high that grazes turf and films off rock and glass all day.\nIt does not breed in a tank.",
        most: MAX_SNAILS,
    },
    Entry {
        kind: Kind::Snail(SnailSpecies::Turbo),
        arg: "turbo",
        help: "*Turbo fluctuosus* snails on the rock and glass",
        label: "Turbo",
        tip: "A large turban snail, 3 to 4 cm when bought, that mows hair algae and turf. It eats several times\nas much as a Trochus and starves where little grows.",
        most: MAX_SNAILS,
    },
    Entry {
        kind: Kind::Snail(SnailSpecies::EmeraldCrab),
        arg: "emerald-crabs",
        help: "Emerald crabs (*Mithraculus sculptus*), out on the rock at night",
        label: "Emerald crabs",
        tip: "Mithraculus sculptus hides under the rock by day. At night it plucks hair algae and turf and comes for\nleftovers. It grows by slipping out of its shell, which lies about for some days.",
        most: MAX_SNAILS,
    },
    Entry {
        kind: Kind::Snail(SnailSpecies::BrittleStar),
        arg: "brittle-stars",
        help: "Brittle stars (*Ophiocoma echinata*), out at night",
        label: "Brittle stars",
        tip: "Ophiocoma echinata hides under the rock by day. At night it sweeps up waste, combs crumbs out of\nthe water with its spiny arms and gathers leftovers.",
        most: MAX_SNAILS,
    },
    Entry {
        kind: Kind::Snail(SnailSpecies::SerpentStar),
        arg: "serpent-stars",
        help: "Banded serpent stars (*Ophiolepis superba*), out at night",
        label: "Serpent stars",
        tip: "Ophiolepis superba, a brittle star with smooth, banded arms and a black star on its back. It hides under the\nrock by day, and comes out at night for waste and leftovers.",
        most: MAX_SNAILS,
    },
    Entry {
        kind: Kind::Snail(SnailSpecies::StarSnail),
        arg: "star-snails",
        help: "Spiny star snails (*Lithopoma phoebium*) on the rock and glass",
        label: "Spiny star snails",
        tip: "An Astraea with long spines around its edge, up to 2.5 cm across when bought. It grazes hair algae\nand films off rock and glass all day, and does not breed in a tank.",
        most: MAX_SNAILS,
    },
    Entry {
        kind: Kind::Urchin(UrchinSpecies::Tripneustes),
        arg: "urchins",
        help: "Collector urchins (2 cm across at first) in the tank",
        label: "Collector urchins",
        tip: "Tripneustes gratilla, put in 2 cm across. It eats Sargassum and turf and scrapes\ncoralline off rock and glass, leaving a bare trail. Give the Sargassum a few weeks\nto root first: a young one is eaten down to the rock.",
        most: 5,
    },
    Entry {
        kind: Kind::Urchin(UrchinSpecies::Diadema),
        arg: "long-spined-urchins",
        help: "Long-spined urchins (*Diadema setosum*, 3 cm across without spines at first)",
        label: "Long-spined urchins",
        tip: "Diadema setosum, put in 3 cm across without its spines. Spends the day in a dark hole and scrapes\nalgae and coralline off rock and glass at night. It also eats Xenia.",
        most: 5,
    },
    Entry {
        kind: Kind::Stony(StonySpecies::Stylophora),
        arg: "corals",
        help: "Colonies of the stony coral *Stylophora pistillata* on the rock",
        label: "Stylophora",
        tip: "Stylophora pistillata, put in as fragments 3.5 cm high. It builds its skeleton from the\ncalcium and alkalinity of the water, feeds on light and drifting particles, and grows\none to three centimetres a year. Each one has its own colour.",
        most: MAX_COLONIES,
    },
    Entry {
        kind: Kind::Stony(StonySpecies::Seriatopora),
        arg: "hystrix",
        help: "Colonies of the needle coral *Seriatopora hystrix*",
        label: "Hystrix",
        tip: "Seriatopora hystrix, the bird's nest or needle coral, put in as fragments 3.5 cm high: a thicket of\nthin branches with sharp tips and polyps in rows. It calcifies like the Stylophora.",
        most: MAX_COLONIES,
    },
    Entry {
        kind: Kind::Stony(StonySpecies::Montipora),
        arg: "montipora",
        help: "Colonies of the plating coral *Montipora capricornis*",
        label: "Montipora",
        tip: "Montipora capricornis, put in as fragments 5 cm across: thin plates that wind up in a scroll, with\ntiny polyps on top. Its rim moves one to three centimetres a year, and shades what is below.",
        most: MAX_COLONIES,
    },
    Entry {
        kind: Kind::Stony(StonySpecies::Caulastrea),
        arg: "caulastrea",
        help: "Colonies of the candy cane coral *Caulastrea furcata*",
        label: "Caulastrea",
        tip: "Caulastrea furcata, the candy cane or trumpet coral, put in 3.5 cm high: plump striped polyps, each on\na tube of its own. A polyp divides in two about once a year. By night it puts out short tentacles.\nIt likes a gentle current and half shade.",
        most: MAX_COLONIES,
    },
    Entry {
        kind: Kind::Stony(StonySpecies::Torch),
        arg: "torch",
        help: "Colonies of the torch coral *Euphyllia glabrescens*",
        label: "Torch",
        tip: "Euphyllia glabrescens, the torch, put in 3.5 cm high: long tentacles with a bright knob at the end,\nwhich sway in the current. Its tubes grow about a centimetre a year. It needs 5 cm of room around it.",
        most: MAX_COLONIES,
    },
    Entry {
        kind: Kind::Stony(StonySpecies::Hammer),
        arg: "hammer",
        help: "Colonies of the branching hammer coral *Euphyllia paraancora*",
        label: "Hammer",
        tip: "Euphyllia (now Fimbriaphyllia) paraancora, the branching hammer, put in 3.5 cm high: tentacles that end\nin a cross-piece like a hammer or an anchor. Its tubes grow about a centimetre a year.",
        most: MAX_COLONIES,
    },
    Entry {
        kind: Kind::Stony(StonySpecies::Frogspawn),
        arg: "frogspawn",
        help: "Colonies of the branching frogspawn coral *Euphyllia paradivisa*",
        label: "Frogspawn",
        tip: "Euphyllia (now Fimbriaphyllia) paradivisa, the branching frogspawn, put in 3.5 cm high: branched tentacles\nwith a knob on every end. Its tubes grow about a centimetre a year.",
        most: MAX_COLONIES,
    },
    Entry {
        kind: Kind::Stony(StonySpecies::Goniopora),
        arg: "goniopora",
        help: "Colonies of the flowerpot coral *Goniopora columna*",
        label: "Goniopora",
        tip: "Goniopora columna, the flowerpot, put in as a small dome 2 cm high: hundreds of flowers with 24 petals on\nstalks up to 4 cm long, which stream in the current by day and draw in at night. The dome gains a few\nmillimetres a year all over. It likes a gentle current, half shade and 5 cm of room.",
        most: MAX_COLONIES,
    },
    Entry {
        kind: Kind::Stony(StonySpecies::Lobophyllia),
        arg: "lobophyllia",
        help: "Colonies of the lobed brain coral *Lobophyllia hemprichii*",
        label: "Lobophyllia",
        tip: "Lobophyllia hemprichii, the lobed brain coral, put in with one or two polyps: each a fleshy ring 3 to 4 cm\nwide, covered with beads, around a bright middle. By night it puts out short tentacles with white tips.\nIt likes a gentle current and half shade.",
        most: MAX_COLONIES,
    },
    Entry {
        kind: Kind::Stony(StonySpecies::Staghorn),
        arg: "staghorn",
        help: "Colonies of the staghorn coral *Acropora muricata*",
        label: "Staghorn",
        tip: "Acropora muricata, the staghorn, put in 3.5 cm high: long pointed branches in an open thicket. It is the\nfastest builder of all, up to ten centimetres a year on each branch, and wants bright light, a strong current\nand steady alkalinity.",
        most: MAX_COLONIES,
    },
    Entry {
        kind: Kind::Stony(StonySpecies::Tenuis),
        arg: "tenuis",
        help: "Colonies of the bushy coral *Acropora tenuis*",
        label: "Tenuis",
        tip: "Acropora tenuis, put in 3.5 cm high: a cushion of slender branchlets, each ringed with small tubes and\noften tipped in another colour. It wants bright light and a strong current.",
        most: MAX_COLONIES,
    },
    Entry {
        kind: Kind::Stony(StonySpecies::Table),
        arg: "table-acropora",
        help: "Colonies of the table coral *Acropora hyacinthus*",
        label: "Table Acropora",
        tip: "Acropora hyacinthus, put in 6 cm across: a flat table on a short stalk with a lawn of branchlets on top.\nIts rim moves up to five centimetres a year, and shades all that is below.",
        most: MAX_COLONIES,
    },
    Entry {
        kind: Kind::Stony(StonySpecies::Humilis),
        arg: "humilis",
        help: "Colonies of the finger coral *Acropora humilis*",
        label: "Humilis",
        tip: "Acropora humilis, put in 3.5 cm high: a cluster of thick fingers, each with one large polyp at its tip. The\nslowest of the Acropora, from the top of the reef, where light and waves are strongest.",
        most: MAX_COLONIES,
    },
    Entry {
        kind: Kind::Stony(StonySpecies::WallHammer),
        arg: "wall-hammer",
        help: "Colonies of the wall hammer coral *Euphyllia ancora*",
        label: "Wall hammer",
        tip: "Euphyllia (now Fimbriaphyllia) ancora, the wall hammer or anchor coral, put in 3.5 cm high: one\nclosed cushion of short tentacles, each with a tip bent like an anchor or a C.",
        most: MAX_COLONIES,
    },
    Entry {
        kind: Kind::Stony(StonySpecies::Favites),
        arg: "favites",
        help: "Colonies of the brain coral *Favites*",
        label: "Brain coral",
        tip: "Favites, a brain coral whose polyps share their walls, put in as a small dome: ribbed bowls a centimetre\nwide, each with a bright mouth. It gains 4 to 5 mm a year all over. It likes moderate light and current\nand 5 cm of room, since it stings its neighbours at night.",
        most: MAX_COLONIES,
    },
    Entry {
        kind: Kind::Mat(MatSpecies::Xenia),
        arg: "xenia",
        help: "Fragments of the pulsing soft coral *Xenia umbellata* on the rock",
        label: "Xenia",
        tip: "Pulsing Xenia, a soft coral put in as fragments of 25 polyps. It needs light and nutrients but\nno calcium or alkalinity, divides every few weeks and can take over the rock.\nTaking a fragment out also takes out all that has grown from it.",
        most: MatSpecies::Xenia.traits().most_fragments,
    },
    Entry {
        kind: Kind::Mat(MatSpecies::Briareum),
        arg: "briareum",
        help: "Fragments of the crust-forming soft coral *Briareum violaceum* on the rock",
        label: "Briareum",
        tip: "Briareum, a soft coral that covers the rock with a purple crust under a lawn of long polyps.\nThey hide at night, when touched, when it feels bad and while it sheds, a few days every two months.\nPut in as fragments of 20 polyps. It needs light, nutrients and, for the needles of lime in its\ncrust, calcium and alkalinity. Taking a fragment out also takes out all that has grown from it.",
        most: MatSpecies::Briareum.traits().most_fragments,
    },
    Entry {
        kind: Kind::Mat(MatSpecies::Zoanthus),
        arg: "zoanthus",
        help: "Fragments (seven polyps each) of the button polyp *Zoanthus sansibaricus* on the rock",
        label: "Zoanthus",
        tip: "Zoanthus, button polyps that spread as a mat, put in as pieces of seven polyps. Each piece has\ncolours of its own. They close when touched and when they feel bad. They need light and\nnutrients, but no calcium or alkalinity. Taking a piece out also takes out all that has grown from it.",
        most: MatSpecies::Zoanthus.traits().most_fragments,
    },
    Entry {
        kind: Kind::Mat(MatSpecies::Discosoma),
        arg: "discosoma",
        help: "Mushrooms *Discosoma nummiforme* on the rock",
        label: "Discosoma",
        tip: "Discosoma, a mushroom coral with a nearly smooth disc up to 5 cm wide. It wants half shade and\nlittle else, bleaches in glare, and leaves pieces of its foot behind that grow into new ones. Each has colours of its own.\nTaking one out also takes out all that has grown from it.",
        most: MatSpecies::Discosoma.traits().most_fragments,
    },
    Entry {
        kind: Kind::Mat(MatSpecies::Rhodactis),
        arg: "rhodactis",
        help: "Mushrooms *Rhodactis indosinensis* on the rock",
        label: "Rhodactis",
        tip: "Rhodactis, the hairy mushroom: a disc of 5 to 8 cm shaggy with short fingers. It splits in two,\nand spreads the fastest of the three mushrooms. Each has colours of its own.\nTaking one out also takes out all that has grown from it.",
        most: MatSpecies::Rhodactis.traits().most_fragments,
    },
    Entry {
        kind: Kind::Mat(MatSpecies::Ricordea),
        arg: "ricordea",
        help: "Mushrooms *Ricordea florida* on the rock",
        label: "Ricordea",
        tip: "Ricordea florida, a mushroom coral packed with round beads, 3 to 6 cm wide. It splits in two every\nmonth or two and needs water of 22 to 31 C. Each has colours of its own.\nTaking one out also takes out all that has grown from it.",
        most: MatSpecies::Ricordea.traits().most_fragments,
    },
    Entry {
        kind: Kind::Mat(MatSpecies::Sarcophyton),
        arg: "sarcophyton",
        help: "Toadstool leather corals *Sarcophyton glaucum* on the rock",
        label: "Sarcophyton",
        tip: "Sarcophyton glaucum, the toadstool: a stalk under a broad cap that folds as it widens, by a centimetre\nor so a year, under a lawn of long polyps. They hide at night, when touched and for days while it sheds\na waxy film. It likes a gentle current, and slows the water around it as it grows.",
        most: MatSpecies::Sarcophyton.traits().most_fragments,
    },
    Entry {
        kind: Kind::Mat(MatSpecies::Lobophytum),
        arg: "lobophytum",
        help: "Lobed leather corals *Lobophytum pauciflorum* on the rock",
        label: "Lobophytum",
        tip: "Lobophytum pauciflorum, a devil's hand: thick upright lobes on a low body, with short polyps. It wants\nmore light and current than the toadstool, and grows slowly. It slows the water around it.",
        most: MatSpecies::Lobophytum.traits().most_fragments,
    },
    Entry {
        kind: Kind::Mat(MatSpecies::Sinularia),
        arg: "sinularia",
        help: "Finger leather corals *Sinularia flexibilis* on the rock",
        label: "Finger Sinularia",
        tip: "Sinularia flexibilis, a finger leather: a bush of long soft fingers that sway in the current, and the\nfastest grower of the leather corals. Once in many years it splits in two.",
        most: MatSpecies::Sinularia.traits().most_fragments,
    },
    Entry {
        kind: Kind::Mat(MatSpecies::TreeSinularia),
        arg: "tree-sinularia",
        help: "Tree-like leather corals (*Sinularia*, species unknown) on the rock",
        label: "Tree Sinularia",
        tip: "A Sinularia that grows as a small tree: smooth pale limbs that fork into knobbly branchlets, with\nsmall brown polyps that curl like tiny hands. Its rates are taken from Sinularia flexibilis.",
        most: MatSpecies::TreeSinularia.traits().most_fragments,
    },
    Entry {
        kind: Kind::Settled(SettledSpecies::BubbleTip),
        arg: "anemones",
        help: "Bubble-tip anemones (*Entacmaea quadricolor*, 8 cm across at first) on the rock",
        label: "Bubble-tip anemone",
        tip: "Entacmaea quadricolor, put in 8 cm across; it can reach 30 cm. It lives on light and on what drifts by, and\nclownfish move into it. It creeps on until light and current suit it, shrinks when it starves, and splits in two\nwhen it has grown large.",
        most: 6,
    },
    Entry {
        kind: Kind::Settled(SettledSpecies::Crocea),
        arg: "giant-clams",
        help: "Boring giant clams (*Tridacna crocea*, 4.5 cm long at first) on the rock",
        label: "Giant clam",
        tip: "Tridacna crocea, the smallest giant clam, put in 4.5 cm long; it grows to 15 cm, about 1.5 cm a year at first.\nIt sits high on the rock and slowly starves where the midday light is below about 300 umol/m2/s. It filters\nthe water and builds its shell from calcium and alkalinity. Each one has its own pattern.",
        most: 6,
    },
    Entry {
        kind: Kind::Settled(SettledSpecies::FeatherDuster),
        arg: "feather-dusters",
        help: "Feather duster worms (*Sabellastarte spectabilis*, crown 5 cm wide at first) on the rock",
        label: "Feather duster",
        tip: "Sabellastarte spectabilis, a worm in a leathery tube, put in with a crown 5 cm wide. It combs drifting food\nout of the water and draws in when something comes close. A starving one throws its crown off and grows\na new one within weeks.",
        most: 8,
    },
    Entry {
        kind: Kind::Cucumber,
        arg: "cucumbers",
        help: "Black sea cucumbers (8 cm long at first) on the sand",
        label: "Sea cucumbers",
        tip: "Holothuria atra, put in 8 cm long. It crawls over the sand day and night, mops up\ndetritus and films with the sand they lie on, and leaves clean tracks and pellets.\nWith too little food it shrinks.",
        most: 3,
    },
    Entry {
        kind: Kind::SandStar,
        arg: "sand-stars",
        help: "Sand-sifting stars (*Archaster typicus*, 7 cm across at first), for a large, mature sand bed",
        label: "Sand-sifting star",
        tip: "Archaster typicus, put in 7 cm across; it can reach 15 cm and more. Buried half of the time, then out for some\nhours, by day or night, gliding over the sand. It cleans off waste, films of algae and leftovers, and eats some\nof the worms that keep the sand alive. Keepers tell that it starves in small or very clean tanks.",
        most: 3,
    },
    Entry {
        kind: Kind::Seaweed(SeaweedSpecies::Halimeda),
        arg: "halimeda",
        help: "Pieces of *Halimeda opuntia*, an alga with a skeleton of lime",
        label: "Halimeda",
        tip: "Halimeda opuntia: chains of small green discs that are two thirds lime. It takes up calcium and alkalinity as\nit grows, few animals eat it, and once in a while a whole plant turns white overnight as it spawns.",
        most: SeaweedSpecies::Halimeda.traits().most,
    },
    Entry {
        kind: Kind::Seaweed(SeaweedSpecies::Racemosa),
        arg: "caulerpa-racemosa",
        help: "Pieces of sea grapes (*Caulerpa racemosa*)",
        label: "Sea grapes",
        tip: "Caulerpa racemosa: bunches of little green grapes on a runner that creeps over rock and sand, and over what\nstands in its way. Now and then a whole plant spawns, dies overnight and clouds the water.",
        most: SeaweedSpecies::Racemosa.traits().most,
    },
    Entry {
        kind: Kind::Seaweed(SeaweedSpecies::Prolifera),
        arg: "caulerpa-prolifera",
        help: "Pieces of the blade seaweed *Caulerpa prolifera*",
        label: "Blade Caulerpa",
        tip: "Caulerpa prolifera: smooth green blades up to 11 cm high on a runner that spreads over the sand and the foot of\nthe rock. Like sea grapes it can spawn and die overnight.",
        most: SeaweedSpecies::Prolifera.traits().most,
    },
    Entry {
        kind: Kind::Seaweed(SeaweedSpecies::Chaetomorpha),
        arg: "chaetomorpha",
        help: "Balls of the thread alga *Chaetomorpha linum*, the usual plant of refugiums",
        label: "Chaetomorpha",
        tip: "Chaetomorpha linum: a loose ball of stiff green threads that lies on the sand and grows as large as the light lets\nit. The usual plant of a refugium: taking it out takes out the nitrate and phosphate it has bound.",
        most: SeaweedSpecies::Chaetomorpha.traits().most,
    },
    Entry {
        kind: Kind::Seaweed(SeaweedSpecies::Gracilaria),
        arg: "gracilaria",
        help: "Bushes of the red seaweed *Gracilaria*",
        label: "Gracilaria",
        tip: "Gracilaria: a red bush of round forked branches, up to 15 cm high. It stores nitrate, and tangs and urchins\nlike it.",
        most: SeaweedSpecies::Gracilaria.traits().most,
    },
    Entry {
        kind: Kind::Seaweed(SeaweedSpecies::Ulva),
        arg: "sea-lettuce",
        help: "Sea lettuce (*Ulva lactuca*)",
        label: "Sea lettuce",
        tip: "Ulva lactuca: thin ruffled green sheets. The fastest grower of all where nitrate and phosphate are high, and the\nfirst to be eaten.",
        most: SeaweedSpecies::Ulva.traits().most,
    },
    Entry {
        kind: Kind::Seaweed(SeaweedSpecies::Valonia),
        arg: "bubble-algae",
        help: "Bubble algae (*Valonia ventricosa*)",
        label: "Bubble algae",
        tip: "Valonia ventricosa: glossy green bubbles up to 2.5 cm wide, each a single cell. They creep up between corals from\nspores. Emerald crabs eat them.",
        most: SeaweedSpecies::Valonia.traits().most,
    },
    Entry {
        kind: Kind::Shrimp(ShrimpSpecies::Amboinensis),
        arg: "cleaner-shrimps",
        help: "Scarlet cleaner shrimps (*Lysmata amboinensis*, 42 mm long at first)",
        label: "Cleaner shrimps",
        tip: "Lysmata amboinensis, put in 42 mm long. Picks up leftovers and detritus, and now and then\ncatches a Stomatella. Rocks from side to side at its station to attract fish, more when hungry.\nLives in pairs: of three, one is killed after a molt.",
        most: 6,
    },
    Entry {
        kind: Kind::Shrimp(ShrimpSpecies::Debelius),
        arg: "fire-shrimps",
        help: "Fire shrimps (*Lysmata debelius*, 38 mm long at first)",
        label: "Fire shrimps",
        tip: "Lysmata debelius, put in 38 mm long. Shy, comes out at night. Lives in pairs.",
        most: 6,
    },
    Entry {
        kind: Kind::Shrimp(ShrimpSpecies::Wurdemanni),
        arg: "peppermint-shrimps",
        help: "Peppermint shrimps (*Lysmata wurdemanni*, 34 mm long at first)",
        label: "Peppermint shrimps",
        tip: "Lysmata wurdemanni, put in 34 mm long. Comes out at night and lives in groups.",
        most: 6,
    },
    Entry {
        kind: Kind::Shrimp(ShrimpSpecies::Hispidus),
        arg: "coral-banded-shrimps",
        help: "Coral banded shrimps (*Stenopus hispidus*, 40 mm long at first)",
        label: "Coral banded shrimps",
        tip: "Stenopus hispidus, put in 40 mm long. Lives in pairs of one male and one female and comes out at\nnight. Fights others of its sex and kills other shrimps that have just molted; hunts Stomatella\nand small hermit crabs.",
        most: 6,
    },
    Entry {
        kind: Kind::Shrimp(ShrimpSpecies::Bellulus),
        arg: "pistol-shrimps",
        help: "Tiger pistol shrimps (*Alpheus bellulus*, 35 mm long at first; a pair at most)",
        label: "Tiger pistol shrimps",
        tip: "Alpheus bellulus, put in 35 mm long. Digs a burrow under a rock, and shares it with a watchman goby if there\nis one: the shrimp digs, many times faster than the goby, and the goby keeps watch.",
        most: 2,
    },
    Entry {
        kind: Kind::Fish(FishSpecies::Firefish),
        arg: "firefish",
        help: "Firefish (*Nemateleotris magnifica*, 6 cm long at first; two at most)",
        label: "Firefish",
        tip: "Nemateleotris magnifica, put in 6 cm long. Hovers over its hole by day, facing the current, and snaps at\ndrifting food; sleeps in the hole. Lives in pairs: two at most. Needs food every day: 0.04 g keeps one,\na pair needs 0.1 g. Visits a cleaner shrimp, if there is one.",
        most: FishSpecies::Firefish.traits().most,
    },
    Entry {
        kind: Kind::Fish(FishSpecies::YellowTang),
        arg: "yellow-tang",
        help: "Yellow tang (*Zebrasoma flavescens*, 10 cm long at first), for a large tank",
        label: "Yellow tang",
        tip: "Zebrasoma flavescens, put in 10 cm long; it grows to 20 cm. Roams the reef all day and grazes films, nori\nand seaweed off rock and glass; sleeps in a crevice. It eats more than the films of a small tank give:\nfeed it nori, some 0.3 g a day. A real one needs a tank of 300 litres or more.",
        most: FishSpecies::YellowTang.traits().most,
    },
    Entry {
        kind: Kind::Fish(FishSpecies::PurpleTang),
        arg: "purple-tang",
        help: "Purple tang (*Zebrasoma xanthurum*, 10 cm long at first), for a large tank",
        label: "Purple tang",
        tip: "Zebrasoma xanthurum, from the Red Sea, put in 10 cm long; it grows to 25 cm. Lives like the yellow tang\nand eats as much. A real one needs a tank of 300 litres or more.",
        most: FishSpecies::PurpleTang.traits().most,
    },
    Entry {
        kind: Kind::Fish(FishSpecies::Clownfish),
        arg: "clownfish",
        help: "Clownfish (*Amphiprion ocellaris*, 6.5 cm long at first, the others smaller; three at most)",
        label: "Clownfish",
        tip: "Amphiprion ocellaris, the first put in 6.5 cm long, the others smaller. Stays around a bubble-tip\nanemone, or else a torch, hammer or frogspawn coral, a toadstool or Xenia, and sleeps in its tentacles; with none\nof them, among the rocks. Eats what drifts by, some 0.05 g a day each.",
        most: FishSpecies::Clownfish.traits().most,
    },
    Entry {
        kind: Kind::Fish(FishSpecies::Anthias),
        arg: "anthias",
        help: "Lyretail anthias (*Pseudanthias squamipinnis*, 8.5 cm long at first, the others smaller; five at most)",
        label: "Lyretail anthias",
        tip: "Pseudanthias squamipinnis, a group that hangs in the current over the reef and hides between the rocks at\nnight. The largest is the male, purple with a long spine on its back; the females are orange. Eats what\ndrifts by, some 0.12 g a day each: it needs feeding several times a day.",
        most: FishSpecies::Anthias.traits().most,
    },
    Entry {
        kind: Kind::Fish(FishSpecies::Cardinalfish),
        arg: "cardinalfish",
        help: "Banggai cardinalfish (*Pterapogon kauderni*, 5.5 cm long at first; four at most)",
        label: "Banggai cardinalfish",
        tip: "Pterapogon kauderni, put in 5.5 cm long. Hangs nearly still in a small group before its shelter among the\nrocks, and eats what drifts by, some 0.05 g a day each.",
        most: FishSpecies::Cardinalfish.traits().most,
    },
    Entry {
        kind: Kind::Fish(FishSpecies::Wrasse),
        arg: "six-line-wrasse",
        help: "Six-line wrasse (*Pseudocheilinus hexataenia*, 5.5 cm long at first; one at most)",
        label: "Six-line wrasse",
        tip: "Pseudocheilinus hexataenia, put in 5.5 cm long. Slips in and out of the rocks all day and picks at them;\nlives alone. Eats what drifts by, some 0.05 g a day.",
        most: FishSpecies::Wrasse.traits().most,
    },
    Entry {
        kind: Kind::Fish(FishSpecies::BlueTang),
        arg: "blue-tang",
        help: "Blue tang (*Paracanthurus hepatus*, 9 cm long at first; one at most), for a large tank",
        label: "Blue tang",
        tip: "Paracanthurus hepatus, put in 9 cm long; it grows to 31 cm. Roams the reef, picks what drifts by out of the water\nand grazes films and nori. A real one needs a tank of 500 litres or more.",
        most: FishSpecies::BlueTang.traits().most,
    },
    Entry {
        kind: Kind::Fish(FishSpecies::Foxface),
        arg: "foxface",
        help: "Foxface (*Siganus vulpinus*, 10 cm long at first; one at most), for a large tank",
        label: "Foxface",
        tip: "Siganus vulpinus, put in 10 cm long; it grows to 20 cm. Grazes films, hair algae, seaweed and nori like a tang;\nfeed it nori in a small tank. Its back fin has venomous spines. It turns blotchy brown at night.",
        most: FishSpecies::Foxface.traits().most,
    },
    Entry {
        kind: Kind::Fish(FishSpecies::FlameAngel),
        arg: "flame-angelfish",
        help: "Flame angelfish (*Centropyge loricula*, 6.5 cm long at first; one at most)",
        label: "Flame angelfish",
        tip: "Centropyge loricula, put in 6.5 cm long. Goes from hole to hole all day and nips films off the rock; also takes\ndrifting food and nori. Real ones may nip at corals, which it does not do here.",
        most: FishSpecies::FlameAngel.traits().most,
    },
    Entry {
        kind: Kind::Fish(FishSpecies::RoyalGramma),
        arg: "royal-gramma",
        help: "Royal gramma (*Gramma loreto*, 5 cm long at first; one at most)",
        label: "Royal gramma",
        tip: "Gramma loreto, put in 5 cm long. Stays under its ledge, belly to the rock, so that it often hangs upside\ndown. Eats what drifts by.",
        most: FishSpecies::RoyalGramma.traits().most,
    },
    Entry {
        kind: Kind::Fish(FishSpecies::Chromis),
        arg: "chromis",
        help: "Blue-green chromis (*Chromis viridis*, 4.5 cm long at first; seven at most)",
        label: "Blue-green chromis",
        tip: "Chromis viridis, put in 4.5 cm long. A shoal hangs in the current over the rocks and snaps at drifting food;\nsleeps between the rocks. The largest bullies the others: in a small group the last one stays thin,\nso six or seven do best, and other big fishes help.",
        most: FishSpecies::Chromis.traits().most,
    },
    Entry {
        kind: Kind::Fish(FishSpecies::YellowWrasse),
        arg: "yellow-wrasse",
        help: "Yellow wrasse (*Halichoeres chrysus*, 7 cm long at first; two at most)",
        label: "Yellow wrasse",
        tip: "Halichoeres chrysus, put in 7 cm long. Searches sand and rocks for copepods all day and takes drifting food;\ndives under the sand for the night, so it wants a bed of some 5 cm.",
        most: FishSpecies::YellowWrasse.traits().most,
    },
    Entry {
        kind: Kind::Fish(FishSpecies::Blenny),
        arg: "lawnmower-blenny",
        help: "Lawnmower blenny (*Salarias fasciatus*, 8 cm long at first; one at most)",
        label: "Lawnmower blenny",
        tip: "Salarias fasciatus, put in 8 cm long. Sits on the rocks and hops from place to place, scraping films and hair\nalgae. It eats nothing else here: it starves in a tank that is too clean for it.",
        most: FishSpecies::Blenny.traits().most,
    },
    Entry {
        kind: Kind::Fish(FishSpecies::WatchmanGoby),
        arg: "watchman-goby",
        help: "Yellow watchman goby (*Cryptocentrus cinctus*, 6 cm long at first; a pair at most)",
        label: "Yellow watchman goby",
        tip: "Cryptocentrus cinctus, put in 6 cm long. Rests on the sand near a rock and snaps at what drifts by; digs\na burrow under a rock, alone or as a pair. Real gobies of this genus quarrel: keep one species of them in a tank.",
        most: FishSpecies::WatchmanGoby.traits().most,
    },
    Entry {
        kind: Kind::Fish(FishSpecies::Mandarin),
        arg: "mandarin",
        help: "Mandarin (*Synchiropus splendidus*, 4.5 cm long at first; a pair at most), for a mature tank",
        label: "Mandarin",
        tip: "Synchiropus splendidus, put in 4.5 cm long. Walks over the rocks and picks copepods, and takes no other food.\nIt starves within weeks where they are few: give it a large, mature tank.",
        most: FishSpecies::Mandarin.traits().most,
    },
    Entry {
        kind: Kind::Fish(FishSpecies::PinkGoby),
        arg: "pink-spotted-goby",
        help: "Pink-spotted watchman goby (*Cryptocentrus leptocephalus*, 8 cm long at first; a pair at most)",
        label: "Pink-spotted watchman goby",
        tip: "Cryptocentrus leptocephalus, put in 8 cm long. Lives like the yellow one but grows larger, to 14.5 cm, and moves\nmuch more sand: it digs a burrow under a rock and keeps guard on its ramp. Better not kept with the yellow one: they quarrel.",
        most: FishSpecies::PinkGoby.traits().most,
    },
];

impl Kind {
    /// The group it belongs to, for the viewer.
    pub fn group(self) -> &'static str {
        match self {
            Kind::Snail(_) => "snail",
            Kind::Urchin(_) => "urchin",
            Kind::Stony(_) => "stony",
            Kind::Mat(_) => "mat",
            Kind::Settled(_) => "settled",
            Kind::Cucumber => "cucumber",
            Kind::SandStar => "sand star",
            Kind::Seaweed(_) => "seaweed",
            Kind::Shrimp(_) => "shrimp",
            Kind::Fish(_) => "fish",
        }
    }

    /// Put some in or take some out of `world`, until there are `n`.
    pub fn set(self, world: &mut ReefWorld, n: usize) {
        match self {
            Kind::Snail(species) => world.set_snails(species, n),
            Kind::Urchin(species) => world.set_urchins(species, n),
            Kind::Stony(species) => world.set_stony_coral(species, n),
            Kind::Mat(species) => world.set_mat_coral(species, n),
            Kind::Settled(species) => world.set_settled(species, n),
            Kind::Cucumber => world.set_cucumbers(n),
            Kind::SandStar => world.set_sand_stars(n),
            Kind::Seaweed(species) => world.set_seaweed(species, n),
            Kind::Shrimp(species) => world.set_shrimps(species, n),
            Kind::Fish(species) => world.set_fishes(species, n),
        }
    }

    /// How many there are: living snails, settled animals, urchins, shrimps and fishes, colonies, the fragments
    /// that mats and seaweeds have grown from, and cucumbers as last put in.
    pub fn count(self, world: &ReefWorld) -> usize {
        match self {
            Kind::Snail(species) => world.ecology.snail_count(species),
            Kind::Urchin(species) => world.urchins.count(species),
            Kind::Stony(species) => world.corals.count(species),
            Kind::Mat(species) => world.mat_corals.founders(species),
            Kind::Settled(species) => world.settled.count(species),
            Kind::Cucumber => world.config.cleanup_crew.cucumber_count,
            Kind::SandStar => world.sand_stars.stars.len(),
            Kind::Seaweed(species) => world.macroalga.seaweeds.plants(species),
            Kind::Shrimp(species) => world.shrimps.count(species),
            Kind::Fish(species) => world.fishes.count(species),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_species_is_listed_once_and_in_order() {
        let snails = SnailSpecies::ALL.map(Kind::Snail);
        let stony = StonySpecies::ALL.map(Kind::Stony);
        let mats = MatSpecies::ALL.map(Kind::Mat);
        let settled = SettledSpecies::ALL.map(Kind::Settled);
        let shrimps = ShrimpSpecies::ALL.map(Kind::Shrimp);
        let fishes = FishSpecies::ALL.map(Kind::Fish);
        let mut all = snails.to_vec();
        all.extend(UrchinSpecies::ALL.map(Kind::Urchin));
        all.extend(stony);
        all.extend(mats);
        all.extend(settled);
        all.push(Kind::Cucumber);
        all.push(Kind::SandStar);
        all.extend(SeaweedSpecies::ALL.map(Kind::Seaweed));
        all.extend(shrimps);
        all.extend(fishes);
        assert_eq!(STOCK.map(|e| e.kind).to_vec(), all);
        for (k, e) in STOCK.iter().enumerate() {
            assert!(STOCK[..k].iter().all(|o| o.arg != e.arg), "{} twice", e.arg);
        }
    }
}
