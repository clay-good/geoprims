//! The catalog ranker (build-web-experience W5, add-seo-and-discoverability S4).
//! One deterministic ranker, compiled into its own lazily loaded `search`
//! module, so the command palette and `geoprims_search` rank identically.
//!
//! Scoring is integer-only: weighted fields (id, title, aliases, keywords,
//! group, summary), exact, stem, prefix, and one-edit typo matches, a coverage
//! factor for multi-word queries, boosts for exact id, alias, and title
//! matches, and a question's direction: "A to B" lifts the tools that convert
//! that way over the ones that convert back. Ties break by id.

mod detect;
mod prefill;

use std::cell::RefCell;
use std::cmp::Ordering;
use std::collections::HashMap;

use gp_base::envelope;
use gp_base::error::{ErrorCode, ToolError};
use gp_base::json::Json;
use gp_base::tool::Registry;
use serde_json::Value;

pub static REGISTRY: Registry = Registry {
    module: "search",
    tools: &[],
};

gp_base::export_module!("search", REGISTRY);

#[derive(Clone, Debug)]
pub struct Entry {
    pub id: String,
    pub title: String,
    pub summary: String,
    pub domain: String,
    pub stability: String,
    /// Weighted fields as vocabulary token ids.
    fields: Vec<(u32, Vec<u32>)>,
    /// Alias and keyword phrases, tokenized.
    phrases: Vec<Vec<u32>>,
    title_tokens: Vec<u32>,
    /// The words before and after "to" across every name that reads
    /// "A to B" (title, aliases, and the id's operation segment), so a
    /// question's direction can pick the tool that converts the way it asks.
    from_words: Vec<u32>,
    to_words: Vec<u32>,
    /// How a typed question fills this tool's inputs.
    slots: Vec<prefill::SlotDef>,
    /// The tool declares itself a simplified method (`x-limitation`), so on
    /// an equal score the full method it names ranks first.
    simplified: bool,
}

const W_ID: u32 = 3;
const W_TITLE: u32 = 4;
const W_ALIAS: u32 = 5;
const W_KEYWORD: u32 = 3;
const W_GROUP: u32 = 2;
const W_SUMMARY: u32 = 1;
/// Added when a question that says "A to B" runs the way the tool's own
/// "A to B" names do, and taken away when it runs the other way, so
/// "convert NZTM to lat long" opens the inverse rather than the forward
/// tool that shares every word. Above the gap a field weight opens between
/// two such tools (an alias word over a title word is 100 a word), below a
/// phrase match.
const DIRECTION_BONUS: u32 = 250;
/// Added when every word of an "A to B" question is in the tool's title, in
/// order, with other title words between them: "MGA2020 to GDA2020 latitude
/// longitude" is the title "MGA2020 coordinates to GDA2020 latitude and
/// longitude" less a word, where the parent's "MGA2020 to latitude and
/// longitude" lacks one the question asked for.
const IN_ORDER_BONUS: u32 = 300;
/// Added per question value a tool's inputs can take.
const FIT_BONUS: u32 = 100;
/// Above any text score, below an exact id: a decisive paste leads the list.
const DECISIVE_SCORE: u32 = 500_000;

const STOPWORDS: &[&str] = &[
    "a", "an", "the", "of", "for", "and", "in", "on", "at", "is", "what", "how", "my", "me", "i",
    "with", "by",
];

/// Words kept for phrase matching ("knots to mph") that never make a match alone.
const CONNECTORS: &[&str] = &["to", "from"];

/// Words that ask for a conversion, kept like connectors when the question
/// also says "to".
const VERBS: &[&str] = &["convert", "converting", "conversion", "converter"];

/// Lowercase alphanumeric tokens.
pub fn tokens(s: &str) -> Vec<String> {
    s.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| !t.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Tokens without stopwords: the words a query keeps.
fn content(s: &str) -> Vec<String> {
    tokens(s)
        .into_iter()
        .filter(|t| !STOPWORDS.contains(&t.as_str()))
        .collect()
}

fn stem(t: &str) -> &str {
    for (suffix, min) in [("ing", 6), ("ies", 5), ("es", 5), ("ed", 5), ("s", 4)] {
        if t.len() >= min
            && let Some(s) = t.strip_suffix(suffix)
        {
            return s;
        }
    }
    t
}

/// True when `a` and `b` differ by exactly one insertion, deletion, or substitution
/// (or an adjacent transposition).
fn one_edit(a: &str, b: &str) -> bool {
    // Nearly every word is ASCII, where bytes are characters: compare them in
    // place. The palette scores every query word against every word in the
    // catalog on each keystroke, and collecting characters allocated twice a
    // call, which is what put it past its 16 ms budget as the catalog grew.
    if a.is_ascii() && b.is_ascii() {
        one_edit_units(a.as_bytes(), b.as_bytes())
    } else {
        let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
        one_edit_units(&a, &b)
    }
}

fn one_edit_units<T: PartialEq>(a: &[T], b: &[T]) -> bool {
    if a == b || a.len().abs_diff(b.len()) > 1 {
        return false;
    }
    let pre = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    let (ra, rb) = (&a[pre..], &b[pre..]);
    let suf = ra
        .iter()
        .rev()
        .zip(rb.iter().rev())
        .take_while(|(x, y)| x == y)
        .count();
    let (ma, mb) = (&ra[..ra.len() - suf], &rb[..rb.len() - suf]);
    (ma.len() <= 1 && mb.len() <= 1)
        || (ma.len() == 2 && mb.len() == 2 && ma[0] == mb[1] && ma[1] == mb[0])
}

/// A query word with what every comparison needs, worked out once per search
/// rather than once per catalog word.
struct QueryWord<'a> {
    word: &'a str,
    stem: &'a str,
    chars: usize,
}

