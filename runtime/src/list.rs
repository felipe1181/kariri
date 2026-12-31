//! The memory of lists. A list is the address of a `List`, with its items right
//! after it. `src/llvm/lists.rs` reads and writes the same form.
//!
//! A block stays until the program ends.

use crate::{kariri_stack_limit, kariri_stop, out_of_memory};
use std::alloc::{alloc, realloc, Layout};
use std::ptr::{copy_nonoverlapping, null};
use std::sync::atomic::Ordering;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct List {
    /// Not zero when more than one place can hold this block.
    shared: u64,
    length: usize,
    /// How many items fit in the block.
    room: usize,
}

const HEADER_BYTES: usize = size_of::<List>();

/// The least room of a list that grows.
const FIRST_ROOM: usize = 4;

/// Marks the lists in the item at this address as shared.
type Share = Option<extern "C" fn(*const u8)>;

/// Whether the items at two addresses are equal.
type Same = extern "C" fn(*const u8, *const u8) -> bool;

/// The size of a block, if it can exist.
fn layout(room: usize, item_bytes: usize) -> Option<Layout> {
    let bytes = room.checked_mul(item_bytes)?.checked_add(HEADER_BYTES)?;
    Layout::from_size_align(bytes, align_of::<List>()).ok()
}

/// Makes a block for this many items, which the caller must write.
#[no_mangle]
pub extern "C" fn kariri_list_new(length: usize, item_bytes: usize) -> *mut List {
    let Some(layout) = layout(length, item_bytes) else {
        out_of_memory()
    };
    // SAFETY: the size is never zero, because it includes the header.
    let list = unsafe { alloc(layout) }.cast::<List>();
    if list.is_null() {
        out_of_memory()
    }
    let header = List {
        shared: 0,
        length,
        room: length,
    };
    // SAFETY: the block exists and has room for the header.
    unsafe { list.write(header) };
    list
}

/// The address of the item at a position, which the list must have before
/// anyone uses it.
fn item(list: *const List, at: usize, item_bytes: usize) -> *const u8 {
    let items = list.cast::<u8>().wrapping_add(HEADER_BYTES);
    items.wrapping_add(at.wrapping_mul(item_bytes))
}

/// # Safety
///
/// `list` must be a list.
unsafe fn length(list: *const List) -> usize {
    // SAFETY: the caller makes the same promise.
    unsafe { (*list).length }
}

/// Copies all the items of a list to an address.
///
/// # Safety
///
/// `list` must be a list with items of this size, and `to` must have room for
/// them in another block.
unsafe fn copy_items(list: *const List, to: *const u8, item_bytes: usize) {
    // SAFETY: the caller promises that this is a list.
    let bytes = unsafe { length(list) } * item_bytes;
    // SAFETY: the list has these bytes, and the caller promises the room.
    unsafe { copy_nonoverlapping(item(list, 0, item_bytes), to.cast_mut(), bytes) };
}

/// Makes a list with the numbers from `first` to the one before `end`.
#[no_mangle]
pub extern "C" fn kariri_list_range(first: i64, end: i64) -> *mut List {
    let length = if first < end { end.abs_diff(first) } else { 0 };
    let Ok(length) = usize::try_from(length) else {
        out_of_memory()
    };
    let list = kariri_list_new(length, size_of::<i64>());
    for (at, number) in (first..end).enumerate() {
        let place = item(list, at, size_of::<i64>()).cast_mut().cast::<i64>();
        // SAFETY: the new block has room for each of these numbers.
        unsafe { place.write(number) };
    }
    list
}

/// Makes a copy that belongs to one place. The lists in the items are now in
/// both.
///
/// # Safety
///
/// `list` must be a list with items of this size, and `share` must accept them.
#[no_mangle]
pub unsafe extern "C" fn kariri_list_copy(
    list: *const List,
    item_bytes: usize,
    share: Share,
) -> *mut List {
    let empty = List {
        shared: 0,
        length: 0,
        room: 0,
    };
    // SAFETY: the caller makes the same promise, and the other list is empty.
    unsafe { kariri_list_join(list, &raw const empty, item_bytes, share) }
}

/// Makes a list with the items of two lists, one after the other.
///
/// # Safety
///
/// Both must be lists with items of this size, and `share` must accept them.
#[no_mangle]
pub unsafe extern "C" fn kariri_list_join(
    left: *const List,
    right: *const List,
    item_bytes: usize,
    share: Share,
) -> *mut List {
    // SAFETY: the caller promises that this is a list.
    let middle = unsafe { length(left) };
    // SAFETY: as above.
    let end = middle.saturating_add(unsafe { length(right) });
    let new = kariri_list_new(end, item_bytes);
    // SAFETY: the new block has room for the items of both.
    unsafe { copy_items(left, item(new, 0, item_bytes), item_bytes) };
    // SAFETY: as above.
    unsafe { copy_items(right, item(new, middle, item_bytes), item_bytes) };
    if let Some(share) = share {
        (0..end).for_each(|at| share(item(new, at, item_bytes)));
    }
    new
}

