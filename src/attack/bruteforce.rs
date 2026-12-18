use rayon::prelude::*;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use crate::archive::{ArchiveHandler, TargetFile};
use crate::charset::{get_combined_charset, index_to_password};
use crate::cli::Charset;

/// 暴力破解结果
pub struct BruteforceResult {
    pub password: Option<String>,
    pub total_tested: u64,
    pub elapsed_secs: f64,
}

/// 暴力破解参数
pub struct BruteforceParams<'a> {
    pub archive_path: &'a str,
    pub charsets: &'a [Charset],
    pub min_len: u32,
    pub max_len: u32,
    pub target: &'a TargetFile,
    pub file_count: usize,
    pub handler: &'a dyn ArchiveHandler,
}

/// 执行暴力破解攻击
#[must_use]
pub fn bruteforce_attack(params: &BruteforceParams) -> BruteforceResult {
    let num_cpus = num_cpus::get();
    let (charset_name, chars) = get_combined_charset(params.charsets);

    println!(
        "=== {} 密码暴力破解器 (Rust 多线程版) ===",
        params.handler.format_name()
    );
    println!("目标文件: {}", params.archive_path);
    println!("CPU 核心数: {num_cpus}");
    println!("字符集: {} ({}字符)", charset_name, chars.len());

    if params.min_len == params.max_len {
        println!("密码长度: {}", params.min_len);
        let total_combinations = (chars.len() as u64).pow(params.min_len);
        println!(
            "密码空间: {}^{} = {} 组合",
            chars.len(),
            params.min_len,
            total_combinations
        );
    } else {
        println!(
            "密码长度: {} ~ {} (递增模式)",
            params.min_len, params.max_len
        );
        let total_combinations: u64 = (params.min_len..=params.max_len)
            .map(|len| (chars.len() as u64).pow(len))
            .sum();
        println!(
            "密码空间: {} 组合 (长度{}到{}的总和)",
            total_combinations, params.min_len, params.max_len
        );
    }
    println!();

    println!(
        "检测到目标文件: {} (索引 {})",
        params.target.name, params.target.index
    );
    println!("文件扩展名: .{}", params.target.extension);
    println!("验证方式: 使用 infer 库检测解密后内容是否匹配扩展名");
    println!();

    println!("压缩包包含 {} 个文件", params.file_count);
    println!();
    println!("开始破解...");

    let found = Arc::new(AtomicBool::new(false));
    let start = Instant::now();
    let mut total_tested: u64 = 0;
    let mut result_password: Option<String> = None;

    // 从最小长度到最大长度逐一尝试
    for current_len in params.min_len..=params.max_len {
        if found.load(Ordering::Relaxed) {
            break;
        }

        if params.min_len != params.max_len {
            println!("尝试长度 {current_len} ...");
        }

        let total_combinations = (chars.len() as u64).pow(current_len);
        total_tested += total_combinations;

        // 使用索引并行搜索，零内存预分配；每个线程只打开一次压缩包
        let result = (0..total_combinations)
            .into_par_iter()
            .map_init(
                || {
                    params
                        .handler
                        .open_tester(params.archive_path, params.target)
                        .ok()
                },
                |tester, index| {
                    if found.load(Ordering::Relaxed) {
                        return None;
                    }
                    let tester = tester.as_mut()?;
                    let pwd = index_to_password(index, &chars, current_len as usize);
                    if tester.try_password(&pwd) {
                        found.store(true, Ordering::Relaxed);
                        return Some(index);
                    }
                    None
                },
            )
            .find_any(Option::is_some)
            .flatten();

        if let Some(index) = result {
            result_password = Some(index_to_password(index, &chars, current_len as usize));
            break;
        }
    }

    let elapsed = start.elapsed();

    BruteforceResult {
        password: result_password,
        total_tested,
        elapsed_secs: elapsed.as_secs_f64(),
    }
}
