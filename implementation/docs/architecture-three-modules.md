# CLI 入口、多语言前端与符号执行引擎

[AI救赎](../../design/chapters/04-AI救赎.md)定义 AI 预处理的职责。它在 CLI 之前交付纯净 Java 或 TypeScript 工程，不是分析运行时的一部分。[符号执行](../../design/chapters/01-符号执行.md)与[PERS登场](../../design/chapters/07-PERS登场.md)定义执行与观察结果。

| 模块 | 责任 |
|---|---|
| CLI 入口 | 读取命令和工程，选择语言前端和入口，调度分析，发布最终 PERS 或诊断。不计算业务语义。 |
| 多语言前端 | 解析、绑定、静态检查并把 Java、TypeScript 翻译成统一 IR。TypeScript 模块及 VO 生产、消费共用这条职责边界；它们不是不同语言。 |
| 符号执行引擎 | 在统一 IR 上建立栈帧和堆，执行路径分裂与合并、异常和副作用、数学化简和统一定形，生成最终 PERS。不以源语言或场景名选择执行规则。 |

统一 IR 是前端与引擎的契约，包含执行节点、类型、入口标识及源码来源，不是第四个运行模块。CLI 用法见[使用区](../../usage/cli.md)，工程交接和发布分别见[源码交接](../contracts/normalized-source-contract.md)与[PERS 机器接口](../contracts/business-pers.md)。

**依赖只能朝交接契约走。** Shell 启动器、`tools/cli/` 和 Rust `pipeline` 二进制负责调度。Java 的 `java-frontend` 与 TypeScript 的 `tools/frontend/`、`tools/scenarios/` 交付执行图，不调用引擎。两边使用 `normalizer-ir` 的同一套执行节点和入口合同。独立的 `normalizer-engine` 不依赖解析器或语言前端，不能读取源码 AST，也没有第二套解释器。

`python3 implementation/tools/architecture/check_boundaries.py` 检查 Rust 直接和传递依赖、TypeScript 适配禁止依赖 CLI 传输和执行设施。

**前端可以证明类型和绑定，不能试跑。** 即使分支守卫是字面量，也交付守卫和两个分支。前端可以验收循环形状与候选边界，不能在前端试跑循环证明哪个分支会退出。能绑定却没有实现的调用保留在 IR，只有引擎真正到达时才能报执行中止。元组保留槽位及观察描述，真假判断、计数和最终投影由引擎计算。

改动接线时分别验证解析和加载、真正执行及最终发布。结构检查通过只能证明交接结构；完整 PERS 或拒绝必须用[正式 CLI 回归](../../tests/README.md)验收。诊断归属和排查顺序见[维护路由](agent-maintenance.md)。
