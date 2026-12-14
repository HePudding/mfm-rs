# mfm-rs

**实验性版本 · 0.1.0**

后续次版本可能调整公共 API。需要固定解析行为时，建议锁定版本，升级前查看[变更日志](CHANGELOG.md)。

[English](README.md) · [语法对照表](docs/design.md#syntax-map) · [兼容性报告](docs/compatibility.md) · [基准方法](docs/benchmarking.md)

mfm-rs 是一个纯 Rust 的 Misskey Flavored Markdown（MFM）解析库。它能保留帖子中的嵌套结构、函数参数和原文位置，也支持遍历、编辑、序列化与纯文本提取。核心只使用 Rust 标准库，禁止 `unsafe`，运行时无需 JavaScript 或 UI 框架。

语法以 [mfm-js 0.28.0](https://github.com/misskey-dev/mfm.js/tree/v0.28.0) 为基准，覆盖 20 种节点、完整模式、简易模式和规范化序列化。上游 0.29.0 在部分 Emoji 序列和复杂畸形输入的嵌套处理上有变化，[差分报告](docs/compatibility.md#upstream-changes) 给出了实测结果。

## 安装与运行

需要 Rust 1.86 或更高版本。在 `Cargo.toml` 中添加实验性版本依赖。

```toml
[dependencies]
mfm-rs = "=0.1.0"
```

直接从 Git 安装时，使用 `mfm-rs = { git = "https://github.com/HePudding/mfm-rs.git", tag = "v0.1.0" }`。

Rust 代码中的包名使用下划线。

```rust
use mfm_rs::{NodeKind, ParseError, parse, to_plain_text, to_string, walk};

fn main() -> Result<(), ParseError> {
    let input = "**你好** @ai！$[ruby 東京 とうきょう] :wave:";
    let nodes = parse(input)?;

    for node in walk(&nodes) {
        if let NodeKind::Mention { username, .. } = node.kind {
            assert_eq!(username, "ai");
            assert_eq!(node.span.slice(input), Some("@ai"));
        }
    }
    assert_eq!(to_plain_text(&nodes), "你好 @ai！東京 とうきょう :wave:");
    assert_eq!(to_string(&nodes), input);
    Ok(())
}
```

在项目目录运行 `cargo run --example inspect` 查看节点与原文位置，运行 `cargo run --example visitor` 查看子树过滤和原地修改。`cargo doc --no-deps --open` 可以打开本地 API 文档。

## 接口选择

| 需求 | 接口 |
| --- | --- |
| 解析完整帖子 | `parse(input)` |
| 只识别 Unicode Emoji、自定义 Emoji、`<plain>` 与文本 | `parse_simple(input)` |
| 为不同场景设置资源限制 | `Parser::default()` 及其配置方法 |
| 提取账号、标签或其他嵌套节点 | `walk(&nodes)` 返回深度优先的先序迭代器 |
| 记录层级或跳过特定子树 | 实现 `Visitor` 的 `enter`、`exit` 方法 |
| 先序编辑节点 | `visit_mut(&mut nodes, action)` |
| 序列化 MFM | `to_string(&nodes)`、`write_mfm(&mut buffer, &nodes)`，单节点支持 `Display` |
| 输出可读纯文本 | `to_plain_text(&nodes)`、`write_plain_text(&mut buffer, &nodes)` |

每个 `Node<'a>` 都包含原文范围 `span` 和类型化数据 `kind`。用 `match` 匹配 `NodeKind` 就能读取属性。只关心树结构时可使用 `children()` 和 `children_mut()`。

常见字符串直接借用传入的 `&str`。跨行引用需要去掉中间的 `> ` 前缀或规范化换行时，相关字段通过 `Cow<str>` 持有新文本。保留语法树期间，原始输入必须保持有效。

### 原文位置

`Span` 使用原始 UTF-8 字符串的字节下标，范围左闭右开。`node.span.slice(input)` 返回原文，包含该节点消费的标记和换行。中日韩文字、组合 Emoji 与 JavaScript 字符串下标的单位不同。

例如原文为 `> **一\r\n> 二**` 时，粗体内部文本节点的值是 `一\n二`，对应的原文范围覆盖 `一\r\n> 二`。编辑节点不会改写其来源位置。需要无损还原时应保留原文。

### 语法与输出

支持引用、搜索按钮、代码块、块级与行内公式、居中、粗体、小字、斜体、删除线、行内代码、远程与本地提及、标签、网址、静默链接、自定义与 Unicode Emoji、原样文本和嵌套函数。

- `$[ruby **東京** とうきょう]` 是名称为 `ruby` 的 `NodeKind::Fn`。子树完整保留粗体基文、分隔空格和读音。
- `$[spin.speed=2s,alternate x]` 的参数按顺序存储，`speed` 的值为 `Some("2s")`，开关 `alternate` 的值为 `None`。重复参数采用最后的值，原始拼写可从节点区间读取。
- 序列化遵循 mfm-js 的规范化规则。`***x***` 会变成 `$[tada x]`，`_x_` 会变成 `<i>x</i>`。规范化后再次解析时，部分嵌套写法可能产生不同的树。
- 纯文本保留链接标签、搜索词、注音读音、账号、标签、表情代码、独立网址、代码与公式。块级内容之间以换行分隔。

库不执行函数、不访问网址。输出字符串仍可能含有用户输入的标记。渲染方应按目标格式转义文本，并在访问网址前验证目标。

## 解析不可信输入

格式错误的语法通常按文本处理。遇到硬性资源上限时，解析返回 `ParseError` 并丢弃未完成的树。每次调用都使用独立预算，可重复使用同一个 `Parser`。

```rust
use mfm_rs::{ParseError, Parser};

let parser = Parser::default()
    .max_bytes(16_384)
    .max_nodes(2_000)
    .max_work(524_288)
    .nest_limit(12);

assert!(parser.parse("**你好**").is_ok());
assert_eq!(parser.parse(&"字".repeat(6_000)), Err(ParseError::InputTooLong));
```

| 配置 | 默认值 | 行为 |
| --- | ---: | --- |
| `max_bytes` | 1,048,576 | 按 UTF-8 字节数先行检查，超限返回 `InputTooLong` |
| `max_nodes` | 100,000 | 限制同时存在的节点数，包含试解析的子节点，超限返回 `TooManyNodes` |
| `max_work` | 67,108,864 | 为扫描、嵌套尝试和引用处理计量，超限返回 `WorkLimit` |
| `nest_limit` | 20 | 达到上游嵌套阈值时，内层回退为文本，最大设置为 64 |

解析还遵循 0.28.0 的内部嵌套尝试次数预算，即输入的 UTF-16 码元数乘 20 再加 1,000。嵌套预算耗尽只影响语法识别。`max_work` 是计算量上限，具体单位会随实现优化调整。部署时应结合并发量设置每次解析的字节与节点限制。

## 性能实测

在 Windows 和 Ryzen 7 7800X3D 上，解析一条 174 字节的中日韩英混排合成帖子，10,000 次采样的 P50、P95 和 P99 分别为 1.0、1.1 和 2.0 微秒。每次解析有 4 次分配和 2 次扩容，累计申请 1,520 字节。独立的吞吐量测试测得 160.27 MiB/s。

[基准报告](docs/benchmarks/README.md) 包含测试环境、优化前后对照、15 种输入的 CSV 数据和复现命令。

## 测试与开发

```sh
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
cargo bench --locked --bench mfm
cargo bench --locked --bench metrics
cargo bench --locked --bench allocations
rustup target add wasm32-unknown-unknown
cargo build --locked --release --lib --target wasm32-unknown-unknown
```

官方语料已随仓库提交。常规 Rust 测试无需 Node.js。执行实时差分和 Emoji 表校验时使用 Node.js 22 及以上版本。

```sh
npm ci --prefix tools/compat --ignore-scripts
cargo test --locked --test compat -- --ignored --nocapture
npm ci --prefix tools/emoji --ignore-scripts
npm test --prefix tools/emoji
```

[贡献指南](CONTRIBUTING.md) 介绍属性测试、模糊测试和 CI。[发布指南](docs/releasing.md) 说明打包和发布步骤。

## 许可证

采用 [MIT](LICENSE) 许可证，版权归 HePudding 所有。上游语料、表情匹配表和开发依赖的许可见[来源清单](docs/licenses.md)。
