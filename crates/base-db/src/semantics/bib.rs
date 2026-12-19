use bibtex_utils::field::text::TextFieldData;
use itertools::Itertools;
use rowan::{TextRange, ast::AstNode};
use rustc_hash::FxHashMap;
use syntax::bibtex::{self, HasName, HasType, HasValue};

use crate::data::{BibtexEntryType, BibtexEntryTypeCategory};

use super::Span;

#[derive(Debug, Clone, Default)]
pub struct Semantics {
    pub entries: Vec<Entry>,
    pub strings: Vec<StringDef>,
    /// Map from string definition keys to their expanded values.
    pub expanded_defs: FxHashMap<String, String>,
    /// Map from entry keys to the keys named in their `crossref`, `entryset`,
    /// `related`, `xdata` or `xref` fields.
    pub entry_references: FxHashMap<String, Vec<Span>>,
}

/// Fields whose values are lists of entry keys.
const KEY_REFERENCE_FIELDS: [&str; 5] = ["crossref", "entryset", "related", "xdata", "xref"];

impl Semantics {
    pub fn process_root(&mut self, root: &bibtex::SyntaxNode) {
        for node in root.children() {
            if let Some(entry) = bibtex::Entry::cast(node.clone()) {
                self.process_entry(entry);
            } else if let Some(string) = bibtex::StringDef::cast(node) {
                self.process_string_def(string);
            }
        }
    }

    fn process_entry(&mut self, entry: bibtex::Entry) {
        if let Some(name) = entry.name_token() {
            let type_token = entry.type_token().unwrap();
            let category = BibtexEntryType::find(type_token.text())
                .map_or(BibtexEntryTypeCategory::Misc, |ty| ty.category);

            for field in entry.fields() {
                let is_key_reference = field.name_token().is_some_and(|name| {
                    KEY_REFERENCE_FIELDS
                        .iter()
                        .any(|key_field| name.text().eq_ignore_ascii_case(key_field))
                });

                let Some(value) = field.value().filter(|_| is_key_reference) else {
                    continue;
                };

                let keys = value
                    .syntax()
                    .descendants_with_tokens()
                    .filter_map(|element| element.into_token())
                    .filter(|token| matches!(token.kind(), bibtex::WORD | bibtex::INTEGER))
                    .map(|token| Span::from(&token));

                self.entry_references
                    .entry(name.text().into())
                    .or_default()
                    .extend(keys);
            }

            let field_values = entry.fields().filter_map(|field| {
                Some(TextFieldData::parse(&field.value()?, &self.expanded_defs)?.text)
            });

            let keywords = [name.text().into(), type_token.text().into()]
                .into_iter()
                .chain(field_values)
                .join(" ");

            self.entries.push(Entry {
                name: Span {
                    range: name.text_range(),
                    text: name.text().into(),
                },
                full_range: entry.syntax().text_range(),
                category,
                keywords,
            });
        }
    }

    fn process_string_def(&mut self, string: bibtex::StringDef) {
        if let Some(name) = string.name_token() {
            self.strings.push(StringDef {
                name: Span {
                    range: name.text_range(),
                    text: name.text().into(),
                },
                full_range: string.syntax().text_range(),
            });
            if let Some(value) = string.value() {
                if let Some(data) = TextFieldData::parse(&value, &self.expanded_defs) {
                    self.expanded_defs.insert(name.text().into(), data.text);
                }
            }
        }
    }
}

#[derive(Debug, PartialEq, Eq, Clone)]
pub struct Entry {
    pub name: Span,
    pub full_range: TextRange,
    pub keywords: String,
    pub category: BibtexEntryTypeCategory,
}

#[derive(Debug, Clone)]
pub struct StringDef {
    pub name: Span,
    pub full_range: TextRange,
}
