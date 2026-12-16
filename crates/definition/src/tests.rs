use rowan::TextRange;
use rustc_hash::FxHashSet;

use crate::{DefinitionParams, DefinitionResult};

fn check(input: &str) {
    let fixture = test_utils::fixture::Fixture::parse(input);
    let (feature, offset) = fixture.make_params().unwrap();
    let origin_document = feature.document;
    let origin_selection_range = fixture
        .locations()
        .filter(|location| location.document == origin_document)
        .find(|location| location.range.contains_inclusive(offset))
        .map_or_else(TextRange::default, |location| location.range);

    let mut expected = FxHashSet::default();
    for document in &fixture.documents {
        let mut ranges = document.ranges.iter();
        while let Some(target_selection_range) = ranges.next().copied() {
            if (&origin_document.uri, origin_selection_range)
                != (&document.uri, target_selection_range)
            {
                expected.insert(DefinitionResult {
                    origin_selection_range,
                    target: fixture.workspace.lookup(&document.uri).unwrap(),
                    target_range: *ranges.next().unwrap(),
                    target_selection_range,
                });
            }
        }
    }

    let actual = crate::goto_definition(&DefinitionParams { feature, offset });

    assert_eq!(actual, expected);
}

#[test]
fn test_old_command_definition() {
    check(
        r#"
%! main.tex
\def\foo{foo}
    ^^^^
^^^^^^^^
\foo
  |
^^^^"#,
    )
}

#[test]
fn test_new_command_definition() {
    check(
        r#"
%! main.tex
\DeclareMathOperator{\foo}{foo}
                     ^^^^
^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
\foo
  |
^^^^"#,
    )
}

#[test]
fn test_new_command_definition_without_curly() {
    check(
        r#"
%! main.tex
\newcommand\foo{foo}
           ^^^^
^^^^^^^^^^^^^^^^^^^^
\foo
  |
^^^^"#,
    )
}

#[test]
fn test_document() {
    check(
        r#"
%! foo.tex
\addbibresource{baz.bib}
                  |
                ^^^^^^^

%! bar.bib
@article{foo, bar = {baz}}

%! baz.bib
@article{foo, bar = {baz}}
!
!"#,
    )
}

#[test]
fn test_entry() {
    check(
        r#"
%! foo.tex
\addbibresource{baz.bib}
\cite{foo}
      |
      ^^^

%! bar.bib
@article{foo, bar = {baz}}

%! baz.bib
@article{foo, bar = {baz}}
         ^^^
^^^^^^^^^^^^^^^^^^^^^^^^^^"#,
    )
}

#[test]
fn test_entry_related() {
    check(
        r#"
%! main.bib
@article{foo, related = {bar, baz}}
                               |
                              ^^^
@article{bar,}
@article{baz,}
         ^^^
^^^^^^^^^^^^^^"#,
    )
}

#[test]
fn test_entry_crossref_other_file() {
    check(
        r#"
%! main.tex
\addbibresource{a.bib}
\addbibresource{b.bib}

%! a.bib
@inproceedings{foo, crossref = {bar}}
                                 |
                                ^^^

%! b.bib
@proceedings{bar,}
             ^^^
^^^^^^^^^^^^^^^^^^"#,
    )
}

#[test]
fn test_entry_related_string() {
    check(
        r#"
%! main.bib
@string{keys = {bar}}
        ^^^^
^^^^^^^^^^^^^^^^^^^^^
@article{foo, related = keys}
                         |
                        ^^^^
@article{bar,}"#,
    )
}

#[test]
fn test_entry_other_field() {
    check(
        r#"
%! main.bib
@article{foo, note = {bar}}
                       |
@article{bar,}"#,
    )
}

#[test]
fn test_string_simple() {
    check(
        r#"
%! main.bib
@string{foo = {bar}}
        ^^^
^^^^^^^^^^^^^^^^^^^^
@article{bar, author = foo}
                        |
                       ^^^"#,
    )
}

#[test]
fn test_string_join() {
    check(
        r#"
%! main.bib
@string{foo = {bar}}
        ^^^
^^^^^^^^^^^^^^^^^^^^
@article{bar, author = foo # "bar"}
                        |
                       ^^^"#,
    )
}

#[test]
fn test_string_field() {
    check(
        r#"
%! main.bib
@string{foo = {bar}}
@article{bar, author = foo # "bar"}
                |"#,
    )
}

#[test]
fn test_acronym_definition() {
    check(
        r#"
%! main.tex
\newacronym{fps}{FPS}{Frames}
           ^^^^^
^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
\acrshort{fps}
          |
         ^^^^^"#,
    )
}

#[test]
fn test_acronym_declaration() {
    check(
        r#"
%! main.tex
\DeclareAcronym{eg}{short=eg}
               ^^^^
^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
\acrshort{eg}
          |
         ^^^^"#,
    )
}

#[test]
fn test_acronym_cross_file() {
    check(
        r#"
%! main.tex
\input{acronyms}
\acrshort{fps}
          |
         ^^^^^

%! acronyms.tex
\newacronym{fps}{FPS}{Frames}
           ^^^^^
^^^^^^^^^^^^^^^^^^^^^^^^^^^^^"#,
    )
}

#[test]
fn test_acronym_no_definition() {
    check(
        r#"
%! main.tex
\acrshort{unknown}
           |"#,
    )
}
