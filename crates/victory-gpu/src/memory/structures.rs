// SPDX-License-Identifier: GPL-3.0-or-later
//! What `VICTORY_BVH_TRACE=1` keeps of the builder's dynamic structures
//! (#6), apart from the card: the asks for a structure's compacted size and
//! when the size came into its slot, and the extents of the structures
//! copied, read from their headers.
//!
//! The title asks for a new structure's compacted size (the builder's
//! program of one thread stores it into a small title buffer, the slot),
//! reads the slot a frame or two later, takes memory of that size and has
//! the structure copied into it. [`Sizes`] says, for each copy, whether the
//! size of the structure it copies had come into its slot by then, and how
//! many frames after it was asked: a copy recorded before the size came is
//! one the title sized from what the slot held before.
//!
//! [`Extents`] keeps the structures copied while nothing has been copied
//! over them, each from its header at the destination (version, nodes,
//! elements, bounds; the layout in `docs/fork-ray-tracing.md`), and says
//! which live structures a new copy lands over. The headers are on the card
//! only: the caller reads them back a few frames after the copy.

use std::collections::{BTreeMap, HashMap};

/// An ask for a structure's compacted size: the frame, the list (its
/// address, to tell submissions apart), the slot, and what the slot held.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Ask {
    pub(super) frame: u64,
    pub(super) list: usize,
    pub(super) slot: u64,
    pub(super) before: u64,
}

/// An ask whose size came: in which frame, and the size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Landed {
    pub(super) ask: Ask,
    pub(super) frame: u64,
    pub(super) size: u64,
}

/// How long an ask is waited for before it is said not to have come.
pub(super) const ASK_FRAMES: u64 = 60;

/// How the size of a structure stood when a copy of it was recorded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Sized {
    /// Its last ask's size had come.
    Landed(Landed),
    /// Asked, and the slot still held what it held before: the title sized
    /// the copy from that.
    Pending(Ask),
    /// Never asked while traced.
    NeverAsked,
}

/// What became of an ask, seen at [`Sizes::look`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Seen {
    Came(Landed),
    /// Still what the slot held before, [`ASK_FRAMES`] after the ask.
    NotCome(Ask),
}

#[derive(Default)]
pub(super) struct Sizes {
    /// By structure: its last ask whose size has not come.
    pending: HashMap<u64, Ask>,
    /// By structure: its last ask whose size came.
    landed: HashMap<u64, Landed>,
}

impl Sizes {
    pub(super) fn ask(&mut self, frame: u64, list: usize, slot: u64, structure: u64, before: u64) {
        self.pending.insert(
            structure,
            Ask {
                frame,
                list,
                slot,
                before,
            },
        );
    }

    /// Once a frame: the asks whose slot changed since, and those that did
    /// not come in [`ASK_FRAMES`]. `read` is what title memory holds at a
    /// slot now. In the order of the structures' addresses.
    pub(super) fn look(&mut self, frame: u64, read: impl Fn(u64) -> u64) -> Vec<(u64, Seen)> {
        let mut seen: Vec<(u64, Seen)> = Vec::new();
        for (&structure, &ask) in &self.pending {
            let now = read(ask.slot);
            if now != ask.before {
                seen.push((
                    structure,
                    Seen::Came(Landed {
                        ask,
                        frame,
                        size: now,
                    }),
                ));
            } else if frame > ask.frame + ASK_FRAMES {
                seen.push((structure, Seen::NotCome(ask)));
            }
        }
        seen.sort_unstable_by_key(|s| s.0);
        for &(structure, what) in &seen {
            self.pending.remove(&structure);
            if let Seen::Came(landed) = what {
                self.landed.insert(structure, landed);
            }
        }
        seen
    }

    /// How the size of `structure` stands for a copy of it now.
    pub(super) fn copy(&self, structure: u64) -> Sized {
        match (self.pending.get(&structure), self.landed.get(&structure)) {
            (Some(&ask), _) => Sized::Pending(ask),
            (None, Some(&landed)) => Sized::Landed(landed),
            (None, None) => Sized::NeverAsked,
        }
    }
}

