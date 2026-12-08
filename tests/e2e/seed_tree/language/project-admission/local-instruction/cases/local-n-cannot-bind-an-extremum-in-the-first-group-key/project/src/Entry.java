import normalizer.intrinsics.N;
class GroupRow { int account_id; }
class Entry {
 static int run(int N) {
    GroupRow[] bills; /* @normalizer-ir bills = from bill as b yield { account_id: b.account_id } */
    int result;
    /* @normalizer-ir result = count groups from bills as row by N.max(row.account_id, 0) */
    return result;
 }
}
