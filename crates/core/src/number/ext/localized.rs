use std::collections::BTreeMap;
use std::sync::OnceLock;

use super::IcuData;
use super::locale::{Tables, rows};
use super::parse::LocalizedParser;
use super::rbnf::Formats;

pub(super) struct Localized {
    parse_data: &'static str,
    parser: OnceLock<Option<LocalizedParser>>,
    default: CatalogSource,
    #[cfg(feature = "number-locale-all")]
    extra: CatalogSource,
}

struct CatalogSource {
    data: &'static str,
    catalog: OnceLock<Option<Catalog>>,
}

struct Catalog {
    locales: BTreeMap<&'static str, &'static str>,
    books: Vec<(&'static str, OnceLock<Option<Formats>>)>,
}

impl CatalogSource {
    const fn new(data: &'static str) -> Self {
        Self {
            data,
            catalog: OnceLock::new(),
        }
    }

    fn get(&self) -> Option<&Catalog> {
        self.catalog
            .get_or_init(|| {
                let (locales, books) = self.data.split_once('\x1e')?;
                let locales = rows(locales)
                    .filter_map(|row| row.split_once('\t'))
                    .filter_map(|(locale, fields)| Some((locale, fields.split_once('\t')?.1)))
                    .collect();
                let books = books.split('\x1e').map(|record| (record, OnceLock::new())).collect();
                Some(Catalog { locales, books })
            })
            .as_ref()
    }
}

impl Catalog {
    fn book(&self, index: &str) -> Option<&Formats> {
        let (record, book) = self.books.get(index.parse::<usize>().ok()?)?;
        book.get_or_init(|| Formats::read(record)).as_ref()
    }
}

impl Localized {
    pub(super) fn parser(&self, tables: &Tables) -> Option<&LocalizedParser> {
        self.parser
            .get_or_init(|| LocalizedParser::read(self.parse_data, tables.english_syntax()?))
            .as_ref()
    }

    pub(super) fn formats(&self, id: &str) -> Option<&Formats> {
        let default = self.default.get()?;
        if let Some(index) = default.locales.get(id) {
            return default.book(index);
        }
        #[cfg(feature = "number-locale-all")]
        {
            let extra = self.extra.get()?;
            let index = extra.locales.get(id)?;
            if let Some(index) = index.strip_prefix('d') {
                default.book(index)
            } else {
                extra.book(index)
            }
        }
        #[cfg(not(feature = "number-locale-all"))]
        None
    }
}

macro_rules! localized_data {
    ($version:literal) => {
        Localized {
            parse_data: include_str!(concat!("data/icu", $version, "-localized-parse.tsv")),
            parser: OnceLock::new(),
            default: CatalogSource::new(include_str!(concat!("data/icu", $version, "-localized-rbnf.txt"))),
            #[cfg(feature = "number-locale-all")]
            extra: CatalogSource::new(include_str!(concat!("data/icu", $version, "-localized-rbnf-all.txt"))),
        }
    };
}

pub(super) fn data(icu: IcuData) -> &'static Localized {
    static ICU72: Localized = localized_data!("72");
    static ICU76: Localized = localized_data!("76");
    match icu {
        IcuData::Icu72 => &ICU72,
        IcuData::Icu76 => &ICU76,
    }
}
