# Java：赋值是否合法与业务数值表示分开

## 设计意图

区分声明初始化、普通赋值、复合赋值、返回等上下文的 Java 源码类型规则。`x += rhs` 与 `x = x + rhs` 的转换规则不同。后续覆写同一变量时，仍须校验前一次赋值。一般算术采用精确业务数值。若复合赋值写回窄整数槽，返回值或后续读取应保留实际观察到的写回转换。

[本主题](README.md)

## 输入原始代码

```java
class AssignmentConversion {
    static int read() {
        int value = 99;
        value += 99L;
        return value;
    }
}
```

## AI 预处理结果

**原样通过。** 复合赋值按 [Java 复合赋值](https://docs.oracle.com/javase/specs/jls/se25/html/jls-15.html#jls-15.26.2) 的源码规则可以把计算结果转回左侧类型。将其改为简单赋值后，右侧是 `long`，不能按 [Java 赋值上下文](https://docs.oracle.com/javase/specs/jls/se25/html/jls-5.html#jls-5.2) 隐式赋给 `int`。

## 归一化最终结果

```yaml
schema: normalizer.pers/1
entry: { function: src/AssignmentConversion.java#AssignmentConversion.read, returns: number }
P: { parameters: {} }
R: '198'
```

| 对照 | 独立预期 |
|---|---|
| 改为 `value = value + 99L` | 编译期无隐式缩窄，入口拒绝且无 PERS |
| 先做非法普通赋值，再将它覆盖 | 仍然拒绝，源码不因写入不可观察而合法 |
| 声明、数组元素初始化或返回把 `long` 隐式赋给 `int` | 相同源码赋值规则，均在入口拒绝 |
| 将同一个累加用在 `long` 声明和返回上 | 合法，业务结果仍为 `198` |
| 用 `byte value = 127; value += 1; return value;` | 加法得到 `128`，写回 `byte` 槽得到 `-128`，返回值读到 `-128`。 |
| 用 `short signed = 32767; signed += 1;` 或 `char unsigned = 0; unsigned -= 1;` | 按目标槽的有符号或无符号范围写回。读回 `signed` 得 `-32768`，`unsigned -= 1` 的表达式结果是 `65535`。 |
| 简单赋值或返回的整数／字符字面量（可带一元正负号）转为 Java `byte` 或 `short` | 编译期只允许落在各自范围内：−128…127、−32768…32767；归一化仍使用精确业务数值。 |
| 普通赋值直接读取非编译常量的参数或局部变量（例如将 `int` 赋给 `byte` 或 `short`，或将 `short` 赋给 `byte`） | 即使变量恰好存着范围内的值，入口也不能按常量隐式窄化。允许 `byte` 到 `short` 的宽化；带编译常量初值的 `final` 局部变量仍可按常量规则转换。 |
| 循环计数器声明为 `final` 却执行递增，或给已有初值的 `final` 局部变量再赋值 | 均违反 Java 编译规则；确定终止不附带修改权限 |

此例只验收已列出的源码转换方向。更一般的常量表达式（包括算式和常量绑定）的缩窄证明、以 `char` 为目标的转换、引用和装箱的赋值转换、空白 `final` 的确定赋值及一般方法参数转换分别有自己的规则，不能由这些场景推断已全部支持。
