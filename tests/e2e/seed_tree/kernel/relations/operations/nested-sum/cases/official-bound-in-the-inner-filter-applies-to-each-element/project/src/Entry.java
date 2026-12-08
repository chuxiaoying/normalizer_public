import normalizer.intrinsics.N;
class Entry {
 static int run(int[][] groups) {
    int result;
    /* @normalizer-ir result = sum from groups as row yield sum from row as value where value <= N.min(3, 5) yield value */
    return result;
 }
}
