//! CommunityModules CBOR decoding across CPU engines and storage modes
use crate::support::{BACKENDS, Verdict, assert_verdict, tlc, write_spec};

/// TLC rejects the first incomparable pair while checking the initial invariant
#[test]
fn incomparable_elements_at_the_timsort_boundary() {
    let tla = "---- MODULE M ----
EXTENDS Naturals, CBOR
VARIABLE x
Init == x = 0
Next == UNCHANGED x
Inv == FromCBOR(<<217,1,2,152,32,0,1,245,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20,21,22,23,32,33,34,35,36,37,38,39>>) = {}
====
";
    assert_verdict(
        "FromCBOR on a mixed set",
        tla,
        "INIT Init\nNEXT Next\nINVARIANT Inv\n",
        &[],
        Verdict::Error(75),
    );

    // the decoder fills a complete array even past TLC's ValueVec growth limit
    let dir = tempfile::tempdir().unwrap();
    write_spec(
        dir.path(),
        "M",
        r"---- MODULE M ----
EXTENDS Naturals, CBOR, FiniteSets
VARIABLE x
Init == x = 0
Next == UNCHANGED x
Inv == Cardinality(FromCBOR(<<217,1,2,139,0,1,2,3,4,5,6,7,8,9,10>>)) = x + 11
====
",
        "INIT Init\nNEXT Next\nINVARIANT Inv\n",
    );
    for backend in BACKENDS {
        let (code, text) = tlc(dir.path(), backend, &["-maxSetSize", "10", "M"]);
        assert_eq!(code, Some(0), "{backend}: {text}");
        assert!(
            text.contains("2 states generated, 1 distinct states found"),
            "{backend}: {text}"
        );
    }
}

/// The decoder accepts the tuple before the longer record. Comparing the record
/// against the tuple again would turn an invariant violation into an evaluation error
#[test]
fn nested_functions_keep_the_normalized_domain() {
    let tla = r"---- MODULE M ----
EXTENDS Naturals, CBOR, Sequences
VARIABLE x
Init == x = 0
Next == UNCHANGED x
F == <<217,128,232,130,130,162,97,97,1,97,98,2,0,130,129,1,0>>
G == <<217,128,232,130,130,162,97,97,1,97,98,2,0,130,129,1,1>>
Inv == x # 0 \/ FromCBOR(<<217,1,2,130>> \o F \o G) = {}
====
";
    assert_verdict(
        "normalized CBOR domain",
        tla,
        "INIT Init\nNEXT Next\nINVARIANT Inv\n",
        &[],
        Verdict::Violated(12, "Inv"),
    );
}
