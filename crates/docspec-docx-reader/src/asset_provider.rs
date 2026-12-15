//! Per-asset handle for DOCX embedded images.

use std::{
    borrow::Cow,
    cell::RefCell,
    io::{self, Write},
    rc::Rc,
};

use docspec_core::AssetHandle;

use crate::content_types::ContentTypes;
use docspec_zip::ReadSeek;

/// Resolves a single embedded asset from a shared DOCX ZIP archive.
pub struct DocxAssetHandle {
    archive: Rc<RefCell<zip::ZipArchive<Box<dyn ReadSeek + 'static>>>>,
    content_types: Rc<ContentTypes>,
    asset_id: String,
}

impl core::fmt::Debug for DocxAssetHandle {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("DocxAssetHandle")
            .field("asset_id", &self.asset_id)
            .finish_non_exhaustive()
    }
}

impl DocxAssetHandle {
    pub(crate) fn new(
        archive: Rc<RefCell<zip::ZipArchive<Box<dyn ReadSeek + 'static>>>>,
        content_types: Rc<ContentTypes>,
        asset_id: String,
    ) -> Self {
        Self {
            archive,
            content_types,
            asset_id,
        }
    }
}

impl AssetHandle for DocxAssetHandle {
    fn content_type(&self) -> Option<Cow<'_, str>> {
        self.asset_id
            .strip_prefix("zip://")
            .and_then(|p| self.content_types.lookup(p))
            .map(Cow::Borrowed)
    }

    fn stream_to(&self, writer: &mut dyn Write) -> io::Result<u64> {
        let path = self
            .asset_id
            .strip_prefix("zip://")
            .ok_or_else(|| io::Error::other(format!("not a zip:// asset_id: {}", self.asset_id)))?;
        let mut archive = self
            .archive
            .try_borrow_mut()
            .map_err(|_e| io::Error::other("docx archive is already in use"))?;
        let mut entry = archive
            .by_name(path)
            .map_err(|e| io::Error::other(format!("zip by_name({path}): {e}")))?;
        io::copy(&mut entry, writer)
    }

    fn asset_id(&self) -> &str {
        &self.asset_id
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    /// A writer that streams the same asset again from inside `write`.
    struct Reentrant<'a>(&'a DocxAssetHandle, Option<io::Error>);

    impl Write for Reentrant<'_> {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.1 = self.0.stream_to(&mut io::sink()).err();
            Ok(buf.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn nested_stream_of_the_same_archive_is_an_error() {
        let bytes = docspec_test_utils::synth_docx_with_entries(&[(
            "word/media/a.png",
            zip::CompressionMethod::Stored,
            b"png",
        )]);
        let archive = docspec_zip::open_archive(io::Cursor::new(bytes)).unwrap();
        let handle = DocxAssetHandle::new(
            Rc::new(RefCell::new(archive)),
            Rc::new(ContentTypes::default()),
            "zip://word/media/a.png".to_owned(),
        );
        let mut writer = Reentrant(&handle, None);
        assert_eq!(handle.stream_to(&mut writer).unwrap(), 3);
        assert_eq!(
            writer.1.map(|error| error.to_string()),
            Some("docx archive is already in use".to_owned())
        );
    }
}
