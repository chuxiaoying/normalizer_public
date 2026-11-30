# Hello World：普通输入默认非空

## 设计意图

检验默认普通形参在已声明合同下非空，区别不可达的 null 分支和显式可空入口。不可把空集合、空文本当成 null，或把入口非空扩展到所有成员。

## 输入原始代码

入口接收两个普通文本参数并返回主文本。业务合同没有允许空值的声明，案例重点是普通参数的统一非空类型合同。

```java
class Greeting {
    static String label(String name, String fallback) {
        return name;
    }
}
```

## AI 预处理结果

**原样通过。** 这是 Java 原生参数返回。Normalizer 按统一业务类型合同把未标记的普通参数视为非空，不为宿主语言允许的 null 自动增加异常路径。

**预处理要点**：普通输入合同由统一业务类型规则提供，AI 和工程都不为每个案例临时添加空值假设。

## 归一化最终结果

```yaml
schema: normalizer.pers/1

entry:
  function: src/Greeting.java#Greeting.label
  returns: text

P:
  parameters:
    name:
      position: 0
      type: text
    fallback:
      position: 1
      type: text

R: name
```

如果业务允许 name 为空，源码或预处理合同必须显式写出 `text?` 和对应处理。当前案例保持两个普通非空输入，因此没有空引用异常分支。

**PERS 验收要点**

- 输入有效性属于统一业务合同，不能由每个入口依赖宿主语言的默认能力自行猜测。
- 没有显式可空声明时，PERS 专注于业务允许的输入域。

**非空返回要覆盖每条正常路径。** 若入口把 `name` 声明为可空，却仍声明返回非空文本，`return useName ? name : "Guest"` 不满足合同：`useName = true` 且 `name = null` 时正常返回 null。应指出这条合同冲突，不为源码补缺省或发布假的非空 PERS。
