//! Place names are derived from immutable founding data. Neither the number of
//! surviving neighbours nor the order in which labels are drawn enters the name.

const FIRST: [&str; 6] = ["Sun", "Cairn", "Willow", "Ash", "Moon", "Brass"];
const ROOTS: [[&str; 8]; 6] = [
    [
        "Amber", "Barley", "Dawn", "Lark", "Gold", "Wind", "Bright", "Oak",
    ],
    [
        "Flint", "Stone", "Granite", "Iron", "Slate", "Anvil", "Quartz", "Marble",
    ],
    [
        "Rowan", "Fern", "Briar", "Alder", "Elm", "Moss", "Thorn", "Birch",
    ],
    [
        "Cinder", "Ember", "Coal", "Basalt", "Soot", "Pyre", "Forge", "Spark",
    ],
    [
        "Glimmer", "Glow", "Dusk", "Lantern", "Night", "Pearl", "Spore", "Mist",
    ],
    [
        "Copper", "Rivet", "Gear", "Cog", "Sprocket", "Kettle", "Bolt", "Bell",
    ],
];

const ENDINGS: [&str; 32] = [
    "vale", "fall", "wash", "wick", "stead", "ford", "hollow", "watch", "reach", "haven", "hold",
    "wood", "gate", "mill", "wall", "crest", "brook", "well", "bridge", "march", "hill", "port",
    "ridge", "bank", "burgh", "den", "field", "mere", "cliff", "cross", "ham", "keep",
];

pub(crate) fn settlement(seed: u64, id: u32, culture: usize, dominion: bool) -> String {
    let mixed = seed ^ (seed >> 32);
    if !dominion || id <= 12 {
        let index = (mixed % 12) as usize;
        return format!("{}{}", FIRST[culture], ENDINGS[(index + id as usize) % 12]);
    }

    // An odd stride permutes all 8 x 32 compounds without replacement.
    // Root sets are disjoint, including the original twelve towns.
    let colony = id - 13;
    let pair = (colony as u8).wrapping_mul(73).wrapping_add(mixed as u8) as usize;
    let mut name = String::with_capacity(20);
    // Larger maps can exhaust one set of compounds. Encode each additional
    // generation in bijective base 16, keeping even very late names distinct.
    const PREFIXES: [&str; 16] = [
        "High ", "Low ", "North ", "South ", "East ", "West ", "Outer ", "Upper ", "Lower ",
        "Little ", "Great ", "Old ", "New ", "Fair ", "Far ", "Near ",
    ];
    let mut generation = colony >> 8;
    while generation > 0 {
        generation -= 1;
        name.push_str(PREFIXES[(generation % 16) as usize]);
        generation /= 16;
    }
    name.push_str(ROOTS[culture][pair % 8]);
    name.push_str(ENDINGS[pair / 8]);
    name
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn old_worlds_and_first_courts_retain_their_spelling() {
        for seed in [0u64, 1620, 9181, 0x8765_4321_2345_6789] {
            let offset = ((seed ^ (seed >> 32)) % 12) as usize;
            for (culture, root) in ["Sun", "Cairn", "Willow", "Ash", "Moon", "Brass"]
                .iter()
                .enumerate()
            {
                for id in 1..=256 {
                    let ending = [
                        "vale", "fall", "wash", "wick", "stead", "ford", "hollow", "watch",
                        "reach", "haven", "hold", "wood",
                    ][(offset + id as usize) % 12];
                    let old = format!("{root}{ending}");
                    assert_eq!(settlement(seed, id, culture, false), old);
                    if id <= 12 {
                        assert_eq!(settlement(seed, id, culture, true), old);
                    }
                }
            }
        }
    }

    #[test]
    fn copper_pass_colonies_remain_distinct_in_reverse_lookup_order() {
        for (id, culture, first) in [(4, 0, "Sunstead"), (5, 2, "Willowford")] {
            let name = settlement(1620, id + 12, culture, true);
            assert_eq!(settlement(1620, id, culture, true), first);
            assert_eq!(settlement(1620, id + 12, culture, false), first);
            assert_ne!(name, first);
            let rebuilt: Vec<_> = (1..=512)
                .rev()
                .map(|n| settlement(1620, n, culture, true))
                .collect();
            assert_eq!(name, rebuilt[512 - (id + 12) as usize]);
        }
    }

    #[test]
    fn no_collisions_across_cultures_or_large_generations() {
        let mut names = HashSet::new();
        for id in 1..=4500 {
            for culture in 0..6 {
                let name = settlement(9181, id, culture, true);
                assert!(names.insert(name.clone()), "duplicate {name}");
            }
        }
    }
}

// Separate sound inventories keep related settlements recognizable across
// a diaspora. Permute 2048 words per language with an odd step. Neither
// occupation, a shifted coast nor the current ruler can rename an old town.
pub(super) fn homeland(seed: u64, id: u32, culture: usize) -> String {
    const ROOTS: [[&str; 16]; 6] = [
        ["Ar","Brin","Cat","Del","Es","Fal","Gris","Hal","Is","Lan","Mer","Os","Pen","Ros","Tel","Whit"],
        ["Borg","Dur","Skal","Garn","Oth","Bar","Gim","Khar","Tor","Jarn","Keld","Thrul","Dun","Rok","Brom","Vorn"],
        ["Ael","Cael","Dae","Eri","Fael","Ith","Leth","Lyr","Maer","Nyth","Orel","Syl","Thael","Vael","Yll","Zir"],
        ["Az","Bash","Drak","Eth","Furg","Ghor","Har","Ish","Kruz","Mok","Nar","Orz","Rakh","Thur","Ush","Varg"],
        ["Bel","Cil","Dew","Esh","Fen","Gill","Hym","Iri","Lum","Myr","Nim","Opal","Pell","Spor","Umb","Veil"],
        ["Bil","Cog","Diz","Fizz","Glix","Hob","Ix","Jib","Kip","Lug","Miz","Nix","Pik","Rat","Tin","Zog"],
    ];
    const JOINS: [[&str; 8]; 6] = [
        ["","a","en","i","ing","er","o","el"],["","an","um","a","ur","en","i","or"],
        ["","ia","in","a","en","o","ie","is"],["","ag","o","ak","u","ar","an","uz"],
        ["","e","an","i","um","a","il","un"],["","ba","it","i","el","a","er","o"],
    ];
    const ENDS: [[&str; 16]; 6] = [
        ["wick","port","ford","hill","mere","ton","mouth","ley","fall","stead","bury","bridge","haven","gate","shaw","dale"],
        ["hold","drum","vik","heim","del","kar","rum","hall","gard","fell","mund","berg","skar","deep","dal","havn"],
        ["riel","wen","lis","dell","ne","thil","loth","wyn","dor","las","reth","nis","thel","vir","mir","lun"],
        ["kar","ruk","dur","gor","maz","tuk","dun","zak","nash","rak","thar","kur","gar","dum","tok","vor"],
        ["bell","mist","veil","den","mire","cap","gleam","well","moor","fen","sil","shade","wake","dew","stem","hush"],
        ["pit","gear","weld","wat","snap","rix","bolt","town","warren","jax","gle","dock","bur","lock","bit","tack"],
    ];
    let key = (seed ^ (seed >> 33)).wrapping_mul(0x94d0_49bb_1331_11eb);
    let salt = key ^ (key >> 29);
    let word = (salt as u32).wrapping_add(id.wrapping_mul(((salt >> 32) as u32) | 1)) as usize;
    format!("{}{}{}", ROOTS[culture][word & 15], JOINS[culture][word >> 4 & 7],
        ENDS[culture][word >> 7 & 15])
}
