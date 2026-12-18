pub mod common;
mod sevenz;
mod zip;

pub use self::sevenz::SevenZHandler;
pub use self::zip::ZipHandler;

use std::path::Path;

/// 压缩包格式
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArchiveFormat {
    Zip,
    SevenZ,
}

impl ArchiveFormat {
    /// 从文件路径自动检测格式
    #[must_use]
    pub fn detect(path: &str) -> Option<Self> {
        let path = Path::new(path);
        let ext = path.extension()?.to_str()?.to_lowercase();

        match ext.as_str() {
            "zip" => Some(Self::Zip),
            "7z" => Some(Self::SevenZ),
            _ => None,
        }
    }
}

/// 目标文件信息
#[derive(Debug, Clone)]
pub struct TargetFile {
    pub index: usize,
    pub name: String,
    pub extension: String,
}

/// 工作线程私有的密码验证器
///
/// 压缩包的打开和目录解析在创建时只做一次，之后每个候选密码
/// 只做解密与内容校验，不再重新打开文件。
pub trait PasswordTester: Send {
    fn try_password(&mut self, password: &str) -> bool;
}

/// 压缩包处理器 trait
pub trait ArchiveHandler: Send + Sync {
    /// 检测压缩包中的目标文件
    fn detect_target(&self, path: &str) -> Option<TargetFile>;

    /// 获取文件数量
    fn file_count(&self, path: &str) -> Result<usize, String>;

    /// 为当前工作线程创建验证器（每个线程只调用一次）
    fn open_tester(
        &self,
        path: &str,
        target: &TargetFile,
    ) -> Result<Box<dyn PasswordTester>, String>;

    /// 格式名称
    fn format_name(&self) -> &'static str;
}

/// 获取对应格式的处理器
#[must_use]
pub fn get_handler(format: ArchiveFormat) -> Box<dyn ArchiveHandler> {
    match format {
        ArchiveFormat::Zip => Box::new(ZipHandler),
        ArchiveFormat::SevenZ => Box::new(SevenZHandler),
    }
}
