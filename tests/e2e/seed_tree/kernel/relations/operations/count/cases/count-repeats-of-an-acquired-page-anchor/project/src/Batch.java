import normalizer.intrinsics.N;
class Batch {
    static int firstId(int[] ids) {
        if (ids.length < 7) return 0;
        int repeats;
        /* @normalizer-ir
           repeats = count from [0, N.length(ids)) as i where ids[i] == ids[2 * 3]
        */
        return repeats;
    }
}
