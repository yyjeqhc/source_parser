use anyhow::{Context, Result};
use clap::{Arg, Command};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use walkdir::WalkDir;

/// 表示一个RPM spec文件的信息
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpecInfo {
    /// spec文件名称
    pub name: String,
    /// spec文件路径
    pub file_path: String,
    /// 包名称
    pub package_name: String,
    /// 版本号
    pub version: String,
    /// 源码下载链接列表
    pub sources: Vec<String>,
}

/// 所有链接的汇总信息
#[derive(Debug, Serialize, Deserialize)]
pub struct AllLinksInfo {
    /// 所有源码链接
    pub all_sources: Vec<String>,
    /// 链接到spec文件的映射
    pub link_to_spec: HashMap<String, String>,
}

/// RPM spec文件解析器
pub struct SpecParser {
    source_regex: Regex,
    name_regex: Regex,
    version_regex: Regex,
    url_regex: Regex,
    define_regex: Regex,
}

impl SpecParser {
    pub fn new() -> Result<Self> {
        Ok(SpecParser {
            source_regex: Regex::new(r"^Source\d*:\s*(.+)")?,
            name_regex: Regex::new(r"^Name:\s*(.+)")?,
            version_regex: Regex::new(r"^Version:\s*(.+)")?,
            url_regex: Regex::new(r"^URL:\s*(.+)")?,
            define_regex: Regex::new(r"^%define\s+(\w+)\s+(.+)")?,
        })
    }

    /// 解析单个spec文件
    pub fn parse_spec_file(&self, file_path: &Path) -> Result<SpecInfo> {
        let content = fs::read_to_string(file_path)
            .with_context(|| format!("无法读取文件: {}", file_path.display()))?;

        let mut spec_info = SpecInfo {
            name: file_path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string(),
            file_path: file_path.to_string_lossy().to_string(),
            package_name: String::new(),
            version: String::new(),
            sources: Vec::new(),
        };

        // 存储变量替换
        let mut variables = HashMap::new();
        let mut found_name = false;
        let mut found_version = false;

        for line in content.lines() {
            let line = line.trim();
            
            // 跳过注释和空行
            if line.starts_with('#') || line.is_empty() {
                continue;
            }

            // 解析Name字段
            if let Some(captures) = self.name_regex.captures(line) {
                let name = captures[1].trim().to_string();
                spec_info.package_name = name.clone();
                variables.insert("name".to_string(), name);
                found_name = true;
                continue;
            }

            // 解析Version字段
            if let Some(captures) = self.version_regex.captures(line) {
                let version = captures[1].trim().to_string();
                spec_info.version = version.clone();
                variables.insert("version".to_string(), version);
                found_version = true;
                continue;
            }

            // 解析URL字段
            if let Some(captures) = self.url_regex.captures(line) {
                let url = captures[1].trim().to_string();
                variables.insert("url".to_string(), url);
                continue;
            }

            // 解析%define指令
            if let Some(captures) = self.define_regex.captures(line) {
                let var_name = captures[1].trim().to_string();
                let var_value = captures[2].trim().to_string();
                variables.insert(var_name, var_value);
                continue;
            }

            // 解析其他常见变量（如srcname, tar_name等）
            if line.starts_with("srcname:") || line.starts_with("%global srcname") {
                if let Some(value) = line.split_whitespace().nth(2) {
                    variables.insert("srcname".to_string(), value.to_string());
                }
                continue;
            }

            // 解析Source字段
            if let Some(captures) = self.source_regex.captures(line) {
                let source = captures[1].trim().to_string();
                let expanded_source = self.expand_variables(&source, &variables);
                
                // 只添加有效的URL链接
                if self.is_valid_url(&expanded_source) {
                    spec_info.sources.push(expanded_source);
                }
                continue;
            }
        }

        // 验证必要字段是否存在
        if !found_name {
            anyhow::bail!("未找到Name字段");
        }
        if !found_version {
            anyhow::bail!("未找到Version字段");
        }
        if spec_info.sources.is_empty() {
            anyhow::bail!("未找到任何有效的URL源码链接");
        }

        Ok(spec_info)
    }

