import normalizer.intrinsics.N;
class BillMemoRow { int id; @N.Nullable String memo; } class DifferentBill { int id; @N.Nullable String memo; }
class NullMemoService { static boolean firstRowHasNullMemo(int accountId) {
BillMemoRow[] bills;
/* @normalizer-ir bills = from bill as b where b.account_id == accountId yield { id: b.id, memo: b.memo } */
DifferentBill[] changed = bills; return changed == null; } }