impl<'a> QueryWord<'a> {
    fn new(word: &'a str) -> QueryWord<'a> {
        QueryWord {
            word,
            stem: stem(word),
            chars: word.chars().count(),
        }
    }
}

/// Match quality of query token `q` against field token `t`, out of 100.
/// The search prepares each query word once and calls `match_word`; this is
/// the one-off form the tests use.
#[cfg(test)]
fn match_score(q: &str, t: &str) -> u32 {
    match_word(&QueryWord::new(q), t)
}

fn match_word(q: &QueryWord, t: &str) -> u32 {
    if q.word == t {
        100
    } else if q.stem == stem(t) {
        90
    } else if q.word.len() >= 2 && t.starts_with(q.word) {
        70
    } else if q.chars < 4 {
        0
    } else if one_edit(q.word, t) {
        60
    } else {
        // The word's first q.chars characters, sliced rather than copied.
        match t.char_indices().nth(q.chars) {
            Some((end, _)) if one_edit(q.word, &t[..end]) => 50,
            _ => 0,
        }
    }
}

fn strs(v: &Value) -> Vec<String> {
    v.as_array()
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

/// Interns tokens so each distinct word is matched against a query once per
/// search, not once per entry (the palette's 16 ms budget at 1,000 entries).
#[derive(Default)]
struct Vocab {
    words: Vec<String>,
    ids: HashMap<String, u32>,
    /// Numbers that name a tool, with the word before them: "plane 2022",
    /// "part 107", from an id, title, alias, or keyword, not a summary.
    names: std::collections::HashSet<(String, String)>,
}

impl Vocab {
    fn intern(&mut self, words: Vec<String>) -> Vec<u32> {
        words
            .into_iter()
            .map(|w| {
                if let Some(&i) = self.ids.get(&w) {
                    return i;
                }
                let i = self.words.len() as u32;
                self.words.push(w.clone());
                self.ids.insert(w, i);
                i
            })
            .collect()
    }
}

impl Entry {
    /// Builds an entry from a catalog manifest (or any object with the same keys).
    fn from_manifest(m: &Value, vocab: &mut Vocab) -> Option<Entry> {
        let s = |k: &str| m[k].as_str().unwrap_or_default().to_owned();
        let id = s("id");
        if id.is_empty() {
            return None;
        }
        let aliases = strs(&m["aliases"]);
        let keywords = strs(&m["keywords"]);
        for name in [id.clone(), s("title")]
            .iter()
            .chain(&aliases)
            .chain(&keywords)
        {
            let ws = tokens(name);
            for pair in ws.windows(2) {
                if pair[1].len() >= 2 && pair[1].chars().all(|c| c.is_ascii_digit()) {
                    vocab.names.insert((pair[0].clone(), pair[1].clone()));
                }
            }
        }
        let mut t = |words: Vec<String>| vocab.intern(words);
        let fields = vec![
            (W_ID, t(tokens(&id))),
            (W_TITLE, t(tokens(&s("title")))),
            (W_ALIAS, t(aliases.iter().flat_map(|a| tokens(a)).collect())),
            (
                W_KEYWORD,
                t(keywords.iter().flat_map(|k| tokens(k)).collect()),
            ),
            (W_GROUP, t(tokens(&s("group")))),
            (W_SUMMARY, t(tokens(&s("summary")))),
        ];
        // The operation segment reads as a phrase too ("f to c", "ft to m"),
        // so a conversion ranks by its direction.
        let op = tokens(id.rsplit('.').next().unwrap_or_default());
        let (mut from_words, mut to_words) = (Vec::new(), Vec::new());
        for ws in std::iter::once(content(&s("title")))
            .chain(aliases.iter().map(|a| content(a)))
            .chain(std::iter::once(op.clone()))
        {
            if let Some(k) = ws.iter().position(|w| w == "to") {
                from_words.extend(t(ws[..k].to_vec()));
                to_words.extend(t(ws[k + 1..].to_vec()));
            }
        }
        // Phrases drop stopwords as queries do, so "point in polygon" matches
        // its alias word for word.
        let phrases = aliases
            .iter()
            .chain(&keywords)
            .map(|a| content(a))
            .chain(std::iter::once(op))
            .map(&mut t)
            .collect();
        Some(Entry {
            slots: prefill::slots(m),
            title_tokens: t(content(&s("title"))),
            from_words,
            to_words,
            phrases,
            id,
            title: s("title"),
            summary: s("summary"),
            domain: s("domain"),
            stability: s("stability"),
            simplified: m["x-limitation"].is_object(),
            fields,
        })
    }

    /// The entry's score for a query whose tokens were matched against the
    /// vocabulary: `table[i][v]` is `match_score` of query token `i` and word
    /// `v`. `connector[i]` marks words that never make a match alone, and
    /// `to` is where the question's first "to" is. 0 means no match.
    fn score(&self, table: &[Vec<u8>], connector: &[bool], to: Option<usize>, raw_id: &str) -> u32 {
        if raw_id == self.id {
            return 1_000_000;
        }
        let mut total = 0;
        let mut matched = 0;
        for (row, &conn) in table.iter().zip(connector) {
            let best = self
                .fields
                .iter()
                .flat_map(|(w, ts)| ts.iter().map(move |&t| w * row[t as usize] as u32))
                .max()
                .unwrap_or(0);
            // A connector ("to", "from") only counts inside a phrase match.
            if best > 0 && !conn {
                matched += 1;
                total += best;
            }
        }
        if matched == 0 {
            return 0;
        }
        let mut score = total * matched / table.len() as u32;
        score += self
            .phrases
            .iter()
            .map(|p| phrase_boost(table, p, 1000))
            .max()
            .unwrap_or(0);
        let title = phrase_boost(table, &self.title_tokens, 800);
        score += if title > 0 {
            title
        } else if to.is_some_and(|k| in_order(table, connector, k, &self.title_tokens)) {
            IN_ORDER_BONUS
        } else {
            0
        };
        match to.map(|k| self.direction(table, k)) {
            Some(Ordering::Greater) => score + DIRECTION_BONUS,
            // Lower, but still listed: the reader may have the words swapped.
            Some(Ordering::Less) => score.saturating_sub(DIRECTION_BONUS).max(1),
            _ => score,
        }
    }

    /// Whether the question, split at its first "to" (`table[k]`), runs
    /// the way this tool's "A to B" names do (`Greater`), the other way
    /// (`Less`), or neither. It runs with them when a word before "to" is
    /// on the names' first side, a word after it on their second side, and
    /// more words sit on the sides they are on than on the opposite ones.
    /// "convert NZTM to lat long" runs with "NZTM to lat long", against
    /// "lat long to NZTM".
    fn direction(&self, table: &[Vec<u8>], k: usize) -> Ordering {
        let (before, after) = (&table[..k], &table[k + 1..]);
        // A word is on a side when it matches one of the side's words by
        // more than a typo of a prefix: "lat" for "latitude" counts.
        let on = |rows: &[Vec<u8>], side: &[u32]| {
            rows.iter()
                .filter(|row| side.iter().any(|&w| row[w as usize] >= 60))
                .count()
        };
        let (with_a, with_b) = (on(before, &self.from_words), on(after, &self.to_words));
        let (back_a, back_b) = (on(before, &self.to_words), on(after, &self.from_words));
        let (with, back) = (with_a + with_b, back_a + back_b);
        if with_a > 0 && with_b > 0 && with > back {
            Ordering::Greater
        } else if back_a > 0 && back_b > 0 && back > with {
            Ordering::Less
        } else {
            Ordering::Equal
        }
    }
}

/// True when every question word is a word of `phrase` or its stem, in the
/// question's order, with other words allowed between them. Connectors and
/// verbs other than the "to" at `table[k]` may be missing: "convert".
fn in_order(table: &[Vec<u8>], connector: &[bool], k: usize, phrase: &[u32]) -> bool {
    let mut rest = phrase.iter();
    table
        .iter()
        .zip(connector)
        .enumerate()
        .all(|(i, (row, &conn))| (conn && i != k) || rest.any(|&w| row[w as usize] >= 90))
}

/// Boost when the query matches a phrase word for word, in order: `full` for an
/// exact match, 60% of it when every word matches with typos or stems, and a
/// quarter of it when the query is a word-for-word prefix of the phrase.
fn phrase_boost(table: &[Vec<u8>], phrase: &[u32], full: u32) -> u32 {
    if table.is_empty() || table.len() > phrase.len() {
        return 0;
    }
    // match_score is 100 only for identical words.
    let exact = table
        .iter()
        .zip(phrase)
        .all(|(row, &b)| row[b as usize] == 100);
    let fuzzy = table
        .iter()
        .zip(phrase)
        .all(|(row, &b)| row[b as usize] >= 50);
    match (table.len() == phrase.len(), exact, fuzzy) {
        (true, true, _) => full,
        (true, false, true) => full * 6 / 10,
        (false, true, _) => full / 4,
        _ => 0,
    }
}

thread_local! {
    static INDEX: RefCell<(Vocab, Vec<Entry>)> = RefCell::new((Vocab::default(), Vec::new()));
}

/// Loads the index from a JSON array of manifests (or `{tools: [...]}`).
pub fn load(json: &str) -> String {
    let v: Value = match serde_json::from_str(json) {
        Ok(v) => v,
        Err(e) => {
            return envelope::failure(&ToolError::new(
                ErrorCode::InvalidInput,
                format!("The index is not JSON: {e}."),
            ));
        }
    };
    let list = if v.is_array() { &v } else { &v["tools"] };
    let mut vocab = Vocab::default();
    let entries: Vec<Entry> = list
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|m| Entry::from_manifest(m, &mut vocab))
        .collect();
    let n = entries.len();
    INDEX.with(|i| *i.borrow_mut() = (vocab, entries));
    Json::obj([("ok", Json::Bool(true)), ("entries", Json::Num(n as f64))])
        .to_string()
        .expect("finite")
}

/// Systems the catalog does not implement, and why. A reader searching for
/// one gets the reason and what to use instead, rather than an empty list
/// that reads as "this site cannot do that" (indexing/hierarchical-cells,
/// "Excluded proprietary systems").
struct Excluded {
    /// Query words that raise the note, lowercased.
    terms: &'static [&'static str],
    title: &'static str,
    body: &'static str,
    /// Tool ids to offer instead.
    instead: &'static [&'static str],
}

