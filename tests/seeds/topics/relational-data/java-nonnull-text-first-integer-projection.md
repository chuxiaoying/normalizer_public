# 非空文本的有序选择拒绝非文本投影

## 设计意图

有序选择落到**非空文本**目标时，投影必须是文本（`text_projection`）。本例把整型字段投影到非空 `String` 目标、回退也用整型（以通过类型匹配检查），应在 `text_projection` 这一项上被拒绝。

## 输入原始代码

```java
import normalizer.intrinsics.N;
class RecIP3 { int id; String label; }
class IntProj3 {
    static String run(int accountId) {
        RecIP3[] rows;
        /* @normalizer-ir rows = from bill as b where b.account_id == accountId order by b.id yield { id: b.id, label: b.label } */
        String picked;
        /* @normalizer-ir picked = first from rows as r yield r.id else 0 */
        return picked;
    }
}
```

## AI 预处理结果

**原样通过。** 预期在归一化阶段被非空文本契约拒绝。

## 归一化最终结果

拒绝：`[NORM-PROJECT] non-null text first requires non-null projection and fallback`。
