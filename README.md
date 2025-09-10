# RPM Spec文件源码链接解析工具

这是一个用Rust编写的工具，用于自动化收集RPM spec文件中的源码下载链接。

## 功能特性

- 解析单个spec文件或递归解析目录中的所有spec文件
- 提取包名、版本号和源码下载链接
- 支持变量展开（如 `%{version}`）
- 生成结构化的JSON输出
- 生成纯文本链接列表，方便下载脚本使用
- 健壮的错误处理，详细报告解析失败的文件

## 安装

确保已安装Rust环境，然后编译项目：

```bash
cargo build --release
```

## 使用方法

### 基本用法

```bash
# 解析单个spec文件
./target/release/source_parser -i package.spec

# 解析目录中的所有spec文件
./target/release/source_parser -i /path/to/spec/directory

# 指定输出目录
./target/release/source_parser -i /path/to/spec/directory -o /path/to/output
```

### 命令行参数

- `-i, --input <FILE_OR_DIR>`: 输入的spec文件或包含spec文件的目录（必需）
- `-o, --output <OUTPUT_DIR>`: 输出目录（默认: `./output`）
- `-h, --help`: 显示帮助信息
- `-V, --version`: 显示版本信息

## 输出文件

工具会在输出目录中生成以下文件：

1. **`[package_name].json`**: 每个spec文件的详细信息
   ```json
   {
     "name": "autoconf.spec",
     "file_path": "autoconf.spec", 
     "package_name": "autoconf",
     "version": "2.72",
     "sources": [
       "https://ftpmirror.gnu.org/gnu/autoconf/autoconf-2.72.tar.xz",
       "https://ftpmirror.gnu.org/gnu/autoconf/autoconf-2.72.tar.xz.sig"
     ]
   }
   ```

2. **`all_links.json`**: 所有链接的汇总信息
   ```json
   {
     "all_sources": [
       "https://ftpmirror.gnu.org/gnu/autoconf/autoconf-2.72.tar.xz",
       "https://ftpmirror.gnu.org/gnu/autoconf/autoconf-2.72.tar.xz.sig"
     ],
     "link_to_spec": {
       "https://ftpmirror.gnu.org/gnu/autoconf/autoconf-2.72.tar.xz": "autoconf.spec"
     }
   }
   ```

3. **`sources.txt`**: 纯文本格式的源码链接列表
   ```
   https://ftpmirror.gnu.org/gnu/autoconf/autoconf-2.72.tar.xz
   https://ftpmirror.gnu.org/gnu/autoconf/autoconf-2.72.tar.xz.sig
   ```

## 数据结构

### SpecInfo
```rust
pub struct SpecInfo {
    pub name: String,           // spec文件名称
    pub file_path: String,      // spec文件路径
    pub package_name: String,   // 包名称
    pub version: String,        // 版本号
    pub sources: Vec<String>,   // 源码下载链接列表
}
```

### AllLinksInfo
```rust
pub struct AllLinksInfo {
    pub all_sources: Vec<String>,                    // 所有源码链接
    pub link_to_spec: HashMap<String, String>,       // 链接到spec文件的映射
}
```

## 解析规则

工具使用正则表达式来解析spec文件中的关键字段：

- `Name:` - 包名称
- `Version:` - 版本号
- `Source0:`, `Source1:`, `Source:` 等 - 源码链接

支持变量展开，目前支持 `%{version}` 变量。

## 错误处理

- 如果spec文件缺少必需字段（Name、Version、Source），会显示详细错误信息
- 在目录解析模式下，会继续处理其他文件，并在最后汇总所有解析失败的文件
- 所有错误都会显示完整的文件路径

## 示例

```bash
$ ./target/release/source_parser -i autoconf.spec -o ./output
🚀 开始解析RPM spec文件...
✓ 解析成功: autoconf.spec

📊 解析统计:
  - 解析的spec文件数量: 1
  - 源码链接总数: 2

📁 输出文件:
  - 单个spec信息: ./output/[package_name].json
  - 所有链接汇总: ./output/all_links.json
  - 源码链接列表: ./output/sources.txt

✅ 解析完成!
```

## 测试

运行单元测试：

```bash
cargo test
```

## 许可证

此项目使用与原项目相同的许可证。
