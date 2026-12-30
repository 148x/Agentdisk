//! Fuzz the JSON and TOML readers with a fixed seed: every input gives a value
//! or an error, never a panic or a hang (#183).

use agentdisk_core::adapters::parse_toml;
use agentdisk_core::json;

/// Small deterministic xorshift64* generator, so a failing run is repeatable.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545F4914F6CDD1D)
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

const JSON_SEEDS: &[&str] = &[
    r#"{"name":"demo","values":[1,2.5,-3,true,false,null],"nested":{"a":"b"},"text":"caf\u00e9"}"#,
    r#"[{"id":1,"path":"/home/me/code","size":1234567890123},{"id":2,"tags":["a","b"]}]"#,
    r#""simple string with \"escapes\" and \\ backslash and \u263a unicode""#,
    r#"{"empty":{},"list":[],"num":1e308,"neg":-0.0001}"#,
];

const TOML_SEEDS: &[&str] = &[
    "projects = [\"/home/me/code\"]\nmin_free_gb = 10\n[adapters]\ndirs = [\"~/.claude\", \"~/.codex\"]\n",
    "name = \"demo\"\nversion = 1\n[[items]]\nkind = \"cache\"\npaths = [\"a\", \"b\"]\n[[items]]\nkind = \"build\"\n",
    "# comment\nkey = \"value with \\\"quotes\\\" and unicode \u{e9}\"\nflag = true\nratio = 0.25\n",
    "table = { inline = true, count = 3 }\nmulti = \"\"\"line one\nline two\"\"\"\n",
];

const INTERESTING: &[&str] = &[
    "",
    " ",
    "{}",
    "[]",
    "\"",
    "{",
    "[",
    "{\"a\":",
    "{\"a\":1,}",
    "{\"a\":1e999}",
    "{\"a\":-}",
    r#"{"a":"\ud800"}"#,
    r#"{"a":"\u"}"#,
    "{\"a\":\"\0\"}",
    "\u{feff}{}",
    "{\"a\":1}trailing",
    "[1,2,3,]",
    "[[[[[[[[[[[[[[[[[[[[",
    "{\"a\":{\"a\":{\"a\":{\"a\":{\"a\":1}}}}}",
    "= 1",
    "[table",
    "[table]]",
    "key = ",
    "key = \"unclosed",
    "key = '''unclosed",
    "a = [1, 2",
    "a = {x = 1",
    "a = 1\na = 2",
    "[[items]]\n[[items]]\n",
    "\u{1f600} = \"emoji key\"",
];

fn mutate(seed: &str, rng: &mut Rng) -> String {
    let mut chars: Vec<char> = seed.chars().collect();
    let edits = 1 + rng.below(6);
    for _ in 0..edits {
        if chars.is_empty() {
            break;
        }
        let at = rng.below(chars.len());
        match rng.below(4) {
            0 => {
                chars.remove(at);
            }
            1 => {
                let pool: Vec<char> = "{}[],:\"\\'=#.-+eE0123456789 \t\n\u{e9}\u{4e2d}\u{1f600}\0"
                    .chars()
                    .collect();
                chars.insert(at, pool[rng.below(pool.len())]);
            }
            2 => {
                let pool: Vec<char> = "{}[],:=\"'\\ \n01eE".chars().collect();
                chars[at] = pool[rng.below(pool.len())];
            }
            _ => {
                let end = (at + 1 + rng.below(8)).min(chars.len());
                let dup = chars[at..end].to_vec();
                chars.splice(at..at, dup);
            }
        }
    }
    chars.into_iter().collect()
}

fn check_json(input: &str, rng: &mut Rng) {
    let owned = input.to_string();
    let result = std::panic::catch_unwind(move || {
        let _ = json::parse(&owned);
    });
    assert!(
        result.is_ok(),
        "json::parse panicked on seed {} input {:?}",
        rng.0,
        input
    );
}

fn check_toml(input: &str, rng: &mut Rng) {
    let owned = input.to_string();
    let result = std::panic::catch_unwind(move || {
        let _ = parse_toml(&owned);
    });
    assert!(
        result.is_ok(),
        "parse_toml panicked on seed {} input {:?}",
        rng.0,
        input
    );
}

#[test]
fn json_reader_never_panics_on_odd_inputs() {
    let mut rng = Rng(0x1234_5678_9abc_def1);
    for input in INTERESTING {
        check_json(input, &mut rng);
    }
    for i in 0..1500 {
        let seed = JSON_SEEDS[i % JSON_SEEDS.len()];
        let input = mutate(seed, &mut rng);
        check_json(&input, &mut rng);
    }
    // Pure random bytes in printable range.
    for _ in 0..500 {
        let len = rng.below(80);
        let mut s = String::new();
        for _ in 0..len {
            s.push(char::from(32 + (rng.below(95)) as u8));
        }
        check_json(&s, &mut rng);
    }
}

#[test]
fn toml_reader_never_panics_on_odd_inputs() {
    let mut rng = Rng(0x0fed_cba9_8765_4321);
    for input in INTERESTING {
        check_toml(input, &mut rng);
    }
    for i in 0..1500 {
        let seed = TOML_SEEDS[i % TOML_SEEDS.len()];
        let input = mutate(seed, &mut rng);
        check_toml(&input, &mut rng);
    }
    for _ in 0..500 {
        let len = rng.below(80);
        let mut s = String::new();
        for _ in 0..len {
            s.push(char::from(32 + (rng.below(95)) as u8));
        }
        check_toml(&s, &mut rng);
    }
}