/// Gives the list more room, perhaps in another place.
///
/// # Safety
///
/// `list` must be a list with items of this size that only one place holds,
/// and nobody can use the old address any more.
#[no_mangle]
pub unsafe extern "C" fn kariri_list_grow(list: *mut List, item_bytes: usize) -> *mut List {
    // SAFETY: the caller promises that this is a list.
    let old_room = unsafe { (*list).room };
    let room = old_room.saturating_mul(2).max(FIRST_ROOM);
    let sizes = (layout(old_room, item_bytes), layout(room, item_bytes));
    let (Some(old), Some(new)) = sizes else {
        out_of_memory()
    };
    // SAFETY: the block was made with the old size, and the new one is larger.
    let list = unsafe { realloc(list.cast(), old, new.size()) }.cast::<List>();
    if list.is_null() {
        out_of_memory()
    }
    // SAFETY: the block exists and starts with the header.
    unsafe { (*list).room = room };
    list
}

/// Two lists are equal when they have equal items in the same order.
///
/// # Safety
///
/// Both must be lists with items of this size, and `same` must accept them.
#[no_mangle]
pub unsafe extern "C" fn kariri_list_equal(
    left: *const List,
    right: *const List,
    item_bytes: usize,
    same: Same,
) -> bool {
    // A list can hold lists that hold lists, for as long as there is memory.
    let mut here = null::<u8>();
    if (&raw mut here).addr() < kariri_stack_limit.load(Ordering::Relaxed) {
        kariri_stop(2, 0, 0)
    }
    // SAFETY: the caller promises that this is a list.
    let end = unsafe { length(left) };
    // SAFETY: as above.
    if end != unsafe { length(right) } {
        return false;
    }
    (0..end).all(|at| same(item(left, at, item_bytes), item(right, at, item_bytes)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    const INT: usize = size_of::<i64>();

    /// The items of a list of numbers.
    fn items(list: *const List) -> Vec<i64> {
        let first = item(list, 0, INT).cast::<i64>();
        // SAFETY: the tests only pass lists of numbers, which stay for ever.
        unsafe { std::slice::from_raw_parts(first, header(list).length) }.to_vec()
    }

    fn header(list: *const List) -> List {
        // SAFETY: the tests only pass lists, which stay for ever.
        unsafe { *list }
    }

    extern "C" fn same(left: *const u8, right: *const u8) -> bool {
        // SAFETY: the tests only compare lists of numbers.
        let left = unsafe { left.cast::<i64>().read() };
        // SAFETY: as above.
        left == unsafe { right.cast::<i64>().read() }
    }

    fn equal(left: *const List, right: *const List) -> bool {
        // SAFETY: both are lists of numbers.
        unsafe { kariri_list_equal(left, right, INT, same) }
    }

    #[test]
    fn a_range_goes_up_to_the_number_before_the_end() {
        assert_eq!(items(kariri_list_range(-1, 2)), [-1, 0, 1]);
        assert_eq!(items(kariri_list_range(2, 2)), []);
        assert_eq!(items(kariri_list_range(3, 2)), []);
    }

    #[test]
    fn lists_are_joined_copied_and_compared() {
        static SHARED: AtomicUsize = AtomicUsize::new(0);
        extern "C" fn share(_: *const u8) {
            SHARED.fetch_add(1, Ordering::Relaxed);
        }
        let (a, b) = (kariri_list_range(0, 2), kariri_list_range(5, 6));
        // SAFETY: both are lists of numbers, and `share` reads nothing.
        let both = unsafe { kariri_list_join(a, b, INT, Some(share)) };
        assert_eq!(items(both), [0, 1, 5]);
        assert_eq!(SHARED.load(Ordering::Relaxed), 3);
        // SAFETY: the block is a list that only this test holds.
        unsafe { (*both).shared = 1 };
        // SAFETY: this is a list of numbers.
        let copy = unsafe { kariri_list_copy(both, INT, None) };
        assert_ne!(copy, both);
        assert_eq!(header(copy).shared, 0);
        assert!(equal(copy, both));
        assert!(!equal(a, both));
        assert!(!equal(a, kariri_list_range(1, 3)));
        assert!(!equal(a, kariri_list_range(0, 1)));
    }

    #[test]
    fn a_list_that_grows_keeps_its_items_and_doubles_its_room() {
        let mut list = kariri_list_range(0, 3);
        for room in [6, 12] {
            // SAFETY: only this test holds the list, and drops the old address.
            list = unsafe { kariri_list_grow(list, INT) };
            assert_eq!(header(list).room, room);
            assert_eq!(items(list), [0, 1, 2]);
        }
        // SAFETY: as above.
        let list = unsafe { kariri_list_grow(kariri_list_new(0, INT), INT) };
        assert_eq!(header(list).room, FIRST_ROOM);
    }

    #[test]
    fn a_block_that_cannot_exist_has_no_layout() {
        assert!(layout(usize::MAX, 2).is_none());
        assert!(layout(usize::MAX, 1).is_none());
        assert!(layout(usize::MAX / 2, 1).is_none());
        assert_eq!(layout(2, 8).map(|layout| layout.size()), Some(40));
    }
}
