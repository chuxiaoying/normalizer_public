# `@normalizer-ir` 现有语法（反推自实现，作为后续用例与报告的标准）

本文只记录**在本仓库实现上实测过**的形式：通过 `normalizer source` 成功产出 PERS 的写法，以及被解析器/适配器明确拒绝的写法。凡未列出的形式，等于尚未验证，不要当作受支持。

## 1. 指令的词法位置

指令写在块注释里，注释以可选空白后紧跟 `@normalizer-ir` 开头（实现见 `crates/simulator-parser/src/parser.rs` 的 `local_ir_start`）。同一方法内可出现多条指令。

```
/* @normalizer-ir total = sum from bill as b where b.account_id == accountId yield b.amount */
```

多行写法同样有效：

```java
/* @normalizer-ir
   rows = from bill as b where b.account_id == accountId order by b.id yield { id: b.id, label: b.label }
*/
```

## 2. 语句形状

统一是「赋值」：`<局部变量> = <关系或标量表达式>`。

## 3. 关系来源（实测可用）

| 形态 | 示例 | 说明 |
| --- | --- | --- |
| 物理表 | `from bill as b` | 别名**必须**写 |
| 已物化的行 | `first from rows as r …`、`count from rows as r` | `rows` 为记录数组参数 |
| 记录数组参数 | `count from rows as r` | 记录字段直接作为列 |
| 标量数组参数 | `sum from values as value yield value` | 元素别名常写 `value` |
| 区间 | `count from [0, limit) as i`、`sum from [2, limit) as i yield i` | 上下界为整数表达式 |

## 4. 子句与聚合（实测可用）

| 形态 | 示例 |
| --- | --- |
| 筛选 | `from bill as b where b.account_id == accountId …` |
| 投影 | `… yield { id: b.id, label: b.label }` |
| 排序 | `… order by b.id …` |
| 求和 | `sum from bill as b where … yield b.amount` |
| 计数 | `count from rows as r` |
| 首次 | 源为**已物化行**时不要重复 `order by`：`first from rows as r yield r.label else "none"`（物化时已排序）；源无序时才需要排序，否则报 `first requires an ordered input` |
| 切片首次 | `first from values[1:] else 0` |
| 嵌套求和（二维） | `sum from groups as group yield sum from group as value yield value` |

## 5. 表达式（实测可用）

- 整数、字符串字面量；参数与局部变量；`r.field` 行字段；`values[i]` 下标；`values[k:]` 切片。
- 比较：`==`、`!=`、`<`、`<=`、`>`、`>=`；逻辑：`and`/`or`（另有布尔参数直接作条件）。
- 算术：`+`、`-`、`*`；区间上下界可用加法组合，如 `count from [0, a + b) as i`。

## 6. 已知被拒绝的形式（实测错误文案）

| 写法 | 实测结果 |
| --- | --- |
| `count from value`（省略 `as`） | `[PARSE] … invalid @normalizer-ir`（`as` 为必需） |
| `… yield … when regular` | `invalid @normalizer-ir: trailing relation input: when regular` |
| `sum from [0, a) as i yield count from [0, b) as j` | `[PARSE]`——yield 内不允许嵌套聚合 |
| `count from [0, a) as i + count from [0, b) as j` | `[PARSE]`——两个聚合不能相加 |
| 以 `$` 开头的标识符（如 `$extra`） | `invalid @normalizer-ir: expected identifier` |
| 记录数组当标量数组用 | `expected a row vector` |
| 三元/可空文本比较放进三元再参与 IR | `the adapter could not build a checked executable`（该文案是降级兜底，不指明具体缺口） |

## 7. 判读提示

- 「行已被执行但分支方向为 0」与「该行从未执行」是两种不同状态，报告时必须分开写；分支数据用 `llvm-cov export` 取（`show` 对部分文件不输出分支行）。
- 同一行可能有多条分支，记账需带分支列号，否则会把相邻分支的命中算到目标点上。

## 8. 追加实测（本轮新增）

- **`first` 必须带 `order by`**：`first from rows as r yield r.active else false` 报 `first requires an ordered input`；写成 `first from rows as r order by r.id yield r.active else false` 才被受理。
- **布尔字段可作为投影**：记录含 `boolean` 字段时，`yield r.active` 合法，返回类型声明为 `boolean` 即可，PERS 正常生成。
- **范围**：普通布尔 first 不触发业务布尔计划的域证明（`proof_boolean_domain`），该函数只服务业务计划中的布尔取值。
- **区间上界要先用 Java 局部变量接住 `.length`**：`count from [0, values.length) as i` 会被当作记录字段访问而报 `field requires immutable record`；正确写法是先 `int length = values.length;`，再在指令里写 `first from [0, length) as i where values[i] > cutoff yield values[i] else fallback`（可参考 `tests/e2e/cases/compositions/loops-and-collections/composition-loop-early-selection/PrefixSelection.firstAbove`）。
- **早停选择必须写成指令，不能用纯 Java 循环**：`for (i…) { if (values[i] > cutoff) return values[i]; } return fallback;` 会被拒绝（`输入不满足当前规范 Java 合同`）；正确做法是像 `PrefixSelection` 那样用 `first from [0, length) as i where values[i] > cutoff yield values[i] else fallback`。注意 `external-boundaries` 下的用例不写指令，是因为它们的行为由 native 调用直接建模，不代表普通循环会被自动降级。
- **区间内按标量下标读文本数组不被受理**：`first from [0, length) as i where i > cutoff yield labels[i] else fallback`（`String[] labels`）报「输入不满足当前规范 Java 合同」。照 `PrefixSelection` 的结构用 **`int[]`** 可以通过；文本数组的区间投影目前没有可用的写法。

