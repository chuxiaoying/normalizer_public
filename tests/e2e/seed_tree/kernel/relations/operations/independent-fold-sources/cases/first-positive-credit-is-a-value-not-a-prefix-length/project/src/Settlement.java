import normalizer.intrinsics.N;
class Settlement {
    static int total(int[] credits) {
        int limit;
        /* @normalizer-ir limit = first from [0,N.length(credits)) as i
           where credits[i] > 0 yield credits[i] else 0 */
        int settled;
        /* @normalizer-ir settled = sum from [0,limit) as j yield credits[j] */
        return settled;
    }
}
