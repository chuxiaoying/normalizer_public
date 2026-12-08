import normalizer.intrinsics.N;
class Entry {
 static int run() {
    int[][] groups = new int[][] { new int[] {2, 3}, new int[] {4} };
    int result;
    /* @normalizer-ir result = sum from groups as row where N.min(2, 5) == 2 yield sum from row as value yield value */
    return result;
 }
}