    /// 展开变量（支持多种变量格式）
    fn expand_variables(&self, text: &str, variables: &HashMap<String, String>) -> String {
        let mut result = text.to_string();
        
        // 替换 %{variable} 格式的变量
        for (key, value) in variables {
            let pattern = format!("%{{{}}}", key);
            result = result.replace(&pattern, value);
        }
        
        // 处理常见的预定义变量，使用已知变量或空字符串
        let empty_string = String::new();
        let name = variables.get("name").unwrap_or(&empty_string);
        let version = variables.get("version").unwrap_or(&empty_string);
        
        result = result.replace("%{name}", name);
        result = result.replace("%{version}", version);
        result = result.replace("%{srcname}", variables.get("srcname").unwrap_or(name));
        result = result.replace("%{tar_name}", variables.get("tar_name").unwrap_or(name));
        result = result.replace("%{tarname}", variables.get("tarname").unwrap_or(name));
        result = result.replace("%{_name}", variables.get("_name").unwrap_or(name));
        
        // 处理URL变量
        if let Some(url) = variables.get("url") {
            result = result.replace("%{url}", url);
        }
        
        // 处理其他常见变量
        result = result.replace("%{package_version}", variables.get("package_version").unwrap_or(version));
        result = result.replace("%{baseversion}", variables.get("baseversion").unwrap_or(version));
        result = result.replace("%{patchlevel}", variables.get("patchlevel").unwrap_or(&empty_string));
        result = result.replace("%{unversion}", variables.get("unversion").unwrap_or(&empty_string));
        result = result.replace("%{version_encoded}", variables.get("version_encoded").unwrap_or(&empty_string));
        result = result.replace("%{xyz_version}", variables.get("xyz_version").unwrap_or(&empty_string));
        result = result.replace("%{d_version}", variables.get("d_version").unwrap_or(&empty_string));
        result = result.replace("%{src_version}", variables.get("src_version").unwrap_or(&empty_string));
        result = result.replace("%{pkg_version}", variables.get("pkg_version").unwrap_or(&empty_string));
        result = result.replace("%{download_version}", variables.get("download_version").unwrap_or(&empty_string));
        result = result.replace("%{doc_version}", variables.get("doc_version").unwrap_or(&empty_string));
        result = result.replace("%{year}", variables.get("year").unwrap_or(&empty_string));
        result = result.replace("%{snap_release}", variables.get("snap_release").unwrap_or(&empty_string));
        result = result.replace("%{version_date}", variables.get("version_date").unwrap_or(&empty_string));
        result = result.replace("%{compileall2_version}", variables.get("compileall2_version").unwrap_or(&empty_string));
        result = result.replace("%{pathfix_version}", variables.get("pathfix_version").unwrap_or(&empty_string));
        
        result
    }

    /// 检查是否为有效的URL
    fn is_valid_url(&self, text: &str) -> bool {
        text.starts_with("http://") || text.starts_with("https://") || text.starts_with("ftp://")
    }

    /// 递归解析文件夹中的所有spec文件
    pub fn parse_directory(&self, dir_path: &Path) -> Result<Vec<SpecInfo>> {
        let mut specs = Vec::new();
        let mut failed_files = Vec::new();

        for entry in WalkDir::new(dir_path) {
            let entry = entry?;
            let path = entry.path();

            if path.is_file() && path.extension().map_or(false, |ext| ext == "spec") {
                match self.parse_spec_file(path) {
                    Ok(spec_info) => {
                        println!("✓ 解析成功: {}", path.display());
                        specs.push(spec_info);
                    }
                    Err(e) => {
                        let full_path = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
                        eprintln!("✗ 解析失败 {}: {}", full_path.display(), e);
                        failed_files.push(full_path.display().to_string());
                    }
                }
            }
        }

        // 如果有解析失败的文件，输出汇总信息
        if !failed_files.is_empty() {
            eprintln!("\n⚠️  解析失败的文件列表:");
            for failed_file in &failed_files {
                eprintln!("   - {}", failed_file);
            }
            eprintln!("   总计: {} 个文件解析失败", failed_files.len());
        }

        Ok(specs)
    }

    /// 生成所有链接的汇总信息
    pub fn generate_all_links(&self, specs: &[SpecInfo]) -> AllLinksInfo {
        let mut all_sources = Vec::new();
        let mut link_to_spec = HashMap::new();

        for spec in specs {
            // 收集源码链接
            for source in &spec.sources {
                all_sources.push(source.clone());
                link_to_spec.insert(source.clone(), spec.name.clone());
            }
        }

        // 去重
        all_sources.sort();
        all_sources.dedup();

        AllLinksInfo {
            all_sources,
            link_to_spec,
        }
    }

