//! The nursery: values made in it resolve, compare and hash as shared ones do, promotion gives
//! the handles interning in the shared arena gives, scratch values go at their end, and a value
//! written out and read back into another nursery is the same value

use warpspec_intern::{DynVal, Handle, InternArena, nursery};

fn rec(i: i32, s: &str) -> DynVal {
    DynVal::Record(vec![
        ("a".into(), DynVal::Int(i)),
        (
            "b".into(),
            DynVal::Set(vec![DynVal::Str(s.into()), DynVal::Model("m1".into())]),
        ),
    ])
}

fn val(i: i32) -> DynVal {
    DynVal::Func(vec![
        (DynVal::Model("m1".into()), rec(i, "x")),
        (
            DynVal::Model("m2".into()),
            DynVal::Seq(vec![rec(i + 1, "y"), DynVal::Bool(true)]),
        ),
    ])
}

#[test]
fn nursery_values_promote_to_the_shared_handles() {
    let a = InternArena::new();
    let seeded = a.intern(&rec(0, "x")).unwrap();
    let before = a.len();
    nursery::enter(&a);
    let n: Vec<Handle> = (0..20).map(|i| a.intern(&val(i)).unwrap()).collect();
    // a value the shared arena held is found there, not made again
    assert_eq!(a.intern(&rec(0, "x")).unwrap(), seeded);
    // values made in the nursery are tagged, and leave the shared arena as it was
    assert!(n.iter().all(|h| h.raw() & nursery::TAG != 0));
    assert_eq!(a.len(), before);
    // the same value is the same handle within the nursery
    assert_eq!(a.intern(&val(3)).unwrap(), n[3]);
    let hashes: Vec<(u64, u64)> = n
        .iter()
        .map(|&h| (a.content_hash(h), a.content_hash2(h)))
        .collect();
    nursery::leave();
    let p: Vec<Handle> = n.iter().map(|&h| a.promote(h).unwrap()).collect();
    assert!(p.iter().all(|h| h.raw() & nursery::TAG == 0));
    nursery::reset();
    // interning the values in the shared arena gives the promoted handles
    for (i, &h) in p.iter().enumerate() {
        assert_eq!(a.intern(&val(i as i32)).unwrap(), h);
        assert_eq!((a.content_hash(h), a.content_hash2(h)), hashes[i]);
        assert_eq!(a.decode(h), a.decode(a.intern(&val(i as i32)).unwrap()));
    }
}

#[test]
fn scratch_values_go_at_its_end() {
    let a = InternArena::new();
    nursery::enter(&a);
    let x = a.intern(&val(1)).unwrap();
    nursery::leave();
    let s = nursery::scratch_begin(&a);
    let y = a.intern(&val(2)).unwrap();
    assert!(y.raw() & nursery::TAG != 0 && y != x);
    nursery::scratch_end(s);
    // the value made before the scratch evaluation stays, the scratch one went
    assert_eq!(a.decode(x), val(1).clone_canonical(&a));
    nursery::enter(&a);
    assert_eq!(a.intern(&val(1)).unwrap(), x);
    nursery::leave();
    nursery::reset();
}

#[test]
fn a_value_written_out_reads_back_into_another_nursery() {
    let a = InternArena::new();
    let shared = a.intern(&rec(5, "z")).unwrap();
    nursery::enter(&a);
    let n = a.intern(&DynVal::Seq(vec![val(7), rec(5, "z")])).unwrap();
    nursery::leave();
    let mut out = Vec::new();
    a.encode_value(n, &mut out);
    a.encode_value(shared, &mut out);
    let want = (a.content_hash(n), a.content_hash2(n), a.decode(n));
    nursery::reset();
    std::thread::scope(|sc| {
        sc.spawn(|| {
            nursery::enter(&a);
            let mut at = 0;
            let m = a.decode_value(&out, &mut at).unwrap();
            let s = a.decode_value(&out, &mut at).unwrap();
            assert_eq!(at, out.len());
            assert_eq!(s, shared);
            assert_eq!((a.content_hash(m), a.content_hash2(m), a.decode(m)), want);
            nursery::leave();
            nursery::reset();
        });
    });
}

trait Canon {
    fn clone_canonical(&self, a: &InternArena) -> DynVal;
}

impl Canon for DynVal {
    /// The canonical form, by interning in the shared arena and decoding
    fn clone_canonical(&self, a: &InternArena) -> DynVal {
        a.decode(a.intern(self).unwrap())
    }
}
