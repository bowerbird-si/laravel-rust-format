use super::{Locale, Table};
use crate::carbon::DiffSyntax;
use crate::carbon::diff::{Difference, JUST_NOW, Join, ONE_DAY_WORDS, TWO_DAY_WORDS, Unit};
use crate::{Error, Result};

const DIRECTIONS: [&str; 4] = ["ago", "from_now", "before", "after"];

pub(super) struct RelativeData {
    pub(super) units: &'static [(&'static str, &'static Table)],
    pub(super) join: [&'static str; 2],
    pub(super) directions: [RelativeDirection; 4],
    pub(super) last_only: [bool; 4],
    pub(super) special: [&'static str; 5],
}

pub(super) enum RelativeDirection {
    Pattern(&'static str),
    Callback(&'static str),
}

impl Locale {
    pub(in crate::carbon) fn render_difference(
        self,
        difference: Difference,
        join: &Join<'_>,
        short: bool,
        article: bool,
        requested_parts: usize,
        options: u32,
    ) -> Result<String> {
        let data = self.data().relative;
        let Difference {
            parts,
            empty,
            syntax,
            future,
        } = difference;
        let direction = match (syntax, future) {
            (DiffSyntax::Absolute, _) => None,
            (DiffSyntax::RelativeToNow, false) => Some(0),
            (DiffSyntax::RelativeToNow, true) => Some(1),
            (_, false) => Some(2),
            (_, true) => Some(3),
        };
        let clock_wording = syntax == DiffSyntax::RelativeToNow;
        let special = match parts[0] {
            _ if clock_wording && empty && options & JUST_NOW != 0 => data.special[0],
            (Unit::Day, count) if clock_wording && requested_parts == 1 && !short => match count {
                1 if options & ONE_DAY_WORDS != 0 => data.special[1 + usize::from(future)],
                2 if options & TWO_DAY_WORDS != 0 => data.special[3 + usize::from(future)],
                _ => "",
            },
            _ => "",
        };

        let glue = match join {
            Join::Default if data.join[0].is_empty() => ["", ""],
            Join::Default => [" ", " "],
            Join::Locale => data.join,
            Join::Glue(glue, last) => [*glue, *last],
            Join::Custom(_) => [" ", " "],
        };
        let space = if glue[0] == " " { " " } else { "" };
        if !special.is_empty() {
            return Ok(special.replace(":optional-space", space));
        }
        let translate = |key: &str, count: i64, direction: Option<usize>| {
            let lookup = |key: &str| {
                data.units
                    .iter()
                    .find(|(candidate, _)| *candidate == key)
                    .map(|(_, table)| table)
            };
            let pattern = direction
                .and_then(|index| lookup(&format!("{key}_{}", DIRECTIONS[index])))
                .or_else(|| lookup(key))
                .map(|table| table.pattern_at(count as usize));
            if pattern == Some("\u{fffe}") {
                return Err(Error::invalid_argument(format!(
                    "Carbon locale {} has no translation for {key} with count {count}",
                    self.code(),
                )));
            }
            Ok(pattern.map(|pattern| {
                pattern
                    .replace(":number", &count.to_string())
                    .replace(":optional-space", space)
            }))
        };
        let key = |unit: Unit| if short { unit.short() } else { unit.name() };
        let labels = parts
            .iter()
            .enumerate()
            .map(|(index, &(unit, count))| {
                if empty {
                    return Ok(translate(key(unit), count, None)?.unwrap_or_else(|| key(unit).into()));
                }
                let direction = direction.filter(|&which| !data.last_only[which] || index + 1 == parts.len());
                let preferred = if short {
                    translate(unit.short(), count, direction)?
                } else if article {
                    translate(&format!("a_{}", unit.name()), count, direction)?
                } else {
                    None
                };
                match preferred {
                    Some(label) => Ok(label),
                    None => Ok(translate(unit.name(), count, direction)?.unwrap_or_else(|| unit.name().into())),
                }
            })
            .collect::<Result<Vec<_>>>()?;

        let time = match join {
            Join::Custom(join) => join(&labels),
            _ => {
                let Some((last, rest)) = labels.split_last() else {
                    return Ok(String::new());
                };
                if rest.is_empty() {
                    last.clone()
                } else {
                    rest.join(glue[0]) + glue[1] + last
                }
            }
        };
        let Some(direction) = direction else { return Ok(time) };
        let time = if requested_parts == 1 {
            let (unit, count) = parts[0];
            let article_label = if article {
                translate(&format!("a_{}", key(unit)), count, Some(direction))?
            } else {
                None
            };
            match article_label {
                Some(label) => label,
                None => translate(key(unit), count, Some(direction))?.unwrap_or(time),
            }
        } else {
            time
        };

        Ok(match data.directions[direction] {
            RelativeDirection::Pattern(pattern) => replace(pattern, &[(":time", &time), (":optional-space", space)]),
            RelativeDirection::Callback(language) => callback(language, direction, time),
        })
    }
}

// Grammar callbacks from Carbon 3.15.1's MIT-licensed Lang files. The exporter
// records the source locale so regional languages inherit the same callbacks.
fn callback(language: &str, direction: usize, time: String) -> String {
    match language {
        "cs" if direction % 2 == 1 => {
            format!(
                "za {}",
                replace(
                    &time,
                    &[("hodina", "hodinu"), ("minuta", "minutu"), ("sekunda", "sekundu")]
                )
            )
        }
        "cs" => {
            let time = replace(
                &time,
                &[("hodina", "hodinou"), ("minuta", "minutou"), ("sekunda", "sekundou")],
            );
            let time = replace_patterns(
                time,
                &[
                    (r"/hodiny?(?!\w)/", "hodinami"),
                    (r"/minuty?(?!\w)/", "minutami"),
                    (r"/sekundy?(?!\w)/", "sekundami"),
                ],
            );
            format!("před {time}")
        }
        "sk" if direction == 1 => {
            format!(
                "o {}",
                replace(
                    &time,
                    &[("hodina", "hodinu"), ("minúta", "minútu"), ("sekunda", "sekundu")]
                )
            )
        }
        "sk" => {
            let time = replace_patterns(
                time,
                &[
                    (r"/\bhodina\b/", "hodinou"),
                    (r"/\bminúta\b/", "minútou"),
                    (r"/\bsekunda\b/", "sekundou"),
                    (r"/\bdeň\b/u", "dňom"),
                    (r"/\btýždeň\b/u", "týždňom"),
                    (r"/\bmesiac\b/", "mesiacom"),
                    (r"/\brok\b/", "rokom"),
                    (r"/\b(?:hodiny|hodín)\b/", "hodinami"),
                    (r"/\b(?:minúty|minút)\b/", "minútami"),
                    (r"/\b(?:sekundy|sekúnd)\b/", "sekundami"),
                    (r"/\bdni\b/", "dňami"),
                    (r"/\bdní\b/u", "dňami"),
                    (r"/\b(?:týždne|týždňov)\b/", "týždňami"),
                    (r"/\b(?:mesiace|mesiacov)\b/", "mesiacmi"),
                    (r"/\b(?:roky|rokov)\b/", "rokmi"),
                ],
            );
            format!("pred {time}")
        }
        "ru" => {
            let time = replace(
                &time,
                &[("неделя", "неделю"), ("секунда", "секунду"), ("минута", "минуту")],
            );
            match direction {
                0 => time + " назад",
                1 => "через ".to_owned() + &time,
                2 => time + " до",
                _ => time + " после",
            }
        }
        "pl" => {
            "za ".to_owned()
                + &replace(
                    &time,
                    &[("godzina", "godzinę"), ("minuta", "minutę"), ("sekunda", "sekundę")],
                )
        }
        "it" if time.as_bytes().first().is_some_and(u8::is_ascii_digit) && time.len() > 1 => format!("tra {time}"),
        "it" => format!("in {time}"),
        "gl" if time.starts_with("un") => format!("n{time}"),
        "gl" => format!("en {time}"),
        "tk_TM" => time + [" ozal", " soňra", " öň", " soň"][direction],
        "cv" => {
            let suffix = if time.ends_with("сехет") {
                "рен"
            } else if time.contains("ҫул") {
                "тан"
            } else {
                "ран"
            };
            time + suffix
        }
        "si" => {
            let day = time.match_indices("දින ").any(|(index, prefix)| {
                time.as_bytes()
                    .get(index + prefix.len())
                    .is_some_and(u8::is_ascii_digit)
            });
            time + if day { " න්" } else { " කින්" }
        }
        "tlh" => {
            let (mapping, suffix) = if direction == 0 {
                ([("jaj", "Hu’"), ("jar", "wen"), ("DIS", "ben")], " ret")
            } else {
                ([("jaj", "leS"), ("jar", "waQ"), ("DIS", "nem")], " pIq")
            };
            let output = replace(&time, &mapping);
            if output == time { time + suffix } else { output }
        }
        "ka" => {
            let nominative = ["წელი", "თვე", "კვირა", "დღე", "საათი", "წუთი", "წამი"];
            let inflected = match direction {
                1 => ["წელიწადში", "თვეში", "კვირაში", "დღეში", "საათში", "წუთში", "წამში"],
                2 => ["წლით", "თვით", "კვირით", "დღით", "საათით", "წუთით", "წამით"],
                _ => ["წლის", "თვის", "კვირის", "დღის", "საათის", "წუთის", "წამის"],
            };
            let time = replace(
                &time,
                &std::array::from_fn::<_, 7, _>(|index| (inflected[index], nominative[index])),
            );
            replace(
                &time,
                &std::array::from_fn::<_, 7, _>(|index| (nominative[index], inflected[index])),
            ) + [" წინ", "", " ადრე", " შემდეგ"][direction]
        }
        "lv" => {
            let result = replace(
                &time,
                &[
                    ("gads", "gada"),
                    ("gadi", "gadiem"),
                    ("gadu", "gadiem"),
                    ("mēnesis", "mēneša"),
                    ("mēneši", "mēnešiem"),
                    ("mēnešu", "mēnešiem"),
                    ("nedēļa", "nedēļas"),
                    ("nedēļas", "nedēļām"),
                    ("nedēļu", "nedēļām"),
                    ("diena", "dienas"),
                    ("dienas", "dienām"),
                    ("dienu", "dienām"),
                    ("stunda", "stundas"),
                    ("stundas", "stundām"),
                    ("stundu", "stundām"),
                    ("minūte", "minūtes"),
                    ("minūtes", "minūtēm"),
                    ("minūšu", "minūtēm"),
                    ("sekunde", "sekundes"),
                    ("sekundes", "sekundēm"),
                    ("sekunžu", "sekundēm"),
                ],
            );
            if direction == 0 {
                format!("pirms {result}")
            } else {
                format!("pēc {result}")
            }
        }
        _ => unreachable!("unrecognized Carbon direction callback {language}"),
    }
}

fn replace_patterns(mut text: String, rules: &[(&str, &str)]) -> String {
    for &(pattern, replacement) in rules {
        if let Ok(rendered) = crate::str::replace_matches(pattern, replacement, &text) {
            text = rendered;
        }
    }
    text
}

fn replace(text: &str, pairs: &[(&str, &str)]) -> String {
    crate::php::replace_longest(text, &mut pairs.to_vec())
}
