//! ODT (OpenDocument Text).
use quire_model::Document;
use crate::Error;

pub fn read(_bytes: &[u8]) -> Result<Document, Error> {
    Err(Error::Unsupported("ODT".into()))
}

pub fn write(_doc: &Document) -> Result<Vec<u8>, Error> {
    Err(Error::Unsupported("ODT".into()))
}
