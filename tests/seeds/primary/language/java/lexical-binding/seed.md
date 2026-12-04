# 局部名称的作用域

**测试意图分类**　语言-Java-局部名称的作用域

两个互不重叠的分支都能使用同一个局部名字，每条路径读取本分支绑定的值。

## 原程序

```java
class LexicalScope {
    int tally;
    int read(boolean choose, int input) {
        int tally = input;
        if (choose) {
            int branch = tally + 1;
            return branch;
        } else {
            int branch = tally + 2;
            return branch;
        }
    }
}
```

## 预处理结果

[旧种子的原程序与预处理对照](../../../../topics/basic-contracts/java-lexical-declaration-scope.md)。本主例选取的正式入口是 `src/LexicalScope.java#LexicalScope.INSTANCE.read`。

[LexicalScope.java](original/src/LexicalScope.java)

## 预期 PERS

```yaml
schema: normalizer.pers/1
entry:
  function: src/LexicalScope.java#LexicalScope.INSTANCE.read
  returns: number
P:
  parameters:
    choose:
      position: 0
      type: bool
    input:
      position: 1
      type: number
R: CASE WHEN choose THEN input + 1 ELSE input + 2 END
```

[正式主用例](original/case.yaml) · [扩散规则](../../../../seed-tree.yaml)
