use base_db::{semantics::bib, util::queries};

use crate::DefinitionContext;

use super::DefinitionResult;

/// Goes from a key in a `crossref`, `entryset`, `related`, `xdata` or `xref`
/// field to the entry with that key.
pub(super) fn goto_definition(context: &mut DefinitionContext) -> Option<()> {
    let feature = &context.params.feature;
    let data = feature.document.data.as_bib()?;

    let key = data
        .semantics
        .entry_references
        .values()
        .flatten()
        .find(|key| key.range.contains_inclusive(context.params.offset))?;

    for (document, entry) in queries::objects_with_name::<bib::Entry>(&feature.project, &key.text) {
        context.results.insert(DefinitionResult {
            origin_selection_range: key.range,
            target: document,
            target_range: entry.full_range,
            target_selection_range: entry.name.range,
        });
    }

    Some(())
}
