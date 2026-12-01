# Hello World：抽取两个候选，保持每次选择的完整记录

## 设计意图

检验相同候选条件下两次选择仍独立，一次结果的多个字段共享同一选择。重命名本地记录不改变身份；把读取移到第二次选择必须改变 R 引用的成员。

[本主题](README.md)

本例的合同限于有声明、非空的候选与备用记录；归一化观察内容，不承诺 Java 引用身份。

## 输入原始代码

数组、备用项及数组成员都不是 null。业务允许每次从非空集合任选一整条，无概率或遍历顺序要求。空集两次都使用调用者给定的备用项。

```java
import java.util.Arrays;
record Offer(String code, int price) {}
record Pick(String firstCode, int firstPrice, String secondCode) {}
class Offers {
    static Pick sample(Offer[] offers, Offer backup) {
        Offer first = Arrays.stream(offers).unordered().findAny().orElse(backup);
        Offer second = Arrays.stream(offers).unordered().findAny().orElse(backup);
        return new Pick(first.code(), first.price(), second.code());
    }
}
```

## AI 预处理结果

在两个 findAny 的原位置分别绑定一次已有的 choose 语义：items 均取 offers，empty 均取 backup。保留原生 record、Pick 的三个结果字段及原构造顺序。完整的候选进入选择，两个调用点各有独立身份。[成员选择种子](../unified-canonical-form/java-member-choice.md)

```diff
--- a/src/Offers.java
+++ b/src/Offers.java
@@ -1,10 +1,11 @@
-import java.util.Arrays;
 record Offer(String code, int price) {}
 record Pick(String firstCode, int firstPrice, String secondCode) {}
 class Offers {
     static Pick sample(Offer[] offers, Offer backup) {
-        Offer first = Arrays.stream(offers).unordered().findAny().orElse(backup);
-        Offer second = Arrays.stream(offers).unordered().findAny().orElse(backup);
+        Offer first;
+        /* @normalizer-ir first = choose from offers else backup */
+        Offer second;
+        /* @normalizer-ir second = choose from offers else backup */
         return new Pick(first.code(), first.price(), second.code());
     }
 }
```

注释中的 choose 是原位关系指令：两个源码位置分别代表独立的选择位置、候选和缺省值；下方 R 中的 `CHOOSE` 每次选一整条记录。投影只读已声明的字段值；不能把选中的记录当作可写引用。

## 归一化最终结果

```yaml
schema: normalizer.pers/1

types:
  Offer: { fields: { code: text, price: number } }
  Pick: { fields: { firstCode: text, firstPrice: number, secondCode: text } }
entry: { function: src/Offers.java#Offers.sample, returns: Pick }
P:
  parameters:
    offers: { position: 0, type: 'Offer[]' }
    backup: { position: 1, type: Offer }
R: |-
  CHOOSE(offers DEFAULT backup AS member0 YIELD
    CHOOSE(offers DEFAULT backup AS member1 YIELD
      {firstCode: member0.code, firstPrice: member0.price, secondCode: member1.code}))
```

`member0.code` 和 `member0.price` 来自同一份报价。第二次选择绑定到 `member1`，可以与第一份相同，也可以不同。

**判别例**　候选为 (A,7)、(B,9) 时，(A,7,B) 和 (A,7,A) 都允许，(A,9,B) 不允许。

增加布尔字段 `available` 时，`Offer` 的公开形状包含 `available: bool`，而没有读取它的 `Pick` 结果保持不变。不因字段类型变化而重排或合并两个选择。

若源类型声明 `class Offer { Object payload; }`，先从 `offers` 任选一条（为空则取 `backup`），再原样返回选中记录的 `payload`。按[宽类型值](../../../../design/chapters/01-符号执行.md#se-03-宽类型值按源码语义执行)保留字段和返回类型 `unknown`，R 为 `CHOOSE(offers DEFAULT backup AS member0 YIELD member0.payload)`，不猜测值的具体类型，也不追加一次选择。

备用记录经由局部别名 `Offer same = backup` 仍是同一个已取得的入口值。首个选择若从 `same` 取得备用值，R 仍写 `DEFAULT backup`，不新增参数或第三次选择。

### 已选记录的源码访问器

访问器可先把字段存入局部变量再返回，也可对已取得的整数价格加零。两种写法都不改变被选记录的字段或引入观察；各自的完整 PERS 与直接返回字段的原例一致。

**嵌套字段仍来自同一次选择。** 若 `record Offer(Amount amount)` 的 Amount 已交付且声明 `int units`，候选、备用项及其 amount 均非空，执行 `selected.amount().units` 读取选中报价的数量。按 SE-01、RA-09 和 PERS-01，完整类型分别声明 Offer.amount 与 Amount.units，R 为 `CHOOSE(offers DEFAULT backup AS member0 YIELD member0.amount.units)`；不把 amount 当作一个数、不增加选择，也不改用备用项的字段。本例仍只观察内容，不比较 Java 引用身份。

**较早选中的记录字段可作为后来整数任选的缺省。** 第一次从 offers 取得一个 Offer，空时取 backup。把该次已取得的 `price` 作为第二次从 values 任选的缺省；只在 values 为空时用它。两个选择仍各有身份，并用外层 `member0.price` 把实际值交给内层，不重新选择一条报价。

### 所选报价是原生数组求和的起点

先从候选报价中选择一条，空时使用备用报价，再以该次取得的 `price` 为初值，用原生 `for` 累加一组独立的调整值。不应为每项调整重新任选，也不能把选择变成一个新的入参。若所选价为 7、调整为 `[2, -1]`，结果是 8；调整数组为空时仍保留价 7。完整 PERS 的一次 `CHOOSE` 包裹选中价格加上调整总和。

### 选中记录不能替源码访问器补出不存在的类型

候选记录允许有 `Object` 字段，归一化可以按宽类型保留字段，但不能自动把它当成精确小数、整数或布尔。以下变体故意让一个方法写成 `int read() { return payload; }`，其中 `payload` 是 `Object` 字段；即使调用者随后能对声明的 `int` 做整数操作，这个方法体在 Java 中仍不合法，必须在源码准入时指出 `Offer.read` 的返回类型不对，不能到执行或 PERS 阶段才发现。

同一不合法的声明放到成员任选之后，分别让调用者用它当精确乘法的左操作数、右操作数、舍入值或舍入位数；也对照取反、三元条件、数组长度、数组下标以及 `var` 推断后的赋值。所有变体都要求源码类型错误，不取得记录、不输出 PERS。与合法地原样返回 `Object` 字段的用例严格区分，不因为选择值是符号化的就猜它的实际类型。

同一宽类型规则也约束成员读取：`Object payload` 自身是合法字段，但 `int read() { return payload.code; }` 不合法，因为源码并未证明 `payload` 具有 `code`。即使候选记录和缺省记录使用同一声明，任选也不会缩窄这个字段的类型。应在源码准入报告 `Offer.read` 的类型错误，不执行任选、不输出 PERS。
