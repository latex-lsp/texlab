use expect_test::{Expect, expect};
use itertools::Itertools;

fn check(input: &str, expect: Expect) {
    let fixture = test_utils::fixture::Fixture::parse(input);
    let mut manager = crate::Manager::default();

    for document in fixture.workspace.iter() {
        manager.update_syntax(&fixture.workspace, document);
    }

    let results = manager.get(&fixture.workspace);
    let results = results
        .iter()
        .filter(|(_, diags)| !diags.is_empty())
        .sorted_by(|(uri1, _), (uri2, _)| uri1.cmp(uri2))
        .map(|(uri, diags)| (uri.as_str(), diags))
        .collect_vec();

    expect.assert_debug_eq(&results);
}

#[test]
fn test_bib_entry_missing_l_delim() {
    check(
        r#"
%! main.bib
@article
        !
"#,
        expect![[r#"
            [
                (
                    "file:///texlab/main.bib",
                    [
                        Bib(
                            8..8,
                            ExpectingLCurly,
                        ),
                    ],
                ),
            ]
        "#]],
    )
}

#[test]
fn test_bib_entry_missing_r_delim() {
    check(
        r#"
%! main.bib
@article{foo,
              !

%! main.tex
\bibliography{main}
\cite{foo}
"#,
        expect![[r#"
            [
                (
                    "file:///texlab/main.bib",
                    [
                        Bib(
                            14..14,
                            ExpectingRCurly,
                        ),
                    ],
                ),
            ]
        "#]],
    )
}

#[test]
fn test_bib_entry_missing_name() {
    check(
        r#"
%! main.bib
@article{
         !"#,
        expect![[r#"
            [
                (
                    "file:///texlab/main.bib",
                    [
                        Bib(
                            9..9,
                            ExpectingKey,
                        ),
                    ],
                ),
            ]
        "#]],
    )
}

#[test]
fn test_bib_field_missing_eq() {
    check(
        r#"
%! main.bib
@article{foo,
    field
         !
}

%! main.tex
\bibliography{main}
\cite{foo}
"#,
        expect![[r#"
            [
                (
                    "file:///texlab/main.bib",
                    [
                        Bib(
                            23..23,
                            ExpectingEq,
                        ),
                    ],
                ),
            ]
        "#]],
    )
}

#[test]
fn test_bib_field_missing_value() {
    check(
        r#"
%! main.bib
@article{foo,
    field =
           !
}

%! main.tex
\bibliography{main}
\cite{foo}
"#,
        expect![[r#"
            [
                (
                    "file:///texlab/main.bib",
                    [
                        Bib(
                            25..25,
                            ExpectingFieldValue,
                        ),
                    ],
                ),
            ]
        "#]],
    )
}

#[test]
fn test_tex_unmatched_braces() {
    check(
        r#"
%! main.tex
} 
^
{  
  !
"#,
        expect![[r#"
            [
                (
                    "file:///texlab/main.tex",
                    [
                        Tex(
                            0..1,
                            UnexpectedRCurly,
                        ),
                        Tex(
                            4..4,
                            ExpectingRCurly,
                        ),
                    ],
                ),
            ]
        "#]],
    )
}

#[test]
fn test_tex_environment_mismatched() {
    check(
        r#"
%! main.tex
\begin{foo}
       ^^^
\end{bar}
"#,
        expect![[r#"
            [
                (
                    "file:///texlab/main.tex",
                    [
                        Tex(
                            7..10,
                            MismatchedEnvironment,
                        ),
                    ],
                ),
            ]
        "#]],
    )
}

#[test]
fn test_label_unused() {
    check(
        r#"
%! main.tex
\label{foo}
       ^^^
\label{bar}\ref{bar}
"#,
        expect![[r#"
            [
                (
                    "file:///texlab/main.tex",
                    [
                        Tex(
                            7..10,
                            UnusedLabel,
                        ),
                    ],
                ),
            ]
        "#]],
    )
}

#[test]
fn test_label_undefined() {
    check(
        r#"
%! main.tex
\ref{foo}
     ^^^
"#,
        expect![[r#"
            [
                (
                    "file:///texlab/main.tex",
                    [
                        Tex(
                            5..8,
                            UndefinedLabel,
                        ),
                    ],
                ),
            ]
        "#]],
    )
}

#[test]
fn test_citation_undefined() {
    check(
        r#"
%! main.tex
\cite{foo}
      ^^^
"#,
        expect![[r#"
            [
                (
                    "file:///texlab/main.tex",
                    [
                        Tex(
                            6..9,
                            UndefinedCitation,
                        ),
                    ],
                ),
            ]
        "#]],
    )
}

#[test]
fn test_citation_undefined_ignore() {
    check(
        r#"
%! main.tex
% texlab: ignore
\cite{foo} 
"#,
        expect![[r#"
            []
        "#]],
    )
}

#[test]
fn test_citation_undefined_ignore_single_line() {
    check(
        r#"
%! main.tex
\cite{foo} % texlab: ignore
"#,
        expect![[r#"
            []
        "#]],
    )
}

#[test]
fn test_citation_unused() {
    check(
        r#"
%! main.bib
@article{foo,}
         ^^^
"#,
        expect![[r#"
            [
                (
                    "file:///texlab/main.bib",
                    [
                        Bib(
                            9..12,
                            UnusedEntry,
                        ),
                    ],
                ),
            ]
        "#]],
    )
}

#[test]
fn test_citation_unused_related() {
    check(
        r#"
%! main.tex
\addbibresource{main.bib}
\cite{foo}

%! main.bib
@article{foo, related = {bar, baz}}
@article{bar,}
@article{baz,}
@article{qux,}
"#,
        expect![[r#"
            [
                (
                    "file:///texlab/main.bib",
                    [
                        Bib(
                            75..78,
                            UnusedEntry,
                        ),
                    ],
                ),
            ]
        "#]],
    )
}

#[test]
fn test_citation_unused_crossref_xref_xdata() {
    check(
        r#"
%! main.tex
\addbibresource{main.bib}
\cite{foo}

%! main.bib
@inproceedings{foo, Crossref = {bar}, xref = {baz}, XDATA = {qux,quux}}
@proceedings{bar,}
@proceedings{baz,}
@xdata{qux,}
@xdata{quux,}
"#,
        expect![[r#"
            []
        "#]],
    )
}

#[test]
fn test_citation_unused_entryset() {
    check(
        r#"
%! main.tex
\addbibresource{main.bib}
\cite{set}

%! main.bib
@set{set, entryset = {foo, bar}}
@article{foo,}
@article{bar,}
"#,
        expect![[r#"
            []
        "#]],
    )
}

#[test]
fn test_citation_unused_entryset_uncited() {
    check(
        r#"
%! main.bib
@set{set, entryset = {foo, bar}}
@article{foo,}
@article{bar,}
"#,
        expect![[r#"
            [
                (
                    "file:///texlab/main.bib",
                    [
                        Bib(
                            5..8,
                            UnusedEntry,
                        ),
                        Bib(
                            42..45,
                            UnusedEntry,
                        ),
                        Bib(
                            57..60,
                            UnusedEntry,
                        ),
                    ],
                ),
            ]
        "#]],
    )
}

#[test]
fn test_citation_unused_references_chain() {
    check(
        r#"
%! main.tex
\addbibresource{main.bib}
\cite{set}

%! main.bib
@set{set, entryset = {foo}}
@article{foo, xdata = {bar}}
@xdata{bar, xdata = {baz}}
@xdata{baz,}
"#,
        expect![[r#"
            []
        "#]],
    )
}

#[test]
fn test_citation_unused_related_other_file() {
    check(
        r#"
%! main.tex
\addbibresource{a.bib}
\addbibresource{b.bib}
\cite{foo}

%! a.bib
@article{foo, related = {bar}}

%! b.bib
@article{bar,}
@article{baz,}
"#,
        expect![[r#"
            [
                (
                    "file:///texlab/b.bib",
                    [
                        Bib(
                            24..27,
                            UnusedEntry,
                        ),
                    ],
                ),
            ]
        "#]],
    )
}

#[test]
fn test_label_duplicate() {
    check(
        r#"
%! main.tex
\label{foo}
       ^^^
\label{foo}
       ^^^
\label{foo} % texlab: ignore

\ref{foo}
"#,
        expect![[r#"
            [
                (
                    "file:///texlab/main.tex",
                    [
                        Tex(
                            7..10,
                            DuplicateLabel(
                                (
                                    "file:///texlab/main.tex",
                                    19..22,
                                ),
                            ),
                        ),
                        Tex(
                            19..22,
                            DuplicateLabel(
                                (
                                    "file:///texlab/main.tex",
                                    7..10,
                                ),
                            ),
                        ),
                    ],
                ),
            ]
        "#]],
    )
}
