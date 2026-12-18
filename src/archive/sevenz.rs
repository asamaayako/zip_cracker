use std::fs::File;
use std::io::{Seek, SeekFrom};

use super::common::{get_extension, is_infer_supported, verify_content};
use super::{ArchiveHandler, PasswordTester, TargetFile};

pub struct SevenZHandler;

/// 一个线程私有的 7z 验证器：目录只解析一次，文件句柄只打开一次
struct SevenZTester {
    archive: sevenz_rust::Archive,
    file: File,
    target_name: String,
    target_extension: String,
}

impl PasswordTester for SevenZTester {
    fn try_password(&mut self, password: &str) -> bool {
        let mut source = &self.file;
        if source.seek(SeekFrom::Start(0)).is_err() {
            return false;
        }

        let target_name = self.target_name.clone();
        let target_extension = self.target_extension.clone();
        let mut found = false;

        // 复用已解析的目录，每次只重建解码栈
        let mut reader =
            sevenz_rust::SevenZReader::from_archive(self.archive.clone(), source, password.into());

        let result = reader.for_each_entries(|entry, input| {
            if entry.is_directory() {
                return Ok(true);
            }
            if entry.name() == target_name {
                let mut buffer = [0u8; 8192];
                if let Ok(bytes_read) = input.read(&mut buffer)
                    && bytes_read > 0
                    && verify_content(&buffer[..bytes_read], &target_extension)
                {
                    found = true;
                }
                return Ok(false);
            }
            Ok(true)
        });

        result.is_ok() && found
    }
}

impl ArchiveHandler for SevenZHandler {
    fn detect_target(&self, path: &str) -> Option<TargetFile> {
        let mut file = File::open(path).ok()?;
        let len = file.metadata().ok()?.len();
        let archive = sevenz_rust::Archive::read(&mut file, len, &[]).ok()?;

        // 收集所有可识别魔数的文件，选择最小的一个
        // 7z 解压时即使跳过写入，固实压缩仍需处理前面的数据
        // 选择最小文件可以减少验证时读取的数据量
        let mut candidates: Vec<(usize, String, String, u64)> = Vec::new();

        for (i, entry) in archive.files.iter().enumerate() {
            if entry.is_directory() {
                continue;
            }

            let name = entry.name();
            if let Some(ext) = get_extension(name)
                && is_infer_supported(&ext)
            {
                candidates.push((i, name.to_string(), ext, entry.size()));
            }
        }

        // 按文件大小排序，选择最小的
        candidates.sort_by_key(|(_, _, _, size)| *size);

        candidates
            .into_iter()
            .next()
            .map(|(index, name, extension, _)| TargetFile {
                index,
                name,
                extension,
            })
    }

    fn file_count(&self, path: &str) -> Result<usize, String> {
        let mut file = File::open(path).map_err(|_| "无法打开 7z 文件")?;
        let len = file.metadata().map_err(|_| "无法获取文件大小")?.len();
        let archive = sevenz_rust::Archive::read(&mut file, len, &[])
            .map_err(|_| "无法解析 7z 文件（可能已加密）")?;
        Ok(archive.files.len())
    }

    fn open_tester(
        &self,
        path: &str,
        target: &TargetFile,
    ) -> Result<Box<dyn PasswordTester>, String> {
        let mut file = File::open(path).map_err(|e| format!("无法打开 7z 文件: {e}"))?;
        let len = file
            .metadata()
            .map_err(|e| format!("无法获取文件大小: {e}"))?
            .len();
        let archive = sevenz_rust::Archive::read(&mut file, len, &[])
            .map_err(|e| format!("无法解析 7z 文件: {e}"))?;
        Ok(Box::new(SevenZTester {
            archive,
            file,
            target_name: target.name.clone(),
            target_extension: target.extension.clone(),
        }))
    }

    fn format_name(&self) -> &'static str {
        "7z"
    }
}