const EXCLUDED: &[Excluded] = &[Excluded {
    terms: &[
        "what3words",
        "what3word",
        "w3w",
        "3 word address",
        "three word address",
    ],
    title: "what3words is not here",
    body: "what3words is proprietary and patented, and its terms do not allow the offline use this site is built for. Plus Codes name a place just as short, are an open standard, and work with no network.",
    instead: &[
        "indexing.plus-code.encode",
        "indexing.plus-code.decode",
        "indexing.plus-code.shorten",
    ],
}];

/// The notes a query raises, as JSON entries.
fn notes_for(query: &str) -> Vec<Json> {
    let q = query.to_lowercase();
    // Words, so "w3w" matches on its own but not inside another word.
    let words: Vec<&str> = q
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    EXCLUDED
        .iter()
        .filter(|e| {
            e.terms.iter().any(|t| {
                if t.contains(' ') {
                    q.contains(t)
                } else {
                    words.contains(t)
                }
            })
        })
        .map(|e| {
            Json::obj([
                ("title", Json::str(e.title)),
                ("body", Json::str(e.body)),
                (
                    "instead",
                    Json::Arr(e.instead.iter().map(|id| Json::str(*id)).collect()),
                ),
            ])
        })
        .collect()
}

pub const DEFAULT_LIMIT: usize = 10;
pub const MAX_LIMIT: usize = 50;

