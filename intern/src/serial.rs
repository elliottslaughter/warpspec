//! proto-ser-frontier: a value written out whole, to wait in a search's frontier without the
//! arena that held it, and read back into whichever arena or nursery the reading thread interns
//! into. A shared value (an id below the nursery's tag) is written as its id, which names the
//! same value for the whole run; a nursery value is written by content, a tag byte and then its
//! parts, children first. Read back, every part is looked up or interned again (`intern_key`),
//! in the order the value was canonical in, so it is canonical again

use crate::arena::InternArena;
use crate::error::{Rt, RtError};
use crate::nursery::TAG;
use crate::value::{ArenaVal, Handle, Key, ModelId, StrId};

const SHARED: u8 = 0;
const FALSE: u8 = 1;
const TRUE: u8 = 2;
const INT: u8 = 3;
const STR: u8 = 4;
const MODEL: u8 = 5;
const SET: u8 = 6;
const SEQ: u8 = 7;
const RECORD: u8 = 8;
const FUNC: u8 = 9;

#[inline]
fn put(out: &mut Vec<u8>, mut x: u64) {
    loop {
        let b = (x & 0x7f) as u8;
        x >>= 7;
        if x == 0 {
            out.push(b);
            return;
        }
        out.push(b | 0x80);
    }
}

#[inline]
fn get(d: &[u8], at: &mut usize) -> Rt<u64> {
    let mut x = 0u64;
    let mut sh = 0;
    loop {
        let b = *d.get(*at).ok_or_else(short)?;
        *at += 1;
        x |= u64::from(b & 0x7f) << sh;
        sh += 7;
        if b & 0x80 == 0 {
            return Ok(x);
        }
    }
}

fn short() -> RtError {
    RtError::TypeMismatch {
        op: "reading a frontier state",
        expected: "a whole value",
        got: "its bytes ending early".into(),
    }
}

impl InternArena {
    /// Appends the value `h` names to `out`, shared values by id
    pub fn encode_value(&self, h: Handle, out: &mut Vec<u8>) {
        if h.0 & TAG == 0 {
            out.push(SHARED);
            put(out, u64::from(h.0));
            return;
        }
        match self.get(h) {
            ArenaVal::Bool(b) => out.push(if *b { TRUE } else { FALSE }),
            ArenaVal::Int(i) => {
                out.push(INT);
                put(out, ((i64::from(*i) << 1) ^ (i64::from(*i) >> 63)) as u64);
            }
            ArenaVal::Str(s) => {
                out.push(STR);
                put(out, u64::from(s.0));
            }
            ArenaVal::Model(m) => {
                out.push(MODEL);
                put(out, u64::from(m.0));
            }
            ArenaVal::Set(xs) | ArenaVal::Seq(xs) => {
                out.push(if matches!(self.get(h), ArenaVal::Set(_)) {
                    SET
                } else {
                    SEQ
                });
                put(out, xs.len() as u64);
                for &x in xs.iter() {
                    self.encode_value(x, out);
                }
            }
            ArenaVal::Record(fs) => {
                out.push(RECORD);
                put(out, fs.len() as u64);
                for &(n, x) in fs.iter() {
                    put(out, u64::from(n.0));
                    self.encode_value(x, out);
                }
            }
            ArenaVal::Func(kv) => {
                out.push(FUNC);
                put(out, kv.len() as u64);
                for &(k, x) in kv.iter() {
                    self.encode_value(k, out);
                    self.encode_value(x, out);
                }
            }
        }
    }

    /// Reads back a value `encode_value` wrote at `d[*at..]`, interning it where this thread
    /// interns now
    pub fn decode_value(&self, d: &[u8], at: &mut usize) -> Rt<Handle> {
        let tag = *d.get(*at).ok_or_else(short)?;
        *at += 1;
        let n = |at: &mut usize| get(d, at).map(|n| n as usize);
        match tag {
            SHARED => Ok(Handle(get(d, at)? as u32)),
            FALSE => Ok(self.intern_bool(false)),
            TRUE => Ok(self.intern_bool(true)),
            INT => {
                let z = get(d, at)?;
                self.intern_key(Key::Int(((z >> 1) as i64 ^ -((z & 1) as i64)) as i32))
            }
            STR => self.intern_key(Key::Str(StrId(get(d, at)? as u32))),
            MODEL => self.intern_key(Key::Model(ModelId(get(d, at)? as u32))),
            SET | SEQ => {
                let len = n(at)?;
                let mut xs = Vec::with_capacity(len);
                for _ in 0..len {
                    xs.push(self.decode_value(d, at)?);
                }
                self.intern_key(if tag == SET {
                    Key::Set(&xs)
                } else {
                    Key::Seq(&xs)
                })
            }
            RECORD => {
                let len = n(at)?;
                let mut fs = Vec::with_capacity(len);
                for _ in 0..len {
                    let name = StrId(get(d, at)? as u32);
                    fs.push((name, self.decode_value(d, at)?));
                }
                self.intern_key(Key::Record(&fs))
            }
            FUNC => {
                let len = n(at)?;
                let mut kv = Vec::with_capacity(len);
                for _ in 0..len {
                    let k = self.decode_value(d, at)?;
                    kv.push((k, self.decode_value(d, at)?));
                }
                self.intern_key(Key::Func(&kv))
            }
            t => Err(RtError::TypeMismatch {
                op: "reading a frontier state",
                expected: "a value's tag",
                got: format!("byte {t}"),
            }),
        }
    }
}
