import normalizer.intrinsics.N;
class GroupRow { int account_id; }
class Entry {
 static int run() {
    GroupRow[] rows; /* @normalizer-ir rows = from demo as b yield { account_id: b.account_id } */
    int result;
    /* @normalizer-ir result = count from rows as N where N.account_id == 3 */
    return result;
 }
}
