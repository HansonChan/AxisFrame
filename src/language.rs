// egui builds the UI on a single thread. Set the locale for each studio frame.
// Stored IDs and serialized material values do not depend on these labels.
use std::cell::Cell;
thread_local! {static ENGLISH:Cell<bool>=const{Cell::new(false)};}
pub fn set(value: bool) {
    ENGLISH.set(value);
}
pub fn english() -> bool {
    ENGLISH.get()
}
macro_rules! tr {
    ($zh:literal,$en:literal) => {
        if crate::language::english() { $en } else { $zh }
    };
}
macro_rules! tr_format{
    ($zh:literal,$en:literal $(,$arg:expr)* $(,)?)=>{if crate::language::english(){format!($en $(,$arg)*)}else{format!($zh $(,$arg)*)}};
}
