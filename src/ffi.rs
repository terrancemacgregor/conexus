#![allow(clippy::not_unsafe_ptr_arg_deref)]

use std::ffi::{CStr, CString};
use std::os::raw::c_char;
use std::path::PathBuf;

use crate::models::{LIFECYCLE_DRAFT_ID, TYPE_TERMS_LIST};
use crate::store::Conexus;

#[no_mangle]
pub extern "C" fn conexus_open(path: *const c_char) -> *mut Conexus {
    let path = unsafe {
        if path.is_null() {
            None
        } else {
            CStr::from_ptr(path).to_str().ok().map(PathBuf::from)
        }
    };
    let opened = match path {
        Some(p) => Conexus::open_path(p),
        None => Conexus::open_default(),
    };
    match opened.and_then(|c| {
        c.seed_lookups()?;
        Ok(c)
    }) {
        Ok(c) => Box::into_raw(Box::new(c)),
        Err(_) => std::ptr::null_mut(),
    }
}

#[no_mangle]
pub extern "C" fn conexus_free(ptr: *mut Conexus) {
    if !ptr.is_null() {
        unsafe {
            drop(Box::from_raw(ptr));
        }
    }
}

#[no_mangle]
pub extern "C" fn conexus_create_terms_list(
    ptr: *mut Conexus,
    name: *const c_char,
) -> *mut c_char {
    if ptr.is_null() || name.is_null() {
        return std::ptr::null_mut();
    }
    let conexus = unsafe { &mut *ptr };
    let name = unsafe { CStr::from_ptr(name) };
    let Ok(name) = name.to_str() else {
        return std::ptr::null_mut();
    };
    match conexus.create_system(name, "", TYPE_TERMS_LIST, "en", LIFECYCLE_DRAFT_ID, None) {
        Ok(system) => CString::new(system.id).unwrap().into_raw(),
        Err(_) => std::ptr::null_mut(),
    }
}

#[no_mangle]
pub extern "C" fn conexus_create_term(
    ptr: *mut Conexus,
    system_id: *const c_char,
    word: *const c_char,
    definition: *const c_char,
) -> *mut c_char {
    if ptr.is_null() || system_id.is_null() || word.is_null() || definition.is_null() {
        return std::ptr::null_mut();
    }
    let conexus = unsafe { &mut *ptr };
    let system_id = unsafe { CStr::from_ptr(system_id) }.to_str().ok();
    let word = unsafe { CStr::from_ptr(word) }.to_str().ok();
    let definition = unsafe { CStr::from_ptr(definition) }.to_str().ok();
    let (Some(system_id), Some(word), Some(definition)) = (system_id, word, definition) else {
        return std::ptr::null_mut();
    };
    match conexus.create_term(system_id, word, definition, LIFECYCLE_DRAFT_ID, None) {
        Ok(term) => CString::new(term.id).unwrap().into_raw(),
        Err(_) => std::ptr::null_mut(),
    }
}

#[no_mangle]
pub extern "C" fn conexus_lookup(
    ptr: *mut Conexus,
    system_id: *const c_char,
    word: *const c_char,
) -> *mut c_char {
    if ptr.is_null() || system_id.is_null() || word.is_null() {
        return std::ptr::null_mut();
    }
    let conexus = unsafe { &*ptr };
    let system_id = unsafe { CStr::from_ptr(system_id) }.to_str().ok();
    let word = unsafe { CStr::from_ptr(word) }.to_str().ok();
    let (Some(system_id), Some(word)) = (system_id, word) else {
        return std::ptr::null_mut();
    };
    match conexus.get_term_by_word(system_id, word) {
        Ok(term) => CString::new(term.definition).unwrap().into_raw(),
        Err(_) => std::ptr::null_mut(),
    }
}

#[no_mangle]
pub extern "C" fn conexus_string_free(ptr: *mut c_char) {
    if !ptr.is_null() {
        unsafe {
            drop(CString::from_raw(ptr));
        }
    }
}
