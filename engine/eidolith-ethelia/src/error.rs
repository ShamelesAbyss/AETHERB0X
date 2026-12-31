//! Typed error reporting for Operation Ethelia serialization, asset validation,
//! PNG decoding, and ecological APIs.

use std::error::Error;
use std::fmt;
use std::io;

/// Typed error returned by fallible Operation Ethelia APIs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EtheliaError {
    InvalidMagic { expected: [u8; 4], actual: [u8; 4] },
    UnsupportedVersion { expected: u16, actual: u16 },
    InvalidLength { expected: usize, actual: usize },
    ChecksumMismatch { expected: u32, actual: u32 },
    InvalidDiscriminant { field: &'static str, value: u8 },
    InvalidGeneValue { index: usize, detail: String },
    InvalidParameter { field: &'static str, detail: String },
    InvalidPng(String),
    ResourceLimitExceeded { resource: &'static str, actual: usize, limit: usize },
    InvalidPackage(String),
    Io(String),
}

impl fmt::Display for EtheliaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidMagic { expected, actual } => {
                write!(f, "invalid magic: expected {expected:?}, got {actual:?}")
            }
            Self::UnsupportedVersion { expected, actual } => {
                write!(f, "unsupported version: expected {expected}, got {actual}")
            }
            Self::InvalidLength { expected, actual } => {
                write!(f, "invalid length: expected {expected} bytes, got {actual} bytes")
            }
            Self::ChecksumMismatch { expected, actual } => {
                write!(f, "CRC-32 checksum mismatch: expected 0x{expected:08x}, got 0x{actual:08x}")
            }
            Self::InvalidDiscriminant { field, value } => {
                write!(f, "invalid discriminant for {field}: {value}")
            }
            Self::InvalidGeneValue { index, detail } => {
                write!(f, "invalid gene[{index}]: {detail}")
            }
            Self::InvalidParameter { field, detail } => {
                write!(f, "invalid parameter '{field}': {detail}")
            }
            Self::InvalidPng(msg) => write!(f, "invalid PNG: {msg}"),
            Self::ResourceLimitExceeded { resource, actual, limit } => {
                write!(f, "resource limit exceeded for {resource}: {actual} > {limit}")
            }
            Self::InvalidPackage(msg) => write!(f, "invalid creature package: {msg}"),
            Self::Io(msg) => write!(f, "I/O error: {msg}"),
        }
    }
}

impl Error for EtheliaError {}

impl From<io::Error> for EtheliaError {
    fn from(err: io::Error) -> Self {
        Self::Io(err.to_string())
    }
}
