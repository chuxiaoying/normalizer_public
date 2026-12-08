import normalizer.intrinsics.N;
class Batch {
    static int firstId(int[] ids, int header) {
        if (ids.length == 0) return 0;
        int total;
        /* @normalizer-ir total = sum from [0, N.length(ids)) as i where ids[0] == header yield ids[i] */
        return total;
    }
}
