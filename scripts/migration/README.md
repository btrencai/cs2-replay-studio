# scripts/migration

阶段 0 的对照工具，只依赖 Python 3 标准库。

| 文件 | 用途 |
| --- | --- |
| `check_baseline.py` | 按基线提交复核 `docs/migration/baseline.md` 的度量数字 |
| `diff_files.py` | 级别 1 文件对比（长度、SHA-256、首个不同字节） |
| `demo_info.py` | 用基线 `source2.exe` 读 demo 的 map / patch / 玩家数（本地用） |
| `case_manifest.example.json` | 匿名样本清单的字段模板（示例占位，不是真实数据） |

```powershell
python scripts/migration/check_baseline.py
python scripts/migration/diff_files.py go.dem rust.dem
python scripts/migration/demo_info.py path\to\demo.dem
```

规则：真实清单 `cases.local.json`、基线构建产物与跟踪日志只在本机保存，不进版本库。
`diff_files.py` 退出码 0=相同、1=不同、2=读取出错。
