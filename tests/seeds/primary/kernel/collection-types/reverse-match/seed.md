# 序列的逆序匹配

**测试意图分类**　内核-集合类型-序列的逆序匹配

关闭序列须按打开序列的相反次序逐项匹配；长度一致仍可能在某项失败。

## 原程序

```java
import java.util.ArrayDeque;
record Task(int id) {}
class TaskBatch {
    static boolean complete(Task[] opened, Task[] closed) {
        var stack = new ArrayDeque<Task>();
        for (Task task : opened) stack.push(task);
        for (Task task : closed) {
            if (stack.isEmpty() || stack.pop().id() != task.id())
                throw new IllegalArgumentException();
        }
        return stack.isEmpty();
    }
}
```

## 预处理结果

[旧种子的原程序与预处理对照](../../../../topics/state-and-aliasing/java-lifo-release.md)。本主例选取的正式入口是 `src/TaskBatch.java#TaskBatch.complete`。

[TaskBatch.java](original/src/TaskBatch.java)

## 预期 PERS

```yaml
schema: normalizer.pers/1
types:
  Task:
    fields:
      id: number
entry:
  function: src/TaskBatch.java#TaskBatch.complete
  returns: bool
P:
  parameters:
    opened:
      position: 0
      type: Task[]
    closed:
      position: 1
      type: Task[]
R: LENGTH(closed) == LENGTH(opened)
throws:
  - type: java.lang.IllegalArgumentException
    when: LENGTH(closed) > LENGTH(opened) OR 0 < COALESCE(SUM(SELECT 1 FROM indices(LEAST(LENGTH(closed), LENGTH(opened))) AS i WHERE closed[i].id != opened[LENGTH(opened) - 1 - i].id), 0)
```

[正式主用例](original/case.yaml) · [扩散规则](../../../../seed-tree.yaml)