    /// 保存结果到文件
    pub fn save_results(&self, specs: &[SpecInfo], output_dir: &Path) -> Result<()> {
        // 创建输出目录
        fs::create_dir_all(output_dir)?;

        // 为每个spec文件生成单独的JSON文件
        for spec in specs {
            let filename = format!("{}.json", spec.package_name);
            let file_path = output_dir.join(filename);
            let json_content = serde_json::to_string_pretty(spec)?;
            fs::write(&file_path, json_content)
                .with_context(|| format!("无法写入文件: {}", file_path.display()))?;
        }

        // 生成所有链接的汇总文件
        let all_links = self.generate_all_links(specs);
        let all_links_path = output_dir.join("all_links.json");
        let all_links_json = serde_json::to_string_pretty(&all_links)?;
        fs::write(&all_links_path, all_links_json)?;

        // 生成纯链接列表文件（方便下载脚本使用）
        let sources_list_path = output_dir.join("sources.txt");
        let sources_content = all_links.all_sources.join("\n");
        fs::write(&sources_list_path, sources_content)?;

        println!("\n📊 解析统计:");
        println!("  - 解析的spec文件数量: {}", specs.len());
        println!("  - 源码链接总数: {}", all_links.all_sources.len());
        println!("\n📁 输出文件:");
        println!("  - 单个spec信息: {}/[package_name].json", output_dir.display());
        println!("  - 所有链接汇总: {}", all_links_path.display());
        println!("  - 源码链接列表: {}", sources_list_path.display());

        Ok(())
    }
}

fn main() -> Result<()> {
    let matches = Command::new("source_parser")
        .version("0.1.0")
        .author("openRuyi")
        .about("RPM spec文件源码链接解析工具")
        .arg(
            Arg::new("input")
                .short('i')
                .long("input")
                .value_name("FILE_OR_DIR")
                .help("输入的spec文件或包含spec文件的目录")
                .required(true),
        )
        .arg(
            Arg::new("output")
                .short('o')
                .long("output")
                .value_name("OUTPUT_DIR")
                .help("输出目录")
                .default_value("./output"),
        )
        .get_matches();

    let input_path = Path::new(matches.get_one::<String>("input").unwrap());
    let output_path = Path::new(matches.get_one::<String>("output").unwrap());

    let parser = SpecParser::new()?;

    println!("🚀 开始解析RPM spec文件...");

    let specs = if input_path.is_file() {
        // 处理单个文件
        if input_path.extension().map_or(false, |ext| ext == "spec") {
            match parser.parse_spec_file(input_path) {
                Ok(spec_info) => {
                    println!("✓ 解析成功: {}", input_path.display());
                    vec![spec_info]
                }
                Err(e) => {
                    let full_path = input_path.canonicalize().unwrap_or_else(|_| input_path.to_path_buf());
                    eprintln!("✗ 解析失败 {}: {}", full_path.display(), e);
                    anyhow::bail!("无法解析spec文件: {}", full_path.display());
                }
            }
        } else {
            anyhow::bail!("输入文件必须是.spec文件");
        }
    } else if input_path.is_dir() {
        // 处理目录
        parser.parse_directory(input_path)?
    } else {
        anyhow::bail!("输入路径不存在: {}", input_path.display());
    };

    if specs.is_empty() {
        println!("⚠️  未找到任何spec文件");
        return Ok(());
    }

    // 保存结果
    parser.save_results(&specs, output_path)?;

    println!("\n✅ 解析完成!");

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    #[test]
    fn test_parse_autoconf_spec() -> Result<()> {
        let parser = SpecParser::new()?;
        let spec_content = r#"
Name:           autoconf
Version:        2.72
Release:        0
Summary:        A GNU Tool for Automatically Configuring Source Code
License:        GPL-3.0-or-later
URL:            https://www.gnu.org/software/autoconf
Source0:        https://ftpmirror.gnu.org/gnu/autoconf/autoconf-%{version}.tar.xz
Source1:        https://ftpmirror.gnu.org/gnu/autoconf/autoconf-%{version}.tar.xz.sig
Patch0:         autoreconf-ltdl.diff
"#;

        let temp_dir = TempDir::new()?;
        let spec_file = temp_dir.path().join("autoconf.spec");
        fs::write(&spec_file, spec_content)?;

        let spec_info = parser.parse_spec_file(&spec_file)?;

        assert_eq!(spec_info.package_name, "autoconf");
        assert_eq!(spec_info.version, "2.72");
        assert_eq!(spec_info.sources.len(), 2);
        assert_eq!(spec_info.sources[0], "https://ftpmirror.gnu.org/gnu/autoconf/autoconf-2.72.tar.xz");

        Ok(())
    }
}
