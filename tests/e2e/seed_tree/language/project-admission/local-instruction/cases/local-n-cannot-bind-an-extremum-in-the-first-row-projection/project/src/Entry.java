import normalizer.intrinsics.N;
class Entry {
 static int run(int N) {
    int[] values = new int[] {5, 2};
    int result;
    /* @normalizer-ir result = first from values as row yield N.min(row, 4) else -1 */
    return result;
 }
}