/// A structure's header: 64 bytes at its start.
pub(super) const HEADER: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Header {
    /// Dword 0: the version (6) in the low half, marks in the high (0x8000
    /// bottom level, 0x4 compacted, 0x2 rehydrated, 0x100 still packed).
    pub(super) version: u32,
    /// Dword 1: the size in 64-byte nodes, without the last one.
    pub(super) nodes: u32,
    /// Dword 3: the elements.
    pub(super) elements: u32,
    /// Dwords 4-9.
    pub(super) bounds: [f32; 6],
}

impl Header {
    /// The header in `bytes`, if it is one: version 6 and some nodes.
    pub(super) fn of(bytes: &[u8; HEADER]) -> Option<Header> {
        let dword =
            |i: usize| u32::from_le_bytes(bytes[i * 4..i * 4 + 4].try_into().expect("four bytes"));
        let version = dword(0);
        let nodes = dword(1);
        (version & 0xFFFF == 6 && nodes > 0).then(|| Header {
            version,
            nodes,
            elements: dword(3),
            bounds: std::array::from_fn(|i| f32::from_bits(dword(4 + i))),
        })
    }

    /// The bytes the structure takes from its start.
    pub(super) fn len(&self) -> u64 {
        (u64::from(self.nodes) + 1) * 64
    }
}

/// A live structure: where it ends, the frame it was copied in, its header.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Live {
    pub(super) end: u64,
    pub(super) frame: u64,
    pub(super) header: Header,
}

/// What a copy's header said.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Copied {
    /// Not a structure's header there after the copy (dword 0 given).
    NoHeader(u32),
    /// A structure up to `end`; the live ones it lands over (start, live),
    /// which are not live any more. One in the same place is its earlier
    /// self, replaced, and not among them.
    Placed { end: u64, over: Vec<(u64, Live)> },
}

#[derive(Default)]
pub(super) struct Extents {
    /// By start; they do not overlap.
    live: BTreeMap<u64, Live>,
}

impl Extents {
    /// A structure was copied to `at` in `frame`, with `bytes` at its start
    /// as the card held them after the copy.
    pub(super) fn copied(&mut self, frame: u64, at: u64, bytes: &[u8; HEADER]) -> Copied {
        let Some(header) = Header::of(bytes) else {
            return Copied::NoHeader(u32::from_le_bytes(
                bytes[..4].try_into().expect("four bytes"),
            ));
        };
        let end = at.saturating_add(header.len());
        // Live extents do not overlap: walking down from `end`, theirs fall too.
        let hit: Vec<u64> = self
            .live
            .range(..end)
            .rev()
            .take_while(|(_, l)| l.end > at)
            .map(|(&start, _)| start)
            .collect();
        let mut over = Vec::new();
        for start in hit.into_iter().rev() {
            let live = self.live.remove(&start).expect("found above");
            if start != at {
                over.push((start, live));
            }
        }
        self.live.insert(at, Live { end, frame, header });
        Copied::Placed { end, over }
    }

