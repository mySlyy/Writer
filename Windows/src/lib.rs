//! Slyy Writer's portable part: the Markdown port, brands, the page as RTF, website colours, file text and the
//! haven.v1 messages. No Windows calls, so `cargo test` runs it with std on any machine; the app links it without.

#![cfg_attr(not(test), no_std)]

extern crate alloc;

pub mod brand;
pub mod haven;
pub mod json;
pub mod markdown;
pub mod rtf;
pub mod text;
pub mod web;