/// Searches the loaded index. Input: `{query, domain?, limit?, includeExperimental?}`.
pub fn search(json: &str) -> String {
    let v: Value = match serde_json::from_str(json) {
        Ok(v) => v,
        Err(e) => {
            return envelope::failure(&ToolError::new(
                ErrorCode::InvalidInput,
                format!("The request is not JSON: {e}."),
            ));
        }
    };
    let Some(query) = v["query"].as_str().filter(|q| !q.trim().is_empty()) else {
        return envelope::failure(&ToolError::invalid(
            "/query",
            "query must be a non-empty string.",
        ));
    };
    let limit = match &v["limit"] {
        Value::Null => DEFAULT_LIMIT,
        l => match l.as_u64().filter(|n| (1..=MAX_LIMIT as u64).contains(n)) {
            Some(n) => n as usize,
            None => {
                return envelope::failure(&ToolError::invalid(
                    "/limit",
                    format!("limit must be an integer from 1 to {MAX_LIMIT}."),
                ));
            }
        },
    };
    let domain = v["domain"].as_str();
    let include_experimental = v["includeExperimental"].as_bool().unwrap_or(false);
    // Quantities fill inputs; the words that remain rank the tools.
    let parsed = prefill::parse(query);
    let words = parsed.words.join(" ");
    let use_words = !parsed.values.is_empty() && !tokens(&words).is_empty();
    let raw_id = query.trim().to_lowercase();
    // A pasted report or code decides its own tool: the numbers inside a METAR
    // are not a question about ellipsoid radii.
    let decisive = detect::decisive(query);
    INDEX.with(|index| {
        let index = index.borrow();
        let (vocab, entries) = &*index;
        // The words that rank the tools: the query less the quantities that
        // fill inputs. A number that follows the word it follows in a tool's
        // name stays, in its place, since it is part of the name rather than
        // a value: the 2022 of "state plane 2022 to lat long", the 107 of
        // "Part 107 altitude". "with 90" names nothing and goes to prefill.
        let ranked: Vec<String> = if use_words {
            let mut left: Vec<String> = tokens(&words);
            let all = tokens(query);
            all.iter()
                .enumerate()
                .filter(|(i, t)| {
                    if let Some(k) = left.iter().position(|w| w == *t) {
                        left.remove(k);
                        true
                    } else {
                        *i > 0 && vocab.names.contains(&(all[i - 1].clone(), (*t).clone()))
                    }
                })
                .map(|(_, t)| t.clone())
                .collect()
        } else {
            tokens(query)
        };
        let q: Vec<String> = ranked
            .iter()
            .filter(|t| !STOPWORDS.contains(&t.as_str()))
            .cloned()
            .collect();
        let q = if q.is_empty() { ranked } else { q };
        let table: Vec<Vec<u8>> = q
            .iter()
            .map(|qt| {
                let qw = QueryWord::new(qt);
                vocab
                    .words
                    .iter()
                    .map(|w| match_word(&qw, w) as u8)
                    .collect()
            })
            .collect();
        let to = q.iter().position(|t| t == "to");
        // In "convert A to B" the verb names no tool: every converter would
        // match it, and the side words decide.
        let connector: Vec<bool> = q
            .iter()
            .map(|t| {
                CONNECTORS.contains(&t.as_str()) || (to.is_some() && VERBS.contains(&t.as_str()))
            })
            .collect();
        let mut hits: Vec<(u32, u32, &Entry)> = entries
            .iter()
            .filter(|e| domain.is_none_or(|d| e.domain == d))
            .map(|e| {
                if decisive.as_ref().is_some_and(|(id, _)| *id == e.id) {
                    return (DECISIVE_SCORE, 0, e);
                }
                let score = e.score(&table, &connector, to, &raw_id);
                let bonus = if score > 0 {
                    FIT_BONUS * prefill::fits(&e.slots, &parsed.values)
                } else {
                    0
                };
                let short = if score > 0 {
                    prefill::unfilled(&e.slots, &parsed.values)
                } else {
                    0
                };
                (score + bonus, short, e)
            })
            .filter(|(s, _, _)| *s > 0)
            .collect();
        // Best score first. On a tie, the full method before a simplified one
        // (haversine is a sphere; the geodesic is the ellipsoid it stands in
        // for), then a verified tool before an experimental one, then by id,
        // so the same question always ranks the same way.
        hits.sort_by(|a, b| {
            b.0.cmp(&a.0)
                .then_with(|| a.1.cmp(&b.1))
                .then_with(|| a.2.simplified.cmp(&b.2.simplified))
                .then_with(|| {
                    (a.2.stability == "experimental").cmp(&(b.2.stability == "experimental"))
                })
                .then_with(|| a.2.id.cmp(&b.2.id))
        });
        let hidden = hits
            .iter()
            .filter(|(_, _, e)| !include_experimental && e.stability == "experimental")
            .count();
        let results: Vec<Json> = hits
            .iter()
            .filter(|(_, _, e)| include_experimental || e.stability != "experimental")
            .take(limit)
            .enumerate()
            .map(|(rank, (_, _, e))| {
                let mut o = vec![
                    ("id", Json::str(&e.id)),
                    ("title", Json::str(&e.title)),
                    ("summary", Json::str(&e.summary)),
                    ("domain", Json::str(&e.domain)),
                    ("stability", Json::str(&e.stability)),
                ];
                // A decisive paste opens its decoder with the whole value in it.
                if let Some((_, input)) =
                    decisive.as_ref().filter(|(id, _)| rank == 0 && *id == e.id)
                {
                    o.push((
                        "prefill",
                        Json::Obj(
                            input
                                .iter()
                                .map(|(k, v)| ((*k).to_owned(), v.clone()))
                                .collect(),
                        ),
                    ));
                } else if rank == 0 && !parsed.values.is_empty() {
                    // The top result carries what the question filled in.
                    let (fields, ambiguous) = prefill::map(&e.slots, &parsed.values);
                    if !fields.is_empty() {
                        o.push(("prefill", Json::Obj(fields)));
                    }
                    if !ambiguous.is_empty() {
                        o.push((
                            "ambiguous",
                            Json::Arr(
                                ambiguous
                                    .into_iter()
                                    .map(|(v, c)| {
                                        Json::obj([
                                            ("value", Json::str(v)),
                                            (
                                                "candidates",
                                                Json::Arr(c.into_iter().map(Json::str).collect()),
                                            ),
                                        ])
                                    })
                                    .collect(),
                            ),
                        ));
                    }
                }
                Json::obj(o)
            })
            .collect();
        let mut out = vec![("results".to_owned(), Json::Arr(results))];
        let notes = notes_for(query);
        if !notes.is_empty() {
            out.push(("notes".to_owned(), Json::Arr(notes)));
        }
        if hidden > 0 {
            out.push(("hiddenExperimental".to_owned(), Json::Num(hidden as f64)));
        }
        Json::obj([("ok", Json::Bool(true)), ("result", Json::Obj(out))])
            .to_string()
            .expect("finite")
    })
}

