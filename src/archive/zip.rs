use std::fs::File;
use std::io::Read;
use zip::ZipArchive;

use super::{ArchiveHandler, PasswordTester, TargetFile};
use crate::archive::common::{get_extension, is_infer_supported};

pub struct ZipHandler;

/// 一个线程私有的 ZIP 验证器：归档只打开、解析一次
struct ZipTester {
    archive: ZipArchive<File>,
    target_index: usize,
    target_extension: String,
}

impl PasswordTester for ZipTester {
    fn try_password(&mut self, password: &str) -> bool {
        let result = self
            .archive
            .by_index_decrypt(self.target_index, password.as_bytes());
        match result {
            Ok(mut file) => {
                let mut buffer = [0u8; 8192];
                let Ok(bytes_read) = file.read(&mut buffer) else {
                    return false;
                };
                if bytes_read == 0 {
                    return false;
                }
                infer::get(&buffer[..bytes_read])
                    .is_some_and(|kind| kind.extension() == self.target_extension.as_str())
            }
            Err(_) => false,
        }
    }
}

impl ArchiveHandler for ZipHandler {
    fn detect_target(&self, path: &str) -> Option<TargetFile> {
        let file = File::open(path).ok()?;
        let archive = ZipArchive::new(file).ok()?;

        for i in 0..archive.len() {
            let name = archive.name_for_index(i)?;

            // 跳过目录
            if name.ends_with('/') {
                continue;
            }

            let name_owned = name.to_string();
            if let Some(ext) = get_extension(&name_owned)
                && is_infer_supported(&ext)
            {
                return Some(TargetFile {
                    index: i,
                    name: name_owned,
                    extension: ext,
                });
            }
        }
        None
    }

    fn file_count(&self, path: &str) -> Result<usize, String> {
        let file = File::open(path).map_err(|_| "无法打开 ZIP 文件")?;
        let archive = ZipArchive::new(file).map_err(|_| "无法解析 ZIP 文件")?;
        Ok(archive.len())
    }

    fn open_tester(
        &self,
        path: &str,
        target: &TargetFile,
    ) -> Result<Box<dyn PasswordTester>, String> {
        let file = File::open(path).map_err(|e| format!("无法打开 ZIP 文件: {e}"))?;
        let archive = ZipArchive::new(file).map_err(|e| format!("无法解析 ZIP 文件: {e}"))?;
        Ok(Box::new(ZipTester {
            archive,
            target_index: target.index,
            target_extension: target.extension.clone(),
        }))
    }

    fn format_name(&self) -> &'static str {
        "ZIP"
    }
}
