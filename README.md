# nexus-repo-uploader

将本地离线 Maven 仓库上传到 Nexus（或任意兼容 Maven 布局的仓库）的独立命令行工具。

- 跨平台：Linux / macOS / Windows
- 无需安装 JDK 或 Maven
- 配置文件可选
- 默认读取当前 Maven 配置：`~/.m2/settings.xml`（Windows 为 `%USERPROFILE%\.m2\settings.xml`）
- 可在当前目录生成样本配置文件

## 下载

从 GitHub Releases 下载对应平台的压缩包：

https://github.com/songweian/nexus-repo-uploader/releases

| 平台 | 文件 |
| --- | --- |
| Linux x86_64 | `nexus-repo-uploader-linux-x86_64.tar.gz` |
| Linux aarch64 | `nexus-repo-uploader-linux-aarch64.tar.gz` |
| macOS Intel | `nexus-repo-uploader-macos-x86_64.tar.gz` |
| macOS Apple Silicon | `nexus-repo-uploader-macos-aarch64.tar.gz` |
| Windows x86_64 | `nexus-repo-uploader-windows-x86_64.zip` |

## 快速开始

生成样本配置：

```bash
nexus-repo-uploader init
```

会在当前目录写出 `nexus-repo-uploader.toml`。之后可直接执行：

```bash
nexus-repo-uploader
```

未提供配置文件时，工具会读取默认 Maven `settings.xml`，本地仓库默认为其中的 `localRepository`，否则使用 `~/.m2/repository`。

指定目标仓库上传：

```bash
nexus-repo-uploader \
  --nexus-url http://nexus.example.com:8081 \
  --repository maven-releases \
  --server-id nexus
```

也可以直接给出完整仓库地址：

```bash
nexus-repo-uploader \
  --local-repository /path/to/offline-repo \
  --repository-url http://nexus.example.com:8081/repository/maven-releases \
  --username admin \
  --password secret
```

先演练：

```bash
nexus-repo-uploader --dry-run
```

## 配置优先级

1. 命令行参数
2. `--config` 指定的配置文件
3. 当前目录下的 `nexus-repo-uploader.toml`（如果存在）
4. Maven `settings.xml`
5. 内置默认值

`settings.xml` 中的 `${env.NAME}` 会被替换为环境变量。Maven 加密密码（`{...}`）不会自动解密，请改用环境变量或 `--password`。

## 常用参数

| 参数 | 说明 |
| --- | --- |
| `init` | 在当前目录生成样本配置 |
| `--config` | 指定配置文件 |
| `--settings` | 指定 Maven settings.xml |
| `--local-repository` | 本地离线仓库目录 |
| `--repository-url` | 完整目标仓库 URL |
| `--nexus-url` / `--repository` | 拼装 Nexus 仓库地址 |
| `--nexus-version` | `3` 或 `2`，默认 `3` |
| `--server-id` | 从 settings.xml 读取账号 |
| `--username` / `--password` | HTTP Basic 认证 |
| `--dry-run` | 只列出将要上传的文件 |
| `--includes` / `--excludes` | 路径前缀或 glob |
| `--threads` | 并发数，默认 4 |

## 构建

```bash
cargo test
cargo build --release
```

## License

Apache License 2.0
