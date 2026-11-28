//! 附件目录：只接受相对路径，防止越界读写宿主文件系统。

use std::path::{Path, PathBuf};

use uuid::Uuid;

use mistaka_core::{model::Attachment, ports::AttachmentStore, AppError, Result};

pub struct FsAttachmentStore {
    root: PathBuf,
}

impl FsAttachmentStore {
    pub fn new(data_dir: &Path) -> Result<Self> {
        let root = data_dir.join("blobs");
        std::fs::create_dir_all(&root)
            .map_err(|e| AppError::Io(format!("创建附件目录失败: {e}")))?;
        Ok(Self { root })
    }

    fn safe_path(&self, rel: &str) -> Result<PathBuf> {
        if rel.starts_with('/') || rel.contains("..") || rel.contains('\\') {
            return Err(AppError::Io("非法附件相对路径".into()));
        }
        Ok(self.root.join(rel))
    }
}

fn ext_for_mime(mime: &str) -> &'static str {
    match mime {
        "image/png" => "png",
        "image/jpeg" | "image/jpg" => "jpg",
        "image/webp" => "webp",
        "image/gif" => "gif",
        "image/bmp" => "bmp",
        "application/pdf" => "pdf",
        _ => "bin",
    }
}

impl AttachmentStore for FsAttachmentStore {
    fn save(&self, mime: &str, bytes: &[u8]) -> Result<Attachment> {
        let id = Uuid::new_v4();
        let rel_path = format!("{}.{}", id, ext_for_mime(mime));
        let path = self.safe_path(&rel_path)?;
        std::fs::write(&path, bytes).map_err(|e| AppError::Io(format!("写入附件失败: {e}")))?;
        Ok(Attachment {
            id,
            rel_path,
            mime: mime.to_string(),
        })
    }

    fn read(&self, rel_path: &str) -> Result<Vec<u8>> {
        let path = self.safe_path(rel_path)?;
        std::fs::read(&path).map_err(|e| AppError::Io(format!("读取附件失败: {e}")))
    }

    fn remove(&self, rel_path: &str) -> Result<()> {
        let path = self.safe_path(rel_path)?;
        match std::fs::remove_file(path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(AppError::Io(format!("删除附件失败: {e}"))),
        }
    }
}
