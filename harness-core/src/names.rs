//! Agent names: every worker and conversation gets an adjective-animal pair no agent had before (`next_name`), told
//! to it in its system prompt (`rule`) and carried by the working tree it holds (git.rs `slot_name`). No Tauri.

use std::collections::HashSet;

/// The first half of a name.
pub const ADJECTIVES: [&str; 236] = [
    "achy", "airy", "ajar", "alert", "aloof", "amber", "ample", "antsy", "arty", "avid", "awry",
    "baggy", "balmy", "beefy", "beige", "bendy", "bitty", "bland", "blue", "blunt", "bold", "bony",
    "bossy", "brash", "brave", "brief", "brisk", "bumpy", "burly", "bushy", "busy", "calm",
    "canny", "catty", "chewy", "chic", "chill", "civil", "cocky", "comfy", "cool", "corny", "cosy",
    "crisp", "curly", "cushy", "cute", "daft", "dandy", "deft", "dewy", "dinky", "dippy", "dizzy",
    "dopey", "dotty", "dozy", "dusty", "eager", "early", "edgy", "eerie", "elfin", "epic", "fancy",
    "feral", "fiery", "fishy", "fizzy", "flaky", "fleet", "fond", "foxy", "frank", "fresh",
    "funky", "fussy", "fuzzy", "giddy", "glad", "glum", "gooey", "goofy", "grand", "gruff",
    "gusty", "hairy", "hammy", "hardy", "hasty", "hazy", "hefty", "hip", "hokey", "huffy", "humid",
    "husky", "icy", "iffy", "inky", "itchy", "jaded", "jazzy", "jolly", "jumpy", "keen", "kooky",
    "lanky", "lazy", "leafy", "leaky", "lofty", "loopy", "loud", "lucky", "lumpy", "lush", "manic",
    "mardy", "mealy", "meek", "merry", "messy", "mild", "minty", "misty", "moody", "mopey",
    "mossy", "muddy", "murky", "mushy", "musty", "natty", "neat", "needy", "nervy", "nifty",
    "nippy", "noble", "noisy", "nosy", "nutty", "odd", "oily", "perky", "pesky", "petty", "picky",
    "plush", "poky", "posh", "prim", "proud", "puffy", "punky", "pushy", "quick", "quiet", "rad",
    "rainy", "rare", "rash", "ready", "regal", "roomy", "rosy", "rowdy", "rusty", "salty", "sandy",
    "sappy", "sassy", "savvy", "scaly", "shady", "shaky", "shiny", "shy", "silky", "silly",
    "sleek", "slick", "sly", "smug", "snide", "snug", "soggy", "soppy", "spicy", "spiky", "spry",
    "stout", "suave", "sulky", "sunny", "super", "swish", "tacky", "tame", "tangy", "tardy",
    "tart", "tatty", "teeny", "testy", "tidy", "tiny", "tipsy", "twee", "uber", "vague", "vain",
    "vast", "wacky", "wary", "wavy", "waxy", "weary", "weird", "whiny", "wild", "wily", "windy",
    "wiry", "wise", "witty", "wonky", "woozy", "wry", "yappy", "zany", "zappy", "zen", "zesty",
    "zippy",
];

/// The second half of a name.
pub const ANIMALS: [&str; 205] = [
    "adder", "ant", "ape", "asp", "auk", "bass", "bat", "bear", "bee", "bison", "boa", "boar",
    "bongo", "buck", "bug", "bull", "bunny", "calf", "camel", "carp", "cat", "chimp", "chub",
    "civet", "clam", "coati", "cobra", "cod", "colt", "coot", "cow", "crab", "crane", "crow",
    "cub", "dace", "deer", "dhole", "dingo", "dodo", "doe", "dog", "dory", "dove", "drake", "duck",
    "eagle", "eel", "eft", "egret", "eland", "elk", "emu", "ewe", "fawn", "finch", "flea", "fly",
    "foal", "fox", "frog", "gar", "gator", "gaur", "gecko", "gnat", "gnu", "goat", "goose", "grub",
    "guan", "gull", "hake", "hare", "hawk", "hen", "heron", "hippo", "hog", "horse", "hound",
    "hyena", "ibex", "ibis", "jay", "joey", "kea", "kite", "kitty", "kiwi", "koala", "koel", "koi",
    "krill", "kudu", "lamb", "lark", "lemur", "ling", "lion", "llama", "loon", "loris", "lory",
    "lynx", "macaw", "mako", "mamba", "manta", "mink", "mite", "mole", "moose", "moray", "moth",
    "mouse", "mule", "mutt", "myna", "nene", "newt", "nyala", "okapi", "orca", "orfe", "oryx",
    "otter", "ouzel", "owl", "owlet", "paca", "panda", "perch", "pig", "piggy", "pika", "pike",
    "pony", "prawn", "pug", "puma", "pup", "puppy", "quail", "quoll", "ram", "rat", "raven", "ray",
    "rhea", "rhino", "robin", "roo", "rook", "ruff", "sable", "saiga", "saki", "seal", "serow",
    "shad", "shark", "sheep", "shrew", "skua", "skunk", "sloth", "slug", "smelt", "snail", "snake",
    "snipe", "sole", "sprat", "squid", "stag", "stoat", "stork", "swan", "swift", "tahr", "tapir",
    "teal", "tegu", "tern", "tetra", "tiger", "titi", "toad", "trout", "tuna", "viper", "vireo",
    "vole", "wasp", "weka", "whale", "wolf", "worm", "wren", "yabby", "yak", "yeti", "zebra",
    "zebu",
];

/// The first name not in `used`, walking the adjective-animal pairs from pair `start` (any number; it wraps). Once every
/// pair is used, the pairs again with 2 added (`odd-yak2`), then 3, and so on.
pub fn next_name(used: &HashSet<String>, start: usize) -> String {
    let pairs = ADJECTIVES.len() * ANIMALS.len();
    let name = |k: usize, round: usize| {
        let i = (start % pairs + k) % pairs;
        let pair = format!(
            "{}-{}",
            ADJECTIVES[i / ANIMALS.len()],
            ANIMALS[i % ANIMALS.len()]
        );
        if round == 1 {
            pair
        } else {
            format!("{pair}{round}")
        }
    };
    (1..)
        .flat_map(|round| (0..pairs).map(move |k| (k, round)))
        .map(|(k, round)| name(k, round))
        .find(|n| !used.contains(n))
        .unwrap_or_default()
}

const RULE: &str = crate::prompts::text(include_str!("../../prompts/agent-name.md"));

/// The system prompt sentence that tells agent `name` its name and which working trees are its own.
pub fn rule(name: &str) -> String {
    crate::prompts::fill(RULE, &[("name", name)])
}

#[cfg(test)]
mod tests;