## 9. 读懂拒绝：错误码在首行

被拒时 stderr 首行是 `[NORM-XXX] kind=… stage=…`，**具体原因在码和 location 首行**，`problem=` 那行只是通用措辞。排查时不要只取 `problem=`：

- `[NORM-EXPLICIT-THROW]`：抛出的是 JDK 异常时要求先声明类型化异常。示例：`throw new IllegalStateException()` 被拒；改为自定义 `class X extends RuntimeException {}` 再 `throw new X()` 即可受理。
- `[NORM-METHOD-SHAPE]`：方法签名形态不受支持（例如 `String[]` 参数做区间投影）。
- `[PARSE] … invalid @normalizer-ir`：指令语法错误，报错行号列号直接可读。

因此"输入不满足当前规范 Java 合同。"**不是无信息兜底**，它总是伴随一个具体错误码；只 grep `problem=` 会丢掉关键信息。

## 10. 写指令（实测自仓库现有用例）

```
affected = delete from bill as b
    where b.account_id == accountId and b.status == "CLOSED"
    returning affected_rows
    atomic throws DatabaseWriteError
```

- 需要先声明异常类型：`class DatabaseWriteError extends RuntimeException {}`。
- `returning affected_rows` 取得影响行数；后续可 `this.removed += affected;` 写入口状态（`@N.EntryState`）。
- 入口为实例方法时用 `Class.INSTANCE.method`。
- 参考用例：`composition-sql-write-and-inmemory-state/CleanupLog.INSTANCE.removeClosed/original`。
- 本次尝试把该写指令放进 `if (step > 0)`（`step` 来自三元）以形成带 CASE 的守卫，在载体阶段被拒（`NORM-PROJECT`, `stage=carrier`，无具体码），说明"条件写 + 含 CASE 守卫"这一组合当前不可用。

### 写指令的两条硬边界（单变量对照实验）

以 `CleanupLog` 的写法为基线（可用），每次只改一处：

| 改动 | 结果 |
| --- | --- |
| 基线：`int affected;` + 顶层写指令 | ✅ 通过 |
| 只把 `int affected;` 改成 `int affected = 0;` | ❌ `NORM-PROJECT` / `stage=carrier` |
| 只把顶层写指令包进 `if (flag) { … }`（不初始化） | ❌ `NORM-PROJECT` / `stage=carrier` |

因此：写指令的目标变量**不能预先初始化**；写指令**不能放在条件分支里**——即"条件写"在用户层写不出来。这条是按"入口、先例、对照实验"三项取证得出的，不是"试几次没成"。
- **对已物化行再写 `order by` 会导致载体阶段失败**：`first from rows as r order by r.id yield …` 在 `stage=carrier` 报 `NORM-PROJECT`；去掉 `order by` 立即通过。单变量对照：M0（无指令）通过、M5（无 order by）通过、M3/M4（有 order by）失败。

- **Java 源码里的文本比较不可用**：`label == "x"` 报 `NORM-PROJECT`（`stage=carrier`，与 `@N.Nullable` 无关，普通 `String` 同样失败）；`label.equals("x")` 报 `NORM-UNBOUND-CALL`（库方法不在可受理范围）。文本比较只能写在 `@normalizer-ir` 的谓词里，例如 `where b.status == "CLOSED"`。

## 实测补充：会被准入/预处理挡住的写法（第三期探索）

以下写法**到不了内核的语义检查**，会在更早的阶段被拒，不能用来触发内核诊断：

| 写法 | 实际输出 |
| --- | --- |
| `values[true]`（布尔下标） | `integer range requires an exact integer` |
| `values[label]`（文本参数下标） | 同上，区间整数性先拦 |
| `values["x"]`（文本字面量下标） | `the adapter could not build a checked executable for the admitted source` |
| `values[i + 0]`（区间变量参与算术的下标） | `index projection cannot prove its subscript stays within the sequence` |
| `sum from bill as b yield b.label`（文本求和） | `the adapter could not build a checked executable for the admitted source` |
| 区间上界写 `length` 而非 `length(values)` | `unknown integer range operand length` |

相反，`first from [0, length(values)) as i yield values[i] else 0` 是**合法**的，会正常产出 PERS。写反例时应先避开上表这些形态，否则只会撞到更早的拒绝。
