//! Writes what lists need outside the functions of the program.
//!
//! A list is the address of a block with three numbers, which are whether more
//! than one place can hold it, how many items it has and how many fit, and then
//! the items. Copying a list only marks the block as shared, and a change to a
//! shared block goes to a copy of it. The runtime has the same block in
//! `runtime/src/list.rs`.

use super::records::same_name;
use super::type_name;
use crate::ir::Type;

/// What every list uses. `%bytes` is the size of an item, and `%share` is the
/// function that marks the lists in an item, or null.
pub const DEFINITIONS: &str = "
declare ptr @kariri_list_new(i64, i64)
declare ptr @kariri_list_range(i64, i64)
declare ptr @kariri_list_copy(ptr, i64, ptr)
declare ptr @kariri_list_grow(ptr, i64)
declare ptr @kariri_list_join(ptr, ptr, i64, ptr)
declare zeroext i1 @kariri_list_equal(ptr, ptr, i64, ptr)
declare void @kariri_stop_outside(i64, i64, i64, i64) cold noreturn

define internal void @share.list(ptr %place) {
  %list = load ptr, ptr %place
  store i64 1, ptr %list
  ret void
}

define internal ptr @own(ptr %place, i64 %bytes, ptr %share) {
start:
  %list = load ptr, ptr %place
  %shared = load i64, ptr %list
  %is_shared = icmp ne i64 %shared, 0
  br i1 %is_shared, label %copy, label %done
copy:
  %new = call ptr @kariri_list_copy(ptr %list, i64 %bytes, ptr %share)
  store ptr %new, ptr %place
  br label %done
done:
  %own = phi ptr [ %list, %start ], [ %new, %copy ]
  ret ptr %own
}

define internal ptr @push(ptr %place, i64 %bytes, ptr %share) {
start:
  %list = call ptr @own(ptr %place, i64 %bytes, ptr %share)
  %length.at = getelementptr inbounds i64, ptr %list, i64 1
  %length = load i64, ptr %length.at
  %room.at = getelementptr inbounds i64, ptr %list, i64 2
  %room = load i64, ptr %room.at
  %is_full = icmp eq i64 %length, %room
  br i1 %is_full, label %grow, label %add
grow:
  %new = call ptr @kariri_list_grow(ptr %list, i64 %bytes)
  store ptr %new, ptr %place
  br label %add
add:
  %larger = phi ptr [ %list, %start ], [ %new, %grow ]
  %more.at = getelementptr inbounds i64, ptr %larger, i64 1
  %more = add i64 %length, 1
  store i64 %more, ptr %more.at
  %items = getelementptr inbounds i8, ptr %larger, i64 24
  %used = mul i64 %length, %bytes
  %item = getelementptr inbounds i8, ptr %items, i64 %used
  ret ptr %item
}
";

/// Gives the functions that compare two lists of each kind, and two places
/// with one.
pub fn definitions(lists: &[Type]) -> String {
    let each = lists.iter().enumerate().map(|(at, item)| {
        format!(
            "\ndefine internal zeroext i1 @equal.l{at}(ptr %a, ptr %b) {{\n  \
             %same = call zeroext i1 @kariri_list_equal(\
             ptr %a, ptr %b, i64 {}, ptr {})\n  \
             ret i1 %same\n}}\n\n\
             define internal zeroext i1 @same.l{at}(ptr %a.at, ptr %b.at) {{\n  \
             %a = load ptr, ptr %a.at\n  \
             %b = load ptr, ptr %b.at\n  \
             %same = call zeroext i1 @equal.l{at}(ptr %a, ptr %b)\n  \
             ret i1 %same\n}}\n",
            bytes(*item),
            same_name(*item),
        )
    });
    each.collect()
}

/// The bytes that a value takes in a list or in a record.
pub fn bytes(ty: Type) -> String {
    let name = type_name(ty);
    format!("ptrtoint (ptr getelementptr ({name}, ptr null, i32 1) to i64)")
}
