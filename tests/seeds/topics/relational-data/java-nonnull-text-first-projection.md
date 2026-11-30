# 非空文本的有序选择拒绝可空投影

## 设计意图

有序选择 `first … else` 落到**非空文本**目标时，投影与回退都必须是非空文本。本例投影来自可空文本字段、目标声明为非空 `String`，应被拒绝。

## 输入原始代码

```java
import normalizer.intrinsics.N;
class RecNP { int id; @N.Nullable String label; }
class NullProj {
    static String run(int accountId) {
        RecNP[] rows;
        /* @normalizer-ir rows = from bill as b where b.account_id == accountId order by b.id yield { id: b.id, label: b.label } */
        String picked;
        /* @normalizer-ir picked = first from rows as r yield r.label else "none" */
        return picked;
    }
}
```

## AI 预处理结果

**原样通过。** 预期在归一化阶段被类型契约拒绝。

## 归一化最终结果

拒绝：`[NORM-PROJECT] non-null text first requires non-null projection and fallback`。
