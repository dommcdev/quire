//! Legacy Word 97-2003 binary documents.
use quire_model::Document;
use crate::Error;

pub fn read(_bytes: &[u8]) -> Result<Document, Error> {
    Err(Error::Unsupported("DOC".into()))
}