/// Paste-to-detect. Input: `{query}`; output: `{ok, result: {candidates}}`.
pub fn detect(json: &str) -> String {
    let v: Value = match serde_json::from_str(json) {
        Ok(v) => v,
        Err(e) => {
            return envelope::failure(&ToolError::new(
                ErrorCode::InvalidInput,
                format!("The request is not JSON: {e}."),
            ));
        }
    };
    let query = v["query"].as_str().unwrap_or_default();
    Json::obj([
        ("ok", Json::Bool(true)),
        (
            "result",
            Json::obj([("candidates", detect::candidates(query))]),
        ),
    ])
    .to_string()
    .expect("finite")
}

#[cfg(target_arch = "wasm32")]
mod exports {
    /// # Safety
    /// The range must be a readable UTF-8 buffer from `gp_alloc`.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn gp_search_load(ptr: *const u8, len: usize) -> *const u8 {
        let out = match unsafe { gp_base::abi::read_str(ptr, len) } {
            Ok(s) => super::load(s),
            Err(_) => gp_base::abi::bad_utf8(),
        };
        gp_base::abi::set_out(&out)
    }

    /// # Safety
    /// The range must be a readable UTF-8 buffer from `gp_alloc`.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn gp_search(ptr: *const u8, len: usize) -> *const u8 {
        let out = match unsafe { gp_base::abi::read_str(ptr, len) } {
            Ok(s) => super::search(s),
            Err(_) => gp_base::abi::bad_utf8(),
        };
        gp_base::abi::set_out(&out)
    }

    /// # Safety
    /// The range must be a readable UTF-8 buffer from `gp_alloc`.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn gp_detect(ptr: *const u8, len: usize) -> *const u8 {
        let out = match unsafe { gp_base::abi::read_str(ptr, len) } {
            Ok(s) => super::detect(s),
            Err(_) => gp_base::abi::bad_utf8(),
        };
        gp_base::abi::set_out(&out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The matcher as it was before it stopped allocating, kept as the oracle
    /// for the one that replaced it.
    fn old_one_edit(a: &str, b: &str) -> bool {
        let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
        if a == b || a.len().abs_diff(b.len()) > 1 {
            return false;
        }
        let pre = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
        let (ra, rb) = (&a[pre..], &b[pre..]);
        let suf = ra
            .iter()
            .rev()
            .zip(rb.iter().rev())
            .take_while(|(x, y)| x == y)
            .count();
        let (ma, mb) = (&ra[..ra.len() - suf], &rb[..rb.len() - suf]);
        (ma.len() <= 1 && mb.len() <= 1)
            || (ma.len() == 2 && mb.len() == 2 && ma[0] == mb[1] && ma[1] == mb[0])
    }

    fn old_match_score(q: &str, t: &str) -> u32 {
        if q == t {
            100
        } else if stem(q) == stem(t) {
            90
        } else if q.len() >= 2 && t.starts_with(q) {
            70
        } else if q.chars().count() >= 4 && old_one_edit(q, t) {
            60
        } else if q.chars().count() >= 4
            && t.chars().count() > q.chars().count()
            && old_one_edit(q, &t.chars().take(q.chars().count()).collect::<String>())
        {
            50
        } else {
            0
        }
    }

    /// Every pair from a vocabulary of real catalog words, their typos,
    /// stems, prefixes, and non-ASCII words scores exactly as before.
    #[test]
    fn the_allocation_free_matcher_scores_as_the_old_one_did() {
        let base = [
            "density",
            "densty",
            "dnesity",
            "densit",
            "dens",
            "d",
            "de",
            "altitude",
            "alt",
            "knots",
            "knot",
            "kts",
            "plane",
            "planes",
            "pennsylvania",
            "pensylvania",
            "traverse",
            "travers",
            "closure",
            "compass",
            "rule",
            "ground",
            "sample",
            "distance",
            "battery",
            "flight",
            "time",
            "tas",
            "wca",
            "geoid",
            "h3",
            "x",
            "xyz",
            "utm",
            "lat",
            "lon",
            "longitude",
            "magnetic",
            "declination",
            "crosswind",
            "runway",
            "27",
            "zürich",
            "zurich",
            "réseau",
            "reseau",
            "géodésique",
            "平面直角座標系",
            "平面直角",
            "naïve",
            "naive",
            "ab",
            "ba",
            "abc",
            "acb",
            "bac",
            "running",
            "runs",
            "studies",
        ];
        for q in base {
            for t in base {
                assert_eq!(match_score(q, t), old_match_score(q, t), "{q} against {t}");
                assert_eq!(one_edit(q, t), old_one_edit(q, t), "{q} against {t}");
            }
        }
    }

    #[test]
    fn what3words_is_explained_rather_than_missing() {
        // indexing/hierarchical-cells "Excluded proprietary systems".
        index();
        for q in [
            "what3words",
            "w3w",
            "What3Words address",
            "three word address",
        ] {
            let out: Value =
                serde_json::from_str(&search(&format!(r#"{{"query":"{q}"}}"#))).unwrap();
            let notes = out["result"]["notes"]
                .as_array()
                .unwrap_or_else(|| panic!("{q}: {out}"));
            assert_eq!(notes.len(), 1, "{q}");
            let body = notes[0]["body"].as_str().unwrap();
            assert!(
                body.contains("proprietary") && body.contains("Plus Codes"),
                "{body}"
            );
            let instead: Vec<&str> = notes[0]["instead"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_str().unwrap())
                .collect();
            assert!(
                instead
                    .iter()
                    .all(|id| id.starts_with("indexing.plus-code.")),
                "{instead:?}"
            );
        }
        // A query that does not name it gets no note.
        let out: Value = serde_json::from_str(&search(r#"{"query":"density altitude"}"#)).unwrap();
        assert!(out["result"]["notes"].is_null(), "{out}");
        // And a word that merely contains one of the terms does not raise it.
        let out: Value = serde_json::from_str(&search(r#"{"query":"w3wx"}"#)).unwrap();
        assert!(out["result"]["notes"].is_null(), "{out}");
    }

    #[test]
    fn edit_distance_one() {
        assert!(one_edit("densty", "density"));
        assert!(one_edit("densit", "density"));
        assert!(one_edit("dnesity", "density"));
        assert!(one_edit("denxity", "density"));
        assert!(!one_edit("dens", "density"));
        assert!(!one_edit("density", "density"));
    }

    #[test]
    fn matching_levels() {
        assert_eq!(match_score("alt", "altitude"), 70);
        assert_eq!(match_score("knots", "knot"), 90);
        assert_eq!(match_score("densty", "density"), 60);
        assert_eq!(match_score("x", "xyz"), 0);
    }

    fn index() {
        let manifests = serde_json::json!([
            {"id":"aviation.altimetry.density-altitude","title":"Density altitude","summary":"Density altitude from elevation, altimeter, and temperature.","domain":"aviation","group":"altimetry","aliases":["DA"],"keywords":["performance"],"stability":"stable"},
            {"id":"aviation.altimetry.pressure-altitude","title":"Pressure altitude","summary":"Pressure altitude from field elevation and altimeter setting.","domain":"aviation","group":"altimetry","aliases":["PA"],"keywords":[],"stability":"stable"},
            {"id":"aviation.airspeed.cas-to-tas","title":"CAS to TAS","summary":"True airspeed from calibrated airspeed.","domain":"aviation","group":"airspeed","aliases":["TAS","true airspeed"],"keywords":[],"stability":"stable"},
            {"id":"aviation.wind.correction-angle","title":"Wind correction angle","summary":"Heading correction for crosswind.","domain":"aviation","group":"wind","aliases":["WCA","E6B","wind triangle"],"keywords":[],"stability":"stable"},
            {"id":"units.speed.convert","title":"Speed converter","summary":"Converts speeds.","domain":"units","group":"speed","aliases":["knots converter"],"keywords":["convert"],"stability":"experimental"}
        ]);
        assert_eq!(load(&manifests.to_string()), r#"{"ok":true,"entries":5}"#);
    }

    fn top(query: &str) -> Vec<String> {
        let out: Value =
            serde_json::from_str(&search(&serde_json::json!({"query": query}).to_string()))
                .unwrap();
        out["result"]["results"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["id"].as_str().unwrap().to_owned())
            .collect()
    }

    #[test]
    fn palette_scenarios() {
        index();
        assert_eq!(top("densty alt")[0], "aviation.altimetry.density-altitude");
        assert_eq!(top("tas")[0], "aviation.airspeed.cas-to-tas");
        assert_eq!(top("wca")[0], "aviation.wind.correction-angle");
        assert_eq!(top("e6b")[0], "aviation.wind.correction-angle");
        assert_eq!(
            top("aviation.altimetry.pressure-altitude")[0],
            "aviation.altimetry.pressure-altitude"
        );
    }

    #[test]
    fn a_stopword_inside_an_alias_still_matches_it_word_for_word() {
        // "in" is dropped from the query, so it must be dropped from the phrase too,
        // or a tool whose title merely holds "point" and "polygon" outranks it.
        let manifests = serde_json::json!([
            {"id":"geometry.buffer.geodesic","title":"Buffer a point, line, or polygon","summary":"The area within a distance of a point, line, or polygon.","domain":"geometry","group":"buffer","aliases":["buffer"],"keywords":["polygon","point"],"stability":"stable"},
            {"id":"geometry.predicate.point-in-polygon","title":"Point in polygon","summary":"Whether points are inside a polygon.","domain":"geometry","group":"predicate","aliases":["point in polygon"],"keywords":["inside"],"stability":"stable"}
        ]);
        load(&manifests.to_string());
        assert_eq!(
            top("point in polygon")[0],
            "geometry.predicate.point-in-polygon"
        );
        assert_eq!(
            top("Point in polygon")[0],
            "geometry.predicate.point-in-polygon"
        );
    }

    #[test]
    fn a_number_that_names_the_tool_still_ranks_it() {
        // "2022" reads as a value to fill, but it is a word of one tool's
        // alias: without it the query is the 1983 tool's alias word for word.
        let manifests = serde_json::json!([
            {"id":"geodesy.spcs.spcs83-inverse","title":"State plane (SPCS 83) to latitude and longitude","summary":"s","domain":"geodesy","group":"spcs","aliases":["state plane to lat long"],"keywords":[],"stability":"stable"},
            {"id":"geodesy.spcs.spcs2022-inverse","title":"State plane (SPCS2022) to latitude and longitude","summary":"s","domain":"geodesy","group":"spcs","aliases":["state plane 2022 to lat long"],"keywords":[],"stability":"stable"}
        ]);
        load(&manifests.to_string());
        assert_eq!(
            top("state plane 2022 to lat long")[0],
            "geodesy.spcs.spcs2022-inverse"
        );
        assert_eq!(
            top("state plane 2022 to lat long with 001001 1716431.051 460849.831")[0],
            "geodesy.spcs.spcs2022-inverse"
        );
        assert_eq!(
            top("state plane to lat long")[0],
            "geodesy.spcs.spcs83-inverse"
        );
    }

    #[test]
    fn experimental_hidden_unless_requested() {
        index();
        let out: Value = serde_json::from_str(&search(r#"{"query":"knots converter"}"#)).unwrap();
        assert_eq!(out["result"]["results"].as_array().unwrap().len(), 0);
        assert_eq!(out["result"]["hiddenExperimental"], 1);
        let out: Value = serde_json::from_str(&search(
            r#"{"query":"knots converter","includeExperimental":true}"#,
        ))
        .unwrap();
        assert_eq!(out["result"]["results"][0]["id"], "units.speed.convert");
    }

    #[test]
    fn bad_requests() {
        index();
        for (req, field) in [
            (r#"{"query":""}"#, "/query"),
            (r#"{"query":"x","limit":0}"#, "/limit"),
            (r#"{"query":"x","limit":51}"#, "/limit"),
        ] {
            let out: Value = serde_json::from_str(&search(req)).unwrap();
            assert_eq!(out["error"]["field"], field, "{req}");
        }
    }

    #[test]
    fn deterministic_ties_by_id() {
        index();
        assert_eq!(
            top("altitude"),
            vec![
                "aviation.altimetry.density-altitude",
                "aviation.altimetry.pressure-altitude"
            ]
        );
    }
    /// A pasted METAR opens the METAR decoder with the report in it, however it
    /// is typed, instead of feeding its wind group to a geometry tool.
    #[test]
    fn a_pasted_report_opens_its_decoder() {
        load(
            r#"[
            {"id":"aviation.weather.metar-decode","title":"METAR decoder","summary":"s","domain":"aviation","group":"weather","aliases":[],"keywords":["metar"],"stability":"stable","inputs":{"properties":{"report":{"type":"string","title":"Report"}}}},
            {"id":"geodesy.ellipsoid.radii","title":"Radii of curvature","summary":"s","domain":"geodesy","group":"ellipsoid","aliases":[],"keywords":["azimuth"],"stability":"stable","inputs":{"properties":{"azimuth":{"type":["number","string"],"title":"Azimuth","x-quantity":"angle","x-unit":"deg","x-angle-range":"[0,360]"}}}}
        ]"#,
        );
        for q in [
            "KDEN 211753Z 36010KT 10SM FEW080 22/05 A3012",
            "metar kden 211753z 36010kt 10sm few080 22/05 a3012",
        ] {
            let v: Value = serde_json::from_str(&search(&format!(r#"{{"query":"{q}"}}"#))).unwrap();
            let top = &v["result"]["results"][0];
            assert_eq!(top["id"], "aviation.weather.metar-decode", "{q}");
            assert_eq!(top["prefill"]["report"], q.to_ascii_uppercase(), "{q}");
        }
        // A word that merely looks like a geohash decides nothing.
        let v: Value = serde_json::from_str(&search(r#"{"query":"denver"}"#)).unwrap();
        assert!(
            v["result"]["results"]
                .as_array()
                .unwrap()
                .iter()
                .all(|r| r["id"] != "indexing.geohash.decode")
        );
    }

    /// A question's "to" picks the tool that converts that way, whatever
    /// else it says, and the tool that converts the other way drops below it.
    #[test]
    fn a_question_runs_one_way() {
        load(
            r#"[
            {"id":"geodesy.projection.nztm-forward","title":"Latitude and longitude to NZTM2000","summary":"s","domain":"geodesy","group":"projection","aliases":["lat long to NZTM","NZTM2000 converter"],"keywords":["NZTM"],"stability":"stable"},
            {"id":"geodesy.projection.nztm-inverse","title":"NZTM2000 to latitude and longitude","summary":"s","domain":"geodesy","group":"projection","aliases":["NZTM to lat long"],"keywords":["NZTM"],"stability":"stable"},
            {"id":"units.length.km-to-nm","title":"Kilometers to nautical miles","summary":"s","domain":"units","group":"length","aliases":[],"keywords":[],"stability":"stable"},
            {"id":"units.length.nm-to-km","title":"Nautical miles to kilometers","summary":"s","domain":"units","group":"length","aliases":[],"keywords":[],"stability":"stable"}
        ]"#,
        );
        for (q, want) in [
            // The forward tool's "converter" alias no longer outweighs the
            // inverse's side words: the verb names no direction.
            (
                "convert NZTM to lat long",
                "geodesy.projection.nztm-inverse",
            ),
            (
                "NZTM2000 to latitude longitude",
                "geodesy.projection.nztm-inverse",
            ),
            (
                "convert lat long to NZTM",
                "geodesy.projection.nztm-forward",
            ),
            (
                "latitude longitude to NZTM2000",
                "geodesy.projection.nztm-forward",
            ),
            // Sides from different names: "nautical miles" from the title,
            // "km" from the id's "nm-to-km".
            ("nautical miles to km", "units.length.nm-to-km"),
            ("km to nautical miles", "units.length.km-to-nm"),
        ] {
            assert_eq!(top(q)[0], want, "{q}");
        }
        // The other way stays listed, below.
        assert_eq!(
            top("convert NZTM to lat long")[..2],
            [
                "geodesy.projection.nztm-inverse",
                "geodesy.projection.nztm-forward"
            ]
        );
        // With no "to", the question has no direction and ranks as before.
        assert_eq!(
            top("NZTM2000 converter")[0],
            "geodesy.projection.nztm-forward"
        );
    }

    /// A tool whose title holds every word of the question, in order, beats
    /// its parent whose shorter title leaves one of them out.
    #[test]
    fn every_word_in_the_title_in_order_beats_a_parent_missing_one() {
        load(
            r#"[
            {"id":"geodesy.projection.mga-inverse","title":"MGA2020 to latitude and longitude","summary":"s","domain":"geodesy","group":"projection","aliases":["MGA to lat long","MGA2020 to latitude longitude"],"keywords":["MGA2020","GDA2020"],"stability":"stable"},
            {"id":"geodesy.projection.mga-to-latlon","title":"MGA2020 coordinates to GDA2020 latitude and longitude","summary":"s","domain":"geodesy","group":"projection","aliases":[],"keywords":["MGA2020","GDA2020"],"stability":"experimental"}
        ]"#,
        );
        let q = r#"{"query":"MGA2020 to GDA2020 latitude longitude","includeExperimental":true}"#;
        let out: Value = serde_json::from_str(&search(q)).unwrap();
        assert_eq!(
            out["result"]["results"][0]["id"],
            "geodesy.projection.mga-to-latlon"
        );
        // The parent's own question still opens the parent.
        assert_eq!(top("MGA to lat long")[0], "geodesy.projection.mga-inverse");
    }

    /// A simplified method never wins a tie against the full one: the page
    /// that says "use the geodesic for anything you act on" should not be
    /// the one a distance question opens.
    #[test]
    fn full_method_wins_a_tie_over_a_simplification() {
        load(
            r#"[
            {"id":"navigation.geodesic.haversine","title":"Distance on a sphere","summary":"s","domain":"navigation","group":"geodesic","aliases":[],"keywords":["distance"],"stability":"stable","x-limitation":{"simplification":"Sphere.","instead":"Use the geodesic.","governs":"Karney."}},
            {"id":"navigation.geodesic.inverse","title":"Distance on the ellipsoid","summary":"s","domain":"navigation","group":"geodesic","aliases":[],"keywords":["distance"],"stability":"stable"}
        ]"#,
        );
        // Alphabetically haversine comes first; the limitation puts it second.
        assert_eq!(
            top("distance"),
            vec![
                "navigation.geodesic.inverse",
                "navigation.geodesic.haversine"
            ]
        );
    }
}