    /// Live structures now.
    pub(super) fn len(&self) -> usize {
        self.live.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SLOT: u64 = 0x2_0000_1000;

    /// A header of version 6 with `marks`, `nodes`, and bounds 0..1.
    fn header(marks: u32, nodes: u32) -> [u8; HEADER] {
        let mut h = [0u8; HEADER];
        let mut put = |i: usize, v: u32| h[i * 4..i * 4 + 4].copy_from_slice(&v.to_le_bytes());
        put(0, marks << 16 | 6);
        put(1, nodes);
        put(3, 7);
        for (i, v) in [0.0f32, 0.0, 0.0, 1.0, 1.0, 1.0].into_iter().enumerate() {
            put(4 + i, v.to_bits());
        }
        h
    }

    /// The race as run light-11 recorded it: a structure asked in frame 10,
    /// copied in frame 11 before its size came (in frame 12); another asked
    /// in 10 whose size came in 11 and copied in 12.
    #[test]
    fn a_copy_before_its_size_came_is_told_apart() {
        let mut sizes = Sizes::default();
        let slot = std::cell::Cell::new(0x40u64);
        sizes.ask(10, 0xA, SLOT, 0x5_0000, 0x40);
        sizes.ask(10, 0xA, SLOT + 8, 0x6_0000, 0x40);
        assert_eq!(sizes.copy(0x7_0000), Sized::NeverAsked);

        // Frame 11: the second structure's size came; the first's slot is as before.
        let read11 = |at: u64| if at == SLOT + 8 { 0x900 } else { slot.get() };
        let seen = sizes.look(11, read11);
        assert_eq!(seen.len(), 1);
        assert!(matches!(
            seen[0],
            (
                0x6_0000,
                Seen::Came(Landed {
                    frame: 11,
                    size: 0x900,
                    ..
                })
            )
        ));
        let racing = sizes.copy(0x5_0000);
        assert_eq!(
            racing,
            Sized::Pending(Ask {
                frame: 10,
                list: 0xA,
                slot: SLOT,
                before: 0x40
            })
        );

        // Frame 12: the first's came, after the copy.
        slot.set(0x1c0);
        let seen = sizes.look(12, |at| if at == SLOT + 8 { 0x900 } else { slot.get() });
        assert!(matches!(
            seen[..],
            [(
                0x5_0000,
                Seen::Came(Landed {
                    frame: 12,
                    size: 0x1c0,
                    ask: Ask { frame: 10, .. }
                })
            )]
        ));
        assert!(matches!(
            sizes.copy(0x6_0000),
            Sized::Landed(Landed {
                frame: 11,
                size: 0x900,
                ..
            })
        ));
    }

    /// An ask whose slot never changes is said once, after [`ASK_FRAMES`].
    #[test]
    fn an_ask_that_never_comes_is_said_once() {
        let mut sizes = Sizes::default();
        sizes.ask(5, 1, SLOT, 0x5_0000, 0x40);
        assert!(sizes.look(5 + ASK_FRAMES, |_| 0x40).is_empty());
        let seen = sizes.look(6 + ASK_FRAMES, |_| 0x40);
        assert!(matches!(
            seen[..],
            [(0x5_0000, Seen::NotCome(Ask { frame: 5, .. }))]
        ));
        assert!(sizes.look(7 + ASK_FRAMES, |_| 0x40).is_empty());
        assert_eq!(sizes.copy(0x5_0000), Sized::NeverAsked);
    }

    #[test]
    fn a_header_is_read_as_the_layout_says() {
        let h = Header::of(&header(0x8004, 0x1b)).unwrap();
        assert_eq!((h.version, h.nodes, h.elements), (0x8004_0006, 0x1b, 7));
        assert_eq!(h.bounds, [0.0, 0.0, 0.0, 1.0, 1.0, 1.0]);
        assert_eq!(h.len(), 0x1c * 64);
        assert_eq!(Header::of(&header(0x8004, 0)), None);
        assert_eq!(Header::of(&[0u8; HEADER]), None);
    }

    /// The invariant the operator's dump checks: a copy whose extent lands
    /// over another live structure is told, with that structure, and that
    /// one is not live any more; a copy to the same place replaces its
    /// earlier self without being told; neighbours that only touch are
    /// left alone.
    #[test]
    fn a_copy_over_a_live_structure_is_told() {
        let mut e = Extents::default();
        // 0x1000..0x1400 and 0x1400..0x1800: neighbours.
        assert_eq!(
            e.copied(1, 0x1000, &header(0x8004, 15)),
            Copied::Placed {
                end: 0x1400,
                over: vec![]
            }
        );
        assert_eq!(
            e.copied(1, 0x1400, &header(0x8004, 15)),
            Copied::Placed {
                end: 0x1800,
                over: vec![]
            }
        );
        // The same place again, smaller: its earlier self, replaced.
        assert_eq!(
            e.copied(2, 0x1000, &header(0x8004, 7)),
            Copied::Placed {
                end: 0x1200,
                over: vec![]
            }
        );
        assert_eq!(e.len(), 2);
        // Sized from another structure's size: 0x1100..0x1900 lands over both.
        let Copied::Placed { end, over } = e.copied(3, 0x1100, &header(0x8004, 31)) else {
            panic!("a header");
        };
        assert_eq!(end, 0x1900);
        assert_eq!(
            over.iter()
                .map(|o| (o.0, o.1.end, o.1.frame))
                .collect::<Vec<_>>(),
            [(0x1000, 0x1200, 2), (0x1400, 0x1800, 1)]
        );
        assert_eq!(e.len(), 1);
        // No header at the destination after a copy: told, nothing changes.
        assert_eq!(e.copied(4, 0x9000, &[0u8; HEADER]), Copied::NoHeader(0));
        assert_eq!(e.len(), 1);
    }
}
