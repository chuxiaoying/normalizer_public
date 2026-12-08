# 规范源码如何交给解析器与内核

本页供维护解析器、场景适配和内核加载的人使用。输入应具备什么语义，以[AI救赎](../../design/提纲.yaml#AI救赎)和[分析副本校验规则](../../design/提纲.yaml#AI救赎/分析副本先通过静态校验)为准；原生类型边界函数查[原生标准操作的合同](../../design/提纲.yaml#design-ai-02)。扩展指令的放置和赋值查[静态校验规则](../../design/提纲.yaml#design-ra-02)。声明的名字和标注位置见[声明标记](../../design/提纲.yaml#design-source-markers)。指令主体的完整清单分别在[关系代数语法](../../design/提纲.yaml#关系代数/关系代数语法)和[局部映射扩展](../../design/提纲.yaml#design-local-map)。这些规则不在这里重新列一份。

| 交接 | 看哪里 | 保留的工程信息 |
|---|---|---|
| Java 源码 → 入口和闭合调用 | `crates/simulator-parser/src/`、`crates/java-frontend/src/admission.rs`、`crates/java-frontend/src/admission/entry_binding.rs` | 解析时保留所属类型、源码位置和参数签名。解析失败沿用原文件及可用行列；部分静态绑定诊断只给出入口或方法身份和失败原因，不保证每条都有源码行列。 |
| 独立模块 / 前端 VO 场景 → 内部工程数据 | [TypeScript 适配](../tools/frontend/README.md)、`tools/scenarios/module-project.mjs` | 从已准备的严格 `.ts` 封装有类型的 `normalizer.kernel-input/1` JSON。CLI 不读取原始组件或改写对照；这类材料由预处理侧保留供审查。 |
| 内部工程数据 → 内核输入 | `crates/normalizer-engine/src/kernel_input.rs`、`crates/normalizer-ir/src/carrier.rs` | 核对载体、声明绑定和表达式类型；这些节点与诊断属于内部交接，不是最终 PERS。 |

`crates/` 相对 `implementation/packages/normalizer/`，`tools/` 相对 `implementation/`。用户命令统一查[CLI 参考](../../usage/cli.md)；内部 JSON 不是额外的公开 CLI。修改任一交接字段，要同时核对生成端、加载端、失败阶段和诊断所能提供的源码定位，再以种子派生的完整 PERS 验收。语言特定的源码证据保留在对应入口，不为同一语义增设第二套 PERS 格式。

## 内部适配信封

以 `normalizer-ir/src/carrier.rs` 的执行节点、入口合同与正式回归为准。Java 前端直接交付 `LoweredEntry`；TypeScript 通过内部 JSON 交付同一种执行图。TypeScript 适配方写入 `entries`、`functions` 和 `entry_contexts`：入口标识对应执行体，执行体自带有序参数、返回类型和可校验的源码来源；入口上下文把它们绑定回业务入口。适配方不生成 Java 声明，内核装载不调用 Java parser。局部关系指令交接为结构化查询；引擎按已绑定的行与类型执行。

排查时核对入口上下文是否齐全、参数位置是否连续、外部类型的字段是否闭合。不能从其他入口借同名声明；参数与结果的绑定以显式字段为准，不依赖 JSON 键顺序。样例载体见场景适配器，工程验收见[验证入口](../docs/validation.md)。
